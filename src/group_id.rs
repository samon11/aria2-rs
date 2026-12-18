//! Migrated from aria2 `GroupId.h`.
//!
//! [`GroupId`] provides unique identifiers for download groups. Each group ID
//! is a 64-bit value that can be represented as a 16-character hex string.
//!
//! The set of currently-allocated IDs is kept in thread-local storage so that
//! tests running in parallel under `cargo test` do not race on shared state.

use std::cell::RefCell;
use std::collections::BTreeSet;

thread_local! {
    static SET: RefCell<BTreeSet<A2Gid>> = RefCell::new(BTreeSet::new());
}

/// The numeric type used for group IDs (equivalent to `a2_gid_t`).
pub type A2Gid = u64;

/// Error codes returned by [`GroupId`] operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupIdError {
    /// The hex string is invalid (wrong length or non-hex characters).
    Invalid,
    /// The prefix matches more than one existing group.
    NotUnique,
    /// No group matches the given prefix.
    NotFound,
}

/// A unique group identifier.
#[derive(Debug, Clone)]
pub struct GroupId {
    numeric_id: A2Gid,
}

/// Returns the numeric value of a hex digit, or `None` if `c` is not a hex
/// digit (mirrors `util::hexCharToUInt`, where 255 signals "invalid").
fn hex_char_to_uint(c: u8) -> Option<u32> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u32),
        b'a'..=b'f' => Some((c - b'a' + 10) as u32),
        b'A'..=b'F' => Some((c - b'A' + 10) as u32),
        _ => None,
    }
}

impl GroupId {
    /// Creates a new unique group ID.
    ///
    /// Returns `None` if the ID pool is exhausted (should not happen in
    /// practice with 64-bit IDs).
    pub fn create() -> Option<Self> {
        loop {
            let mut buf = [0u8; 8];
            crate::util::generate_random_data(&mut buf);
            let n = u64::from_le_bytes(buf);
            if n != 0 && !SET.with(|s| s.borrow().contains(&n)) {
                SET.with(|s| {
                    s.borrow_mut().insert(n);
                });
                return Some(GroupId { numeric_id: n });
            }
        }
    }

    /// Imports an existing numeric ID as a group.
    ///
    /// Returns `None` if the ID is already in use or is zero (which is
    /// reserved as the "no group" sentinel).
    pub fn import(numeric_id: A2Gid) -> Option<Self> {
        if numeric_id == 0 {
            return None;
        }
        let inserted = SET.with(|s| s.borrow_mut().insert(numeric_id));
        if inserted {
            Some(GroupId { numeric_id })
        } else {
            None
        }
    }

    /// Returns the numeric ID of this group.
    pub fn get_numeric_id(&self) -> A2Gid {
        self.numeric_id
    }

    /// Clears all registered group IDs (for testing).
    pub fn clear() {
        SET.with(|s| s.borrow_mut().clear());
    }

    /// Converts a 16-character hex string to a numeric group ID.
    ///
    /// Returns `Err(GroupIdError::Invalid)` if the string is not exactly 16
    /// hex characters or represents zero.
    pub fn to_numeric_id(hex_str: &str) -> Result<A2Gid, GroupIdError> {
        let bytes = hex_str.as_bytes();
        let mut p: A2Gid = 0;
        for &c in bytes {
            match hex_char_to_uint(c) {
                Some(v) => {
                    p <<= 4;
                    p |= v as A2Gid;
                }
                None => return Err(GroupIdError::Invalid),
            }
        }
        if p == 0 || bytes.len() != std::mem::size_of::<A2Gid>() * 2 {
            return Err(GroupIdError::Invalid);
        }
        Ok(p)
    }

    /// Expands a prefix to a unique full 16-character hex group ID.
    ///
    /// Returns `Err(GroupIdError::NotUnique)` if the prefix matches more than
    /// one registered group, `Err(GroupIdError::NotFound)` if no group matches,
    /// or `Err(GroupIdError::Invalid)` if the prefix is malformed.
    pub fn expand_unique(prefix: &str) -> Result<A2Gid, GroupIdError> {
        let bytes = prefix.as_bytes();
        let i = bytes.len();
        if i == 0 || i > std::mem::size_of::<A2Gid>() * 2 {
            return Err(GroupIdError::Invalid);
        }
        let mut p: A2Gid = 0;
        for &c in bytes {
            match hex_char_to_uint(c) {
                Some(v) => {
                    p <<= 4;
                    p |= v as A2Gid;
                }
                None => return Err(GroupIdError::Invalid),
            }
        }
        let shift = 64 - i * 4;
        p <<= shift;
        // mask keeps the high i*4 bits.
        let mask: A2Gid = if shift == 64 {
            0
        } else {
            u64::MAX - ((1u64 << shift) - 1)
        };

        SET.with(|s| {
            let set = s.borrow();
            let mut it = set.range(p..).filter(|&&g| (g & mask) == p);
            match it.next() {
                None => Err(GroupIdError::NotFound),
                Some(&n) => {
                    if it.next().is_some() {
                        Err(GroupIdError::NotUnique)
                    } else {
                        Ok(n)
                    }
                }
            }
        })
    }

    /// Returns the 16-character lowercase hex representation of `id`.
    ///
    /// The C++ original byte-swaps to network order then hex-encodes, which on
    /// a little-endian machine is equivalent to plain big-endian hex.
    pub fn to_hex(id: A2Gid) -> String {
        format!("{:016x}", id)
    }

    /// Returns the first 6 characters of the hex representation of `id`.
    pub fn to_abbrev_hex(id: A2Gid) -> String {
        Self::to_hex(id).chars().take(6).collect()
    }
}