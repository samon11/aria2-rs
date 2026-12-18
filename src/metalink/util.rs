//! Small utility helpers used by the Metalink parser.
//!
//! Mirrors the subset of `aria2::util` functions required by the Metalink
//! parsing pipeline (`util::detectDirTraversal`, `util::escapePath`,
//! `util::parseIntNoThrow`, `util::parseUIntNoThrow`,
//! `util::parseLLIntNoThrow`, `util::applyDir`).

/// Returns true if `s` contains control characters (0x00-0x1f, 0x7f) or
/// attempts directory traversal.
///
/// Migrated from `util::detectDirTraversal` (non-MinGW branch for the
/// traversal patterns; the control-character check is platform
/// independent).
pub fn detect_dir_traversal(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    for c in s.chars() {
        let ch = c as u32;
        if (0x00..=0x1f).contains(&ch) || ch == 0x7f {
            return true;
        }
    }
    s == "."
        || s == ".."
        || s.starts_with('/')
        || s.starts_with("./")
        || s.starts_with("../")
        || s.contains("/../")
        || s.contains("/./")
        || s.ends_with('/')
        || s.ends_with("/.")
        || s.ends_with("/..")
}

/// Escapes characters that are invalid in file paths.
///
/// Migrated from `util::escapePath`. On Windows targets (the C++ suite
/// exercises the MinGW branch) the Windows-invalid path characters
/// `" * : < > ? \ |` are escaped in addition to control characters.
/// '/' is deliberately not escaped because it is used as a path separator.
pub fn escape_path(s: &str) -> String {
    let mut d = String::with_capacity(s.len());
    for c in s.chars() {
        let ch = c as u32;
        let invalid = (0x00..=0x1f).contains(&ch)
            || ch == 0x7f
            || (cfg!(target_os = "windows")
                && matches!(c, '"' | '*' | ':' | '<' | '>' | '?' | '\\' | '|'));
        if invalid {
            d.push_str(&format!("%{:02X}", ch));
        } else {
            d.push(c);
        }
    }
    d
}

/// Parses `s` as a decimal i32 without panicking.
///
/// Migrated from `util::parseIntNoThrow`. Leading/trailing whitespace is
/// tolerated, mirroring `strtol`/`strtoll` behavior used by the C++ code.
pub fn parse_i32_no_throw(s: &str) -> Option<i32> {
    let t: i64 = parse_long_strict(s)?;
    if t >= i32::MIN as i64 && t <= i32::MAX as i64 {
        Some(t as i32)
    } else {
        None
    }
}

/// Parses `s` as a non-negative u32 without panicking.
///
/// Migrated from `util::parseUIntNoThrow`.
pub fn parse_u32_no_throw(s: &str) -> Option<u32> {
    let t: i64 = parse_long_strict(s)?;
    if t >= 0 && t <= i32::MAX as i64 {
        Some(t as u32)
    } else {
        None
    }
}

/// Parses `s` as a decimal i64 without panicking.
///
/// Migrated from `util::parseLLIntNoThrow`.
pub fn parse_llint_no_throw(s: &str) -> Option<i64> {
    parse_long_strict(s)
}

/// Strict decimal long parser mimicking `strtol`/`strtoll` + the
/// "entire string must be consumed (trailing whitespace allowed)" rule
/// applied by the `parse*NoThrow` wrappers.
fn parse_long_strict(s: &str) -> Option<i64> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (negative, digits) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut value: i64 = 0;
    for b in digits.bytes() {
        value = value
            .checked_mul(10)?
            .checked_add((b - b'0') as i64)?;
    }
    if negative {
        value = -value;
    }
    Some(value)
}

/// Prepends `dir` to `rel_path`.
///
/// Migrated from `util::applyDir` (non-MinGW path handling; on Windows the
/// C++ code additionally normalizes backslashes, which is irrelevant here
/// because the escaped paths never contain raw separators introduced by
/// the caller).
pub fn apply_dir(dir: &str, rel_path: &str) -> String {
    if dir.is_empty() {
        format!("./{}", rel_path)
    } else if dir == "/" {
        format!("/{}", rel_path)
    } else {
        format!("{}/{}", dir, rel_path)
    }
}

/// Splits `s` on `delimiter`, dropping empty tokens.
///
/// Migrated from the `util::split(..., skipEmpty=true)` usage in
/// Metalink2RequestGroup (PREF_METALINK_LOCATION parsing).
pub fn split_skip_empty(s: &str, delimiter: char) -> Vec<String> {
    s.split(delimiter)
        .filter(|token| !token.is_empty())
        .map(|token| token.to_string())
        .collect()
}

/// Lowercases `s` in place.
///
/// Migrated from `util::lowercase`, which folds ASCII 'A'..='Z' only.
pub fn lowercase(s: &mut String) {
    s.make_ascii_lowercase();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_dir_traversal() {
        assert!(!detect_dir_traversal(""));
        assert!(!detect_dir_traversal("foo"));
        assert!(detect_dir_traversal("\u{0}"));
        assert!(detect_dir_traversal("\u{1f}"));
        assert!(detect_dir_traversal("\u{7f}"));
        assert!(detect_dir_traversal("."));
        assert!(detect_dir_traversal(".."));
        assert!(detect_dir_traversal("/foo"));
        assert!(detect_dir_traversal("./foo"));
        assert!(detect_dir_traversal("../foo"));
        assert!(detect_dir_traversal("foo/../bar"));
        assert!(detect_dir_traversal("foo/./bar"));
        assert!(detect_dir_traversal("foo/"));
        assert!(detect_dir_traversal("foo/."));
        assert!(detect_dir_traversal("foo/.."));
        // Encoded traversal is not detected (matches C++ behavior).
        assert!(!detect_dir_traversal("..%5C..%5Cexample.ext"));
        assert!(!detect_dir_traversal("..\\..\\example.ext"));
    }

    #[test]
    fn test_escape_path() {
        assert_eq!(escape_path("aria2-0.5.2.tar.bz2"), "aria2-0.5.2.tar.bz2");
        assert_eq!(escape_path("t/README"), "t/README");
        if cfg!(target_os = "windows") {
            assert_eq!(escape_path("..\\..\\example.ext"), "..%5C..%5Cexample.ext");
        }
    }

    #[test]
    fn test_parse_numbers() {
        assert_eq!(parse_i32_no_throw("100"), Some(100));
        assert_eq!(parse_i32_no_throw("-1"), Some(-1));
        assert_eq!(parse_i32_no_throw("xyz"), None);
        assert_eq!(parse_i32_no_throw(""), None);
        assert_eq!(parse_i32_no_throw("2147483648"), None);
        assert_eq!(parse_u32_no_throw("262144"), Some(262144));
        assert_eq!(parse_u32_no_throw("-1"), None);
        assert_eq!(parse_u32_no_throw("A"), None);
        assert_eq!(parse_llint_no_throw("9223372036854775807"), Some(i64::MAX));
        assert_eq!(parse_llint_no_throw("abc"), None);
    }

    #[test]
    fn test_apply_dir() {
        assert_eq!(apply_dir("", "file"), "./file");
        assert_eq!(apply_dir("/tmp", "file"), "/tmp/file");
        assert_eq!(apply_dir("/", "file"), "/file");
    }
}