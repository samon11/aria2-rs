# aria2 Rust Migration Status

## Current Progress

**Date:** 2026-12-18
**Phase:** Test migration and library test-completion phase COMPLETE; CLI parity work in progress

The migration now satisfies its test-parity goal:

- C++ reference: 989 registered `CPPUNIT_TEST` methods across 187 real test suites.
- Rust integration tests: 989 tests across 187 files.
- Library unit tests: 13 additional Rust tests.
- Full test run: 1,002 passed, 0 failed across 188 test targets.
- `reconcile_precise.ps1`: 989 Rust tests / 989 registered C++ tests, net delta 0, zero mismatches, zero unmapped files.
- No `unimplemented!()` remains in `src/` or `tests/`.

## CLI Parity Milestone

The first real CLI front end is now present:

- `src/usage_text.rs` ports the C++ `usage_text.h` option help strings.
- `src/version_usage.rs` implements C++ `showVersion`, `showUsage`, and `OptionHandler::write` behavior.
- `src/option_handler_factory.rs` registers the C++ `OptionHandlerFactory` surface, including `HostPortOptionHandler` and `LocalFilePathOptionHandler`.
- `src/option_processing.rs` implements the C++ two-pass option pipeline, config-file handling, environment proxy overrides, early `--version`/`--help` handling, unknown-option suggestions, URI-required handling, deferred-input conflict handling, and daemon hook.
- `src/cli_error.rs` ports the C++ `error_code.h` values used as CLI exit codes.
- `src/main.rs` now uses the migrated option-processing pipeline. A temporary `reqwest`/rustls transport performs real HTTP/HTTPS downloads while the native command engine is being completed.
- The native segment/piece write path now connects stream-filter output to global disk offsets, piece hashing, block state, and write-back cache handling.

Verification for this milestone:

- `cargo build`: completed successfully.
- Focused CLI/data-path tests: 72 passed, 0 failed.
- `cargo test --tests`: 189 targets, 1,074 passed, 0 failed.
- `reconcile_precise.ps1`: 989 Rust tests / 989 registered C++ tests, net delta 0, zero mismatches, zero unmapped files.
- Local HTTP smoke test downloaded a small file through the new CLI and wrote the expected bytes.
- Release executable rebuilt and copied to `aria2-rs\aria2-rs.exe`.

## Final Verification

Commands used the required Windows PATH refresh and an external `CARGO_TARGET_DIR`:

```powershell
$env:PATH = [Environment]::GetEnvironmentVariable("PATH", "User") + ";" + [Environment]::GetEnvironmentVariable("PATH", "Machine")
$env:CARGO_TARGET_DIR = "C:\Users\mjsam\AppData\Local\Temp\opencode\aria2-rs-target-orchestrator"
cargo check --lib
cargo test --test rpc_method_test -- --test-threads=1
cargo test --test aria2_api_test --test rpc_response_test --test rpc_helper_test -- --test-threads=1
cargo test --tests -- --test-threads=1
powershell -NoProfile -ExecutionPolicy Bypass -File .\reconcile_precise.ps1
```

Results:

- `cargo check --lib`: completed successfully.
- `rpc_method_test`: 42/42 passed.
- `aria2_api_test`: 8/8 passed.
- `rpc_helper_test`: 3/3 passed.
- `rpc_response_test`: 2/2 passed.
- `cargo test --tests`: 188 targets, 1,002 passed, 0 failed.
- `request_group_man_test`: 9/9 passed after aligning its `DownloadResult` fixture with the migrated struct.
- Reconciliation: exact 989/989 parity.

## RPC Migration Completion

`src/rpc_method.rs` now implements the public dispatch surface used by the migrated tests:

- `PACKAGE_VERSION`
- `RpcMethod`
- `RpcMethodImpl`
- `get_method`
- `all_method_names`
- `all_notifications_names`
- `gather_stopped_download`
- `gather_progress_common`
- `gather_bittorrent_metadata`

The final RPC work includes:

- C++-accurate `token:` stripping and HMAC-backed secret validation.
- C++-accurate system RPC execution:
  - `system.multicall` bypasses outer authorization and aggregates nested authorization state.
  - nested requests preserve the JSON-RPC flag.
  - `system.listMethods` and `system.listNotifications` bypass secret authorization.
- A crate-private dispatch hook so callers cannot bypass authorization through the public `RpcMethod` interface.
- Distinct unknown-method behavior: `No such method: <name>`.
- Raw torrent/metalink bytes for non-JSON-RPC requests and Base64 decoding for JSON-RPC requests.
- Add-uri/add-torrent/add-metalink group creation, metadata saving, positions, and queue-check calls.
- C++ numeric protocol error codes for stopped downloads.
- Dedicated option gathering for initial, active-changeable, reserved-changeable, and global options.
- Active/reserved option destination selection matching C++ `gatherChangeableOption`, including the reserved-changeable flag for `max-connection-per-server`.
- C++ pagination semantics, including negative offsets and reversal, with widened arithmetic to avoid debug overflow panics.
- `"true"`/`"false"` wire strings for file selection and seeder state.
- C++-accurate state checks: `aria2.getServers` requires an active group, while `aria2.getPeers` only requires a known active or reserved group.
- Empty GID lists rather than an extra fault when metalink processing produces no groups.
- A single multicall execution path in `RpcMethod::execute`; the unreachable duplicate `process` implementation was removed to prevent authorization drift.

## Remaining Documented Deviations

These are infrastructure limitations or deliberate simplifications outside the 989 migrated assertions:

1. `aria2.getPeers` and `aria2.getServers` return empty per-group data for valid groups because the peer/in-flight server plumbing needed to populate C++ peer and server statistics is not present.
2. Active progress does not yet expose every BitTorrent piece-storage field. In particular, the active bitfield and integrity-verification fields require extending the current `PieceStorage` and engine integrity models.
3. The complete C++ `OptionHandlerFactory` registry has been migrated for the CLI, but the RPC option parser may still need to be switched from its test-driven subset to that shared registry.
4. SQLite cookie database support remains deferred until a SQLite dependency is approved and added.
5. BitTorrent and Metalink RPC methods are registered unconditionally because the current Rust build includes those modules; C++ conditionally registers them from build-time feature macros.

## Build Notes

- Use an external `CARGO_TARGET_DIR`; the OneDrive-backed default `target/` directory has previously caused `LNK1104`.
- PowerShell 5.1 can report misleading cargo exit codes. The authoritative signals are `Finished ...` and `test result: ok ...` output.
- The full-run logs are stored outside the source tree:
  - `C:\Users\mjsam\AppData\Local\Temp\opencode\aria2-full-test-20261218.log`
  - `C:\Users\mjsam\AppData\Local\Temp\opencode\aria2-full-test-post-parity-20261218.log`
  - `C:\Users\mjsam\AppData\Local\Temp\opencode\aria2-full-test-final-20261218.log`

## Next Steps

The required migration gate is complete. The active follow-up is full CLI parity:

1. Replace the temporary `reqwest` transport with the native `DownloadEngine` command loop and HTTP/HTTPS command chain.
2. Wire request-group promotion, segment scheduling, checksum/integrity handling, and stopped-group finalization into the engine.
3. Extend the CLI from the current temporary download loop to C++ `Context`/`MultiUrlRequestInfo` behavior, including console stats, logging, notifiers, signals, and result reporting.
4. Switch the RPC option path to the complete `OptionHandlerFactory` registry when its runtime wiring is revisited.
5. Add the approved SQLite dependency and close the cookie-database parity gap.
6. Review compiler warnings and commit/push when the maintainer is ready; all work remains uncommitted and unpushed.
