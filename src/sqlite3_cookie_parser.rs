//! SQLite cookie parser API surface.
//!
//! The upstream implementation links against SQLite. This crate intentionally
//! has no SQLite dependency, so opening a valid database reports a
//! configuration error instead of reading it. File-open and corrupt-file
//! diagnostics remain available.

use crate::cookie::Cookie;
use std::fs::File;
use std::io::Read;
use std::path::Path;

#[derive(Debug)]
pub struct Sqlite3CookieParser {
    filename: String,
    opened: bool,
}

impl Sqlite3CookieParser {
    pub fn new(filename: &str) -> Self {
        let opened = Path::new(filename).is_file();
        Self {
            filename: filename.to_string(),
            opened,
        }
    }

    pub fn get_filename(&self) -> &str {
        &self.filename
    }

    pub fn parse(&self) -> Result<Vec<Cookie>, String> {
        if !self.opened {
            return Err("SQLite3 database is not opened.".to_string());
        }
        let mut header = [0; 16];
        let mut file = File::open(&self.filename)
            .map_err(|e| format!("Failed to read SQLite3 database: {}", e))?;
        file.read_exact(&mut header)
            .map_err(|e| format!("Failed to read SQLite3 database: {}", e))?;
        if header != *b"SQLite format 3\0" {
            return Err(
                "Failed to read SQLite3 database: file is not a SQLite3 database".to_string()
            );
        }
        Err(
            "Failed to read SQLite3 database: SQLite3 support is disabled by configuration."
                .to_string(),
        )
    }
}

#[derive(Debug)]
pub struct Sqlite3MozCookieParser {
    inner: Sqlite3CookieParser,
}

impl Sqlite3MozCookieParser {
    pub fn new(filename: &str) -> Self {
        Self {
            inner: Sqlite3CookieParser::new(filename),
        }
    }

    pub fn parse(&self) -> Result<Vec<Cookie>, String> {
        self.inner.parse()
    }
}

#[derive(Debug)]
pub struct Sqlite3ChromiumCookieParser {
    inner: Sqlite3CookieParser,
}

impl Sqlite3ChromiumCookieParser {
    pub fn new(filename: &str) -> Self {
        Self {
            inner: Sqlite3CookieParser::new(filename),
        }
    }

    pub fn parse(&self) -> Result<Vec<Cookie>, String> {
        self.inner.parse()
    }
}
