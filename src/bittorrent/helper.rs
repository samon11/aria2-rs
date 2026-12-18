//! Migrated from aria2 `bittorrent_helper.h` / `bittorrent_helper.cc`.
//!
//! Helpers for constructing and parsing BitTorrent peer message buffers,
//! loading torrent files, and managing torrent attributes.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::Mutex;
use std::sync::OnceLock;

use sha1::{Digest, Sha1};

use crate::bittorrent::bencode::Bencode;
use crate::bittorrent::peer::Peer;
use crate::download_context::DownloadContext;
use crate::option::Options;
use crate::util;

/// Create a peer message string with length prefix.
///
/// `message_length` is the number of bytes that follow the 4-byte length
/// prefix, including the message id byte. Mirrors the C++
/// `bittorrent::createPeerMessageString`.
pub fn create_peer_message_string(msg: &mut [u8], message_length: usize, id: u8) {
    msg[0..4].copy_from_slice(&(message_length as u32).to_be_bytes());
    if message_length > 0 {
        msg[4] = id;
    }
}

/// Write a 4-byte big endian integer at `offset`.
///
/// Mirrors the C++ `bittorrent::setIntParam`.
pub fn set_int_param(msg: &mut [u8], offset: usize, value: u32) {
    msg[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}

/// Write a 2-byte big endian integer at `offset`.
///
/// Mirrors the C++ `bittorrent::setShortIntParam`.
pub fn set_short_int_param(msg: &mut [u8], offset: usize, value: u16) {
    msg[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
}

/// Read a 4-byte big endian integer at `offset`.
///
/// Mirrors the C++ `bittorrent::getIntParam`.
pub fn get_int_param(msg: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([msg[offset], msg[offset + 1], msg[offset + 2], msg[offset + 3]])
}

/// Read a 2-byte big endian integer at `offset`.
///
/// Mirrors the C++ `bittorrent::getShortIntParam`.
pub fn get_short_int_param(msg: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([msg[offset], msg[offset + 1]])
}

// ---------------------------------------------------------------------------
// Torrent attribute types
// ---------------------------------------------------------------------------

/// The file mode of a BitTorrent: no mode set, a single file, or a
/// multi-file directory.
///
/// Migrated from the C++ `BtFileMode` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BtFileMode {
    /// No mode set (C++ `BT_FILE_MODE_NONE`, numeric value 0).
    None,
    /// Single-file torrent.
    #[default]
    Single,
    /// Multi-file torrent.
    Multi,
}

/// Constant representing no BitTorrent file mode.
///
/// Mirrors the C++ `BT_FILE_MODE_NONE`.
pub const BT_FILE_MODE_NONE: BtFileMode = BtFileMode::None;

/// Constant representing single-file torrent mode.
///
/// Mirrors the C++ `BT_FILE_MODE_SINGLE`.
pub const BT_FILE_MODE_SINGLE: BtFileMode = BtFileMode::Single;

/// Constant representing multi-file torrent mode.
///
/// Mirrors the C++ `BT_FILE_MODE_MULTI`.
pub const BT_FILE_MODE_MULTI: BtFileMode = BtFileMode::Multi;

/// Returns the string representation of `mode`.
///
/// Mirrors the C++ `bittorrent::getModeString`: `"single"` / `"multi"` for
/// the corresponding modes and `""` for [`BT_FILE_MODE_NONE`].
pub fn get_mode_string(mode: BtFileMode) -> &'static str {
    match mode {
        BtFileMode::Single => "single",
        BtFileMode::Multi => "multi",
        BtFileMode::None => "",
    }
}

/// Attributes describing a loaded BitTorrent file.
///
/// Migrated from the aria2 `TorrentAttribute` struct. Field names follow the
/// Rust snake_case convention while preserving the C++ semantics.
#[derive(Debug, Clone, Default)]
pub struct TorrentAttribute {
    /// The name of the torrent (or the download name when overridden).
    pub name: String,
    /// Whether this is a single-file or multi-file torrent.
    pub mode: BtFileMode,
    /// The announce list, organized as tiers of tracker URLs.
    pub announce_list: Vec<Vec<String>>,
    /// DHT nodes as (hostname, port) pairs.
    pub nodes: Vec<(String, u16)>,
    /// The 20-byte info hash (raw bytes).
    pub info_hash: Vec<u8>,
    /// The raw bencoded `info` dictionary used to compute the info hash.
    pub metadata: Vec<u8>,
    /// The size of `metadata` in bytes.
    pub metadata_size: usize,
    /// Whether the torrent is private.
    pub private_torrent: bool,
    /// Creation date as a Unix timestamp (seconds since the epoch).
    pub creation_date: i64,
    /// The comment field of the torrent.
    pub comment: String,
    /// The creator ("created by") field of the torrent.
    pub created_by: String,
    /// The URL list (web seed) of the torrent.
    pub url_list: Vec<String>,
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

const INFO_HASH_LENGTH: usize = 20;
const PIECE_HASH_LENGTH: usize = 20;
const COMPACT_LEN_IPV4: usize = 6;
const COMPACT_LEN_IPV6: usize = 18;

/// Mirrors C++ `util::encodeNonUtf8`: if the bytes are valid UTF-8 (using
/// aria2's strict rules, which reject control characters other than \b, \t,
/// \n, \f and \r), return them as a String; otherwise percent-encode them.
fn encode_non_utf8(bytes: &[u8]) -> String {
    if util::is_utf8(bytes) {
        String::from_utf8_lossy(bytes).into_owned()
    } else {
        percent_encode_bytes(bytes)
    }
}

/// Percent-encodes bytes that are not RFC 3986 unreserved characters.
fn percent_encode_bytes(bytes: &[u8]) -> String {
    let mut result = String::new();
    for &b in bytes {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            result.push(b as char);
        } else {
            result.push_str(&format!("%{:02X}", b));
        }
    }
    result
}

/// Strips leading/trailing whitespace bytes, mirroring C++ `util::strip`
/// on a byte string.
fn strip_bytes(bytes: &[u8]) -> Vec<u8> {
    let charset = util::DEFAULT_STRIP_CHARSET;
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && charset.contains(&bytes[start]) {
        start += 1;
    }
    while end > start && charset.contains(&bytes[end - 1]) {
        end -= 1;
    }
    bytes[start..end].to_vec()
}

/// SHA-1 hash of the given data.
fn sha1_hash(data: &[u8]) -> [u8; 20] {
    let mut hasher = Sha1::new();
    hasher.update(data);
 hasher.finalize().into()
}

/// Bencode-encode a Bencode value (convenience wrapper).
fn bencode_encode(value: &Bencode) -> Vec<u8> {
    value.encode()
}

/// Helper to look up a key in a BTreeMap<Vec<u8>, Bencode> using a byte string literal.
#[inline]
fn dict_get<'a>(dict: &'a BTreeMap<Vec<u8>, Bencode>, key: &[u8]) -> Option<&'a Bencode> {
    dict.get(key)
}

// ---------------------------------------------------------------------------
// Torrent loading / attribute accessors
// ---------------------------------------------------------------------------

/// Load a torrent file from disk and populate `dctx`.
///
/// `override_name`, when provided, replaces the name from the torrent.
///
/// Mirrors the C++ `bittorrent::load`.
pub fn load(
    torrent_file: &str,
    dctx: &mut DownloadContext,
    option: &Options,
    override_name: Option<&str>,
) -> Result<(), String> {
    let content = std::fs::read(torrent_file)
        .map_err(|e| format!("Failed to read torrent file: {}", e))?;
    let default_name = std::path::Path::new(torrent_file)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    load_from_memory_impl(&content, dctx, option, &default_name, override_name.unwrap_or(""))
}

/// Load a torrent from in-memory bencoded data and populate `dctx`.
///
/// `name`, when provided, is used as the override name.
///
/// Mirrors the C++ `bittorrent::loadFromMemory`.
pub fn load_from_memory(
    content: &[u8],
    dctx: &mut DownloadContext,
    option: &Options,
    name: Option<&str>,
) -> Result<(), String> {
    load_from_memory_impl(content, dctx, option, "", name.unwrap_or(""))
}

/// Internal implementation shared by load and load_from_memory.
fn load_from_memory_impl(
    content: &[u8],
    dctx: &mut DownloadContext,
    option: &Options,
    default_name: &str,
    override_name: &str,
) -> Result<(), String> {
    let root = crate::bittorrent::bencode::decode(content)?;
    process_root_dictionary(dctx, &root, option, default_name, override_name, &[])
}

/// Process the root bencode dictionary of a torrent file.
///
/// Mirrors C++ `processRootDictionary`.
fn process_root_dictionary(
    dctx: &mut DownloadContext,
    root: &Bencode,
    option: &Options,
    default_name: &str,
    override_name: &str,
    extra_uris: &[String],
) -> Result<(), String> {
    let root_dict = root
        .as_dict()
        .ok_or("torrent file does not contain a root dictionary.")?;

    let info_dict = root_dict
        .get(&b"info"[..])
        .and_then(|v| v.as_dict())
        .ok_or("Missing required key in torrent file: info")?;

    let mut torrent = TorrentAttribute::default();

    // Compute info hash from bencoded info dict
    let encoded_info_dict = bencode_encode(&Bencode::Dict(info_dict.clone()));
    let info_hash = sha1_hash(&encoded_info_dict);
    torrent.info_hash = info_hash.to_vec();
    torrent.metadata = encoded_info_dict.clone();
    torrent.metadata_size = encoded_info_dict.len();

    // Retrieve pieces
    let pieces_data = info_dict
        .get(&b"pieces"[..])
        .and_then(|v| v.as_bytes())
        .ok_or("Missing required key in torrent file: pieces")?;
    let num_pieces = pieces_data.len() / PIECE_HASH_LENGTH;

    // Retrieve piece length
    let piece_length = info_dict
        .get(&b"piece length"[..])
        .and_then(|v| v.as_integer())
        .ok_or("Missing required key in torrent file: piece length")?;
    if piece_length < 0 {
        return Err(format!(
            "Negative {} found in torrent file.",
            "piece length"
        ));
    }
    let piece_length = piece_length as u64;
    dctx.set_piece_length(piece_length);

    // Extract piece hashes. Mirrors C++ extractPieceHash: the raw hash bytes
    // are stored as-is (std::string in C++). Rust's String cannot hold
    // arbitrary bytes, so each byte is mapped 1:1 to a char (Latin-1), which
    // preserves the data losslessly for ASCII hashes like in the test files.
    let mut piece_hashes: Vec<String> = Vec::with_capacity(num_pieces);
    for i in 0..num_pieces {
        let start = i * PIECE_HASH_LENGTH;
        let end = start + PIECE_HASH_LENGTH;
        let hash_bytes = &pieces_data[start..end];
        piece_hashes.push(hash_bytes.iter().map(|&b| b as char).collect());
    }
    dctx.set_piece_hashes("sha-1", &piece_hashes);

    // Private flag
    if let Some(private) = dict_get(info_dict, b"private").and_then(|v| v.as_integer()) {
        if private == 1 {
            torrent.private_torrent = true;
        }
    }

    // Retrieve url-list
    let mut url_list: Vec<String> = Vec::new();
    extract_url_list(&mut torrent, &mut url_list, dict_get(root_dict, b"url-list"));
    // Add extra URIs
    url_list.extend_from_slice(extra_uris);
    // Sort and dedup
    url_list.sort();
    url_list.dedup();

    // Extract file entries
    extract_file_entries(
        dctx,
        &mut torrent,
        info_dict,
        option,
        default_name,
        override_name,
        &url_list,
    )?;

    // Validate piece count
    let total_length = dctx.get_total_length();
    if piece_length > 0 {
        let expected_pieces = (total_length + piece_length - 1) / piece_length;
        if expected_pieces as usize != num_pieces {
            return Err("Too few/many piece hash.".to_string());
        }
    }

    // Retrieve announce
    extract_announce(&mut torrent, root_dict);

    // Retrieve nodes
    extract_nodes(&mut torrent, dict_get(root_dict, b"nodes"));

    // Retrieve creation date
    if let Some(creation_date) = dict_get(root_dict, b"creation date").and_then(|v| v.as_integer()) {
        torrent.creation_date = creation_date;
    }

    // Retrieve comment (prefer comment.utf-8)
    if let Some(comment_utf8) = dict_get(root_dict, b"comment.utf-8").and_then(|v| v.as_bytes()) {
        torrent.comment = encode_non_utf8(comment_utf8);
    } else if let Some(comment) = dict_get(root_dict, b"comment").and_then(|v| v.as_bytes()) {
        torrent.comment = encode_non_utf8(comment);
    }

    // Retrieve created by
    if let Some(created_by) = dict_get(root_dict, b"created by").and_then(|v| v.as_bytes()) {
        torrent.created_by = encode_non_utf8(created_by);
    }

    dctx.set_torrent_attrs(torrent);
    Ok(())
}

/// Extract the URL list from the root dictionary.
///
/// Mirrors C++ `extractUrlList`.
fn extract_url_list(
    torrent: &mut TorrentAttribute,
    uris: &mut Vec<String>,
    v: Option<&Bencode>,
) {
    if let Some(val) = v {
        match val {
            Bencode::ByteArray(b) => {
                let uri = encode_non_utf8(b);
                uris.push(uri.clone());
                torrent.url_list.push(uri);
            }
            Bencode::List(items) => {
                for item in items {
                    if let Bencode::ByteArray(b) = item {
                        let uri = encode_non_utf8(b);
                        uris.push(uri.clone());
                        torrent.url_list.push(uri);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Create URIs from a base URL list and a file path.
///
/// Mirrors C++ `createUri`.
fn create_uri(url_list: &[String], file_path: &str) -> Vec<String> {
    let mut uris = Vec::new();
    for base in url_list {
        if base.is_empty() || base.ends_with('/') {
            uris.push(format!("{}{}", base, file_path));
        } else {
            uris.push(format!("{}/{}", base, file_path));
        }
    }
    uris
}

/// Extract file entries from the info dictionary.
///
/// Mirrors C++ `extractFileEntries`.
fn extract_file_entries(
    dctx: &mut DownloadContext,
    torrent: &mut TorrentAttribute,
    info_dict: &BTreeMap<Vec<u8>, Bencode>,
    option: &Options,
    default_name: &str,
    override_name: &str,
    url_list: &[String],
) -> Result<(), String> {
    let utf8_name: String;
    if override_name.is_empty() {
        // Prefer name.utf-8 over name
        let name_key = if dict_get(info_dict, b"name.utf-8").is_some() {
            b"name.utf-8".as_slice()
        } else {
            b"name"
        };
        if let Some(name_data) = info_dict.get(name_key).and_then(|v| v.as_bytes()) {
            utf8_name = encode_non_utf8(name_data);
            if util::detect_dir_traversal(&utf8_name) {
                return Err(format!(
                    "Directory traversal detected: {}",
                    utf8_name
                ));
            }
        } else {
            utf8_name = format!("{}.file", std::path::Path::new(default_name)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| default_name.to_string()));
        }
    } else {
        utf8_name = override_name.to_string();
    }
    torrent.name = utf8_name.clone();

    let max_conn = option.get_as_int("max-connection-per-server");
    let dir = option.get("dir").unwrap_or("");

    let mut file_entries = Vec::new();

    if let Some(files_list) = dict_get(info_dict, b"files").and_then(|v| v.as_list()) {
        // Multi-file mode
        torrent.mode = BT_FILE_MODE_MULTI;
        let mut offset: i64 = 0;

        for file_val in files_list {
            let file_dict = match file_val.as_dict() {
                Some(d) => d,
                None => continue,
            };

            let file_length = file_dict
                .get(&b"length"[..])
                .and_then(|v| v.as_integer())
                .ok_or("Missing required key in torrent file: length")?;
            if file_length < 0 {
                return Err(format!(
                    "Negative {} found in torrent file.",
                    "length"
                ));
            }

            // Prefer path.utf-8 over path
            let path_key = if dict_get(file_dict, b"path.utf-8").is_some() {
                b"path.utf-8".as_slice()
            } else {
                b"path"
            };
            let path_list = file_dict
                .get(path_key)
                .and_then(|v| v.as_list())
                .ok_or("Path is empty.")?;
            if path_list.is_empty() {
                return Err("Path is empty.".to_string());
            }

            // Build pathelem (raw): [utf8_name, path_elem1, path_elem2, ...]
            // Mirrors C++: pathelem[0] is the already-encoded utf8Name, the
            // remaining elements are the raw path strings.
            let mut pathelem: Vec<Vec<u8>> = vec![utf8_name.as_bytes().to_vec()];
            for p in path_list {
                match p.as_bytes() {
                    Some(elem) => pathelem.push(elem.to_vec()),
                    None => return Err("Path element is not string.".to_string()),
                }
            }

            // utf8Path = join(pathelem, "/", encodeNonUtf8)
            let utf8_path_parts: Vec<String> =
                pathelem.iter().map(|e| encode_non_utf8(e)).collect();
            let utf8_path = utf8_path_parts.join("/");
            if util::detect_dir_traversal(&utf8_path) {
                return Err(format!(
                    "Directory traversal detected: {}",
                    utf8_path
                ));
            }

            // pePath = join(pathelem, "/", percentEncode)
            let pe_path_parts: Vec<String> =
                pathelem.iter().map(|e| percent_encode_bytes(e)).collect();
            let pe_path = pe_path_parts.join("/");

            // Create URIs
            let uris = create_uri(url_list, &pe_path);

            let suffix_path = util::escape_path(&utf8_path);
            let path = util::apply_dir(dir, &suffix_path);

            let mut entry = crate::file_entry::FileEntry::new(
                &path,
                file_length as u64,
                offset,
            );
            entry.set_original_name(utf8_path.clone());
            entry.set_suffix_path(suffix_path);
            entry.set_max_connection_per_server(max_conn);
            entry.set_remaining_uris(uris);

            file_entries.push(entry);
            offset += file_length;
        }
    } else {
        // Single-file mode
        torrent.mode = BT_FILE_MODE_SINGLE;
        let total_length = info_dict
            .get(&b"length"[..])
            .and_then(|v| v.as_integer())
            .ok_or("Missing required key in torrent file: length")?;
        if total_length < 0 {
            return Err(format!(
                "Negative {} found in torrent file.",
                "length"
            ));
        }

        // For each uri in urlList, if it ends with '/', append the encoded name
        let mut uris: Vec<String> = Vec::new();
        for elem in url_list {
            if !elem.is_empty() && elem.ends_with('/') {
                uris.push(format!("{}{}", elem, util::percent_encode(&utf8_name)));
            } else {
                uris.push(elem.clone());
            }
        }

        let suffix_path = util::escape_path(&utf8_name);
        let path = util::apply_dir(dir, &suffix_path);

        let mut entry = crate::file_entry::FileEntry::new(
            &path,
            total_length as u64,
            0,
        );
        entry.set_original_name(utf8_name.clone());
        entry.set_suffix_path(suffix_path);
        entry.set_max_connection_per_server(max_conn);
        entry.set_remaining_uris(uris);

        file_entries.push(entry);
    }

    dctx.set_file_entries(file_entries);

    if torrent.mode == BT_FILE_MODE_MULTI {
        let base_path = util::apply_dir(dir, &util::escape_path(&utf8_name));
        dctx.set_base_path(&base_path);
    }

    Ok(())
}

/// Extract announce list from the root dictionary.
///
/// Mirrors C++ `extractAnnounce`.
fn extract_announce(torrent: &mut TorrentAttribute, root_dict: &BTreeMap<Vec<u8>, Bencode>) {
    if let Some(announce_list) = dict_get(root_dict, b"announce-list").and_then(|v| v.as_list()) {
        for elem in announce_list {
            if let Some(tier_list) = elem.as_list() {
                let mut ntier: Vec<String> = Vec::new();
                for t in tier_list {
                    if let Some(uri) = t.as_bytes() {
                        ntier.push(encode_non_utf8(&strip_bytes(uri)));
                    }
                }
                if !ntier.is_empty() {
                    torrent.announce_list.push(ntier);
                }
            }
        }
    } else if let Some(announce) = dict_get(root_dict, b"announce").and_then(|v| v.as_bytes()) {
        torrent.announce_list.push(vec![encode_non_utf8(&strip_bytes(announce))]);
    }
}

/// Extract DHT nodes from the root dictionary.
///
/// Mirrors C++ `extractNodes`.
fn extract_nodes(torrent: &mut TorrentAttribute, nodes_list_src: Option<&Bencode>) {
    if let Some(Bencode::List(nodes_list)) = nodes_list_src {
        for elem in nodes_list {
            if let Some(addr_pair_list) = elem.as_list() {
                if addr_pair_list.len() != 2 {
                    continue;
                }
                let hostname = match addr_pair_list[0].as_bytes() {
                    Some(b) => b,
                    None => continue,
                };
                let utf8_hostname = encode_non_utf8(&strip_bytes(hostname));
                if utf8_hostname.is_empty() {
                    continue;
                }
                let port = match addr_pair_list[1].as_integer() {
                    Some(p) if p > 0 && p < 65536 => p as u16,
                    _ => continue,
                };
                torrent.nodes.push((utf8_hostname, port));
            }
        }
    }
}

/// Returns the hex-encoded info hash string of the torrent loaded in `dctx`.
///
/// Mirrors the C++ `bittorrent::getInfoHashString`.
pub fn get_info_hash_string(dctx: &DownloadContext) -> String {
    if let Some(attrs) = dctx.get_torrent_attrs() {
        util::to_hex(&attrs.info_hash)
    } else {
        String::new()
    }
}

/// Returns the [`TorrentAttribute`] associated with the torrent loaded in
/// `dctx`.
///
/// Mirrors the C++ `bittorrent::getTorrentAttrs`.
pub fn get_torrent_attrs(dctx: &DownloadContext) -> TorrentAttribute {
    dctx.get_torrent_attrs()
        .cloned()
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Peer ID / Peer agent
// ---------------------------------------------------------------------------

/// Generates a 20-byte Peer ID using `peer_id_prefix` as a prefix, padding
/// with random bytes if necessary. If the prefix is longer than 20 bytes,
/// only the first 20 bytes are used.
///
/// Mirrors the C++ `bittorrent::generatePeerId`.
pub fn generate_peer_id(peer_id_prefix: &str) -> String {
    use rand::Rng;
    let mut peer_id = peer_id_prefix.to_string();
    let len = 20i64 - peer_id_prefix.len() as i64;
    if len > 0 {
        let mut rng = rand::thread_rng();
        for _ in 0..len {
            // Generate printable ASCII to ensure valid UTF-8
            let byte: u8 = rng.gen_range(0x20..=0x7e);
            peer_id.push(byte as char);
        }
    }
    if peer_id.len() > 20 {
        // Truncate to 20 bytes on a char boundary
        let mut end = 20;
        while end > 0 && !peer_id.is_char_boundary(end) {
            end -= 1;
        }
        peer_id.truncate(end);
    }
    peer_id
}

static STATIC_PEER_AGENT: OnceLock<Mutex<String>> = OnceLock::new();

fn peer_agent_mutex() -> &'static Mutex<String> {
    STATIC_PEER_AGENT.get_or_init(|| Mutex::new(String::new()))
}

/// Sets the statically stored Peer agent string.
///
/// Mirrors the C++ `bittorrent::setStaticPeerAgent`.
pub fn set_static_peer_agent(new_peer_agent: &str) {
    let mut agent = peer_agent_mutex().lock().unwrap();
    *agent = new_peer_agent.to_string();
}

/// Generates the static Peer agent string from `peer_agent` and stores it.
///
/// Mirrors the C++ `bittorrent::generateStaticPeerAgent`.
pub fn generate_static_peer_agent(peer_agent_new: &str) -> String {
    let mut agent = peer_agent_mutex().lock().unwrap();
    if agent.is_empty() {
        *agent = peer_agent_new.to_string();
    }
    agent.clone()
}

/// Returns the statically stored Peer agent string previously set by
/// [`generate_static_peer_agent`] or [`set_static_peer_agent`].
///
/// Mirrors the C++ `bittorrent::getStaticPeerAgent`.
pub fn get_static_peer_agent() -> String {
    let mut agent = peer_agent_mutex().lock().unwrap();
    if agent.is_empty() {
        *agent = "aria2/1.0.0".to_string();
    }
    agent.clone()
}

// ---------------------------------------------------------------------------
// Fast set
// ---------------------------------------------------------------------------

/// Computes a pseudo-random "fast set" of piece indices for the given IP
/// address and info hash, used to select which pieces to request first.
///
/// `info_hash` is the 20-byte info hash. Returns up to `fast_set_size`
/// piece indices (or all `num_pieces` indices if fewer pieces than the
/// requested set size).
///
/// Mirrors the C++ `bittorrent::computeFastSet`.
pub fn compute_fast_set(
    ipaddr: &str,
    num_pieces: usize,
    info_hash: &[u8],
    fast_set_size: usize,
) -> Vec<usize> {
    let mut fast_set: Vec<usize> = Vec::new();

    // Pack the IP address (port 0) to compact form
    let mut compact = [0u8; COMPACT_LEN_IPV6];
    let compactlen = pack_compact(&mut compact, ipaddr, 0);
    if compactlen != COMPACT_LEN_IPV4 {
        return fast_set;
    }

    let mut fast_set_size = fast_set_size;
    if num_pieces < fast_set_size {
        fast_set_size = num_pieces;
    }
    if num_pieces == 0 {
        return fast_set;
    }

    // Build tx[24]: first 4 bytes = IP, then filtering, then 20 bytes info hash
    let mut tx = [0u8; 24];
    tx[0..4].copy_from_slice(&compact[0..4]);
    // Filtering rules
    if (tx[0] & 0x80) == 0 || (tx[0] & 0x40) == 0 {
        tx[2] = 0x00;
        tx[3] = 0x00;
    } else {
        tx[3] = 0x00;
    }
    tx[4..24].copy_from_slice(&info_hash[..20]);

    // SHA-1 hash tx -> x[20]
    let mut x: [u8; 20] = sha1_hash(&tx);

    while fast_set.len() < fast_set_size {
        for i in 0..5 {
            if fast_set.len() >= fast_set_size {
                break;
            }
            let j = i * 4;
            let ny = u32::from_be_bytes([x[j], x[j + 1], x[j + 2], x[j + 3]]);
            let index = (ny as usize) % num_pieces;
            if !fast_set.contains(&index) {
                fast_set.push(index);
            }
        }
        // Re-hash x -> new x
        x = sha1_hash(&x);
    }

    fast_set
}

// ---------------------------------------------------------------------------
// Magnet / metadata conversion
// ---------------------------------------------------------------------------

/// Parses a BitTorrent Magnet URI and returns the corresponding
/// [`TorrentAttribute`] (populating `info_hash`, `name` and `announce_list`).
///
/// Mirrors the C++ `bittorrent::parseMagnet`.
pub fn parse_magnet(magnet: &str) -> Result<TorrentAttribute, String> {
    // Mirrors C++ magnet::parse: the URI must start with "magnet:?" and the
    // query string follows the 8-character prefix.
    if !magnet.starts_with("magnet:?") {
        return Err("Bad BitTorrent Magnet URI.".to_string());
    }
    let query = &magnet[8..];

    // Parse parameters
    let mut xts: Vec<String> = Vec::new();
    let mut dns: Vec<String> = Vec::new();
    let mut trs: Vec<String> = Vec::new();

    for param in query.split('&') {
        if param.is_empty() {
            continue;
        }
        let (key, value) = match param.find('=') {
            Some(pos) => (&param[..pos], &param[pos + 1..]),
            None => (param, ""),
        };
        // Percent-decode the value
        let decoded = String::from_utf8_lossy(&util::percent_decode(value.as_bytes())).to_string();
        match key {
            "xt" => xts.push(decoded),
            "dn" => dns.push(decoded),
            "tr" => trs.push(decoded),
            _ => {}
        }
    }

    // Find the btih info hash
    let mut info_hash: Vec<u8> = Vec::new();
    for xt in &xts {
        if let Some(hash_str) = xt.strip_prefix("urn:btih:") {
            let size = hash_str.len();
            if size == 40 {
                // Hex
                if let Some(raw) = util::from_hex(hash_str) {
                    if !raw.is_empty() {
                        info_hash = raw;
                        break;
                    }
                }
            } else if size == 32 {
                // Base32
                if let Some(raw) = crate::base32::decode(hash_str) {
                    if raw.len() == 20 {
                        info_hash = raw;
                        break;
                    }
                }
            }
        }
    }

    if info_hash.is_empty() {
        return Err(
            "Bad BitTorrent Magnet URI. No valid BitTorrent Info Hash found.".to_string(),
        );
    }

    let mut attrs = TorrentAttribute::default();

    // Trackers
    for tr in &trs {
        attrs.announce_list.push(vec![tr.clone()]);
    }

    // Name
    let mut name = "[METADATA]".to_string();
    if !dns.is_empty() {
        name.push_str(&dns[0]);
    } else {
        name.push_str(&util::to_hex(&info_hash));
    }

    attrs.info_hash = info_hash;
    attrs.name = name;
    Ok(attrs)
}

/// Converts the raw `metadata` (the bencoded `info` dictionary) into a full
/// torrent, merging in any announce list from `attrs`.
///
/// Mirrors the C++ `bittorrent::metadata2Torrent`.
pub fn metadata2_torrent(metadata: &str, attrs: &TorrentAttribute) -> String {
    let mut torrent = String::from("d");

    // Build announce list bencode
    let tiers: Vec<Bencode> = attrs
        .announce_list
        .iter()
        .filter(|tier| !tier.is_empty())
        .map(|tier| {
            Bencode::List(
                tier.iter()
                    .map(|uri| Bencode::ByteArray(uri.as_bytes().to_vec()))
                    .collect(),
            )
        })
        .collect();

    if !tiers.is_empty() {
        torrent.push_str("13:announce-list");
        let announce_list = Bencode::List(tiers);
        torrent.push_str(&String::from_utf8_lossy(&announce_list.encode()));
    }

    torrent.push_str("4:info");
    torrent.push_str(metadata);
    torrent.push('e');
    torrent
}

/// Constructs a BitTorrent Magnet URI from `attrs`.
///
/// Mirrors the C++ `bittorrent::torrent2Magnet`.
pub fn torrent2_magnet(attrs: &TorrentAttribute) -> String {
    if attrs.info_hash.is_empty() {
        return String::new();
    }
    let mut uri = String::from("magnet:?");
    uri.push_str("xt=urn:btih:");
    uri.push_str(&util::to_upper(&util::to_hex(&attrs.info_hash)));

    if !attrs.name.is_empty() {
        uri.push_str("&dn=");
        uri.push_str(&util::percent_encode(&attrs.name));
    }

    for tier in &attrs.announce_list {
        for e in tier {
            uri.push_str("&tr=");
            uri.push_str(&util::percent_encode(e));
        }
    }

    uri
}

// ---------------------------------------------------------------------------
// Peer extraction / compact address packing
// ---------------------------------------------------------------------------

/// Extracts peers from `peer_data` and appends them to `peers`.
///
/// `family` selects the address family: `true` for IPv6 (18-byte compact
/// form) and `false` for IPv4 (6-byte compact form). When `peer_data` is a
/// byte string it is treated as a sequence of compact addresses; when it is
/// a list of dictionaries the `ip`/`port` fields are read directly.
///
/// Mirrors the C++ `bittorrent::extractPeer`.
pub fn extract_peer(
    peer_data: &Bencode,
    family: bool,
    peers: &mut Vec<Peer>,
) -> Result<(), String> {
    match peer_data {
        Bencode::ByteArray(data) => {
            let peer_len = if family { COMPACT_LEN_IPV6 } else { COMPACT_LEN_IPV4 };
            if data.len() % peer_len != 0 {
                return Err("Invalid peer data length.".to_string());
            }
            let mut offset = 0;
            while offset < data.len() {
                let (ip, port) = unpack_compact(&data[offset..offset + peer_len], family);
                peers.push(Peer::new(&ip, port));
                offset += peer_len;
            }
            Ok(())
        }
        Bencode::List(items) => {
            for item in items {
                if let Some(dict) = item.as_dict() {
                    let ip = dict
                        .get(&b"ip"[..])
                        .and_then(|v| v.as_string())
                        .unwrap_or_default();
                    let port = dict
                        .get(&b"port"[..])
                        .and_then(|v| v.as_integer())
                        .unwrap_or(0) as u16;
                    if !ip.is_empty() {
                        peers.push(Peer::new(&ip, port));
                    }
                }
            }
            Ok(())
        }
        _ => Err("Unexpected peer data type.".to_string()),
    }
}

/// Packs an IPv4 or IPv6 address and port into the compact binary form and
/// writes it into `compact`. Returns the number of bytes written (6 for
/// IPv4, 18 for IPv6) or 0 on failure. `compact` must be at least 18 bytes.
///
/// Mirrors the C++ `bittorrent::packcompact`.
pub fn pack_compact(compact: &mut [u8], addr: &str, port: u16) -> usize {
    // Try IPv4 first
    if let Ok(ipv4) = addr.parse::<Ipv4Addr>() {
        let octets = ipv4.octets();
        compact[0..4].copy_from_slice(&octets);
        compact[4..6].copy_from_slice(&port.to_be_bytes());
        return 6;
    }
    // Try IPv6
    if let Ok(ipv6) = addr.parse::<Ipv6Addr>() {
        let octets = ipv6.octets();
        compact[0..16].copy_from_slice(&octets);
        compact[16..18].copy_from_slice(&port.to_be_bytes());
        return 18;
    }
    0
}

/// Unpacks a compact address and port. `family` selects the address family:
/// `true` for IPv6 (reads 18 bytes) and `false` for IPv4 (reads 6 bytes).
/// Returns the `(address, port)` pair.
///
/// Mirrors the C++ `bittorrent::unpackcompact`.
pub fn unpack_compact(compact: &[u8], family: bool) -> (String, u16) {
    if family {
        // IPv6: 16 bytes IP + 2 bytes port
        if compact.len() >= 18 {
            let mut arr = [0u8; 16];
            arr.copy_from_slice(&compact[0..16]);
            let ip = Ipv6Addr::from(arr).to_string();
            let port = u16::from_be_bytes([compact[16], compact[17]]);
            (ip, port)
        } else {
            (String::new(), 0)
        }
    } else {
        // IPv4: 4 bytes IP + 2 bytes port
        if compact.len() >= 6 {
            let ip = Ipv4Addr::new(compact[0], compact[1], compact[2], compact[3]).to_string();
            let port = u16::from_be_bytes([compact[4], compact[5]]);
            (ip, port)
        } else {
            (String::new(), 0)
        }
    }
}

/// Validates that `bitfield` has enough bits to cover `pieces` pieces and
/// that no trailing unused bits are set. Returns `Ok(())` when valid.
///
/// Mirrors the C++ `bittorrent::checkBitfield`.
pub fn check_bitfield(bitfield: &[u8], pieces: usize) -> Result<(), String> {
    let expected_len = (pieces + 7) / 8;
    if bitfield.len() != expected_len {
        return Err(format!(
            "Invalid bitfield length: {} (expected {})",
            bitfield.len(),
            expected_len
        ));
    }
    if expected_len == 0 {
        return Ok(());
    }
    // Check if last byte contains garbage set bits
    let last_byte = bitfield[expected_len - 1];
    let mask = crate::bitfield::bitfield::last_byte_mask(pieces);
    if last_byte & !mask != 0 {
        return Err("Invalid bitfield".to_string());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Announce URI management
// ---------------------------------------------------------------------------

/// Removes the announce URIs listed in `uris` from `attrs`. If `uris`
/// contains `"*"`, all announce URIs are removed.
///
/// Mirrors the C++ `bittorrent::removeAnnounceUri`.
pub fn remove_announce_uri(attrs: &mut TorrentAttribute, uris: &[&str]) {
    if uris.is_empty() {
        return;
    }
    if uris.contains(&"*") {
        attrs.announce_list.clear();
        return;
    }
    let mut i = 0;
    while i < attrs.announce_list.len() {
        attrs.announce_list[i].retain(|uri| !uris.contains(&uri.as_str()));
        if attrs.announce_list[i].is_empty() {
            attrs.announce_list.remove(i);
        } else {
            i += 1;
        }
    }
}

/// Adds each URI in `uris` to `attrs`, creating a new announce tier for
/// each one.
///
/// Mirrors the C++ `bittorrent::addAnnounceUri`.
pub fn add_announce_uri(attrs: &mut TorrentAttribute, uris: &[&str]) {
    for uri in uris {
        attrs.announce_list.push(vec![uri.to_string()]);
    }
}

/// Adjusts the announce list in `attrs` using the `bt-tracker` and
/// `bt-exclude-tracker` options: first removes the excluded trackers, then
/// adds the additional trackers.
///
/// Mirrors the C++ `bittorrent::adjustAnnounceUri`.
pub fn adjust_announce_uri(attrs: &mut TorrentAttribute, option: &Options) {
    let ex_tracker = option.get_str("bt-exclude-tracker");
    let exclude_uris = util::split(&ex_tracker, b',', true, false);
    let bt_tracker = option.get_str("bt-tracker");
    let add_uris = util::split(&bt_tracker, b',', true, false);

    let exclude_refs: Vec<&str> = exclude_uris.iter().map(|s| s.as_str()).collect();
    let add_refs: Vec<&str> = add_uris.iter().map(|s| s.as_str()).collect();

    remove_announce_uri(attrs, &exclude_refs);
    add_announce_uri(attrs, &add_refs);
}