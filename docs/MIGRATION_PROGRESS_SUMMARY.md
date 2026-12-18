# Migration Progress Summary

**Date:** 2026-12-18

## Final Status

The aria2 C++ to Rust migration has reached its test-parity gate.

- C++ registered tests: **989**
- Rust integration tests: **989**
- Additional Rust library unit tests: **85**
- Latest full `cargo test --tests` result: **1,074 passed, 0 failed**
- Test targets: **189**
- `reconcile_precise.ps1`: **989/989, delta 0**
- Per-file mismatches: **0**
- Unmapped Rust test files: **0**
- Remaining `unimplemented!()` macros in `src/` and `tests/`: **0**

## Final RPC Work

The last incomplete area was `rpc_method`. It is now implemented and verified:

- `rpc_method_test`: 42/42 passed
- `aria2_api_test`: 8/8 passed
- `rpc_helper_test`: 3/3 passed
- `rpc_response_test`: 2/2 passed

The implementation covers authorization, unknown-method faults, add-uri/add-torrent/add-metalink behavior, option gathering and side effects, pagination, stopped-download gathering, BitTorrent metadata gathering, session information, version reporting, shutdown requests, and system methods.

A read-only C++ parity audit was completed afterward. The high-confidence gaps it identified were fixed, including system multicall authorization, nested JSON-RPC propagation, protocol error-code mapping, boolean wire strings, reserved-group RPC checks, option-handler semantics, queue-check side effects, empty metalink results, and pagination overflow safety. A second review then corrected the `max-connection-per-server` reserved-option flag, aligned `aria2.getPeers` group-state behavior with C++, and removed the unreachable duplicate multicall implementation. The full suite and exact test reconciliation were rerun after those final fixes and remained green.

## CLI Parity Work

The CLI front end has moved beyond the version/help stub:

- complete C++ option help text and version/usage formatting
- complete `OptionHandlerFactory` registry
- C++ option-processing pipeline and CLI error codes
- native segment/piece write path for stream-filter output
- real local HTTP download through the new binary using a temporary `reqwest`/rustls transport

The native `DownloadEngine` command loop and HTTP/HTTPS command chain remain the main work required for full C++ CLI parity.

## Verification Command

```powershell
$env:PATH = [Environment]::GetEnvironmentVariable("PATH", "User") + ";" + [Environment]::GetEnvironmentVariable("PATH", "Machine")
$env:CARGO_TARGET_DIR = "C:\Users\mjsam\AppData\Local\Temp\opencode\aria2-rs-target-orchestrator"
cargo test --tests -- --test-threads=1
```

Use the external `CARGO_TARGET_DIR`; the default OneDrive-backed target directory has previously caused linker lock failures.

## Remaining Follow-Ups

The 989-test migration gate is complete. The active parity follow-up is full CLI behavior:

- Native `DownloadEngine` command loop
- HTTP/HTTPS command chain and request-group lifecycle
- CLI console stats, logging, notifiers, signals, and result reporting
- Complete `OptionHandlerFactory` registry for RPC when that path is revisited
- SQLite cookie support
- Full active BitTorrent bitfield/integrity fields
- Peer/server statistics plumbing for `aria2.getPeers` and `aria2.getServers`
- Warning cleanup and final commit/push

All work remains uncommitted and unpushed.
