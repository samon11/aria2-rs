// Migrated from aria2 UriListParser.h/UriListParser.cc.
//
// Parses a URI list file (typically .txt, also used for .metalink/.metalink2
// input lists): each non-empty, non-comment line holds one or more
// tab-separated URIs; lines indented with a space or tab that follow a URI
// line are per-URI options (`key=value`), comment lines (`#...`) are
// skipped.
//
// The C++ original reads through IOFile::getLine (GZipFile when built with
// zlib support). Since no gzip crate is available here, the file is read
// eagerly and split with the same line semantics: a line ends at '\n' (the
// newline is not part of the line).

use crate::option::Options;

/// Character set used by C++ `util::stripIter` / DEFAULT_STRIP_CHARSET.
const STRIP_CHARSET: &[u8] = b"\r\n\t ";

fn strip(input: &str) -> &str {
    let bytes = input.as_bytes();
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && STRIP_CHARSET.contains(&bytes[start]) {
        start += 1;
    }
    while end > start && STRIP_CHARSET.contains(&bytes[end - 1]) {
        end -= 1;
    }
    &input[start..end]
}

/// Line reader mimicking C++ `IOFile::getLine` on top of an in-memory copy
/// of the file contents.
struct LineReader {
    content: Vec<u8>,
    pos: usize,
    eof: bool,
}

impl LineReader {
    fn new(content: Vec<u8>) -> Self {
        LineReader {
            content,
            pos: 0,
            eof: false,
        }
    }

    /// Returns the next line without its trailing '\n', or an empty string
    /// at end of input. Sets `eof` once the end of the input has been
    /// reached, mirroring the C++ `feof()` behavior.
    fn get_line(&mut self) -> String {
        if self.eof {
            return String::new();
        }
        if self.pos >= self.content.len() {
            self.eof = true;
            return String::new();
        }
        match self.content[self.pos..].iter().position(|&b| b == b'\n') {
            Some(j) => {
                let line = String::from_utf8_lossy(
                    &self.content[self.pos..self.pos + j],
                )
                .into_owned();
                self.pos += j + 1;
                line
            }
            None => {
                let line =
                    String::from_utf8_lossy(&self.content[self.pos..]).into_owned();
                self.pos = self.content.len();
                self.eof = true;
                line
            }
        }
    }

    fn eof(&self) -> bool {
        self.eof
    }
}

/// Parses option lines (`key=value`, whitespace stripped around key and
/// value) into `op`. Mirrors the effective behavior of
/// `OptionParser::parse(Option&, istream)` for string-valued options;
/// lines that are empty, comments, or lack a non-empty key are ignored.
fn parse_options(op: &mut Options, input: &str) {
    for line in input.split('\n') {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(pos) = line.find('=') {
            let key = strip(&line[..pos]);
            let value = strip(&line[pos + 1..]);
            if !key.is_empty() {
                op.put(key, value);
            }
        }
    }
}

/// Parser for URI list files. Mirrors the C++ `aria2::UriListParser`.
pub struct UriListParser {
    path: String,
    reader: Option<LineReader>,
    line: String,
}

impl UriListParser {
    /// Opens the URI list file at `path`. If the file cannot be read, the
    /// parser behaves as if the list were empty (`has_next` returns false).
    pub fn new(path: &str) -> Self {
        let reader = std::fs::read(path)
            .ok()
            .map(LineReader::new);
        Self {
            path: path.to_string(),
            reader,
            line: String::new(),
        }
    }

    /// Creates a parser over in-memory content, primarily for tests.
    pub fn from_content(content: Vec<u8>) -> Self {
        Self {
            path: String::new(),
            reader: Some(LineReader::new(content)),
            line: String::new(),
        }
    }

    pub fn get_path(&self) -> &str {
        &self.path
    }

    /// Returns true if there is another entry in the list. Mirrors C++
    /// `hasNext`: the file is closed once exhausted.
    pub fn has_next(&mut self) -> bool {
        let rv = match &self.reader {
            None => false,
            Some(reader) => !self.line.is_empty() || !reader.eof(),
        };
        if !rv {
            // C++ closes the file here; dropping the reader has the same
            // observable effect.
            self.reader = None;
        }
        rv
    }

    /// Parses the next entry: splits the current URI line on tabs into
    /// `uris` and reads the indented option lines that follow into `op`.
    /// Mirrors C++ `parseNext`.
    pub fn parse_next(&mut self, uris: &mut Vec<String>, op: &mut Options) {
        let Some(reader) = self.reader.as_mut() else {
            return;
        };
        loop {
            if !self.line.is_empty() && !self.line.starts_with('#') {
                // Split the URI line on tabs; strip whitespace (including a
                // stray '\r') from each token and drop empty tokens.
                for token in self.line.split('\t') {
                    let token = strip(token);
                    if !token.is_empty() {
                        uris.push(token.to_string());
                    }
                }
                // Read per-URI option lines. Note that C++ reassigns line_
                // on every iteration, so after an EOF break line_ is empty.
                let mut ss = String::new();
                loop {
                    self.line = reader.get_line();
                    if self.line.is_empty() {
                        if reader.eof() {
                            break;
                        }
                        continue;
                    }
                    let first = self.line.as_bytes()[0];
                    if first == b' ' || first == b'\t' {
                        ss.push_str(&self.line);
                        ss.push('\n');
                    } else if first == b'#' {
                        continue;
                    } else {
                        // Not an option line: keep it for the next parse_next.
                        break;
                    }
                }
                parse_options(op, &ss);
                return;
            }
            self.line = reader.get_line();
            if self.line.is_empty() {
                if reader.eof() {
                    return;
                }
                // Not EOF and not an error state: keep reading.
            }
        }
    }
}

impl Default for UriListParser {
    fn default() -> Self {
        UriListParser {
            path: String::new(),
            reader: None,
            line: String::new(),
        }
    }
}