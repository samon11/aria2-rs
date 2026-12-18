//! Ported from aria2 src/version_usage.cc and src/OptionHandler.cc.
//!
//! Provides CLI help and version display functionality matching the C++
//! implementation. Includes showVersion, showUsage, and OptionHandler write
//! functions.

use std::io::Write;

use crate::feature_config::feature_summary;
use crate::help_tags::{id_help_tag, str_help_tag, STR_TAG_ALL, TAG_BASIC};
use crate::message_digest::MessageDigest;
use crate::option_parser::OptionParser;
use crate::option_handler::OptionHandler;

// Constants from OptionHandler.cc
const DEFAULT_MSG: &str = "                              Default: ";
const TAGS_MSG: &str = "                              Tags: ";
const POSSIBLE_MSG: &str = "                              Possible Values: ";

// Build-time configuration constants. The package name follows the Rust
// package, while PACKAGE_VERSION tracks the C++ aria2 release being migrated.
const PACKAGE: &str = env!("CARGO_PKG_NAME");
const PACKAGE_VERSION: &str = "1.37.0";
const PACKAGE_BUGREPORT: &str = "https://github.com/aria2/aria2/issues";
const PACKAGE_URL: &str = "https://aria2.github.io/";

/// Writes version information to the output stream.
///
/// Mirrors C++ `showVersion()` from version_usage.cc.
///
/// # Arguments
///
/// * `out` - The output stream to write version information to
pub fn show_version(out: &mut impl Write) {
    let features = feature_summary();
    let hash_types = MessageDigest::get_supported_hash_type_string();
    
    let _ = writeln!(out, "{} version {}", PACKAGE, PACKAGE_VERSION);
    let _ = writeln!(out, "Copyright (C) 2006, 2019 Tatsuhiro Tsujikawa");
    let _ = writeln!(out);
    let _ = writeln!(out, "This program is free software; you can redistribute it and/or modify");
    let _ = writeln!(out, "it under the terms of the GNU General Public License as published by");
    let _ = writeln!(out, "the Free Software Foundation; either version 2 of the License, or");
    let _ = writeln!(out, "(at your option) any later version.");
    let _ = writeln!(out);
    let _ = writeln!(out, "This program is distributed in the hope that it will be useful,");
    let _ = writeln!(out, "but WITHOUT ANY WARRANTY; without even the implied warranty of");
    let _ = writeln!(out, "MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the");
    let _ = writeln!(out, "GNU General Public License for more details.");
    let _ = writeln!(out);
    let _ = writeln!(out, "** Configuration **");
    let _ = writeln!(out, "Enabled Features: {}", features);
    let _ = writeln!(out, "Hash Algorithms: {}", hash_types);
    let _ = writeln!(out, "Libraries: (not available in Rust port)");
    let _ = writeln!(out, "Compiler: Rust (see rustc --version)");
    let _ = writeln!(out, "System: (not available in Rust port)");
    let _ = writeln!(out);
    let _ = writeln!(out, "Report bugs to {}", PACKAGE_BUGREPORT);
    let _ = writeln!(out, "Visit {}", PACKAGE_URL);
}

/// Writes help and usage information based on the keyword provided.
///
/// Mirrors C++ `showUsage()` from version_usage.cc.
///
/// # Arguments
///
/// * `keyword` - The help keyword/tag/substring to search for:
///   - Empty string: shows very short usage
///   - Starts with '#': treats as a tag (e.g., "#http", "#all")
///   - Otherwise: searches for substring in option names
/// * `parser` - The OptionParser containing registered handlers
/// * `out` - The output stream to write usage information to
pub fn show_usage(keyword: &str, parser: &OptionParser, out: &mut impl Write) {
    let _ = write!(out, "Usage: aria2c [OPTIONS] [URI | MAGNET | TORRENT_FILE | METALINK_FILE]...");
    let _ = writeln!(out);
    
    if keyword.is_empty() {
        // Very short version of usage
        let _ = write!(out, "See 'aria2c -h'.");
        let _ = writeln!(out);
        return;
    }
    
    if keyword.starts_with('#') {
        // Tag-based lookup
        let handlers = if keyword == STR_TAG_ALL {
            parser.find_all()
        } else {
            let tag_id = id_help_tag(keyword);
            parser.find_by_tag(tag_id)
        };
        
        if keyword == STR_TAG_ALL {
            let _ = write!(out, "Printing all options.");
        } else {
            let _ = write!(out, "Printing options tagged with '{}'.", keyword);
            let _ = writeln!(out);
            let _ = write!(out, "See 'aria2c -h#help' to know all available tags.");
        }
        let _ = writeln!(out);
        let _ = write!(out, "Options:");
        let _ = writeln!(out);
        
        for handler in &handlers {
            write_option_handler(*handler, out);
            let _ = writeln!(out);
        }
    } else {
        // Substring search
        let handlers = parser.find_by_name_substring(keyword);
        
        if !handlers.is_empty() {
            let _ = write!(out, "Printing options whose name includes '{}'.", keyword);
            let _ = writeln!(out);
            let _ = write!(out, "Options:");
            let _ = writeln!(out);
            
            for handler in &handlers {
                write_option_handler(*handler, out);
                let _ = writeln!(out);
            }
        } else {
            // No matches found
            let _ = write!(out, "No option matching with '{}'.", keyword);
            let _ = writeln!(out);
            
            // Show the help option itself
            if let Some(help_handler) = parser.find("help") {
                write_option_handler(help_handler, out);
            }
        }
    }
    
    // Additional info for #basic tag
    if keyword == str_help_tag(TAG_BASIC) {
        let _ = write!(out, "URI, MAGNET, TORRENT_FILE, METALINK_FILE:");
        let _ = writeln!(out);
        let _ = write!(out, " You can specify multiple HTTP(S)/FTP URIs. Unless you specify -Z option, all\n URIs must point to the same file or downloading will fail.");
        let _ = writeln!(out);
        let _ = write!(out, " You can also specify arbitrary number of BitTorrent Magnet URIs, torrent/\n metalink files stored in a local drive. Please note that they are always\n treated as a separate download.");
        let _ = writeln!(out);
        let _ = writeln!(out);
        let _ = write!(out, " You can specify both torrent file with -T option and URIs. By doing this,\n download a file from both torrent swarm and HTTP/FTP server at the same time,\n while the data from HTTP/FTP are uploaded to the torrent swarm. For single file\n torrents, URI can be a complete URI pointing to the resource or if URI ends\n with '/', 'name' in torrent file is added. For multi-file torrents, 'name' and\n 'path' in torrent are added to form a URI for each file.");
        let _ = writeln!(out);
        let _ = writeln!(out);
        let _ = write!(out, " Make sure that URI is quoted with single(\') or double(\") quotation if it\n contains \"&\" or any characters that have special meaning in shell.");
        let _ = writeln!(out);
        let _ = writeln!(out);
        let _ = write!(out, "About the number of connections\n Since 1.10.0 release, aria2 uses 1 connection per host by default and has 20MiB\n segment size restriction. So whatever value you specify using -s option, it\n uses 1 connection per host. To make it behave like 1.9.x, use\n --max-connection-per-server=4 --min-split-size=1M.\n");
        let _ = writeln!(out);
    }
    
    let _ = write!(out, "Refer to man page for more information.");
    let _ = writeln!(out);
}

/// Writes formatted option handler information to the output stream.
///
/// Mirrors C++ `write()` function from OptionHandler.cc.
///
/// # Arguments
///
/// * `handler` - The OptionHandler to write information for
/// * `out` - The output stream to write option information to
pub fn write_option_handler(handler: &dyn OptionHandler, out: &mut impl Write) {
    // Write description
    let _ = writeln!(out, "{}", handler.get_description());
    let _ = writeln!(out);
    
    // Write possible values if present
    let possible_values = handler.create_possible_values_string();
    if !possible_values.is_empty() {
        let _ = writeln!(out, "{}{}", POSSIBLE_MSG, possible_values);
    }
    
    // Write default value if present
    let default_value = handler.get_default_value();
    if !default_value.is_empty() {
        let _ = writeln!(out, "{}{}", DEFAULT_MSG, default_value);
    }
    
    // Write tags
    let tags = handler.to_tag_string();
    let _ = writeln!(out, "{}{}", TAGS_MSG, tags);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::option_handler::{AbstractOptionHandler, ArgType};
    use crate::help_tags::{TAG_HTTP, TAG_BASIC};

    /// Test handler wrapper to provide a concrete implementation
    struct TestHandler {
        base: AbstractOptionHandler,
    }

    impl TestHandler {
        fn new(name: &str, description: &str, default_value: &str) -> Self {
            Self {
                base: AbstractOptionHandler::new(
                    name,
                    description,
                    default_value,
                    ArgType::ReqArg,
                    '\0',
                ),
            }
        }

        fn with_tag(mut self, tag: u32) -> Self {
            self.base.add_tag(tag);
            self
        }
    }

    impl OptionHandler for TestHandler {
        fn parse(&self, _option: &mut crate::option::Options, _arg: &str) -> Result<(), crate::exception::Exception> {
            Ok(())
        }

        fn create_possible_values_string(&self) -> String {
            String::new()
        }

        fn base(&self) -> &AbstractOptionHandler {
            &self.base
        }

        fn base_mut(&mut self) -> &mut AbstractOptionHandler {
            &mut self.base
        }
    }

    #[test]
    fn test_show_version() {
        let mut output = Vec::new();
        show_version(&mut output);
        let output_str = String::from_utf8(output).unwrap();
        
        // Check that key elements are present
        assert!(output_str.contains("version"));
        assert!(output_str.contains("Copyright"));
        assert!(output_str.contains("GNU General Public License"));
        assert!(output_str.contains("** Configuration **"));
    }

    #[test]
    fn test_show_usage_empty_keyword() {
        let parser = OptionParser::new();
        let mut output = Vec::new();
        
        show_usage("", &parser, &mut output);
        let output_str = String::from_utf8(output).unwrap();
        
        assert!(output_str.contains("Usage: aria2c"));
        assert!(output_str.contains("See 'aria2c -h'."));
    }

    #[test]
    fn test_show_usage_with_handlers() {
        let mut parser = OptionParser::new();
        
        // Create and register a test handler
        let handler = TestHandler::new("test-option", "Test option description", "default");
        parser.add_option_handler(Box::new(handler));
        
        let mut output = Vec::new();
        show_usage("test", &parser, &mut output);
        let output_str = String::from_utf8(output).unwrap();
        
        // Should find the option by substring
        assert!(output_str.contains("Printing options whose name includes 'test'"));
        assert!(output_str.contains("Test option description"));
    }

    #[test]
    fn test_show_usage_tag_lookup() {
        let mut parser = OptionParser::new();
        
        // OptionParser indexes handlers by known preference name, so the test
        // handlers must use real preference names rather than arbitrary labels.
        let handler1 = TestHandler::new("http-proxy", "HTTP option", "")
            .with_tag(TAG_HTTP);
        let handler2 = TestHandler::new("dir", "Basic option", "")
            .with_tag(TAG_BASIC);
        
        parser.add_option_handler(Box::new(handler1));
        parser.add_option_handler(Box::new(handler2));
        
        let mut output = Vec::new();
        show_usage("#http", &parser, &mut output);
        let output_str = String::from_utf8(output).unwrap();
        
        // Should find HTTP-tagged option
        assert!(output_str.contains("Printing options tagged with '#http'"));
        assert!(output_str.contains("HTTP option"));
        // Should not include basic-tagged option
        assert!(!output_str.contains("Basic option"));
    }

    #[test]
    fn test_show_usage_all_tag() {
        let mut parser = OptionParser::new();
        
        let handler1 = TestHandler::new("dir", "First option", "");
        let handler2 = TestHandler::new("http-proxy", "Second option", "");
        
        parser.add_option_handler(Box::new(handler1));
        parser.add_option_handler(Box::new(handler2));
        
        let mut output = Vec::new();
        show_usage("#all", &parser, &mut output);
        let output_str = String::from_utf8(output).unwrap();
        
        // Should show all options
        assert!(output_str.contains("Printing all options."));
        assert!(output_str.contains("First option"));
        assert!(output_str.contains("Second option"));
    }

    #[test]
    fn test_show_usage_no_match() {
        let mut parser = OptionParser::new();
        
        let handler = TestHandler::new("specific", "Specific option", "");
        parser.add_option_handler(Box::new(handler));
        
        let mut output = Vec::new();
        show_usage("nonexistent", &parser, &mut output);
        let output_str = String::from_utf8(output).unwrap();
        
        // Should report no match
        assert!(output_str.contains("No option matching with 'nonexistent'"));
    }

    #[test]
    fn test_write_option_handler() {
        let handler = TestHandler::new(
            "test",
            "Test description",
            "default_value",
        );
        
        let mut output = Vec::new();
        write_option_handler(&handler, &mut output);
        let output_str = String::from_utf8(output).unwrap();
        
        assert!(output_str.contains("Test description"));
        assert!(output_str.contains("Default: default_value"));
        assert!(output_str.contains("Tags: "));
    }

    #[test]
    fn test_write_option_handler_no_default() {
        let handler = TestHandler::new("test", "Description", "");
        
        let mut output = Vec::new();
        write_option_handler(&handler, &mut output);
        let output_str = String::from_utf8(output).unwrap();
        
        assert!(output_str.contains("Description"));
        // Should not contain Default when default is empty
        assert!(!output_str.contains("Default:"));
    }

    #[test]
    fn test_basic_tag_additional_info() {
        let mut parser = OptionParser::new();
        
        let handler = TestHandler::new("basic-opt", "Basic", "")
            .with_tag(TAG_BASIC);
        parser.add_option_handler(Box::new(handler));
        
        let mut output = Vec::new();
        show_usage("#basic", &parser, &mut output);
        let output_str = String::from_utf8(output).unwrap();
        
        // Should include the additional URI/MAGNET info
        assert!(output_str.contains("URI, MAGNET, TORRENT_FILE, METALINK_FILE"));
        assert!(output_str.contains("About the number of connections"));
    }
}