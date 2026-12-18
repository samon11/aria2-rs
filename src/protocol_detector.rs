//! Migrated from aria2 `ProtocolDetector.h` / `ProtocolDetector.cc`.
//!
//! [`ProtocolDetector`] inspects URIs and file names to guess which protocol
//! handler should take care of a given download (BitTorrent, Metalink, ...).

use crate::uri_split::uri_split;

/// Guesses the download protocol from a URI or file path.
#[derive(Debug, Clone, Default)]
pub struct ProtocolDetector;

impl ProtocolDetector {
    /// Creates a new detector.
    pub fn new() -> Self {
        Self
    }

    /// Returns `true` if `uri` uses a streaming protocol (e.g. `http://`,
    /// `ftp://`) as opposed to a local file path.
    ///
    /// Mirrors C++ `isStreamProtocol`, which succeeds iff the URI can be
    /// split by the URI splitter.
    pub fn is_stream_protocol(&self, uri: &str) -> bool {
        uri_split(uri).is_ok()
    }

    /// Returns `true` if `file` looks like a BitTorrent torrent file.
    ///
    /// Mirrors C++ `guessTorrentFile`: opens the file and checks that the
    /// first byte is `'d'` (the bencode dictionary opener).
    pub fn guess_torrent_file(&self, file: &str) -> bool {
        use std::io::Read;
        match std::fs::File::open(file) {
            Ok(mut fp) => {
                let mut head = [0u8; 1];
                match fp.read_exact(&mut head) {
                    Ok(()) => head[0] == b'd',
                    Err(_) => false,
                }
            }
            Err(_) => false,
        }
    }

    /// Returns `true` if `uri` is a BitTorrent magnet link.
    ///
    /// Mirrors C++ `guessTorrentMagnet`, which runs `bittorrent::parseMagnet`
    /// and returns `false` when it throws:
    /// - the URI must start with `magnet:?`
    /// - the query is split on `'&'`, each part on its first `'='`
    /// - parameter values are percent-decoded
    /// - an `xt` parameter starting with `urn:btih:` must carry a valid info
    ///   hash: 40 hex characters, or 32 base32 characters (which always
    ///   decode to exactly 20 bytes)
    pub fn guess_torrent_magnet(&self, uri: &str) -> bool {
        let Some(query) = uri.strip_prefix("magnet:?") else {
            return false;
        };
        let mut has_valid_hash = false;
        for param in query.split('&') {
            let Some((name, value)) = param.split_once('=') else {
                continue;
            };
            if name != "xt" {
                continue;
            }
            let value = percent_decode(value);
            let Some(hash) = value.strip_prefix("urn:btih:") else {
                continue;
            };
            if hash.len() == 40 && hash.bytes().all(|c| c.is_ascii_hexdigit()) {
                has_valid_hash = true;
            } else if hash.len() == 32 && is_base32(hash) {
                has_valid_hash = true;
            }
        }
        has_valid_hash
    }

    /// Returns `true` if `file` looks like a Metalink file.
    ///
    /// Mirrors C++ `guessMetalinkFile`: opens the file and checks that the
    /// first five bytes are `<?xml`.
    pub fn guess_metalink_file(&self, file: &str) -> bool {
        use std::io::Read;
        match std::fs::File::open(file) {
            Ok(mut fp) => {
                let mut head = [0u8; 5];
                match fp.read_exact(&mut head) {
                    Ok(()) => &head == b"<?xml",
                    Err(_) => false,
                }
            }
            Err(_) => false,
        }
    }
}

/// Returns `true` if every byte of `s` is in the base32 alphabet.
fn is_base32(s: &str) -> bool {
    s.bytes().all(|c| {
        c.is_ascii_uppercase() || c.is_ascii_lowercase() || (b'2'..=b'7').contains(&c)
    })
}

/// Minimal percent-decoder, mirroring `util::percentDecode` for the ASCII
/// subset relevant to magnet links. Invalid escape sequences are kept as-is.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut res: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                res.push(h << 4 | l);
                i += 3;
                continue;
            }
        }
        res.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&res).into_owned()
}

fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}