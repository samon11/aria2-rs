// DHT constants - migrated from aria2 DHTConstants.h

/// DHT ID length in bytes
pub const DHT_ID_LENGTH: usize = 20;

/// DHT transaction ID length in bytes
pub const DHT_TRANSACTION_ID_LENGTH: usize = 4;

/// DHT version
pub const DHT_VERSION: u16 = 3;

/// Default DHT message timeout in seconds
pub const DHT_MESSAGE_TIMEOUT: u64 = 10;

/// DHT node contact interval in seconds (15 minutes)
pub const DHT_NODE_CONTACT_INTERVAL: u64 = 900;

/// DHT bucket refresh interval in seconds (15 minutes)
pub const DHT_BUCKET_REFRESH_INTERVAL: u64 = 900;

/// DHT bucket refresh check interval in seconds (5 minutes)
pub const DHT_BUCKET_REFRESH_CHECK_INTERVAL: u64 = 300;

/// DHT peer announce purge interval in seconds (30 minutes)
pub const DHT_PEER_ANNOUNCE_PURGE_INTERVAL: u64 = 1800;

/// DHT peer announce interval in seconds (15 minutes)
pub const DHT_PEER_ANNOUNCE_INTERVAL: u64 = 900;

/// DHT peer announce check interval in seconds (5 minutes)
pub const DHT_PEER_ANNOUNCE_CHECK_INTERVAL: u64 = 300;

/// DHT token update interval in seconds (10 minutes)
pub const DHT_TOKEN_UPDATE_INTERVAL: u64 = 600;

/// Address family: IPv4.
///
/// Mirrors the C++ AF_INET usage in DHT messages. The numeric value is
/// platform-specific in C++; these constants exist so migrated tests and
/// stubs can pass a family value around portably.
pub const AF_INET: i32 = 2;

/// Address family: IPv6.
pub const AF_INET6: i32 = 10;

/// Length of a packed IPv4 endpoint (4 bytes address + 2 bytes port).
pub const COMPACT_LEN_IPV4: usize = 6;

/// Length of a packed IPv6 endpoint (16 bytes address + 2 bytes port).
pub const COMPACT_LEN_IPV6: usize = 18;