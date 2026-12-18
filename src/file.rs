//! File and directory abstraction.
//!
//! Migrated from aria2 `File.h` / `File.cc`. Represents a file or directory
//! identified by a path and provides existence/type checks, removal, recursive
//! directory creation, size queries, path manipulation and timestamp access.

use std::fs::FileTimes;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Represents a file and directory.
#[derive(Debug, Clone)]
pub struct File {
    name: String,
}

impl File {
    /// Creates a new `File` denoted by `name`.
    pub fn new(name: &str) -> Self {
        File {
            name: name.to_string(),
        }
    }

    /// Returns the path of this file.
    pub fn get_path(&self) -> &str {
        &self.name
    }

    /// Tests whether the file or directory denoted by name exists.
    pub fn exists(&self) -> bool {
        std::fs::metadata(&self.name).is_ok()
    }

    /// Tests whether the file denoted by name is a regular file.
    pub fn is_file(&self) -> bool {
        std::fs::metadata(&self.name)
            .map(|m| m.is_file())
            .unwrap_or(false)
    }

    /// Tests whether the file denoted by name is a directory.
    pub fn is_dir(&self) -> bool {
        std::fs::metadata(&self.name)
            .map(|m| m.is_dir())
            .unwrap_or(false)
    }

    /// Deletes the file or directory denoted by name.
    /// If name denotes a directory, it must be empty in order to be deleted.
    pub fn remove(&self) -> bool {
        if self.is_file() {
            std::fs::remove_file(&self.name).is_ok()
        } else if self.is_dir() {
            std::fs::remove_dir(&self.name).is_ok()
        } else {
            false
        }
    }

    /// Creates the directory denoted by name, including any missing parent
    /// directories. Returns `true` if the directory was created successfully.
    /// If the directory already exists, returns `false`.
    pub fn mkdirs(&self) -> bool {
        if self.is_dir() {
            return false;
        }
        std::fs::create_dir_all(&self.name).is_ok()
    }

    /// Returns the size of the file in bytes, or 0 if the size cannot be
    /// determined.
    pub fn size(&self) -> i64 {
        std::fs::metadata(&self.name)
            .map(|m| m.len() as i64)
            .unwrap_or(0)
    }

    /// Returns the last component of the path.
    pub fn get_basename(&self) -> String {
        let seps = Self::get_path_separators();
        match self.name.rfind(|c| seps.contains(c)) {
            None => self.name.clone(),
            Some(i) => self.name[i + 1..].to_string(),
        }
    }

    /// Returns the path without the last component.
    pub fn get_dirname(&self) -> String {
        let seps = Self::get_path_separators();
        match self.name.rfind(|c| seps.contains(c)) {
            None => {
                if self.name.is_empty() {
                    String::new()
                } else {
                    ".".to_string()
                }
            }
            Some(0) => "/".to_string(),
            Some(i) => self.name[..i].to_string(),
        }
    }

    /// Renames this file to `dest`. On success the internal path is updated to
    /// `dest`. If the destination already exists it is replaced.
    pub fn rename_to(&mut self, dest: &str) -> bool {
        if std::fs::rename(&self.name, dest).is_ok() {
            self.name = dest.to_string();
            true
        } else {
            false
        }
    }

    /// Sets the access and modification times of the file, measured in seconds
    /// since the Unix epoch. Returns `true` on success.
    pub fn utime(&self, actime: i64, modtime: i64) -> bool {
        let times = FileTimes::new()
            .set_accessed(epoch_to_system_time(actime))
            .set_modified(epoch_to_system_time(modtime));
        match std::fs::OpenOptions::new().write(true).open(&self.name) {
            Ok(f) => f.set_times(times).is_ok(),
            Err(_) => false,
        }
    }

    /// Returns the modification time of the file in seconds since the Unix
    /// epoch, or 0 if it cannot be determined.
    pub fn get_modified_time(&self) -> i64 {
        std::fs::metadata(&self.name)
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    /// Returns the current working directory, or `"."` if it cannot be
    /// retrieved.
    pub fn get_current_dir() -> String {
        match std::env::current_dir() {
            Ok(p) => {
                let s = p.to_string_lossy().into_owned();
                if s.len() > 2048 {
                    ".".to_string()
                } else {
                    s
                }
            }
            Err(_) => ".".to_string(),
        }
    }

    /// Returns the possible path separators for the underlying platform.
    pub fn get_path_separators() -> &'static str {
        if cfg!(windows) {
            "/\\"
        } else {
            "/"
        }
    }
}

/// Converts a Unix-epoch second count into a `SystemTime`.
fn epoch_to_system_time(secs: i64) -> SystemTime {
    if secs >= 0 {
        UNIX_EPOCH + Duration::from_secs(secs as u64)
    } else {
        UNIX_EPOCH - Duration::from_secs((-secs) as u64)
    }
}

/// Returns `true` if `path` denotes an existing directory.
pub fn is_dir(path: &str) -> bool {
    Path::new(path).is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basename_dirname() {
        assert_eq!(File::new("/usr/lib").get_basename(), "lib");
        assert_eq!(File::new("/usr/lib").get_dirname(), "/usr");
        assert_eq!(File::new("/usr/").get_dirname(), "/usr");
        assert_eq!(File::new("usr").get_dirname(), ".");
        assert_eq!(File::new("/").get_dirname(), "/");
        assert_eq!(File::new(".").get_dirname(), ".");
        assert_eq!(File::new("..").get_dirname(), ".");
        assert_eq!(File::new("").get_dirname(), "");
        assert_eq!(File::new("").get_basename(), "");
    }
}
