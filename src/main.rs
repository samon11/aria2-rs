use aria2_rs::cli_error;
use aria2_rs::native_engine::{EngineLoop, NativeHttpDownloadCommand};
use aria2_rs::option::Options;
use aria2_rs::option_handler_factory::create_option_parser;
use aria2_rs::option_processing::{option_processing_with_parser, OptionProcessing};
use std::env;
use std::path::PathBuf;
use std::process;
use std::rc::Rc;
use std::cell::RefCell;

fn main() {
    // Install the rustls crypto provider (required for HTTPS support)
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Failed to install crypto provider");

    let args: Vec<String> = env::args().collect();
    let oparser = create_option_parser();
    let mut option = Options::new();
    let mut uris = Vec::new();
    let outcome = option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &oparser);

    match outcome {
        OptionProcessing::EarlyExit(code) => process::exit(code),
        OptionProcessing::Completed(cli_error::FINISHED) => {}
        OptionProcessing::Completed(code) => process::exit(code),
    }

    if uris.is_empty() {
        eprintln!("aria2-rs: no URI specified.");
        process::exit(cli_error::UNKNOWN_ERROR);
    }

    let mut failed = false;
    for uri in &uris {
        match download(uri, &option) {
            Ok(bytes) => {
                if !option.get_as_bool("quiet") {
                    println!("Download complete: {} ({} bytes)", uri, bytes);
                }
            }
            Err(error) => {
                failed = true;
                eprintln!("Download failed: {}: {}", uri, error);
            }
        }
    }
    if failed {
        process::exit(cli_error::UNKNOWN_ERROR);
    }
}

fn download(uri: &str, option: &Options) -> Result<u64, String> {
    // Determine output directory
    let output_dir = option.get_str("dir");
    let output_dir = if output_dir.is_empty() {
        env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    } else {
        PathBuf::from(output_dir)
    };

    // Determine output filename
    let out_str = option.get_str("out");
    let output_path = if !out_str.is_empty() {
        output_dir.join(out_str)
    } else {
        // Extract filename from URI
        let filename = extract_filename_from_uri(uri)
            .unwrap_or_else(|| "download".to_string());
        output_dir.join(filename)
    };

    if !option.get_as_bool("quiet") {
        println!("Downloading {} to {}", uri, output_path.display());
    }

    // Create native engine loop
    let mut engine = EngineLoop::new();

    // Create and add download command
    let cuid = engine.next_cuid();
    let cmd = NativeHttpDownloadCommand::new(
        cuid,
        uri.to_string(),
        output_path.clone(),
        option.clone(),
    );
    engine.add_command(Rc::new(RefCell::new(cmd)));

    // Run the engine
    engine.run().map_err(|e| e.to_string())?;

    // Check for errors from commands
    if let Some(err) = engine.last_error() {
        return Err(err.to_string());
    }

    // Check if download completed
    if engine.command_count() == 0 {
        // Get file size
        let metadata = std::fs::metadata(&output_path)
            .map_err(|e| format!("Failed to get file metadata: {}", e))?;
        Ok(metadata.len())
    } else {
        Err("Download did not complete".to_string())
    }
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
