# AGENTS.md - aria2 Rust Migration Project

## Project Overview

This project is migrating the aria2 C++ download utility to Rust. The goal is to achieve feature parity with the original C++ implementation while leveraging Rust's safety and performance benefits.

**Source Repository:** https://github.com/aria2/aria2  
**Target:** Complete Rust library with all 989 C++ tests migrated and passing

## Project Structure

```
aria2-rs/
├── src/
│   ├── lib.rs           # Main library entry point
│   ├── base64.rs        # Base64 encoding/decoding
│   ├── base32.rs        # Base32 encoding/decoding
│   ├── uri.rs           # URI handling
│   ├── crypto/          # Cryptographic modules
│   ├── http/            # HTTP protocol
│   ├── bittorrent/      # BitTorrent protocol
│   ├── dht/             # Distributed Hash Table
│   ├── metalink/        # Metalink parsing
│   ├── rpc/             # JSON-RPC interface
│   └── ...              # Other modules
├── tests/
│   ├── base64_test.rs   # Integration tests
│   ├── base32_test.rs
│   └── ...              # One test file per module
├── Cargo.toml           # Rust package configuration
├── AGENTS.md           # This file
├── MIGRATION_PROGRESS.md
├── MIGRATION_ORCHESTRATION.md
└── track_progress.ps1   # Progress tracking script

aria2-src/              # Original C++ source (reference only)
├── src/               # C++ source files
└── test/              # C++ test files
```

## Build Commands

**Note for Windows:** Before running cargo commands, ensure Rust is in your PATH:
```powershell
$env:PATH = [Environment]::GetEnvironmentVariable("PATH", "User") + ";" + [Environment]::GetEnvironmentVariable("PATH", "Machine");
```

### Build the library
```bash
cargo build
```

### Build in release mode
```bash
cargo build --release
```

### Build with specific features
```bash
cargo build --features "bitTorrent,metalink,rpc"
```

## Test Commands

### Run all tests
```bash
cargo test
```

### Run tests for a specific module
```bash
cargo test base64
cargo test uri
cargo test crypto
```

### Run tests with output
```bash
cargo test -- --nocapture
```

### Run a specific test
```bash
cargo test test_encode
```

### Run integration tests only
```bash
cargo test --test '*'
```

### Check progress
```powershell
.\track_progress.ps1
```

## Code Conventions

### Module Structure

Each module should follow this pattern:

```rust
// src/module_name.rs
//! Module description and purpose

pub fn public_function() -> Result<(), Error> {
    // Implementation
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_public_function() {
        // Unit tests here
    }
}
```

### Integration Tests

Create separate integration test files:

```rust
// tests/module_name_test.rs
use aria2_rs::module_name::*;

#[test]
fn test_functionality() {
    // Test implementation
}
```

### Naming Conventions

- **Modules:** snake_case (e.g., `base64`, `http_request`)
- **Functions:** snake_case (e.g., `encode_base64`, `parse_uri`)
- **Structs:** CamelCase (e.g., `HttpRequest`, `DownloadContext`)
- **Enums:** CamelCase (e.g., `DownloadResult`, `ErrorCode`)
- **Constants:** SCREAMING_SNAKE_CASE (e.g., `MAX_PIECE_SIZE`)
- **Test functions:** snake_case with `test_` prefix (e.g., `test_encode`)

### Error Handling

Use `Result<T, E>` for fallible operations:

```rust
use std::result::Result;

pub fn decode(input: &str) -> Result<Vec<u8>, DecodeError> {
    // Implementation
}

#[derive(Debug)]
pub enum DecodeError {
    InvalidPadding,
    InvalidCharacter,
}
```

### Documentation

Document all public APIs:

```rust
/// Encodes bytes to base64 string.
/// 
/// # Arguments
/// 
/// * `input` - The bytes to encode
/// 
/// # Returns
/// 
/// Returns the base64 encoded string
/// 
/// # Examples
/// 
/// ```
/// use aria2_rs::base64::encode;
/// let encoded = encode(b"Hello World");
/// assert_eq!(encoded, "SGVsbG8gV29ybGQ=");
/// ```
pub fn encode(input: &[u8]) -> String {
    // Implementation
}
```

## Migration Patterns

### 1. Test Migration Pattern

When migrating a C++ test file:

1. Read the C++ test from `aria2-src/test/ExampleTest.cc`
2. Create Rust test in `aria2-rs/tests/example_test.rs`
3. Map C++ test methods to Rust `#[test]` functions
4. Preserve test logic and assertions
5. Use Rust idioms (e.g., `assert_eq!` instead of `CPPUNIT_ASSERT_EQUAL`)

Example:
```cpp
// C++
void ExampleTest::testEncode() {
    std::string s = "Hello";
    CPPUNIT_ASSERT_EQUAL(std::string("SGVsbG8="), 
                        base64::encode(s.begin(), s.end()));
}
```

```rust
// Rust
#[test]
fn test_encode() {
    let input = b"Hello";
    assert_eq!(encode(input), "SGVsbG8=");
}
```

### 2. Library Migration Pattern

When migrating C++ library code:

1. Read C++ source from `aria2-src/src/Example.cc` and `.h`
2. Create Rust module in `aria2-rs/src/example.rs`
3. Convert C++ classes to Rust structs/enums
4. Use traits for interfaces
5. Leverage Rust's type system for safety
6. Use appropriate crates from crates.io

### 3. Dependency Mapping

Map C++ dependencies to Rust crates:

| C++ Library | Rust Crate |
|-------------|------------|
| OpenSSL/libgcrypt | `ring`, `sha2`, `md-5` |
| zlib | `flate2` |
| libxml2/expat | `quick-xml`, `xml-rs` |
| SQLite | `rusqlite` |
| libuv | `tokio` |
| cJSON | `serde_json` |
| bencode | `bencode` |

## Subagent Coordination

### Agent Responsibilities

Each subagent is responsible for:
1. Migrating a specific category of modules
2. Creating both library code and tests
3. Ensuring tests compile and pass
4. Reporting progress back to orchestrator

### Agent Communication

Agents should:
- Work independently on their assigned modules
- Not modify files outside their scope
- Report completion status
- Note any blockers or conflicts

### Integration Process

1. Subagent completes module migration
2. Orchestrator reviews the code
3. Resolve any conflicts or issues
4. Integrate into main codebase
5. Run full test suite
6. Update progress tracking

## Common Issues and Solutions

### Issue: Test fails due to missing implementation

**Solution:** This is expected in test-first migration. Implement the library code to make tests pass.

### Issue: C++ pointer semantics don't translate to Rust

**Solution:** Use Rust's ownership system. Replace raw pointers with:
- `Box<T>` for owned values
- `Rc<T>` / `Arc<T>` for shared ownership
- `&T` / `&mut T` for borrowing

### Issue: C++ exceptions vs Rust errors

**Solution:** Convert exceptions to `Result<T, E>`:
```cpp
// C++
throw DownloadException("Error");
```

```rust
// Rust
return Err(DownloadError::Custom("Error".to_string()));
```

### Issue: C++ inheritance patterns

**Solution:** Use Rust traits and composition:
```cpp
// C++
class Derived : public Base { ... };
```

```rust
// Rust
trait Base { ... }
struct Derived { base: Box<dyn Base> }
```

## Testing Strategy

### Unit Tests

- Test individual functions and methods
- Place in `#[cfg(test)] mod tests` within source files
- Focus on edge cases and error conditions

### Integration Tests

- Test module interactions
- Place in `tests/` directory
- Test public APIs
- One test file per module

### Test Coverage

Aim for:
- 100% coverage of migrated C++ tests
- Additional tests for Rust-specific functionality
- Error path coverage
- Edge case coverage

## Performance Considerations

- Use `&str` and `&[u8]` instead of `String` and `Vec<u8>` when possible
- Avoid unnecessary allocations
- Use iterators instead of indices where appropriate
- Profile with `cargo bench` for hot paths

## Security Considerations

- Use constant-time comparisons for cryptographic operations
- Validate all inputs
- Use Rust's type system to prevent buffer overflows
- Review crypto implementations carefully
- Use well-tested crates from crates.io

## Resources

- **Rust Book:** https://doc.rust-lang.org/book/
- **Rust API Guidelines:** https://rust-lang.github.io/api-guidelines/
- **aria2 Documentation:** https://aria2.github.io/
- **Crates.io:** https://crates.io/

## Progress Tracking

Use the tracking script to monitor progress:
```powershell
.\track_progress.ps1
```

Update `MIGRATION_PROGRESS.md` with:
- Completed modules
- Test counts
- Blockers and issues
- Next steps

## Getting Help

If you encounter issues:
1. Check the original C++ implementation in `aria2-src/`
2. Review Rust documentation for relevant crates
3. Consult the Rust Book for language features
4. Ask the orchestrator for clarification

## License

This migration project follows the same license as the original aria2 project (GPL-2.0-or-later).