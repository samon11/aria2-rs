//! Migrated from aria2 `FeatureConfig.h`.
//!
//! Reports which optional features were compiled into the library and the
//! default port for common protocols.

/// Optional build-time features.
///
/// Mirrors the C++ `Feature` enum used by `strSupportedFeature`. Only the
/// variants exercised by the tests are listed here; the real migration will
/// add the remaining ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Feature {
    /// Asynchronous DNS resolution.
    AsyncDns,
    /// BitTorrent support.
    Bittorrent,
    /// Firefox3 cookie database support.
    Firefox3Cookie,
    /// GZip compression.
    GZip,
    /// HTTPS (TLS) support.
    Https,
    /// Message digests (always available).
    MessageDigest,
    /// Metalink support.
    Metalink,
    /// XML-RPC support.
    XmlRpc,
    /// SFTP support.
    Sftp,
    /// Sentinel value equal to the number of features. `strSupportedFeature`
    /// returns `None` for this value.
    MaxFeature,
}

/// Returns the default port for `protocol` (e.g. `"http"` -> 80).
///
/// Returns `0` for unknown protocols.
///
/// Mirrors the C++ `getDefaultPort` in FeatureConfig.cc.
pub fn get_default_port(protocol: &str) -> u16 {
    match protocol {
        "http" => 80,
        "https" => 443,
        "ftp" => 21,
        "sftp" => 22,
        _ => 0,
    }
}

/// Returns the human readable name of `feature`, or `None` if the feature is
/// not enabled / `feature` is [`Feature::MaxFeature`].
///
/// The C++ original returns a `const char*` which is `nullptr` when the
/// feature is unavailable; the Rust port uses [`Option`]. The C++ build
/// flags (ENABLE_BITTORRENT, HAVE_ZLIB, ENABLE_SSL, ...) map onto what this
/// crate actually provides: BitTorrent/Metalink/XML-RPC/GZip/Message Digest
/// are implemented, HTTPS is always considered available, and Firefox3
/// Cookie (needs SQLite) and SFTP (needs libssh2) are not linked in.
///
/// Mirrors the C++ `strSupportedFeature`.
pub fn str_supported_feature(feature: Feature) -> Option<&'static str> {
    match feature {
        Feature::AsyncDns => Some("Async DNS"),
        Feature::Bittorrent => Some("BitTorrent"),
        Feature::Firefox3Cookie => None,
        Feature::GZip => Some("GZip"),
        Feature::Https => Some("HTTPS"),
        Feature::MessageDigest => Some("Message Digest"),
        Feature::Metalink => Some("Metalink"),
        Feature::XmlRpc => Some("XML-RPC"),
        Feature::Sftp => None,
        Feature::MaxFeature => None,
    }
}

/// Returns a comma separated summary of the enabled features.
///
/// Mirrors the C++ `featureSummary`: the names of all supported features,
/// joined with `", "`, in enum order.
pub fn feature_summary() -> String {
    let mut parts = Vec::new();
    let all = [
        Feature::AsyncDns,
        Feature::Bittorrent,
        Feature::Firefox3Cookie,
        Feature::GZip,
        Feature::Https,
        Feature::MessageDigest,
        Feature::Metalink,
        Feature::XmlRpc,
        Feature::Sftp,
    ];
    for f in all {
        if let Some(name) = str_supported_feature(f) {
            parts.push(name);
        }
    }
    parts.join(", ")
}