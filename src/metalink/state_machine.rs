//! Metalink parser state machine.
//!
//! Migrated from aria2 `MetalinkParserStateMachine` +
//! `MetalinkParserStateImpl.h/cc` + `MetalinkParserStateV3Impl.h/cc` +
//! `MetalinkParserStateV4Impl.h/cc` + `ExpatXmlParser`.
//!
//! The C++ implementation is a stack of parser states driven by an expat
//! pull parser. This Rust version drives the same state stack from the
//! xml-rs event reader. Element/attribute names carry a resolved namespace
//! (xml-rs `OwnedName::namespace`, `None` when the name has no namespace),
//! which corresponds to expat's `nsUri` (nullptr when absent).

use std::io::Read;

use xml::reader::{EventReader, XmlEvent};

use super::parser_controller::MetalinkParserController;
use super::util::{detect_dir_traversal, parse_i32_no_throw, parse_llint_no_throw, parse_u32_no_throw};
use super::resource::ResourceType;

/// Metalink3Spec namespace URI.
pub const METALINK3_NAMESPACE_URI: &str = "http://www.metalinker.org/";
/// Metalink4Spec namespace URI.
pub const METALINK4_NAMESPACE_URI: &str = "urn:ietf:params:xml:ns:metalink";

/// A single parser state, mirroring the C++ state class hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// InitialMetalinkParserState
    Initial,
    /// SkipTagMetalinkParserState
    SkipTag,
    // ---- Metalink3Spec ----
    /// MetalinkMetalinkParserState
    MetalinkV3,
    /// FilesMetalinkParserState
    Files,
    /// FileMetalinkParserState
    FileV3,
    /// SizeMetalinkParserState
    SizeV3,
    /// VersionMetalinkParserState
    VersionV3,
    /// LanguageMetalinkParserState
    LanguageV3,
    /// OSMetalinkParserState
    OsV3,
    /// VerificationMetalinkParserState
    Verification,
    /// HashMetalinkParserState
    HashV3,
    /// PiecesMetalinkParserState
    PiecesV3,
    /// PieceHashMetalinkParserState
    PieceHashV3,
    /// SignatureMetalinkParserState
    SignatureV3,
    /// ResourcesMetalinkParserState
    Resources,
    /// URLMetalinkParserState
    UrlV3,
    // ---- Metalink4Spec ----
    /// MetalinkMetalinkParserStateV4
    MetalinkV4,
    /// FileMetalinkParserStateV4
    FileV4,
    /// SizeMetalinkParserStateV4
    SizeV4,
    /// VersionMetalinkParserStateV4
    VersionV4,
    /// LanguageMetalinkParserStateV4
    LanguageV4,
    /// OSMetalinkParserStateV4
    OsV4,
    /// HashMetalinkParserStateV4
    HashV4,
    /// PiecesMetalinkParserStateV4
    PiecesV4,
    /// PieceHashMetalinkParserStateV4
    PieceHashV4,
    /// SignatureMetalinkParserStateV4
    SignatureV4,
    /// URLMetalinkParserStateV4
    UrlV4,
    /// MetaurlMetalinkParserStateV4
    MetaurlV4,
}

impl State {
    /// Mirrors `MetalinkParserState::needsCharactersBuffering`.
    fn needs_characters_buffering(self) -> bool {
        !matches!(
            self,
            State::Initial | State::SkipTag | State::MetalinkV3 | State::MetalinkV4
        )
    }
}

/// An XML attribute: local name, resolved namespace (None when the
/// attribute carries no prefix) and value.
#[derive(Debug, Clone)]
pub struct XmlAttr {
    pub local_name: String,
    pub ns_uri: Option<String>,
    pub value: String,
}

/// Finds an attribute by local name, matching the C++ `findAttr`:
/// the attribute local name must match and its namespace must either be
/// absent (or empty) or equal to the requested one.
fn find_attr<'a>(attrs: &'a [XmlAttr], local_name: &str, ns_uri: &str) -> Option<&'a str> {
    attrs.iter().find_map(|attr| {
        let ns = attr.ns_uri.as_deref().unwrap_or("");
        if attr.local_name == local_name && (ns.is_empty() || ns == ns_uri) {
            Some(attr.value.as_str())
        } else {
            None
        }
    })
}

fn is_metalink3_ns(ns_uri: &str) -> bool {
    ns_uri == METALINK3_NAMESPACE_URI
}

fn is_metalink4_ns(ns_uri: &str) -> bool {
    ns_uri == METALINK4_NAMESPACE_URI
}

/// Applies the XML specification's line-end normalization to character
/// data: both "\r\n" and a lone "\r" become "\n".
///
/// The C++ parser (expat) performs this normalization as mandated by the
/// XML specification; xml-rs does not, so it is applied here. Without it,
/// documents stored with CRLF line endings (like the test fixtures) would
/// yield different character data than the C++ implementation.
fn normalize_line_endings(s: &str) -> String {
    if !s.contains('\r') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut prev_cr = false;
    for c in s.chars() {
        if c == '\r' {
            if prev_cr {
                // A lone \r followed by another \r: the first one is
                // finalized as a newline.
                out.push('\n');
            }
            prev_cr = true;
            continue;
        }
        if prev_cr {
            prev_cr = false;
            if c != '\n' {
                // Lone \r -> \n. For \r\n the following \n is the newline
                // itself and is pushed below.
                out.push('\n');
            }
        }
        out.push(c);
    }
    if prev_cr {
        out.push('\n');
    }
    out
}

/// Error returned when a Metalink document cannot be parsed.
#[derive(Debug)]
pub enum MetalinkError {
    /// The XML document itself could not be parsed.
    Parse(String),
    /// The document parsed but violated the Metalink specification.
    Specification(String),
    /// I/O error (e.g., reading the metalink file).
    Io(std::io::Error),
}

impl std::fmt::Display for MetalinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MetalinkError::Parse(msg) => write!(f, "Could not parse Metalink XML document: {}", msg),
            MetalinkError::Specification(msg) => write!(f, "{}", msg),
            MetalinkError::Io(err) => write!(f, "I/O error: {}", err),
        }
    }
}

impl std::error::Error for MetalinkError {}

impl From<std::io::Error> for MetalinkError {
    fn from(err: std::io::Error) -> Self {
        MetalinkError::Io(err)
    }
}

/// Drives the parser state stack over an XML event stream.
#[derive(Debug)]
pub struct MetalinkParserStateMachine {
    ctrl: MetalinkParserController,
    state_stack: Vec<State>,
    /// Stack of character buffers, one per element whose state requires
    /// buffering (mirrors the C++ `charactersStack`).
    char_stack: Vec<String>,
    errors: Vec<String>,
    /// Piece order remembered between `<pieces><hash piece="N">` and its
    /// closing tag (the C++ `tempHashPair_.first`).
    pending_piece_order: Option<u32>,
}

impl MetalinkParserStateMachine {
    pub fn new() -> Self {
        MetalinkParserStateMachine {
            ctrl: MetalinkParserController::new(),
            state_stack: vec![State::Initial],
            char_stack: Vec::new(),
            errors: Vec::new(),
            pending_piece_order: None,
        }
    }

    pub fn set_base_uri(&mut self, uri: &str) {
        self.ctrl.set_base_uri(uri);
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    pub fn get_error_string(&self) -> String {
        let mut error = String::from("Specification violation: ");
        for (i, e) in self.errors.iter().enumerate() {
            if i > 0 {
                error.push_str(", ");
            }
            error.push_str(e);
        }
        error
    }

    /// Parses the whole document from `source`.
    pub fn parse<R: Read>(&mut self, source: R) -> Result<(), MetalinkError> {
        let mut reader = EventReader::new(source);
        loop {
            let event = match reader.next() {
                Ok(event) => event,
                Err(e) => return Err(MetalinkError::Parse(e.to_string())),
            };
            match event {
                XmlEvent::StartElement {
                    name, attributes, ..
                } => {
                    let ns_uri = name.namespace.clone().unwrap_or_default();
                    let attrs: Vec<XmlAttr> = attributes
                        .iter()
                        .map(|attr| XmlAttr {
                            local_name: attr.name.local_name.clone(),
                            ns_uri: attr.name.namespace.clone(),
                            value: attr.value.clone(),
                        })
                        .collect();
                    self.begin_element(&name.local_name, &ns_uri, &attrs);
                    if self.top().needs_characters_buffering() {
                        self.char_stack.push(String::new());
                    }
                }
                XmlEvent::EndElement { name } => {
                    let ns_uri = name.namespace.clone().unwrap_or_default();
                    let mut characters = String::new();
                    if self.top().needs_characters_buffering() {
                        characters = self.char_stack.pop().unwrap_or_default();
                        characters = normalize_line_endings(&characters);
                    }
                    self.end_element(&name.local_name, &ns_uri, &characters);
                }
                XmlEvent::Characters(text) | XmlEvent::Whitespace(text) | XmlEvent::CData(text) => {
                    // C++ ExpatXmlParser appends character data to the front
                    // buffer only while the current state needs characters
                    // buffering; text inside a SkipTag subtree is discarded.
                    if self.top().needs_characters_buffering() {
                        if let Some(buf) = self.char_stack.last_mut() {
                            buf.push_str(&text);
                        }
                    }
                }
                XmlEvent::EndDocument => break,
                // Declaration, comments, processing instructions, doctype:
                // not relevant for Metalink parsing.
                _ => {}
            }
        }
        Ok(())
    }

    /// Consumes the state machine and returns the parse result.
    ///
    /// Mirrors the C++ `MetalinkParserStateMachine::getResult` combined
    /// with the error check performed by `metalink::parseFile` /
    /// `metalink::parseBinaryStream`.
    pub fn into_result(self) -> Result<super::metalinker::Metalinker, MetalinkError> {
        if !self.errors.is_empty() {
            let msg = self.get_error_string();
            return Err(MetalinkError::Specification(msg));
        }
        let result = self.ctrl.get_result();
        let mut metalinker = super::metalinker::Metalinker::new();
        for entry in result.get_entries() {
            metalinker.add_entry(entry.clone());
        }
        Ok(metalinker)
    }

    fn top(&self) -> State {
        *self.state_stack.last().unwrap_or(&State::Initial)
    }

    fn log_error(&mut self, log: &str) {
        if self.errors.len() < 10 {
            self.errors.push(log.to_string());
        }
    }

    fn begin_element(&mut self, local_name: &str, ns_uri: &str, attrs: &[XmlAttr]) {
        match self.top() {
            State::Initial => {
                if ns_uri.is_empty() || local_name != "metalink" {
                    self.state_stack.push(State::SkipTag);
                } else if is_metalink4_ns(ns_uri) {
                    self.state_stack.push(State::MetalinkV4);
                } else if is_metalink3_ns(ns_uri) {
                    self.state_stack.push(State::MetalinkV3);
                } else {
                    self.state_stack.push(State::SkipTag);
                }
            }
            State::SkipTag => {
                self.state_stack.push(State::SkipTag);
            }
            State::MetalinkV3 => {
                if is_metalink3_ns(ns_uri) && local_name == "files" {
                    self.state_stack.push(State::Files);
                } else {
                    self.state_stack.push(State::SkipTag);
                }
            }
            State::Files => {
                if is_metalink3_ns(ns_uri) && local_name == "file" {
                    self.state_stack.push(State::FileV3);
                    if let Some(name) = find_attr(attrs, "name", METALINK3_NAMESPACE_URI) {
                        if name.is_empty() || detect_dir_traversal(name) {
                            return;
                        }
                        self.ctrl.new_entry_transaction();
                        self.ctrl.set_file_name_of_entry(name);
                    }
                } else {
                    self.state_stack.push(State::SkipTag);
                }
            }
            State::FileV3 => {
                if !is_metalink3_ns(ns_uri) {
                    self.state_stack.push(State::SkipTag);
                } else {
                    match local_name {
                        "size" => self.state_stack.push(State::SizeV3),
                        "version" => self.state_stack.push(State::VersionV3),
                        "language" => self.state_stack.push(State::LanguageV3),
                        "os" => self.state_stack.push(State::OsV3),
                        "verification" => self.state_stack.push(State::Verification),
                        "resources" => {
                            self.state_stack.push(State::Resources);
                            let max_connections =
                                match find_attr(attrs, "maxconnections", METALINK3_NAMESPACE_URI) {
                                    None => -1,
                                    Some(v) => match parse_i32_no_throw(v) {
                                        Some(n) if n > 0 => n,
                                        _ => -1,
                                    },
                                };
                            self.ctrl.set_max_connections_of_entry(max_connections);
                        }
                        _ => self.state_stack.push(State::SkipTag),
                    }
                }
            }
            State::Verification => {
                if !is_metalink3_ns(ns_uri) {
                    self.state_stack.push(State::SkipTag);
                } else {
                    match local_name {
                        "hash" => {
                            self.state_stack.push(State::HashV3);
                            if let Some(hash_type) =
                                find_attr(attrs, "type", METALINK3_NAMESPACE_URI)
                            {
                                self.ctrl.new_checksum_transaction();
                                self.ctrl.set_type_of_checksum(hash_type);
                            }
                        }
                        "pieces" => {
                            self.state_stack.push(State::PiecesV3);
                            let length =
                                match find_attr(attrs, "length", METALINK3_NAMESPACE_URI) {
                                    None => return,
                                    Some(v) => match parse_u32_no_throw(v) {
                                        Some(l) => l as i32,
                                        None => return,
                                    },
                                };
                            let hash_type =
                                match find_attr(attrs, "type", METALINK3_NAMESPACE_URI) {
                                    None => return,
                                    Some(t) => t,
                                };
                            self.ctrl.new_chunk_checksum_transaction();
                            self.ctrl.set_length_of_chunk_checksum(length);
                            self.ctrl.set_type_of_chunk_checksum(hash_type);
                        }
                        "signature" => {
                            self.state_stack.push(State::SignatureV3);
                            if let Some(sig_type) =
                                find_attr(attrs, "type", METALINK3_NAMESPACE_URI)
                            {
                                self.ctrl.new_signature_transaction();
                                self.ctrl.set_type_of_signature(sig_type);
                                if let Some(file) =
                                    find_attr(attrs, "file", METALINK3_NAMESPACE_URI)
                                {
                                    if !detect_dir_traversal(file) {
                                        self.ctrl.set_file_of_signature(file);
                                    }
                                }
                            }
                        }
                        _ => self.state_stack.push(State::SkipTag),
                    }
                }
            }
            State::PiecesV3 => {
                if is_metalink3_ns(ns_uri) && local_name == "hash" {
                    self.state_stack.push(State::PieceHashV3);
                    match find_attr(attrs, "piece", METALINK3_NAMESPACE_URI) {
                        None => {
                            self.ctrl.cancel_chunk_checksum_transaction();
                            self.pending_piece_order = None;
                        }
                        Some(v) => match parse_u32_no_throw(v) {
                            Some(idx) => {
                                self.pending_piece_order = Some(idx);
                            }
                            None => {
                                self.ctrl.cancel_chunk_checksum_transaction();
                                self.pending_piece_order = None;
                            }
                        },
                    }
                } else {
                    self.state_stack.push(State::SkipTag);
                }
            }
            State::Resources => {
                if !is_metalink3_ns(ns_uri) {
                    self.state_stack.push(State::SkipTag);
                } else if local_name == "url" {
                    self.state_stack.push(State::UrlV3);
                    let resource_type =
                        match find_attr(attrs, "type", METALINK3_NAMESPACE_URI) {
                            None => return,
                            Some(t) => t,
                        };
                    let location =
                        find_attr(attrs, "location", METALINK3_NAMESPACE_URI).unwrap_or("");
                    // In Metalink3Spec, highest preference value is 100. We
                    // use Metalink4Spec priority unit system in which 1 is
                    // highest.
                    let priority =
                        match find_attr(attrs, "preference", METALINK3_NAMESPACE_URI) {
                            None => ResourceType::get_lowest_priority(),
                            Some(v) => match parse_i32_no_throw(v) {
                                Some(p) if p >= 0 => 101 - p,
                                _ => ResourceType::get_lowest_priority(),
                            },
                        };
                    let max_connections =
                        match find_attr(attrs, "maxconnections", METALINK3_NAMESPACE_URI) {
                            None => -1,
                            Some(v) => match parse_i32_no_throw(v) {
                                Some(n) if n > 0 => n,
                                _ => -1,
                            },
                        };
                    self.ctrl.new_resource_transaction();
                    self.ctrl.set_type_of_resource(resource_type);
                    self.ctrl.set_location_of_resource(location);
                    self.ctrl.set_priority_of_resource(priority);
                    self.ctrl.set_max_connections_of_resource(max_connections);
                } else {
                    self.state_stack.push(State::SkipTag);
                }
            }
            State::MetalinkV4 => {
                if !is_metalink4_ns(ns_uri) || local_name != "file" {
                    self.state_stack.push(State::SkipTag);
                    return;
                }
                self.state_stack.push(State::FileV4);
                let name = match find_attr(attrs, "name", METALINK4_NAMESPACE_URI) {
                    None => {
                        self.log_error("Missing file@name");
                        return;
                    }
                    Some(name) if name.is_empty() => {
                        self.log_error("Missing file@name");
                        return;
                    }
                    Some(name) => name,
                };
                if detect_dir_traversal(name) {
                    self.log_error("Bad file@name");
                    return;
                }
                self.ctrl.new_entry_transaction();
                self.ctrl.set_file_name_of_entry(name);
            }
            State::FileV4 => {
                if !is_metalink4_ns(ns_uri) {
                    self.state_stack.push(State::SkipTag);
                } else {
                    match local_name {
                        "size" => self.state_stack.push(State::SizeV4),
                        "version" => self.state_stack.push(State::VersionV4),
                        "language" => self.state_stack.push(State::LanguageV4),
                        "os" => self.state_stack.push(State::OsV4),
                        "metaurl" => {
                            self.state_stack.push(State::MetaurlV4);
                            let mut name = String::new();
                            if let Some(n) =
                                find_attr(attrs, "name", METALINK4_NAMESPACE_URI)
                            {
                                name.push_str(n);
                                if name.is_empty() || detect_dir_traversal(&name) {
                                    self.log_error("Bad metaurl@name");
                                    return;
                                }
                            }
                            let priority =
                                match find_attr(attrs, "priority", METALINK4_NAMESPACE_URI) {
                                    None => ResourceType::get_lowest_priority(),
                                    Some(v) => match parse_i32_no_throw(v) {
                                        Some(p) => {
                                            if p < 1 || ResourceType::get_lowest_priority() < p {
                                                self.log_error("metaurl@priority is out of range");
                                                return;
                                            }
                                            p
                                        }
                                        None => {
                                            self.log_error("Bad metaurl@priority");
                                            return;
                                        }
                                    },
                                };
                            let mediatype =
                                match find_attr(attrs, "mediatype", METALINK4_NAMESPACE_URI) {
                                    None => {
                                        self.log_error("Missing metaurl@mediatype");
                                        return;
                                    }
                                    Some(m) if m.is_empty() => {
                                        self.log_error("Missing metaurl@mediatype");
                                        return;
                                    }
                                    Some(m) => m,
                                };
                            self.ctrl.new_metaurl_transaction();
                            self.ctrl.set_priority_of_metaurl(priority);
                            self.ctrl.set_mediatype_of_metaurl(mediatype);
                            self.ctrl.set_name_of_metaurl(&name);
                        }
                        "url" => {
                            self.state_stack.push(State::UrlV4);
                            let location =
                                find_attr(attrs, "location", METALINK4_NAMESPACE_URI).unwrap_or("");
                            let priority =
                                match find_attr(attrs, "priority", METALINK4_NAMESPACE_URI) {
                                    None => ResourceType::get_lowest_priority(),
                                    Some(v) => match parse_i32_no_throw(v) {
                                        Some(p) => {
                                            if p < 1 || ResourceType::get_lowest_priority() < p {
                                                self.log_error("url@priority is out of range");
                                                return;
                                            }
                                            p
                                        }
                                        None => {
                                            self.log_error("Bad url@priority");
                                            return;
                                        }
                                    },
                                };
                            self.ctrl.new_resource_transaction();
                            self.ctrl.set_location_of_resource(location);
                            self.ctrl.set_priority_of_resource(priority);
                        }
                        "hash" => {
                            self.state_stack.push(State::HashV4);
                            let hash_type =
                                match find_attr(attrs, "type", METALINK4_NAMESPACE_URI) {
                                    None => {
                                        self.log_error("Missing hash@type");
                                        return;
                                    }
                                    Some(t) if t.is_empty() => {
                                        self.log_error("Missing hash@type");
                                        return;
                                    }
                                    Some(t) => t,
                                };
                            self.ctrl.new_checksum_transaction();
                            self.ctrl.set_type_of_checksum(hash_type);
                        }
                        "pieces" => {
                            self.state_stack.push(State::PiecesV4);
                            let length =
                                match find_attr(attrs, "length", METALINK4_NAMESPACE_URI) {
                                    None => {
                                        self.log_error("Missing pieces@length");
                                        return;
                                    }
                                    Some(l) if l.is_empty() => {
                                        self.log_error("Missing pieces@length");
                                        return;
                                    }
                                    Some(l) => match parse_u32_no_throw(l) {
                                        Some(len) => len as i32,
                                        None => {
                                            self.log_error("Bad pieces@length");
                                            return;
                                        }
                                    },
                                };
                            let hash_type =
                                match find_attr(attrs, "type", METALINK4_NAMESPACE_URI) {
                                    None => {
                                        self.log_error("Missing pieces@type");
                                        return;
                                    }
                                    Some(t) if t.is_empty() => {
                                        self.log_error("Missing pieces@type");
                                        return;
                                    }
                                    Some(t) => t,
                                };
                            self.ctrl.new_chunk_checksum_transaction_v4();
                            self.ctrl.set_length_of_chunk_checksum_v4(length);
                            self.ctrl.set_type_of_chunk_checksum_v4(hash_type);
                        }
                        "signature" => {
                            self.state_stack.push(State::SignatureV4);
                            let mediatype =
                                match find_attr(attrs, "mediatype", METALINK4_NAMESPACE_URI) {
                                    None => {
                                        self.log_error("Missing signature@mediatype");
                                        return;
                                    }
                                    Some(m) if m.is_empty() => {
                                        self.log_error("Missing signature@mediatype");
                                        return;
                                    }
                                    Some(m) => m,
                                };
                            self.ctrl.new_signature_transaction();
                            self.ctrl.set_type_of_signature(mediatype);
                        }
                        _ => self.state_stack.push(State::SkipTag),
                    }
                }
            }
            State::PiecesV4 => {
                if is_metalink4_ns(ns_uri) && local_name == "hash" {
                    self.state_stack.push(State::PieceHashV4);
                } else {
                    self.state_stack.push(State::SkipTag);
                }
            }
            // All remaining states inherit SkipTagMetalinkParserState in
            // C++, whose beginElement pushes a SkipTag state for nested
            // elements (keeping the state stack balanced).
            _ => self.state_stack.push(State::SkipTag),
        }
    }

    fn end_element(&mut self, _local_name: &str, _ns_uri: &str, characters: &str) {
        match self.top() {
            State::FileV3 => self.ctrl.commit_entry_transaction(),
            State::SizeV3 => {
                // current metalink specification doesn't require size element.
                if let Some(size) = parse_llint_no_throw(characters) {
                    if size >= 0 {
                        self.ctrl.set_file_length_of_entry(size);
                    }
                }
            }
            State::VersionV3 => self.ctrl.set_version_of_entry(characters),
            State::LanguageV3 => self.ctrl.set_language_of_entry(characters),
            State::OsV3 => self.ctrl.set_os_of_entry(characters),
            State::HashV3 => {
                self.ctrl.set_hash_of_checksum(characters);
                self.ctrl.commit_checksum_transaction();
            }
            State::PiecesV3 => self.ctrl.commit_chunk_checksum_transaction(),
            State::PieceHashV3 => {
                if let Some(order) = self.pending_piece_order.take() {
                    self.ctrl.add_hash_of_chunk_checksum(order, characters);
                }
            }
            State::SignatureV3 => {
                self.ctrl.set_body_of_signature(characters);
                self.ctrl.commit_signature_transaction();
            }
            State::UrlV3 => {
                self.ctrl.set_url_of_resource(characters);
                self.ctrl.commit_resource_transaction();
            }
            State::FileV4 => self.ctrl.commit_entry_transaction(),
            State::SizeV4 => {
                if let Some(size) = parse_llint_no_throw(characters) {
                    if size >= 0 {
                        self.ctrl.set_file_length_of_entry(size);
                    } else {
                        self.ctrl.cancel_entry_transaction();
                        self.log_error("Bad size");
                    }
                } else {
                    self.ctrl.cancel_entry_transaction();
                    self.log_error("Bad size");
                }
            }
            State::VersionV4 => self.ctrl.set_version_of_entry(characters),
            State::LanguageV4 => self.ctrl.set_language_of_entry(characters),
            State::OsV4 => self.ctrl.set_os_of_entry(characters),
            State::HashV4 => {
                self.ctrl.set_hash_of_checksum(characters);
                self.ctrl.commit_checksum_transaction();
            }
            State::PiecesV4 => self.ctrl.commit_chunk_checksum_transaction_v4(),
            State::PieceHashV4 => self.ctrl.add_hash_of_chunk_checksum_v4(characters),
            State::SignatureV4 => {
                self.ctrl.set_body_of_signature(characters);
                self.ctrl.commit_signature_transaction();
            }
            State::UrlV4 => {
                self.ctrl.set_url_of_resource(characters);
                self.ctrl.commit_resource_transaction();
            }
            State::MetaurlV4 => {
                self.ctrl.set_url_of_metaurl(characters);
                self.ctrl.commit_metaurl_transaction();
            }
            _ => {}
        }
        self.state_stack.pop();
    }
}

impl Default for MetalinkParserStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_line_endings() {
        assert_eq!(normalize_line_endings(""), "");
        assert_eq!(normalize_line_endings("plain"), "plain");
        assert_eq!(normalize_line_endings("a\r\nb"), "a\nb");
        assert_eq!(normalize_line_endings("a\rb"), "a\nb");
        assert_eq!(normalize_line_endings("\r\n"), "\n");
        assert_eq!(normalize_line_endings("\r"), "\n");
        assert_eq!(normalize_line_endings("a\r\r\nb"), "a\n\nb");
        assert_eq!(normalize_line_endings("line1\r\nline2\r\n"), "line1\nline2\n");
    }
}