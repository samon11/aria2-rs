//! Migrated from aria2 src/help_tags.h / src/help_tags.cc.
//!
//! Help tags classify options for documentation/help output. Each tag has a
//! numeric ID; handlers store the bitwise OR of `(1 << tag)` for all tags
//! added to them (see `AbstractOptionHandler` in `option_handler.rs`).

/// Mirrors the C++ `aria2::HelpTag` enum.
pub const TAG_BASIC: u32 = 0;
pub const TAG_ADVANCED: u32 = 1;
pub const TAG_HTTP: u32 = 2;
pub const TAG_HTTPS: u32 = 3;
pub const TAG_FTP: u32 = 4;
pub const TAG_METALINK: u32 = 5;
pub const TAG_BITTORRENT: u32 = 6;
pub const TAG_COOKIE: u32 = 7;
pub const TAG_HOOK: u32 = 8;
pub const TAG_FILE: u32 = 9;
pub const TAG_RPC: u32 = 10;
pub const TAG_CHECKSUM: u32 = 11;
pub const TAG_EXPERIMENTAL: u32 = 12;
pub const TAG_DEPRECATED: u32 = 13;
pub const TAG_HELP: u32 = 14;
pub const MAX_HELP_TAG: u32 = 15;

pub const STR_TAG_ALL: &str = "#all";

static HELP_TAG_NAMES: [&str; 15] = [
    "#basic",
    "#advanced",
    "#http",
    "#https",
    "#ftp",
    "#metalink",
    "#bittorrent",
    "#cookie",
    "#hook",
    "#file",
    "#rpc",
    "#checksum",
    "#experimental",
    "#deprecated",
    "#help",
];

/// Returns the tag name of the given tag ID. Mirrors C++ `strHelpTag`.
pub fn str_help_tag(tag: u32) -> &'static str {
    if tag >= MAX_HELP_TAG {
        "UNKNOWN"
    } else {
        HELP_TAG_NAMES[tag as usize]
    }
}

/// Returns the corresponding enum value of the given tag name. If there is
/// no such tag, returns `MAX_HELP_TAG`. Mirrors C++ `idHelpTag`.
pub fn id_help_tag(tag_name: &str) -> u32 {
    for (id, name) in HELP_TAG_NAMES.iter().enumerate() {
        if *name == tag_name {
            return id as u32;
        }
    }
    MAX_HELP_TAG
}
