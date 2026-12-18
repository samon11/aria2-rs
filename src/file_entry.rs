//! File entry module for representing files in a download.
//!
//! Migrated from aria2 `FileEntry.h`/`FileEntry.cc`, including the URI
//! management machinery (`uris_`/`spentUris_`/`uriResults_`/`requestPool_`/
//! `inFlightRequests_`) and the local `Request`/`URIResult`/`URISelector`
//! types.

use std::cell::Cell;
use std::rc::Rc;

use crate::request_group::ErrorCode;
use crate::uri_split::{uri_split, UriField};

/// A download request for a single URI.
///
/// Simplified port of aria2 `Request` (no PeerStat / ServerStat integration).
/// `removal_requested` and `wake_time` are interior-mutable because `Request`
/// objects are shared between the in-flight set and the request pool via
/// `Rc`, mirroring C++ `shared_ptr` semantics.
#[derive(Debug)]
pub struct Request {
    uri: String,
    host: String,
    protocol: String,
    referer: String,
    method: String,
    removal_requested: Cell<bool>,
    wake_time: Cell<i64>,
}

impl Request {
    pub fn new() -> Self {
        Self {
            uri: String::new(),
            host: String::new(),
            protocol: String::new(),
            referer: String::new(),
            method: String::new(),
            removal_requested: Cell::new(false),
            wake_time: Cell::new(0),
        }
    }

    /// Port of C++ `Request::setUri`: parses `uri` and extracts the host and
    /// protocol. Returns false if the URI cannot be parsed.
    pub fn set_uri(&mut self, uri: &str) -> bool {
        match uri_split(uri) {
            Ok(us) => {
                self.uri = uri.to_string();
                self.host = us.field_str(UriField::Host, uri).to_string();
                self.protocol = us.field_str(UriField::Scheme, uri).to_string();
                true
            }
            Err(()) => false,
        }
    }

    pub fn set_referer(&mut self, referer: &str) {
        self.referer = referer.to_string();
    }

    pub fn set_method(&mut self, method: &str) {
        self.method = method.to_string();
    }

    pub fn get_uri(&self) -> &str {
        &self.uri
    }

    pub fn get_host(&self) -> &str {
        &self.host
    }

    pub fn get_protocol(&self) -> &str {
        &self.protocol
    }

    pub fn get_referer(&self) -> &str {
        &self.referer
    }

    pub fn get_method(&self) -> &str {
        &self.method
    }

    pub fn removal_requested(&self) -> bool {
        self.removal_requested.get()
    }

    pub fn request_removal(&self) {
        self.removal_requested.set(true);
    }

    pub fn get_wake_time(&self) -> i64 {
        self.wake_time.get()
    }

    pub fn set_wake_time(&self, wake_time: i64) {
        self.wake_time.set(wake_time);
    }
}

impl Default for Request {
    fn default() -> Self {
        Self::new()
    }
}

/// The result of a URI attempt: the URI and the error code it produced.
///
/// Port of aria2 `URIResult`.
#[derive(Debug, Clone)]
pub struct URIResult {
    uri: String,
    result: ErrorCode,
}

impl URIResult {
    pub fn new(uri: &str, result: ErrorCode) -> Self {
        Self {
            uri: uri.to_string(),
            result,
        }
    }

    pub fn get_uri(&self) -> &str {
        &self.uri
    }

    pub fn get_result(&self) -> ErrorCode {
        self.result
    }
}

/// Strategy for picking the next URI to try.
///
/// Port of aria2 `URISelector`.
pub trait URISelector {
    /// Returns the next URI to use, or an empty string when none is
    /// available. Implementations may mutate the file entry (e.g. pop from
    /// the remaining-URI list).
    fn select(&self, file_entry: &mut FileEntry, used_hosts: &[(usize, String)]) -> String;
}

/// Port of aria2 `InorderURISelector`: takes the first remaining URI.
#[derive(Debug, Default, Clone, Copy)]
pub struct InorderURISelector;

impl URISelector for InorderURISelector {
    fn select(&self, file_entry: &mut FileEntry, _used_hosts: &[(usize, String)]) -> String {
        if file_entry.remaining_uris.is_empty() {
            String::new()
        } else {
            file_entry.remaining_uris.remove(0)
        }
    }
}

/// Port of aria2 `util::percentEncodeMini`: percent-encodes every byte that
/// is not in the "safe" range (`0x21..0x7f` excluding `"`, `<`, `>`).
/// Notably `%` itself is kept verbatim, and hex digits are uppercase.
pub fn percent_encode_mini(input: &str) -> String {
    let mut out = Vec::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b > 0x20 && b < 0x7f && b != b'"' && b != b'<' && b != b'>' {
            out.push(b);
        } else {
            out.push(b'%');
            out.push(HEX_TABLE[(b >> 4) as usize]);
            out.push(HEX_TABLE[(b & 0xf) as usize]);
        }
    }
    // Every byte in `out` is ASCII (either passed through or %XX-encoded),
    // so the conversion always succeeds.
    String::from_utf8(out).expect("percent_encode_mini output is always ASCII")
}

const HEX_TABLE: [u8; 16] = *b"0123456789ABCDEF";

/// Represents a single file in a download.
///
/// Migrated from aria2 `FileEntry.h`. The constructor takes the file path,
/// the file length and the file index (mirroring the C++ constructor
/// `FileEntry(const std::string& path, size_t length, size_t index)`).
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: String,
    pub length: u64,
    pub index: i64,
    pub offset: i64,
    pub original_name: String,
    pub suffix_path: String,
    pub max_connection_per_server: i32,
    pub remaining_uris: Vec<String>,
    pub requested: bool,
    /// URIs already handed out (C++ `spentUris_`).
    spent_uris: Vec<String>,
    /// Results recorded for URIs (C++ `uriResults_`).
    uri_results: Vec<URIResult>,
    /// Pooled requests available for reuse (C++ `requestPool_`).
    request_pool: Vec<Rc<Request>>,
    /// Requests currently in flight (C++ `inFlightRequests_`).
    in_flight_requests: Vec<Rc<Request>>,
    /// Dead in C++ `getRequest` (only setter/getter), kept for parity.
    unique_protocol: bool,
    /// Content type of the downloaded resource (C++ `contentType_`).
    content_type: String,
}

impl Default for FileEntry {
    /// Mirrors the C++ default constructor: `maxConnectionPerServer_ = 1`,
    /// `requested_ = false`.
    fn default() -> Self {
        Self {
            path: String::new(),
            length: 0,
            index: 0,
            offset: 0,
            original_name: String::new(),
            suffix_path: String::new(),
            max_connection_per_server: 1,
            remaining_uris: Vec::new(),
            requested: false,
            spent_uris: Vec::new(),
            uri_results: Vec::new(),
            request_pool: Vec::new(),
            in_flight_requests: Vec::new(),
            unique_protocol: false,
            content_type: String::new(),
        }
    }
}

impl FileEntry {
    /// Creates a new file entry with the given path, length and index.
    ///
    /// Mirrors the C++ 3-argument constructor, which sets `requested_ =
    /// true`.
    pub fn new(path: &str, length: u64, index: i64) -> Self {
        Self {
            path: path.to_string(),
            length,
            index,
            requested: true,
            ..Default::default()
        }
    }

    /// Returns the index of this file entry.
    pub fn get_index(&self) -> i64 {
        self.index
    }

    /// Returns the offset of this file entry within the download.
    pub fn get_offset(&self) -> i64 {
        self.offset
    }

    /// Returns the offset of the last byte of this file entry within the
    /// download (C++ `getLastOffset`).
    pub fn get_last_offset(&self) -> i64 {
        self.offset + self.length as i64
    }

    /// Sets the offset of this file entry within the download.
    pub fn set_offset(&mut self, offset: i64) {
        self.offset = offset;
    }

    /// Returns the file path.
    pub fn get_path(&self) -> &str {
        &self.path
    }

    /// Returns the file length.
    pub fn get_length(&self) -> u64 {
        self.length
    }

    /// Sets the file length.
    pub fn set_length(&mut self, length: u64) {
        self.length = length;
    }

    /// Sets the file path.
    pub fn set_path(&mut self, path: &str) {
        self.path = path.to_string();
    }

    /// Returns the original name of the file as stored in the torrent.
    pub fn get_original_name(&self) -> String {
        self.original_name.clone()
    }

    /// Sets the original name of the file.
    pub fn set_original_name(&mut self, name: String) {
        self.original_name = name;
    }

    /// Returns the maximum number of connections per server for this file.
    pub fn get_max_connection_per_server(&self) -> i32 {
        self.max_connection_per_server
    }

    /// Sets the maximum number of connections per server for this file.
    pub fn set_max_connection_per_server(&mut self, max: i32) {
        self.max_connection_per_server = max;
    }

    /// Returns the content type of this file entry (C++ `getContentType`).
    pub fn get_content_type(&self) -> &str {
        &self.content_type
    }

    /// Sets the content type of this file entry (C++ `setContentType`).
    pub fn set_content_type(&mut self, content_type: &str) {
        self.content_type = content_type.to_string();
    }

    /// Returns the path of the file relative to the base path.
    pub fn get_suffix_path(&self) -> String {
        self.suffix_path.clone()
    }

    /// Sets the suffix path of the file.
    pub fn set_suffix_path(&mut self, path: String) {
        self.suffix_path = path;
    }

    /// Returns the URIs that have not been tried yet for this file.
    pub fn get_remaining_uris(&self) -> Vec<String> {
        self.remaining_uris.clone()
    }

    /// Sets the remaining URIs for this file.
    pub fn set_remaining_uris(&mut self, uris: Vec<String>) {
        self.remaining_uris = uris;
    }

    /// Returns true if this file entry is requested (selected for download).
    pub fn is_requested(&self) -> bool {
        self.requested
    }

    /// Marks this file entry as requested or not.
    pub fn set_requested(&mut self, requested: bool) {
        self.requested = requested;
    }

    // ------------------------------------------------------------------
    // URI management (port of C++ FileEntry URI machinery)
    // ------------------------------------------------------------------

    /// Returns the URIs that have already been spent.
    pub fn get_spent_uris(&self) -> &[String] {
        &self.spent_uris
    }

    /// Sets the spent URIs for this file.
    ///
    /// Additive accessor for the SessionSerializer migration: the C++ test
    /// suite manipulates `getSpentUris()` in place (push/swap), which this
    /// port cannot expose through an immutable getter. Mirrors
    /// [`set_remaining_uris`](Self::set_remaining_uris).
    pub fn set_spent_uris(&mut self, uris: Vec<String>) {
        self.spent_uris = uris;
    }

    /// Sets whether only one URI per protocol may be in use per host.
    pub fn set_unique_protocol(&mut self, unique: bool) {
        self.unique_protocol = unique;
    }

    pub fn is_unique_protocol(&self) -> bool {
        self.unique_protocol
    }

    /// Replaces the remaining URIs with `uris`, percent-encoding and
    /// validating each one (C++ `setUris`). Returns the number accepted.
    pub fn set_uris(&mut self, uris: &[String]) -> usize {
        self.remaining_uris.clear();
        let mut count = 0;
        for uri in uris {
            if self.add_uri(uri) {
                count += 1;
            }
        }
        count
    }

    /// Adds a single URI after percent-encoding and validation (C++
    /// `addUri`).
    pub fn add_uri(&mut self, uri: &str) -> bool {
        let pe_uri = percent_encode_mini(uri);
        if uri_split(&pe_uri).is_ok() {
            self.remaining_uris.push(pe_uri);
            true
        } else {
            false
        }
    }

    /// Adds multiple URIs (C++ `addUris`). Returns the number accepted.
    pub fn add_uris(&mut self, uris: &[&str]) -> usize {
        let mut count = 0;
        for uri in uris {
            if self.add_uri(uri) {
                count += 1;
            }
        }
        count
    }

    /// Inserts a URI at position `pos`, clamped to the current size
    /// (C++ `insertUri`).
    pub fn insert_uri(&mut self, uri: &str, pos: usize) -> bool {
        let pe_uri = percent_encode_mini(uri);
        if uri_split(&pe_uri).is_err() {
            return false;
        }
        let pos = std::cmp::min(pos, self.remaining_uris.len());
        self.remaining_uris.insert(pos, pe_uri);
        true
    }

    /// Returns spent and remaining URIs in one vector (C++ `getUris`).
    pub fn get_uris(&self) -> Vec<String> {
        let mut uris = self.spent_uris.clone();
        uris.extend_from_slice(&self.remaining_uris);
        uris
    }

    /// Removes every remaining URI whose host equals `hostname` (C++
    /// `removeURIWhoseHostnameIs`). URIs that fail to parse are dropped,
    /// mirroring the C++ `continue`.
    pub fn remove_uri_whose_hostname_is(&mut self, hostname: &str) {
        self.remaining_uris.retain(|uri| match uri_split(uri) {
            Ok(us) => us.field_str(UriField::Host, uri) != hostname,
            Err(()) => false,
        });
    }

    /// Removes all occurrences of `uri` from the remaining URIs (C++
    /// `removeIdenticalURI`).
    pub fn remove_identical_uri(&mut self, uri: &str) {
        self.remaining_uris.retain(|u| u != uri);
    }

    /// Records the result of a URI attempt (C++ `addURIResult`).
    pub fn add_uri_result(&mut self, uri: &str, result: ErrorCode) {
        self.uri_results.push(URIResult::new(uri, result));
    }

    /// Returns the recorded URI results, in insertion order (C++
    /// `getURIResults`).
    pub fn get_uri_results(&self) -> &[URIResult] {
        &self.uri_results
    }

    /// Moves every URI result with error code `r` into `res`, preserving
    /// relative order (C++ `extractURIResult`).
    pub fn extract_uri_result(&mut self, res: &mut Vec<URIResult>, r: ErrorCode) {
        let (matching, rest): (Vec<URIResult>, Vec<URIResult>) =
            self.uri_results.drain(..).partition(|ur| ur.get_result() == r);
        res.extend(matching);
        self.uri_results = rest;
    }

    /// Re-queues spent URIs that did not fail, excluding hosts in `ignore`
    /// (C++ `reuseUri`).
    pub fn reuse_uri(&mut self, ignore: &[String]) {
        let mut uris = self.spent_uris.clone();
        uris.sort();
        uris.dedup();

        let mut error_uris: Vec<String> = self
            .uri_results
            .iter()
            .map(|u| u.get_uri().to_string())
            .collect();
        error_uris.sort();
        error_uris.dedup();

        // set_difference(spent, error)
        let mut reusable: Vec<String> = Vec::new();
        for uri in &uris {
            if error_uris.binary_search(uri).is_err() {
                reusable.push(uri.clone());
            }
        }
        // Keep only URIs that parse and whose host is not ignored.
        reusable.retain(|uri| match uri_split(uri) {
            Ok(us) => {
                let host = us.field_str(UriField::Host, uri);
                !ignore.iter().any(|h| h == host)
            }
            Err(()) => false,
        });
        self.remaining_uris.extend(reusable);
    }

    /// Drops the request pool and the in-flight set (C++
    /// `releaseRuntimeResource`).
    pub fn release_runtime_resource(&mut self) {
        self.request_pool.clear();
        self.in_flight_requests.clear();
    }

    /// Returns the pooled and in-flight request URIs to the front of the
    /// remaining-URI list (C++ `putBackRequest`).
    pub fn put_back_request(&mut self) {
        for req in self.request_pool.iter() {
            self.remaining_uris.insert(0, req.get_uri().to_string());
        }
        for req in self.in_flight_requests.iter() {
            self.remaining_uris.insert(0, req.get_uri().to_string());
        }
    }

    /// Returns the number of in-flight requests (C++
    /// `countInFlightRequest`).
    pub fn count_in_flight_request(&self) -> usize {
        self.in_flight_requests.len()
    }

    /// Returns the number of pooled requests (C++ `countPooledRequest`).
    pub fn count_pooled_request(&self) -> usize {
        self.request_pool.len()
    }

    /// Returns true when no URI or request is left (C++
    /// `emptyRequestUri`).
    pub fn empty_request_uri(&self) -> bool {
        self.remaining_uris.is_empty()
            && self.in_flight_requests.is_empty()
            && self.request_pool.is_empty()
    }

    /// Returns a pooled request to the pool after removing it from the
    /// in-flight set (C++ `poolRequest`). Requests marked for removal are
    /// dropped instead of pooled.
    pub fn pool_request(&mut self, request: &Rc<Request>) {
        self.remove_request(request);
        if !request.removal_requested() {
            self.store_pool(request);
        }
    }

    fn remove_request(&mut self, request: &Rc<Request>) -> bool {
        let before = self.in_flight_requests.len();
        self.in_flight_requests.retain(|r| !Rc::ptr_eq(r, request));
        self.in_flight_requests.len() < before
    }

    fn store_pool(&mut self, request: &Rc<Request>) {
        self.request_pool.push(Rc::clone(request));
    }

    /// Removes `uri` from the spent list (marking any matching in-flight or
    /// pooled request for removal) or from the remaining list (C++
    /// `removeUri`). Returns false when the URI is not present anywhere.
    pub fn remove_uri(&mut self, uri: &str) -> bool {
        if let Some(pos) = self.spent_uris.iter().position(|u| u == uri) {
            self.spent_uris.remove(pos);
            if let Some(req) = self
                .in_flight_requests
                .iter()
                .find(|r| !r.removal_requested() && r.get_uri() == uri)
            {
                req.request_removal();
            } else if let Some(pos) = self
                .request_pool
                .iter()
                .position(|r| !r.removal_requested() && r.get_uri() == uri)
            {
                let req = self.request_pool.remove(pos);
                req.request_removal();
            } else {
                return true;
            }
            return true;
        }
        if let Some(pos) = self.remaining_uris.iter().position(|u| u == uri) {
            self.remaining_uris.remove(pos);
            return true;
        }
        false
    }

    /// Hands out the next request (C++ `getRequest`).
    ///
    /// If the pool is non-empty, a pooled request is reused (its wake time
    /// is 0 by default, so it is always eligible). Otherwise a URI is
    /// selected via `selector` and a fresh `Request` is created, honoring
    /// `max_connection_per_server`. When `uri_reuse` is true and selection
    /// comes up empty, spent URIs are recycled via `reuse_uri` and selection
    /// is retried once.
    pub fn get_request(
        &mut self,
        selector: &dyn URISelector,
        uri_reuse: bool,
        used_hosts: &[(usize, String)],
        referer: &str,
        method: &str,
    ) -> Option<Rc<Request>> {
        if self.request_pool.is_empty() {
            let in_flight_hosts: Vec<String> = self
                .in_flight_requests
                .iter()
                .filter_map(|r| {
                    uri_split(r.get_uri())
                        .ok()
                        .map(|us| us.field_str(UriField::Host, r.get_uri()).to_string())
                })
                .collect();
            return self.get_request_with_in_flight_hosts(
                selector,
                uri_reuse,
                used_hosts,
                referer,
                method,
                &in_flight_hosts,
            );
        }

        // Skip Request objects that are still sleeping. The default wake
        // time is 0, which is never in the future, so the first pooled
        // request is always eligible (C++ compares against wallclock()).
        let req = self.request_pool.remove(0);
        self.in_flight_requests.push(Rc::clone(&req));
        Some(req)
    }

    fn get_request_with_in_flight_hosts(
        &mut self,
        selector: &dyn URISelector,
        uri_reuse: bool,
        used_hosts: &[(usize, String)],
        referer: &str,
        method: &str,
        in_flight_hosts: &[String],
    ) -> Option<Rc<Request>> {
        let mut req: Option<Rc<Request>> = None;

        for g in 0..2 {
            let mut pending: Vec<String> = Vec::new();
            let mut ignore_host: Vec<String> = Vec::new();
            loop {
                let uri = selector.select(self, used_hosts);
                if uri.is_empty() {
                    break;
                }
                let mut request = Request::new();
                if request.set_uri(&uri) {
                    let host = request.get_host().to_string();
                    if in_flight_hosts.iter().filter(|h| **h == host).count()
                        >= self.max_connection_per_server as usize
                    {
                        pending.push(uri);
                        ignore_host.push(host);
                        continue;
                    }
                    if referer == "*" {
                        // Assuming uri has already been percent-encoded.
                        request.set_referer(&uri);
                    } else {
                        request.set_referer(&percent_encode_mini(referer));
                    }
                    request.set_method(method);
                    self.spent_uris.push(uri.clone());
                    let rc = Rc::new(request);
                    self.in_flight_requests.push(Rc::clone(&rc));
                    req = Some(rc);
                    break;
                }
                // Unparseable URI: drop it and try the next one.
            }
            // Re-insert the pending URIs at the front of the remaining list.
            for p in pending.iter().rev() {
                self.remaining_uris.insert(0, p.clone());
            }
            if g == 0 && uri_reuse && req.is_none() && self.remaining_uris.len() == pending.len() {
                // Reuse URIs other than ones in pending.
                self.reuse_uri(&ignore_host);
                continue;
            }
            break;
        }
        req
    }
}