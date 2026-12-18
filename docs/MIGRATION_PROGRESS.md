# aria2 C++ to Rust Migration Progress

## Status Summary

- **Date:** 2026-12-18
- **Reference tests:** 989 registered C++ `CPPUNIT_TEST` methods across 187 real test suites
- **Rust integration tests:** 989, exact parity
- **Additional Rust library unit tests:** 85
- **Latest full run:** 1,074 passed, 0 failed across 189 test targets
- **Reconciliation:** `reconcile_precise.ps1` reports 989/989 with zero mismatches and zero unmapped files
- **Current gate:** test-parity gate COMPLETE; CLI parity work in progress

The C++ test suite was migrated first. Each Rust integration test corresponds to a registered C++ test method, preserving the C++ suite structure and names. The library implementation phase then made the migrated tests pass without changing the 989-test contract.

## Completed Work

- Migrated all 187 C++ test suites into Rust integration tests.
- Reconciled the registered C++ test count exactly; the earlier 998/995 estimates were superseded by the strict `CPPUNIT_TEST` count of 989.
- Implemented the migrated library modules across utility, crypto, HTTP/FTP, BitTorrent, DHT, Metalink, option, session, disk, and RPC areas.
- Completed the final 42 `rpc_method` tests and removed the last hollow RPC test bodies.
- Fixed the stale `request_group_man_test.rs` `DownloadResult` fixture so the full suite compiles and runs.
- Ran the full integration suite repeatedly after the final RPC parity and review fixes: 1,002 total passing tests and zero failures each time.
- Completed a second read-only RPC parity review; corrected the `max-connection-per-server` reserved-option flag, aligned `aria2.getPeers` group-state behavior with C++, and removed the unreachable duplicate multicall implementation.
- Corrected the stale `AGENTS.md` migration target from 935 to the verified 989 C++ tests.
- Verified RPC smoke suites:
  - `aria2_api_test`: 8/8
  - `rpc_helper_test`: 3/3
  - `rpc_response_test`: 2/2
  - `rpc_method_test`: 42/42
- Added the first real CLI foundation:
  - complete C++ option help text and version/usage formatting
  - complete `OptionHandlerFactory` registry, including host/port and local-file-path handlers
  - C++ option-processing pipeline with config, environment, suggestion, and exit-code behavior
  - native segment/piece write path for stream-filter output
  - `aria2-rs` binary now parses options through the migrated pipeline and can download through a temporary `reqwest`/rustls transport

## Module Categories

### Core Utilities

- base64, base32, URI parsing/splitting
- File, FileEntry, util, util_security
- Fmt, ParamedString, GroupId, Signature
- TimeA2, Timer, message digests

### Crypto

- MessageDigest and digest helpers
- ARC4
- DH key exchange
- HMAC/token validation support

### Network

- Socket core and buffers
- HTTP request/response/header processing
- HTTP server support
- FTP connection support

### BitTorrent

- Bencode, magnets, torrent attributes
- Peer and peer-session resources
- BitTorrent messages and message dispatch/factory
- Piece/segment storage and selection
- Tracker, DHT, MSE, and extension-message support

### Metalink

- Metalink entries, helpers, parser controller, processor, and request groups
- Metalink post-download handling

### RPC

- JSON and XML-RPC request handling
- RPC response serialization
- RPC helpers and method dispatch
- All 42 active C++ RPC method/notification registrations
- Authorization, pagination, option gathering, group creation, stopped-download gathering, multicall, and system-method behavior

### Session Management

- RequestGroup and RequestGroupMan
- DownloadContext and DownloadResult
- DownloadEngine
- Option, Options, OptionParser, option handlers, and the complete OptionHandlerFactory registry
- Option-processing pipeline and CLI error codes
- Session serialization

### Disk I/O

- Disk adaptor/writer abstractions
- Buffered and direct disk handling
- Write-behind disk cache

## Known Remaining Deviations

The migrated test surface is fully green, but some deeper infrastructure parity remains outside the 989 assertions:

- `aria2.getPeers` and `aria2.getServers` return empty per-group data for valid groups because peer/in-flight server statistics plumbing is absent; `getServers` remains active-only as in C++.
- Active BitTorrent bitfield and integrity-verification fields need broader `PieceStorage`/integrity-manager models.
- The complete C++ `OptionHandlerFactory` registry is now available to the CLI; the RPC option path may still need to be moved from its test-driven subset to that shared registry.
- SQLite cookie support is deferred until a SQLite dependency is approved.
- BitTorrent/Metalink RPC registration is unconditional in the current Rust build.

See `MIGRATION_STATUS.md` for final verification commands and detailed RPC completion notes.

## Build Configuration

Use the required Windows PATH refresh and an external target directory:

```powershell
$env:PATH = [Environment]::GetEnvironmentVariable("PATH", "User") + ";" + [Environment]::GetEnvironmentVariable("PATH", "Machine")
$env:CARGO_TARGET_DIR = "C:\Users\mjsam\AppData\Local\Temp\opencode\aria2-rs-target-orchestrator"
cargo test --tests -- --test-threads=1
```

The default in-tree `target/` directory has previously hit OneDrive/linker lock issues.

## Next Steps

The required test-parity and green-suite gate is complete. The active work is full CLI parity: replace the temporary transport with the native command engine, complete request-group promotion and HTTP/HTTPS command orchestration, extend CLI orchestration/result reporting, and then revisit RPC option wiring. Approved SQLite support and warning cleanup remain optional follow-ups. All work remains uncommitted and unpushed.
