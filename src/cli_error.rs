//! Migrated from aria2 src/error_code.h.
//!
//! Application-level error codes (`aria2::error_code::Value` in C++). These
//! are the codes returned by [`crate::option_processing::option_processing`]
//! and used as CLI process exit codes.
//!
//! [`crate::option_processing::option_processing`]: crate::option_processing::option_processing

/// C++ `error_code::UNDEFINED`.
pub const UNDEFINED: i32 = -1;
/// C++ `error_code::FINISHED`.
pub const FINISHED: i32 = 0;
/// C++ `error_code::UNKNOWN_ERROR`.
pub const UNKNOWN_ERROR: i32 = 1;
/// C++ `error_code::TIME_OUT`.
pub const TIME_OUT: i32 = 2;
/// C++ `error_code::RESOURCE_NOT_FOUND`.
pub const RESOURCE_NOT_FOUND: i32 = 3;
/// C++ `error_code::MAX_FILE_NOT_FOUND`.
pub const MAX_FILE_NOT_FOUND: i32 = 4;
/// C++ `error_code::TOO_SLOW_DOWNLOAD_SPEED`.
pub const TOO_SLOW_DOWNLOAD_SPEED: i32 = 5;
/// C++ `error_code::NETWORK_PROBLEM`.
pub const NETWORK_PROBLEM: i32 = 6;
/// C++ `error_code::IN_PROGRESS`.
pub const IN_PROGRESS: i32 = 7;
/// C++ `error_code::CANNOT_RESUME`.
pub const CANNOT_RESUME: i32 = 8;
/// C++ `error_code::NOT_ENOUGH_DISK_SPACE`.
pub const NOT_ENOUGH_DISK_SPACE: i32 = 9;
/// C++ `error_code::PIECE_LENGTH_CHANGED`.
pub const PIECE_LENGTH_CHANGED: i32 = 10;
/// C++ `error_code::DUPLICATE_DOWNLOAD`.
pub const DUPLICATE_DOWNLOAD: i32 = 11;
/// C++ `error_code::DUPLICATE_INFO_HASH`.
pub const DUPLICATE_INFO_HASH: i32 = 12;
/// C++ `error_code::FILE_ALREADY_EXISTS`.
pub const FILE_ALREADY_EXISTS: i32 = 13;
/// C++ `error_code::FILE_RENAMING_FAILED`.
pub const FILE_RENAMING_FAILED: i32 = 14;
/// C++ `error_code::FILE_OPEN_ERROR`.
pub const FILE_OPEN_ERROR: i32 = 15;
/// C++ `error_code::FILE_CREATE_ERROR`.
pub const FILE_CREATE_ERROR: i32 = 16;
/// C++ `error_code::FILE_IO_ERROR`.
pub const FILE_IO_ERROR: i32 = 17;
/// C++ `error_code::DIR_CREATE_ERROR`.
pub const DIR_CREATE_ERROR: i32 = 18;
/// C++ `error_code::NAME_RESOLVE_ERROR`.
pub const NAME_RESOLVE_ERROR: i32 = 19;
/// C++ `error_code::METALINK_PARSE_ERROR`.
pub const METALINK_PARSE_ERROR: i32 = 20;
/// C++ `error_code::FTP_PROTOCOL_ERROR`.
pub const FTP_PROTOCOL_ERROR: i32 = 21;
/// C++ `error_code::HTTP_PROTOCOL_ERROR`.
pub const HTTP_PROTOCOL_ERROR: i32 = 22;
/// C++ `error_code::HTTP_TOO_MANY_REDIRECTS`.
pub const HTTP_TOO_MANY_REDIRECTS: i32 = 23;
/// C++ `error_code::HTTP_AUTH_FAILED`.
pub const HTTP_AUTH_FAILED: i32 = 24;
/// C++ `error_code::BENCODE_PARSE_ERROR`.
pub const BENCODE_PARSE_ERROR: i32 = 25;
/// C++ `error_code::BITTORRENT_PARSE_ERROR`.
pub const BITTORRENT_PARSE_ERROR: i32 = 26;
/// C++ `error_code::MAGNET_PARSE_ERROR`.
pub const MAGNET_PARSE_ERROR: i32 = 27;
/// C++ `error_code::OPTION_ERROR`.
pub const OPTION_ERROR: i32 = 28;
/// C++ `error_code::HTTP_SERVICE_UNAVAILABLE`.
pub const HTTP_SERVICE_UNAVAILABLE: i32 = 29;
/// C++ `error_code::JSON_PARSE_ERROR`.
pub const JSON_PARSE_ERROR: i32 = 30;
/// C++ `error_code::REMOVED`.
pub const REMOVED: i32 = 31;
/// C++ `error_code::CHECKSUM_ERROR`.
pub const CHECKSUM_ERROR: i32 = 32;

#[cfg(test)]
mod tests {
    use super::*;

    /// Spot-checks the values against aria2 src/error_code.h.
    #[test]
    fn test_error_code_values() {
        assert_eq!(UNDEFINED, -1);
        assert_eq!(FINISHED, 0);
        assert_eq!(UNKNOWN_ERROR, 1);
        assert_eq!(TIME_OUT, 2);
        assert_eq!(OPTION_ERROR, 28);
        assert_eq!(HTTP_SERVICE_UNAVAILABLE, 29);
        assert_eq!(JSON_PARSE_ERROR, 30);
        assert_eq!(REMOVED, 31);
        assert_eq!(CHECKSUM_ERROR, 32);
    }
}