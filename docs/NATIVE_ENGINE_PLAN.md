# Native Download Engine Implementation Plan

**Date:** 2026-12-18  
**Goal:** Replace temporary `reqwest` transport with native DownloadEngine command loop

## Current State

- ✅ HTTP protocol modules migrated (`src/http/`)
- ✅ SocketCore migrated (`src/socket_core.rs`)
- ⚠️  AbstractCommand partially migrated (only proxy helpers)
- ⚠️  DownloadEngine is RPC-only scaffolding (`src/session.rs`)
- ❌ Command infrastructure not implemented
- ❌ Event poll abstraction not implemented
- ❌ HTTP command chain not implemented
- ❌ Native transport not wired into CLI

## Implementation Phases

### Phase 1: Core Command Infrastructure
1. Create `Command` trait/struct mirroring C++ `Command` class
2. Create `EventPoll` abstraction for I/O multiplexing
3. Create command queue management
4. Implement basic command lifecycle (prepare, execute, process)

### Phase 2: HTTP Command Chain
1. Migrate `HttpInitiateConnectionCommand` - TCP connection establishment
2. Migrate `HttpRequestCommand` - HTTP request sending
3. Migrate `HttpResponseCommand` - HTTP response parsing
4. Migrate `HttpDownloadCommand` - Data download and writing

### Phase 3: Engine Integration
1. Extend `DownloadEngine` with event loop
2. Wire command creation to request groups
3. Implement command scheduling and execution
4. Add connection pooling/reuse

### Phase 4: CLI Integration
1. Replace `reqwest` transport in `main.rs`
2. Wire native engine to CLI option processing
3. Add proper error handling and exit codes
4. Test with real HTTP/HTTPS downloads

## Key C++ Components to Migrate

### Command Hierarchy
- `Command` - Base command class
- `AbstractCommand` - Network command base
- `HttpInitiateConnectionCommand` - Connection establishment
- `HttpRequestCommand` - Request sending
- `HttpResponseCommand` - Response parsing
- `HttpDownloadCommand` - Data transfer

### Support Classes
- `EventPoll` - I/O multiplexing (poll/select/epoll)
- `DownloadEngine` - Main event loop
- `SocketCore` - Already migrated
- `HttpRequest` - Already migrated
- `HttpResponse` - Already migrated

## Dependencies

- No new external dependencies required
- Uses existing `SocketCore` for TCP operations
- Uses existing HTTP modules for protocol handling
- Will use `std::net::TcpStream` for now (can optimize later)

## Success Criteria

1. Native HTTP download works without `reqwest`
2. All 989 tests continue to pass
3. HTTPS support via native TLS (when available)
4. Performance parity or better than temporary transport
5. Proper connection management and error handling
