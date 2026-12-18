//! Cookie storage, migrated from aria2 `CookieStorage.cc`.

use crate::cookie::Cookie;
use crate::cookie_helper::{is_numeric_host, parse};
use crate::ns_cookie_parser::NsCookieParser;
use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

/// Maximum number of cookies kept for one domain node.
pub const MAX_COOKIE_PER_DOMAIN: usize = 50;
const DOMAIN_EVICTION_TRIGGER: usize = 2000;
const DOMAIN_EVICTION_NUM: usize = DOMAIN_EVICTION_TRIGGER / 10;

#[derive(Debug, Default)]
pub struct DomainNode {
    label: String,
    parent: Option<usize>,
    children: HashMap<String, usize>,
    cookies: Vec<usize>,
    last_access_time: i64,
    lru_access_time: i64,
    in_lru: bool,
}

impl DomainNode {
    fn new(label: &str, parent: Option<usize>) -> Self {
        Self {
            label: label.to_string(),
            parent,
            children: HashMap::new(),
            cookies: Vec::new(),
            last_access_time: 0,
            lru_access_time: 0,
            in_lru: false,
        }
    }

    fn count_cookie(&self) -> usize {
        self.cookies.len()
    }

    fn contains(&self, cookie: &Cookie, cookies: &[Cookie]) -> bool {
        self.cookies
            .iter()
            .any(|&idx| &cookies[idx] == cookie)
    }

    fn empty(&self) -> bool {
        self.cookies.is_empty()
    }

    pub fn has_next(&self) -> bool {
        !self.children.is_empty()
    }

    fn find_cookie(&self, cookies: &[Cookie], out: &mut Vec<usize>, request_host: &str, request_path: &str, now: i64, secure: bool) {
        for &idx in &self.cookies {
            if cookies[idx].match_request(request_host, request_path, now, secure) {
                out.push(idx);
            }
        }
    }
}

/// Stores cookies in a reversed-domain tree and tracks domain LRU order.
#[derive(Default)]
pub struct CookieStorage {
    nodes: Vec<DomainNode>,
    cookies: Vec<Cookie>,
    lru_tracker: BTreeSet<(i64, usize)>,
}

impl CookieStorage {
    pub fn new() -> Self {
        Self {
            nodes: vec![DomainNode::new("", None)],
            cookies: Vec::new(),
            lru_tracker: BTreeSet::new(),
        }
    }

    pub fn store(&mut self, mut cookie: Cookie, now: i64) -> bool {
        if self.lru_tracker.len() >= DOMAIN_EVICTION_TRIGGER {
            self.evict_node(DOMAIN_EVICTION_NUM);
        }
        let labels = split_domain_label(cookie.get_domain());
        let mut node = 0;
        for label in labels.iter().rev() {
            node = match self.nodes[node].children.get(label) {
                Some(&child) => child,
                None => {
                    let idx = self.nodes.len();
                    self.nodes.push(DomainNode::new(label, Some(node)));
                    self.nodes[node].children.insert(label.clone(), idx);
                    idx
                }
            };
        }

        let expired = cookie.is_expired(now);
        if let Some(pos) = self.nodes[node]
            .cookies
            .iter()
            .position(|&idx| self.cookies[idx] == cookie)
        {
            let existing_idx = self.nodes[node].cookies[pos];
            if expired {
                self.nodes[node].cookies.remove(pos);
                return false;
            }
            cookie.set_creation_time(self.cookies[existing_idx].get_creation_time());
            let new_idx = self.cookies.len();
            self.cookies.push(cookie);
            self.nodes[node].cookies[pos] = new_idx;
            self.nodes[node].last_access_time = now;
            self.update_lru(node, now);
            return true;
        }

        if expired {
            self.nodes[node].last_access_time = now;
            return false;
        }

        if self.nodes[node].cookies.len() >= MAX_COOKIE_PER_DOMAIN {
            self.nodes[node]
                .cookies
                .retain(|&idx| !self.cookies[idx].is_expired(now));
            if self.nodes[node].cookies.len() >= MAX_COOKIE_PER_DOMAIN {
                let Some(min_pos) = self.nodes[node]
                    .cookies
                    .iter()
                    .enumerate()
                    .min_by_key(|&(_, &idx)| self.cookies[idx].get_last_access_time())
                    .map(|(pos, _)| pos)
                else {
                    return false;
                };
                let new_idx = self.cookies.len();
                self.cookies.push(cookie);
                self.nodes[node].cookies[min_pos] = new_idx;
            } else {
                let new_idx = self.cookies.len();
                self.cookies.push(cookie);
                self.nodes[node].cookies.push(new_idx);
            }
        } else {
            let new_idx = self.cookies.len();
            self.cookies.push(cookie);
            self.nodes[node].cookies.push(new_idx);
        }
        self.nodes[node].last_access_time = now;
        self.update_lru(node, now);
        true
    }

    pub fn parse_and_store(
        &mut self,
        set_cookie_string: &str,
        request_host: &str,
        request_path: &str,
        now: i64,
    ) -> bool {
        match parse(set_cookie_string, request_host, request_path, now) {
            Some(cookie) => self.store(cookie, now),
            None => false,
        }
    }

    pub fn criteria_find(
        &mut self,
        request_host: &str,
        request_path: &str,
        now: i64,
        secure: bool,
    ) -> Vec<&Cookie> {
        let mut indices = Vec::new();
        if request_path.is_empty() {
            return indices.into_iter().filter_map(|idx| Some(&self.cookies[idx])).collect();
        }
        let labels = split_domain_label(request_host);
        let mut node = 0;
        for label in labels.iter().rev() {
            let Some(&next) = self.nodes[node].children.get(label) else {
                break;
            };
            self.nodes[next].last_access_time = now;
            if self.nodes[next].in_lru {
                self.update_lru(next, now);
            }
            self.nodes[next].find_cookie(
                &self.cookies,
                &mut indices,
                request_host,
                request_path,
                now,
                secure,
            );
            node = next;
        }

        indices.sort_by(|&a, &b| {
            let da = path_depth(self.cookies[a].get_path());
            let db = path_depth(self.cookies[b].get_path());
            db.cmp(&da).then_with(|| {
                self.cookies[a].get_creation_time().cmp(&self.cookies[b].get_creation_time())
            })
        });
        indices.into_iter().map(|idx| &self.cookies[idx]).collect()
    }

    pub fn load(&mut self, filename: &str, now: i64) -> bool {
        let mut header = [0; 16];
        match File::open(filename).and_then(|mut file| file.read_exact(&mut header)) {
            Ok(()) => {}
            Err(_) => return false,
        }
        if header == *b"SQLite format 3\0" {
            // SQLite support is intentionally unavailable in this crate.
            return false;
        }
        match NsCookieParser::new().parse(filename, now) {
            Ok(cookies) => {
                for cookie in cookies {
                    self.store(cookie, now);
                }
                true
            }
            Err(_) => false,
        }
    }

    pub fn save_ns_format(&self, filename: &str) -> bool {
        let temp_filename = format!("{}__temp", filename);
        let target = Path::new(filename);
        let result = (|| -> std::io::Result<()> {
            let mut output = File::create(&temp_filename)?;
            for &(_, node_idx) in &self.lru_tracker {
                for &cookie_idx in &self.nodes[node_idx].cookies {
                    let mut line = self.cookies[cookie_idx].to_ns_cookie_format();
                    line.push('\n');
                    output.write_all(line.as_bytes())?;
                }
            }
            output.flush()?;
            drop(output);
            if target.exists() {
                fs::remove_file(target)?;
            }
            fs::rename(&temp_filename, target)
        })();
        result.is_ok()
    }

    pub fn size(&self) -> usize {
        self.lru_tracker
            .iter()
            .map(|&(_, node_idx)| self.nodes[node_idx].count_cookie())
            .sum()
    }

    pub fn contains(&self, cookie: &Cookie) -> bool {
        self.find_node(cookie.get_domain())
            .map(|idx| self.nodes[idx].contains(cookie, &self.cookies))
            .unwrap_or(false)
    }

    pub fn dump_cookie(&self) -> Vec<&Cookie> {
        let mut result: Vec<&Cookie> = self
            .lru_tracker
            .iter()
            .flat_map(|&(_, node_idx)| self.nodes[node_idx].cookies.iter())
            .map(|&idx| &self.cookies[idx])
            .collect();
        result.sort_by(|a, b| {
            a.get_domain()
                .cmp(b.get_domain())
                .then_with(|| a.get_name().cmp(b.get_name()))
        });
        result
    }

    pub fn get_lru_tracker_size(&self) -> usize {
        self.lru_tracker.len()
    }

    pub fn evict_node(&mut self, delnum: usize) {
        for _ in 0..delnum {
            let Some((lru_time, mut node_idx)) = self.lru_tracker.iter().next().copied() else {
                break;
            };
            self.lru_tracker.remove(&(lru_time, node_idx));
            self.nodes[node_idx].in_lru = false;
            self.nodes[node_idx].cookies.clear();

            while self.nodes[node_idx].empty() && !self.nodes[node_idx].has_next() {
                let Some(parent_idx) = self.nodes[node_idx].parent else {
                    break;
                };
                let label = self.nodes[node_idx].label.clone();
                self.nodes[parent_idx].children.remove(&label);
                if !self.nodes[parent_idx].empty()
                    || self.nodes[parent_idx].has_next()
                    || parent_idx == 0
                {
                    break;
                }
                node_idx = parent_idx;
                if self.nodes[node_idx].in_lru {
                    let key = (self.nodes[node_idx].lru_access_time, node_idx);
                    self.lru_tracker.remove(&key);
                    self.nodes[node_idx].in_lru = false;
                }
            }
        }
    }

    pub fn get_root_node(&self) -> &DomainNode {
        &self.nodes[0]
    }

    fn find_node(&self, domain: &str) -> Option<usize> {
        let labels = split_domain_label(domain);
        let mut node = 0;
        for label in labels.iter().rev() {
            node = *self.nodes[node].children.get(label)?;
        }
        Some(node)
    }

    fn update_lru(&mut self, node_idx: usize, now: i64) {
        if self.nodes[node_idx].in_lru {
            self.lru_tracker
                .remove(&(self.nodes[node_idx].lru_access_time, node_idx));
        } else {
            self.nodes[node_idx].in_lru = true;
        }
        self.nodes[node_idx].lru_access_time = now;
        self.lru_tracker.insert((now, node_idx));
    }
}

fn split_domain_label(domain: &str) -> Vec<String> {
    if is_numeric_host(domain) {
        vec![domain.to_string()]
    } else if domain.is_empty() {
        Vec::new()
    } else {
        domain.split('.').map(|label| label.to_string()).collect()
    }
}

fn path_depth(path: &str) -> usize {
    let mut depth = 0;
    let bytes = path.as_bytes();
    if !bytes.is_empty() {
        for i in 1..bytes.len() {
            if bytes[i] == b'/' && bytes[i - 1] != b'/' {
                depth += 1;
            }
        }
        if bytes[bytes.len() - 1] != b'/' {
            depth += 1;
        }
    }
    depth
}
