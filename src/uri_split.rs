// Migrated from aria2 uri_split.h/uri_split.c
//
// Splits a URI into its components (scheme, host, port, path, query, fragment,
// userinfo, user, passwd, basename) using a state machine.

/// URI split field indices
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum UriField {
    Scheme = 0,
    Host = 1,
    Port = 2,
    Path = 3,
    Query = 4,
    Fragment = 5,
    Userinfo = 6,
    User = 7,
    Passwd = 8,
    Basename = 9,
}

impl UriField {
    pub const MAX: usize = 10;

    pub fn from_index(idx: usize) -> Option<UriField> {
        match idx {
            0 => Some(UriField::Scheme),
            1 => Some(UriField::Host),
            2 => Some(UriField::Port),
            3 => Some(UriField::Path),
            4 => Some(UriField::Query),
            5 => Some(UriField::Fragment),
            6 => Some(UriField::Userinfo),
            7 => Some(UriField::User),
            8 => Some(UriField::Passwd),
            9 => Some(UriField::Basename),
            _ => None,
        }
    }
}

/// Flags for uri_split
pub const USF_IPV6ADDR: u8 = 1;

/// A field range (offset + length) into the original URI string
#[derive(Debug, Clone, Copy)]
pub struct FieldRange {
    pub off: usize,
    pub len: usize,
}

/// Result of uri_split
#[derive(Debug, Clone)]
pub struct UriSplitResult {
    pub field_set: u16,
    pub port: u16,
    pub fields: [FieldRange; UriField::MAX],
    pub flags: u8,
}

impl UriSplitResult {
    pub fn new() -> Self {
        UriSplitResult {
            field_set: 0,
            port: 0,
            fields: [FieldRange { off: 0, len: 0 }; UriField::MAX],
            flags: 0,
        }
    }

    pub fn has_field(&self, field: UriField) -> bool {
        self.field_set & (1 << (field as u16)) != 0
    }

    /// Extract the field string from the original URI
    pub fn field_str<'a>(&self, field: UriField, uri: &'a str) -> &'a str {
        if self.has_field(field) {
            let f = &self.fields[field as usize];
            &uri[f.off..f.off + f.len]
        } else {
            ""
        }
    }
}

// State machine states
const URI_BEFORE_SCHEME: i32 = 0;
const URI_SCHEME: i32 = 1;
const URI_SCHEME_SLASH1: i32 = 2;
const URI_SCHEME_SLASH2: i32 = 3;
const URI_BEFORE_MAYBE_USER: i32 = 4;
const URI_MAYBE_USER: i32 = 5;
const URI_BEFORE_MAYBE_PASSWD: i32 = 6;
const URI_MAYBE_PASSWD: i32 = 7;
const URI_BEFORE_HOST: i32 = 8;
const URI_HOST: i32 = 9;
const URI_BEFORE_IPV6HOST: i32 = 10;
const URI_IPV6HOST: i32 = 11;
const URI_AFTER_IPV6HOST: i32 = 12;
const URI_BEFORE_PORT: i32 = 13;
const URI_PORT: i32 = 14;
const URI_PATH: i32 = 15;
const URI_BEFORE_QUERY: i32 = 16;
const URI_QUERY: i32 = 17;
const URI_BEFORE_FRAGMENT: i32 = 18;
const URI_FRAGMENT: i32 = 19;

fn is_digit(c: u8) -> bool {
    c >= b'0' && c <= b'9'
}

/// Split a URI into its components.
/// Returns Ok(result) on success, Err(()) on failure.
pub fn uri_split(uri: &str) -> Result<UriSplitResult, ()> {
    let bytes = uri.as_bytes();
    let uri_len = bytes.len();

    let mut state = URI_BEFORE_SCHEME;
    let mut scheme_first: Option<usize> = None;
    let mut scheme_last: Option<usize> = None;
    let mut host_first: Option<usize> = None;
    let mut host_last: Option<usize> = None;
    let mut path_first: Option<usize> = None;
    let mut path_last: Option<usize> = None;
    let mut query_first: Option<usize> = None;
    let mut query_last: Option<usize> = None;
    let mut fragment_first: Option<usize> = None;
    let mut fragment_last: Option<usize> = None;
    let mut user_first: Option<usize> = None;
    let mut user_last: Option<usize> = None;
    let mut passwd_first: Option<usize> = None;
    let mut passwd_last: Option<usize> = None;
    let mut last_atmark: Option<usize> = None;
    let mut last_slash: Option<usize> = None;
    let mut port: i32 = -1;
    let mut flags: u8 = 0;

    let mut p = 0;
    while p < uri_len {
        let c = bytes[p];
        match state {
            URI_BEFORE_SCHEME => {
                scheme_first = Some(p);
                state = URI_SCHEME;
            }
            URI_SCHEME => {
                if c == b':' {
                    scheme_last = Some(p);
                    state = URI_SCHEME_SLASH1;
                }
            }
            URI_SCHEME_SLASH1 => {
                if c == b'/' {
                    state = URI_SCHEME_SLASH2;
                } else {
                    return Err(());
                }
            }
            URI_SCHEME_SLASH2 => {
                if c == b'/' {
                    state = URI_BEFORE_MAYBE_USER;
                } else {
                    return Err(());
                }
            }
            URI_BEFORE_MAYBE_USER => {
                match c {
                    b'@' | b':' | b'/' => return Err(()),
                    b'[' => {
                        state = URI_BEFORE_IPV6HOST;
                    }
                    _ => {
                        user_first = Some(p);
                        state = URI_MAYBE_USER;
                    }
                }
            }
            URI_MAYBE_USER => {
                match c {
                    b'@' => {
                        last_atmark = Some(p);
                    }
                    b':' => {
                        user_last = Some(p);
                        state = URI_BEFORE_MAYBE_PASSWD;
                    }
                    b'[' => {
                        if let Some(la) = last_atmark {
                            if la + 1 == p {
                                user_last = Some(la);
                                state = URI_BEFORE_IPV6HOST;
                            } else {
                                return Err(());
                            }
                        } else {
                            return Err(());
                        }
                    }
                    b'/' | b'?' | b'#' => {
                        if let Some(la) = last_atmark {
                            host_first = Some(la + 1);
                            host_last = Some(p);
                            user_last = Some(la);
                        } else {
                            host_first = user_first;
                            host_last = Some(p);
                            user_first = None;
                            user_last = None;
                        }
                        match c {
                            b'/' => {
                                path_first = Some(p);
                                last_slash = Some(p);
                                state = URI_PATH;
                            }
                            b'?' => {
                                state = URI_BEFORE_QUERY;
                            }
                            b'#' => {
                                state = URI_BEFORE_FRAGMENT;
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            URI_BEFORE_MAYBE_PASSWD => {
                passwd_first = Some(p);
                match c {
                    b'@' => {
                        passwd_last = Some(p);
                        last_atmark = Some(p);
                        state = URI_BEFORE_HOST;
                    }
                    b'/' => return Err(()),
                    _ => {
                        if is_digit(c) {
                            port = (c - b'0') as i32;
                        }
                        state = URI_MAYBE_PASSWD;
                    }
                }
            }
            URI_MAYBE_PASSWD => {
                match c {
                    b'@' => {
                        passwd_last = Some(p);
                        last_atmark = Some(p);
                        port = -1;
                        state = URI_BEFORE_HOST;
                    }
                    b'[' => return Err(()),
                    b'/' | b'?' | b'#' => {
                        // This is port, not password
                        if port == -1 {
                            return Err(());
                        }
                        if let Some(la) = last_atmark {
                            host_first = Some(la + 1);
                            host_last = Some(passwd_first.unwrap() - 1);
                            user_last = Some(la);
                        } else {
                            host_first = user_first;
                            host_last = Some(passwd_first.unwrap() - 1);
                            user_first = None;
                            user_last = None;
                        }
                        passwd_first = None;
                        passwd_last = None;
                        match c {
                            b'/' => {
                                path_first = Some(p);
                                last_slash = Some(p);
                                state = URI_PATH;
                            }
                            b'?' => {
                                state = URI_BEFORE_QUERY;
                            }
                            b'#' => {
                                state = URI_BEFORE_FRAGMENT;
                            }
                            _ => {}
                        }
                    }
                    _ => {
                        if port != -1 {
                            if is_digit(c) {
                                port = port * 10 + (c - b'0') as i32;
                                if port > 65535 {
                                    port = -1;
                                }
                            } else {
                                port = -1;
                            }
                        }
                    }
                }
            }
            URI_BEFORE_HOST => {
                match c {
                    b':' | b'/' => return Err(()),
                    b'[' => {
                        state = URI_BEFORE_IPV6HOST;
                    }
                    _ => {
                        host_first = Some(p);
                        state = URI_HOST;
                    }
                }
            }
            URI_HOST => {
                match c {
                    b':' => {
                        host_last = Some(p);
                        state = URI_BEFORE_PORT;
                    }
                    b'/' => {
                        host_last = Some(p);
                        path_first = Some(p);
                        last_slash = Some(p);
                        state = URI_PATH;
                    }
                    b'?' => {
                        host_last = Some(p);
                        state = URI_BEFORE_QUERY;
                    }
                    b'#' => {
                        host_last = Some(p);
                        state = URI_BEFORE_FRAGMENT;
                    }
                    _ => {}
                }
            }
            URI_BEFORE_IPV6HOST => {
                if c == b']' {
                    return Err(());
                }
                host_first = Some(p);
                state = URI_IPV6HOST;
            }
            URI_IPV6HOST => {
                if c == b']' {
                    flags |= USF_IPV6ADDR;
                    host_last = Some(p);
                    state = URI_AFTER_IPV6HOST;
                }
            }
            URI_AFTER_IPV6HOST => {
                match c {
                    b':' => {
                        state = URI_BEFORE_PORT;
                    }
                    b'/' => {
                        path_first = Some(p);
                        last_slash = Some(p);
                        state = URI_PATH;
                    }
                    b'?' => {
                        state = URI_BEFORE_QUERY;
                    }
                    b'#' => {
                        state = URI_BEFORE_FRAGMENT;
                    }
                    _ => return Err(()),
                }
            }
            URI_BEFORE_PORT => {
                if is_digit(c) {
                    port = (c - b'0') as i32;
                    state = URI_PORT;
                } else {
                    return Err(());
                }
            }
            URI_PORT => {
                match c {
                    b'/' => {
                        path_first = Some(p);
                        last_slash = Some(p);
                        state = URI_PATH;
                    }
                    b'?' => {
                        state = URI_BEFORE_QUERY;
                    }
                    b'#' => {
                        state = URI_BEFORE_FRAGMENT;
                    }
                    _ => {
                        if is_digit(c) {
                            port = port * 10 + (c - b'0') as i32;
                            if port > 65535 {
                                return Err(());
                            }
                        } else {
                            return Err(());
                        }
                    }
                }
            }
            URI_PATH => {
                match c {
                    b'/' => {
                        last_slash = Some(p);
                    }
                    b'?' => {
                        path_last = Some(p);
                        state = URI_BEFORE_QUERY;
                    }
                    b'#' => {
                        path_last = Some(p);
                        state = URI_BEFORE_FRAGMENT;
                    }
                    _ => {}
                }
            }
            URI_BEFORE_QUERY => {
                query_first = Some(p);
                if c == b'#' {
                    query_last = Some(p);
                    state = URI_BEFORE_FRAGMENT;
                } else {
                    state = URI_QUERY;
                }
            }
            URI_QUERY => {
                if c == b'#' {
                    query_last = Some(p);
                    state = URI_BEFORE_FRAGMENT;
                }
            }
            URI_BEFORE_FRAGMENT => {
                fragment_first = Some(p);
                state = URI_FRAGMENT;
            }
            URI_FRAGMENT => {
                // consume remaining
            }
            _ => return Err(()),
        }
        p += 1;
    }

    // Handle premature states
    match state {
        URI_BEFORE_SCHEME | URI_SCHEME | URI_SCHEME_SLASH1 | URI_SCHEME_SLASH2 => {
            return Err(());
        }
        URI_BEFORE_MAYBE_USER => return Err(()),
        URI_MAYBE_USER => {
            if let Some(la) = last_atmark {
                host_first = Some(la + 1);
                host_last = Some(uri_len);
                if host_first == host_last {
                    return Err(());
                }
                user_last = Some(la);
            } else {
                host_first = user_first;
                host_last = Some(uri_len);
                user_first = None;
                user_last = None;
            }
        }
        URI_BEFORE_MAYBE_PASSWD => return Err(()),
        URI_MAYBE_PASSWD => {
            if port == -1 {
                return Err(());
            }
            if let Some(la) = last_atmark {
                host_first = Some(la + 1);
                host_last = Some(passwd_first.unwrap() - 1);
                user_last = Some(la);
            } else {
                host_first = user_first;
                host_last = Some(passwd_first.unwrap() - 1);
                user_first = None;
                user_last = None;
            }
            passwd_first = None;
            passwd_last = None;
        }
        URI_BEFORE_HOST => return Err(()),
        URI_HOST => {
            host_last = Some(uri_len);
        }
        URI_BEFORE_IPV6HOST | URI_IPV6HOST => return Err(()),
        URI_AFTER_IPV6HOST => {}
        URI_BEFORE_PORT => return Err(()),
        URI_PORT => {
            if port == -1 {
                return Err(());
            }
        }
        URI_PATH => {
            path_last = Some(uri_len);
        }
        URI_BEFORE_QUERY => {
            query_first = Some(uri_len);
            query_last = Some(uri_len);
        }
        URI_QUERY => {
            query_last = Some(uri_len);
        }
        URI_BEFORE_FRAGMENT => {
            fragment_first = Some(uri_len);
            fragment_last = Some(uri_len);
        }
        URI_FRAGMENT => {
            fragment_last = Some(uri_len);
        }
        _ => return Err(()),
    }

    let mut res = UriSplitResult::new();
    res.flags = flags;

    // Set fields
    if let Some(first) = scheme_first {
        if let Some(last) = scheme_last {
            res.field_set |= 1 << UriField::Scheme as u16;
            res.fields[UriField::Scheme as usize] = FieldRange {
                off: first,
                len: last - first,
            };
        }
    }
    if let Some(first) = host_first {
        if let Some(last) = host_last {
            res.field_set |= 1 << UriField::Host as u16;
            res.fields[UriField::Host as usize] = FieldRange {
                off: first,
                len: last - first,
            };
        }
    }
    if let Some(first) = path_first {
        if let Some(last) = path_last {
            res.field_set |= 1 << UriField::Path as u16;
            res.fields[UriField::Path as usize] = FieldRange {
                off: first,
                len: last - first,
            };
        }
    }
    if let Some(first) = query_first {
        if let Some(last) = query_last {
            res.field_set |= 1 << UriField::Query as u16;
            res.fields[UriField::Query as usize] = FieldRange {
                off: first,
                len: last - first,
            };
        }
    }
    if let Some(first) = fragment_first {
        if let Some(last) = fragment_last {
            res.field_set |= 1 << UriField::Fragment as u16;
            res.fields[UriField::Fragment as usize] = FieldRange {
                off: first,
                len: last - first,
            };
        }
    }
    if let Some(first) = user_first {
        if let Some(last) = user_last {
            res.field_set |= 1 << UriField::User as u16;
            res.fields[UriField::User as usize] = FieldRange {
                off: first,
                len: last - first,
            };
        }
    }
    if let Some(first) = passwd_first {
        if let Some(last) = passwd_last {
            res.field_set |= 1 << UriField::Passwd as u16;
            res.fields[UriField::Passwd as usize] = FieldRange {
                off: first,
                len: last - first,
            };
        }
    }
    // Userinfo: from user_first to last_atmark
    if res.has_field(UriField::User) {
        if let Some(first) = user_first {
            if let Some(la) = last_atmark {
                res.field_set |= 1 << UriField::Userinfo as u16;
                res.fields[UriField::Userinfo as usize] = FieldRange {
                    off: first,
                    len: la - first,
                };
            }
        }
    }
    // Basename: from last_slash+1 to path_last
    if let Some(ls) = last_slash {
        if let Some(pl) = path_last {
            if ls + 1 != pl {
                res.field_set |= 1 << UriField::Basename as u16;
                res.fields[UriField::Basename as usize] = FieldRange {
                    off: ls + 1,
                    len: pl - (ls + 1),
                };
            }
        }
    }
    if port != -1 {
        res.field_set |= 1 << UriField::Port as u16;
        res.port = port as u16;
    }

    Ok(res)
}