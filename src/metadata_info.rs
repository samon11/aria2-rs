//! Migrated from aria2 `MetadataInfo.h` / `MetadataInfo.cc`.
//!
//! [`MetadataInfo`] describes the metadata a download was derived from: for
//! BitTorrent/Metalink downloads it carries the GID of the metadata download
//! (the .torrent/.meta4 file download) and the URI it came from. A
//! default-constructed instance has no GID and is "data only" (C++
//! `dataOnly()` returns `!gid_`).

/// Metadata about the source of a download's metadata (C++ `MetadataInfo`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MetadataInfo {
    /// The GID of the metadata download; `None` for data-only instances
    /// (C++ `gid_`, a `shared_ptr<GroupId>`).
    gid: Option<u64>,
    /// The URI the metadata was loaded from (C++ `uri_`).
    uri: String,
}

impl MetadataInfo {
    /// Creates a MetadataInfo with the given GID and URI.
    ///
    /// Mirrors the C++ `MetadataInfo(const std::shared_ptr<GroupId>&, const
    /// std::string&)` constructor.
    pub fn new(gid: u64, uri: &str) -> Self {
        MetadataInfo {
            gid: Some(gid),
            uri: uri.to_string(),
        }
    }

    /// Returns true when this instance carries no GID.
    ///
    /// Mirrors the C++ `MetadataInfo::dataOnly` (`!gid_`). A data-only
    /// instance is created by [`Default`](std::default::Default::default),
    /// mirroring the C++ default constructor `MetadataInfo()`.
    pub fn data_only(&self) -> bool {
        self.gid.is_none()
    }

    /// Returns the numeric GID, if any.
    ///
    /// The C++ `MetadataInfo::getGID` asserts that the GID is set; this port
    /// returns `None` instead of panicking (callers that require a GID have
    /// already checked [`data_only`](Self::data_only)).
    pub fn get_gid(&self) -> Option<u64> {
        self.gid
    }

    /// Returns the URI the metadata was loaded from.
    ///
    /// Mirrors the C++ `MetadataInfo::getUri`.
    pub fn get_uri(&self) -> &str {
        &self.uri
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_data_only() {
        let mi = MetadataInfo::default();
        assert!(mi.data_only());
        assert_eq!(mi.get_gid(), None);
        assert_eq!(mi.get_uri(), "");
    }

    #[test]
    fn test_with_gid_and_uri() {
        let mi = MetadataInfo::new(0x1234, "http://example.org/x.torrent");
        assert!(!mi.data_only());
        assert_eq!(mi.get_gid(), Some(0x1234));
        assert_eq!(mi.get_uri(), "http://example.org/x.torrent");
    }
}