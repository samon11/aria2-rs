//! IOFile implementation using standard file I/O.
//!
//! Migrated from aria2 `BufferedFile.h` / `BufferedFile.cc`.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};

use crate::io_file::IOFile;

/// A file wrapper providing buffered read/write and line-reading helpers.
pub struct BufferedFile {
    file: Option<File>,
    supports_color: bool,
    eof_seen: bool,
}

impl BufferedFile {
    /// Opens the file at `filename` using `mode` (`"rb"`, `"wb"` or `"ab"`).
    /// If the file cannot be opened, the returned instance is not open.
    pub fn new(filename: &str, mode: &str) -> Self {
        let mut opts = OpenOptions::new();
        match mode {
            "rb" | "r" => { opts.read(true); }
            "wb" | "w" => { opts.write(true).create(true).truncate(true); }
            "ab" | "a" => { opts.append(true).create(true); }
            "rb+" | "r+" => { opts.read(true).write(true); }
            _ => { opts.read(true); }
        }
        let file = opts.open(filename).ok();
        BufferedFile {
            file,
            supports_color: false,
            eof_seen: false,
        }
    }

    /// Returns whether the file supports ANSI color escape codes.
    pub fn supports_color(&self) -> bool {
        self.supports_color
    }
}

impl IOFile for BufferedFile {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        let mut total = 0;
        if let Some(f) = self.file.as_mut() {
            while total < buf.len() {
                match f.read(&mut buf[total..]) {
                    Ok(0) => {
                        self.eof_seen = true;
                        break;
                    }
                    Ok(n) => total += n,
                    Err(_) => break,
                }
            }
        }
        total
    }

    fn write(&mut self, buf: &[u8]) -> usize {
        if let Some(f) = self.file.as_mut() {
            match f.write_all(buf) {
                Ok(()) => buf.len(),
                Err(_) => 0,
            }
        } else {
            0
        }
    }

    fn gets(&mut self, size: usize) -> Option<Vec<u8>> {
        if size == 0 || self.file.is_none() {
            return None;
        }
        let max = size - 1;
        let mut buf: Vec<u8> = Vec::new();
        let mut eof = false;
        {
            let f = self.file.as_mut().unwrap();
            loop {
                let mut b = [0u8; 1];
                match f.read(&mut b) {
                    Ok(0) => {
                        eof = true;
                        break;
                    }
                    Ok(_) => {
                        buf.push(b[0]);
                        if b[0] == b'\n' || buf.len() >= max {
                            break;
                        }
                    }
                    Err(_) => return None,
                }
            }
        }
        if eof {
            self.eof_seen = true;
        }
        if buf.is_empty() {
            None
        } else {
            Some(buf)
        }
    }

    fn getsn(&mut self, size: usize) -> Option<Vec<u8>> {
        let mut line = self.gets(size)?;
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        Some(line)
    }

    fn flush(&mut self) -> i32 {
        if let Some(f) = self.file.as_mut() {
            match f.flush() {
                Ok(()) => 0,
                Err(_) => 1,
            }
        } else {
            0
        }
    }

    fn close(&mut self) -> i32 {
        if let Some(f) = self.file.take() {
            match f.sync_all() {
                Ok(()) => 0,
                Err(_) => 1,
            }
        } else {
            0
        }
    }

    fn eof(&self) -> bool {
        !self.is_open() || self.eof_seen
    }

    fn is_valid(&self) -> bool {
        self.is_open()
    }

    fn is_open(&self) -> bool {
        self.file.is_some()
    }
}
