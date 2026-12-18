//! DownloadEngine scaffolding for the RPC method dispatch layer.
//!
//! Migrated from the aria2 `DownloadEngine` class, but reduced to the state
//! that the RPC method layer ([`crate::rpc_method`]) actually needs:
//!
//! - the engine-wide [`Options`],
//! - the [`RequestGroupMan`] that owns active / reserved groups and download
//!   results,
//! - a random 20-byte session id,
//! - the lazily-initialised HMAC used by [`DownloadEngine::validate_token`],
//! - the BitTorrent registries.
//!
//! The C++ engine is an event-loop object with pointers to an
//! `EventPoll`, `CookieStorage`, `DNSCache`, etc. None of that belongs in the
//! RPC dispatch layer, so it is deliberately absent here. Interior
//! mutability ([`RefCell`] / [`Cell`]) lets [`crate::rpc_method::execute`]
//! take the engine by shared reference while still mutating its contents,
//! mirroring how the C++ RPC methods mutate the engine through the
//! `std::shared_ptr<DownloadEngine>` they are handed.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::bittorrent::bt_registry::BtRegistry;
use crate::bt_runtime::BtRuntime;
use crate::option::Options;
use crate::request_group_man::RequestGroupMan;
use crate::util;
use crate::util_security::Hmac;

/// The number of bytes in a session id (C++ `unsigned char sessionId[20]`).
const SESSION_ID_LEN: usize = 20;

/// The engine-wide session object handed to every RPC method call.
pub struct DownloadEngine {
    /// Engine-wide options (C++ `option_`).
    pub option: RefCell<Options>,
    /// Manages active / reserved request groups and download results
    /// (C++ `requestGroupMan_`).
    pub request_group_man: RefCell<RequestGroupMan>,
    /// The session id: 20 random bytes rendered as 40 hex characters by
    /// `aria2.getSessionInfo` (C++ `sessionId_`).
    pub session_id: Vec<u8>,
    /// Lazily created HMAC keyed by a random secret, used to validate the
    /// `token:` parameter against `rpc-secret` (C++ `tokenHMAC_`).
    token_hmac: RefCell<Option<Hmac>>,
    /// The expected HMAC result for the configured secret (C++
    /// `tokenExpected_`).
    token_expected: RefCell<Option<crate::util_security::HmacResult>>,
    /// Registry of live BitTorrent objects keyed by gid (C++ `btRegistry_`).
    pub bt_registry: RefCell<BtRegistry>,
    /// Per-download BitTorrent runtime state keyed by gid (C++
    /// `RequestGroup::btRuntime_`). The Rust [`BtObject`] has no runtime
    /// field, so the engine keeps the map separately.
    pub bt_runtimes: RefCell<HashMap<u32, BtRuntime>>,
    /// Set by `aria2.shutdown` / `aria2.forceShutdown` (C++
    /// `haltRequested_`).
    shutdown: Cell<bool>,
}

impl DownloadEngine {
    /// Creates a new engine from `option`.
    ///
    /// Mirrors the C++ `DownloadEngine` constructor plus the
    /// `RequestGroupMan` constructor semantics: the overall download / upload
    /// speed limits and the download-result cap are read from the option and
    /// handed to the [`RequestGroupMan`].
    pub fn new(option: Options) -> Self {
        let mut session_id = vec![0u8; SESSION_ID_LEN];
        util::generate_random_data(&mut session_id);

        // C++ RequestGroupMan ctor: maxConcurrentDownloads comes from the
        // option; the overall limits and max-download-result are read there.
        let max_concurrent = option.get_as_llint("max-concurrent-downloads");
        let max_concurrent = if max_concurrent <= 0 {
            // C++ treats a non-positive value as "unlimited"; cap the usize.
            0
        } else {
            max_concurrent as usize
        };

        let request_group_man =
            RequestGroupMan::new(Vec::new(), max_concurrent, option.clone());

        DownloadEngine {
            option: RefCell::new(option),
            request_group_man: RefCell::new(request_group_man),
            session_id,
            token_hmac: RefCell::new(None),
            token_expected: RefCell::new(None),
            bt_registry: RefCell::new(BtRegistry::new()),
            bt_runtimes: RefCell::new(HashMap::new()),
            shutdown: Cell::new(false),
        }
    }

    /// Validates the `token:` parameter against the configured `rpc-secret`.
    ///
    /// Exact port of C++ `DownloadEngine::validateToken`:
    /// - no `rpc-secret` defined -> always valid,
    /// - otherwise lazily create a random-keyed HMAC and remember the expected
    ///   result for the configured secret, then compare.
    pub fn validate_token(&self, token: &str) -> bool {
        let option = self.option.borrow();
        if !option.defined("rpc-secret") {
            return true;
        }
        let secret = option.get_str("rpc-secret");
        drop(option);

        // Lazily initialise the HMAC + expected result.
        if self.token_hmac.borrow().is_none() {
            match Hmac::create_random("sha-1") {
                Some(hmac) => {
                    let expected = hmac.get_result(secret.as_bytes());
                    *self.token_hmac.borrow_mut() = Some(hmac);
                    *self.token_expected.borrow_mut() = Some(expected);
                }
                None => return false,
            }
        }

        let hmac = self.token_hmac.borrow();
        let expected = self.token_expected.borrow();
        match (hmac.as_ref(), expected.as_ref()) {
            (Some(h), Some(e)) => *e == h.get_result(token.as_bytes()),
            _ => false,
        }
    }

    /// Returns `true` once a shutdown has been requested.
    pub fn is_shutdown(&self) -> bool {
        self.shutdown.get()
    }

    /// Requests a (non-forced) shutdown. C++ sets `haltRequested_` to
    /// `SHUTDOWN_NORMAL`.
    pub fn request_shutdown(&self) {
        self.shutdown.set(true);
    }

    /// Requests a forced shutdown. C++ sets `haltRequested_` to
    /// `SHUTDOWN_FORCE`.
    pub fn request_force_shutdown(&self) {
        self.shutdown.set(true);
    }
}

impl Default for DownloadEngine {
    fn default() -> Self {
        DownloadEngine::new(Options::new())
    }
}