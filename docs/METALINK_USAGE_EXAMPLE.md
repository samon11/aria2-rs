# Metalink Module Usage Example

This document shows how to use the migrated Metalink module in Rust.

## Basic Usage

### Parsing a Metalink File

```rust
use aria2_rs::metalink::{parse_file, Metalinker};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Parse a Metalink file
    let metalinker = parse_file("example.metalink")?;
    
    // Get all entries
    let entries = metalinker.get_entries();
    
    for entry in entries {
        println!("File: {}", entry.get_path());
        println!("Version: {}", entry.version);
        println!("Size: {}", entry.get_length());
        
        // Print resources
        for resource in &entry.resources {
            println!("  Resource: {} ({})", resource.url, resource.rtype);
        }
        
        // Print checksum if available
        if let Some(checksum) = &entry.checksum {
            println!("  Checksum: {} ({})", 
                hex::encode(checksum.get_digest()),
                checksum.get_hash_type());
        }
    }
    
    Ok(())
}
```

### Querying Entries

```rust
use aria2_rs::metalink::{parse_and_query, MetalinkEntry};

fn query_example() -> Result<(), Box<dyn std::error::Error>> {
    // Parse and query with filters
    let entries = parse_and_query(
        "example.metalink",
        "1.0",           // version filter
        "en-US",         // language filter
        "Linux"          // OS filter
    )?;
    
    println!("Found {} matching entries", entries.len());
    
    for entry in entries {
        println!("Version: {}", entry.version);
        println!("Languages: {:?}", entry.languages);
        println!("OS: {:?}", entry.oses);
    }
    
    Ok(())
}
```

### Using MetalinkEntry Directly

```rust
use aria2_rs::metalink::{
    MetalinkEntry, MetalinkResource, ResourceType, MetalinkMetaurl
};

fn entry_example() {
    let mut entry = MetalinkEntry::new();
    
    // Set file information
    entry.file = Some(FileEntry::new(
        "example.tar.bz2".to_string(),
        1024000,
        0
    ));
    
    // Set metadata
    entry.version = "1.0".to_string();
    entry.languages.push("en-US".to_string());
    entry.oses.push("Linux".to_string());
    
    // Add resources
    let mut resource = MetalinkResource::new();
    resource.url = "http://example.com/example.tar.bz2".to_string();
    resource.rtype = ResourceType::Http;
    resource.location = "US".to_string();
    resource.priority = 100;
    resource.max_connections = 4;
    
    entry.resources.push(resource);
    
    // Add metaurl
    let metaurl = MetalinkMetaurl::with_params(
        "http://example.com/example.tar.bz2.torrent".to_string(),
        "torrent".to_string(),
        "example".to_string(),
        50
    );
    entry.metaurls.push(metaurl);
    
    // Operations
    entry.drop_unsupported_resource();
    entry.reorder_resources_by_priority();
    
    // Query
    if entry.contains_language("en-US") {
        println!("English language available");
    }
    
    if entry.contains_os("Linux") {
        println!("Linux version available");
    }
}
```

### Using ParserController

```rust
use aria2_rs::metalink::MetalinkParserController;

fn parser_controller_example() {
    let mut controller = MetalinkParserController::new();
    
    // Start a new entry transaction
    controller.new_entry_transaction();
    controller.set_file_name_of_entry("example.tar.bz2".to_string());
    controller.set_file_length_of_entry(1024000);
    controller.set_version_of_entry("1.0".to_string());
    controller.set_language_of_entry("en-US".to_string());
    controller.set_os_of_entry("Linux".to_string());
    
    // Add a resource
    controller.new_resource_transaction();
    controller.set_url_of_resource("http://example.com/file.tar.bz2".to_string());
    controller.set_type_of_resource("http".to_string());
    controller.set_location_of_resource("US".to_string());
    controller.set_priority_of_resource(100);
    controller.commit_entry_transaction();
    
    // Get the result
    let metalinker = controller.get_result();
    
    for entry in metalinker.get_entries() {
        println!("Parsed: {}", entry.get_path());
    }
}
```

### Grouping by Metaurl

```rust
use aria2_rs::metalink::{group_entry_by_metaurl_name, MetalinkEntry, MetalinkMetaurl};

fn grouping_example() {
    let mut entries = Vec::new();
    
    // Create some entries with metaurls
    let mut entry1 = MetalinkEntry::new();
    entry1.version = "1.0".to_string();
    entry1.metaurls.push(MetalinkMetaurl::with_params(
        "http://meta1.example.com".to_string(),
        "torrent".to_string(),
        "file1".to_string(),
        1
    ));
    
    let mut entry2 = MetalinkEntry::new();
    entry2.version = "2.0".to_string();
    entry2.metaurls.push(MetalinkMetaurl::with_params(
        "http://meta1.example.com".to_string(),
        "torrent".to_string(),
        "file2".to_string(),
        1
    ));
    
    entries.push(entry1);
    entries.push(entry2);
    
    // Group by metaurl
    let grouped = group_entry_by_metaurl_name(&entries);
    
    for (url, group) in grouped {
        println!("Metaurl: {}", url);
        for entry in group {
            println!("  Version: {}", entry.version);
        }
    }
}
```

## Resource Types

```rust
use aria2_rs::metalink::ResourceType;

fn resource_types_example() {
    // Convert string to ResourceType
    let rt = ResourceType::from_str("http");
    assert_eq!(rt, ResourceType::Http);
    
    // Convert ResourceType to string
    let type_str = ResourceType::Ftp.as_str();
    assert_eq!(type_str, "ftp");
    
    // Available types:
    // - Ftp (ftp, sftp)
    // - Http
    // - Https
    // - Bittorrent (bittorrent, torrent)
    // - NotSupported
    // - Unknown
}
```

## Checksum Handling

```rust
use aria2_rs::metalink::entry::Checksum;

fn checksum_example() {
    let mut checksum = Checksum::new();
    checksum.set_hash_type("md5".to_string());
    
    // Set digest from hex string
    let hex_str = "acbd18db4cc2f85cedef654fccc4a4d8";
    if let Ok(bytes) = hex::decode(hex_str) {
        checksum.set_digest(bytes);
    }
    
    // Get digest as hex
    let digest_hex = hex::encode(checksum.get_digest());
    println!("MD5: {}", digest_hex);
}
```

## Error Handling

```rust
use aria2_rs::metalink::parse_file;

fn error_handling_example() {
    match parse_file("nonexistent.metalink") {
        Ok(metalinker) => {
            println!("Successfully parsed {}", metalinker.get_entries().len());
        }
        Err(e) => {
            eprintln!("Failed to parse Metalink: {}", e);
        }
    }
}
```

## Testing

Run the metalink tests:

```bash
cargo test metalink
```

Run with output:

```bash
cargo test metalink -- --nocapture
```

## Best Practices

1. **Always check for None**: Many fields are Optional, use `if let` or `match`
2. **Validate hex strings**: Always validate before decoding
3. **Handle errors**: Use Result types for fallible operations
4. **Use iterators**: Prefer iterators over indices for collections
5. **Resource management**: Let Rust's ownership system handle cleanup

## Performance Tips

1. **Reuse parsers**: Create parser controllers once and reuse
2. **Avoid clones**: Use references when possible
3. **Batch operations**: Group related operations together
4. **Use appropriate data structures**: Vec for ordered, HashMap for lookups

## Integration with Other Modules

The metalink module can integrate with:
- **HTTP module**: Download resources from Metalink
- **BitTorrent module**: Handle torrent metaurls
- **Crypto module**: Verify checksums
- **File module**: Manage downloaded files

Example integration:

```rust
use aria2_rs::metalink::parse_file;
use aria2_rs::http::HttpClient;

async fn download_from_metalink() -> Result<(), Box<dyn std::error::Error>> {
    let metalinker = parse_file("example.metalink")?;
    let client = HttpClient::new()?;
    
    for entry in metalinker.get_entries() {
        if let Some(resource) = entry.resources.first() {
            // Download using HTTP client
            client.download(&resource.url)?;
        }
    }
    
    Ok(())
}
```

---

For more details, see:
- `METALINK_MIGRATION_SUMMARY.md` - Full migration summary
- `METALINK_COMPLETION_REPORT.md` - Completion report
- Source code in `src/metalink/` - Implementation details