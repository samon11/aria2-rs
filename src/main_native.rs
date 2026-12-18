//! aria2-rs command-line interface.
//!
//! Native implementation using the native download engine.

use std::path::PathBuf;
use std::process;

use aria2_rs::native_engine::{EngineLoop, NativeHttpDownloadCommand, Command};
use aria2_rs::option::Options;
use aria2_rs::option_processing::option_processing_with_parser;
use aria2_rs::usage_text::print_usage;
use aria2_rs::version_usage::show_version;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    
    // Handle --version and --help early
    if args.len() > 1 {
        match args[1].as_str() {
            "--version" | "-v" => {
                show_version();
                process::exit(0);
            }
            "--help" | "-h" => {
                print_usage();
                process::exit(0);
            }
            _ => {}
        }
    }

    // Parse options using the migrated option processing pipeline
    let (option, uris) = match option_processing_with_parser(&args[1..]) {
        Ok(result) => result,
        Err(err) => {
            eprintln!("{}", err);
            process::exit(1);
        }
    };

    if uris.is_empty() {
        eprintln!("Specify at least one URL.");
        print_usage();
        process::exit(1);
    }

    // Determine output directory
    let output_dir = option.get_str("dir");
    let output_dir = if output_dir.is_empty() {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    } else {
        PathBuf::from(output_dir)
    };

    // Create native engine loop
    let mut engine = EngineLoop::new();

    // Download each URI
    let mut exit_code = 0;
    for uri in uris {
        // Determine output filename
        let output_path = if let Some(out) = option.get_str("out").as_ref().filter(|s| !s.is_empty()) {
            output_dir.join(out)
        } else {
            // Extract filename from URI
            let filename = extract_filename_from_uri(&uri)
                .unwrap_or_else(|| "download".to_string());
            output_dir.join(filename)
        };

        println!("Downloading {} to {}", uri, output_path.display());

        // Create and add download command
        let cuid = engine.next_cuid();
        let cmd = NativeHttpDownloadCommand::new(
            cuid,
            uri.clone(),
            output_path,
            option.clone(),
        );
        engine.add_command(std::rc::Rc::new(std::cell::RefCell::new(cmd)));

        // Run the engine
        if let Err(e) = engine.run() {
            eprintln!("Download failed: {}", e);
            exit_code = 1;
            break;
        }

        if engine.command_count() == 0 {
            println!("Download complete: {}", uri);
        } else {
            eprintln!("Download incomplete: {}", uri);
            exit_code = 1;
        }
    }

    process::exit(exit_code);
}

/// Extracts a filename from a URI.
fn extract_filename_from_uri(uri: &str) -> Option<String> {
    // Remove scheme
    let without_scheme = if uri.starts_with("http://") {
        &uri[7..]
    } else if uri.starts_with("https://") {
        &uri[8..]
    } else {
        uri
    };

    // Get the path component
    let path = without_scheme.splitn(2, '/').nth(1)?;
    
    // Get the last path component
    let filename = path.split('/').last()?;
    
    // Remove query parameters
    let filename = filename.split('?').next()?;
    
    if filename.is_empty() {
        None
    } else {
        Some(filename.to_string())
    }
}
