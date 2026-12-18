//! Announcement tier and announce-list infrastructure.
//!
//! Migrated from aria2 `AnnounceTier.h`/`AnnounceTier.cc` and
//! `AnnounceList.h`/`AnnounceList.cc`.

use std::collections::VecDeque;

/// Announce event types, mirroring the C++ `AnnounceTier::AnnounceEvent` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnnounceEvent {
    #[default]
    Started,
    StartedAfterCompletion,
    Downloading,
    Stopped,
    Completed,
    Seeding,
    Halted,
}

/// A single announce tier containing tracker URLs and the current event.
///
/// Mirrors the C++ `AnnounceTier` class.
#[derive(Debug, Clone)]
pub struct AnnounceTier {
    /// The current announce event for this tier.
    pub event: AnnounceEvent,
    /// The tracker URLs in this tier.
    pub urls: VecDeque<String>,
}

impl AnnounceTier {
    /// Creates a new tier with the given URLs and default event (Started).
    pub fn new(urls: VecDeque<String>) -> Self {
        Self {
            event: AnnounceEvent::Started,
            urls,
        }
    }

    /// Advances the event to the next state after a successful announce.
    ///
    /// Mirrors the C++ `AnnounceTier::nextEvent`.
    pub fn next_event(&mut self) {
        match self.event {
            AnnounceEvent::Started => self.event = AnnounceEvent::Downloading,
            AnnounceEvent::StartedAfterCompletion => self.event = AnnounceEvent::Seeding,
            AnnounceEvent::Stopped => self.event = AnnounceEvent::Halted,
            AnnounceEvent::Completed => self.event = AnnounceEvent::Seeding,
            _ => {}
        }
    }

    /// Advances the event if the current event is after Started.
    ///
    /// Mirrors the C++ `AnnounceTier::nextEventIfAfterStarted`.
    pub fn next_event_if_after_started(&mut self) {
        match self.event {
            AnnounceEvent::Stopped => self.event = AnnounceEvent::Halted,
            AnnounceEvent::Completed => self.event = AnnounceEvent::Seeding,
            _ => {}
        }
    }
}

/// Manages a list of announce tiers and tracks the current position.
///
/// Mirrors the C++ `AnnounceList` class.
#[derive(Debug, Clone)]
pub struct AnnounceList {
    tiers: Vec<AnnounceTier>,
    current_tier_idx: Option<usize>,
    current_tracker_idx: Option<usize>,
    current_tracker_initialized: bool,
}

impl AnnounceList {
    /// Creates an empty announce list.
    pub fn new() -> Self {
        Self {
            tiers: Vec::new(),
            current_tier_idx: None,
            current_tracker_idx: None,
            current_tracker_initialized: false,
        }
    }

    /// Creates an announce list from a nested vector of tracker URLs.
    ///
    /// Each inner `Vec<String>` represents a tier of tracker URLs.
    pub fn from_announce_list(announce_list: &[Vec<String>]) -> Self {
        let mut tiers = Vec::new();
        for tier_urls in announce_list {
            if !tier_urls.is_empty() {
                tiers.push(AnnounceTier::new(tier_urls.iter().cloned().collect()));
            }
        }
        let mut result = Self {
            tiers,
            current_tier_idx: None,
            current_tracker_idx: None,
            current_tracker_initialized: false,
        };
        result.reset_iterator();
        result
    }

    /// Creates an announce list from a single URL.
    pub fn from_single_url(url: &str) -> Self {
        let mut tiers = Vec::new();
        tiers.push(AnnounceTier::new(vec![url.to_string()].into()));
        let mut result = Self {
            tiers,
            current_tier_idx: None,
            current_tracker_idx: None,
            current_tracker_initialized: false,
        };
        result.reset_iterator();
        result
    }

    /// Creates an announce list from pre-built tiers.
    pub fn from_tiers(tiers: Vec<AnnounceTier>) -> Self {
        let mut result = Self {
            tiers,
            current_tier_idx: None,
            current_tracker_idx: None,
            current_tracker_initialized: false,
        };
        result.reset_iterator();
        result
    }

    /// Resets the internal iterators to the beginning.
    fn reset_iterator(&mut self) {
        if !self.tiers.is_empty() {
            self.current_tier_idx = Some(0);
            if !self.tiers[0].urls.is_empty() {
                self.current_tracker_idx = Some(0);
                self.current_tracker_initialized = true;
            } else {
                self.current_tracker_initialized = false;
            }
        } else {
            self.current_tier_idx = None;
            self.current_tracker_idx = None;
            self.current_tracker_initialized = false;
        }
    }

    /// Returns the number of tiers.
    pub fn count_tier(&self) -> usize {
        self.tiers.len()
    }

    /// Returns the current announce URL, or empty string if not initialized.
    pub fn get_announce(&self) -> String {
        if self.current_tracker_initialized {
            if let (Some(tier_idx), Some(tracker_idx)) = (self.current_tier_idx, self.current_tracker_idx) {
                if tier_idx < self.tiers.len() && tracker_idx < self.tiers[tier_idx].urls.len() {
                    return self.tiers[tier_idx].urls[tracker_idx].clone();
                }
            }
        }
        String::new()
    }

    /// Returns the current event string.
    pub fn get_event_string(&self) -> &'static str {
        if self.current_tracker_initialized {
            if let Some(tier_idx) = self.current_tier_idx {
                if tier_idx < self.tiers.len() {
                    match self.tiers[tier_idx].event {
                        AnnounceEvent::Started | AnnounceEvent::StartedAfterCompletion => "started",
                        AnnounceEvent::Stopped => "stopped",
                        AnnounceEvent::Completed => "completed",
                        _ => "",
                    }
                } else {
                    ""
                }
            } else {
                ""
            }
        } else {
            ""
        }
    }

    /// Returns the current announce event.
    pub fn get_event(&self) -> AnnounceEvent {
        if self.current_tracker_initialized {
            if let Some(tier_idx) = self.current_tier_idx {
                if tier_idx < self.tiers.len() {
                    return self.tiers[tier_idx].event;
                }
            }
        }
        AnnounceEvent::Started
    }

    /// Sets the event for the current tier.
    pub fn set_event(&mut self, event: AnnounceEvent) {
        if self.current_tracker_initialized {
            if let Some(tier_idx) = self.current_tier_idx {
                if tier_idx < self.tiers.len() {
                    self.tiers[tier_idx].event = event;
                }
            }
        }
    }

    /// Called when an announce succeeds. Promotes the current tracker to the
    /// front of its tier and resets to the first tier.
    pub fn announce_success(&mut self) {
        if self.current_tracker_initialized {
            if let (Some(tier_idx), Some(tracker_idx)) = (self.current_tier_idx, self.current_tracker_idx) {
                if tier_idx < self.tiers.len() && tracker_idx < self.tiers[tier_idx].urls.len() {
                    self.tiers[tier_idx].next_event();
                    if let Some(url) = self.tiers[tier_idx].urls.remove(tracker_idx) {
                        self.tiers[tier_idx].urls.push_front(url);
                    }
                    self.current_tier_idx = Some(0);
                    self.current_tracker_idx = Some(0);
                }
            }
        }
    }

    /// Called when an announce fails. Advances to the next tracker or tier.
    pub fn announce_failure(&mut self) {
        if self.current_tracker_initialized {
            if let (Some(tier_idx), Some(tracker_idx)) = (self.current_tier_idx, self.current_tracker_idx) {
                if tier_idx < self.tiers.len() {
                    let next_tracker = tracker_idx + 1;
                    if next_tracker < self.tiers[tier_idx].urls.len() {
                        // Move to next tracker in current tier
                        self.current_tracker_idx = Some(next_tracker);
                    } else {
                        // Move to next tier
                        self.tiers[tier_idx].next_event_if_after_started();
                        let next_tier = tier_idx + 1;
                        if next_tier < self.tiers.len() {
                            self.current_tier_idx = Some(next_tier);
                            self.current_tracker_idx = Some(0);
                        } else {
                            // All tiers failed
                            self.current_tracker_initialized = false;
                        }
                    }
                }
            }
        }
    }

    /// Returns true if all tiers have failed.
    pub fn all_tiers_failed(&self) -> bool {
        !self.current_tracker_initialized
    }

    /// Resets the tier state, allowing announces to proceed again.
    pub fn reset_tier(&mut self) {
        self.reset_iterator();
    }

    /// Counts the number of tiers that accept stopped events.
    pub fn count_stopped_allowed_tier(&self) -> usize {
        self.tiers
            .iter()
            .filter(|tier| tier.event == AnnounceEvent::Downloading
                || tier.event == AnnounceEvent::Stopped
                || tier.event == AnnounceEvent::Completed
                || tier.event == AnnounceEvent::Seeding)
            .count()
    }

    /// Counts the number of tiers that accept completed events.
    pub fn count_completed_allowed_tier(&self) -> usize {
        self.tiers
            .iter()
            .filter(|tier| tier.event == AnnounceEvent::Downloading
                || tier.event == AnnounceEvent::Completed)
            .count()
    }

    /// Returns true if the current tier accepts stopped events.
    pub fn current_tier_accepts_stopped_event(&self) -> bool {
        if self.current_tracker_initialized {
            if let Some(tier_idx) = self.current_tier_idx {
                if tier_idx < self.tiers.len() {
                    return self.tiers[tier_idx].event == AnnounceEvent::Downloading
                        || self.tiers[tier_idx].event == AnnounceEvent::Stopped
                        || self.tiers[tier_idx].event == AnnounceEvent::Completed
                        || self.tiers[tier_idx].event == AnnounceEvent::Seeding;
                }
            }
        }
        false
    }

    /// Returns true if the current tier accepts completed events.
    pub fn current_tier_accepts_completed_event(&self) -> bool {
        if self.current_tracker_initialized {
            if let Some(tier_idx) = self.current_tier_idx {
                if tier_idx < self.tiers.len() {
                    return self.tiers[tier_idx].event == AnnounceEvent::Downloading
                        || self.tiers[tier_idx].event == AnnounceEvent::Completed;
                }
            }
        }
        false
    }

    /// Moves to the next tier that accepts stopped events.
    ///
    /// Uses a two-stage search: first from current position to end, then
    /// from beginning to current position.
    pub fn move_to_stopped_allowed_tier(&mut self) {
        if self.tiers.is_empty() {
            return;
        }

        let current = self.current_tier_idx.unwrap_or(0);
        let len = self.tiers.len();

        // First pass: from current to end
        for i in current..len {
            if self.tiers[i].event == AnnounceEvent::Downloading
                || self.tiers[i].event == AnnounceEvent::Stopped
                || self.tiers[i].event == AnnounceEvent::Completed
                || self.tiers[i].event == AnnounceEvent::Seeding {
                self.current_tier_idx = Some(i);
                self.current_tracker_idx = Some(0);
                return;
            }
        }

        // Second pass: from beginning to current (wrapped)
        for i in 0..current {
            if self.tiers[i].event == AnnounceEvent::Downloading
                || self.tiers[i].event == AnnounceEvent::Stopped
                || self.tiers[i].event == AnnounceEvent::Completed
                || self.tiers[i].event == AnnounceEvent::Seeding {
                self.current_tier_idx = Some(i);
                self.current_tracker_idx = Some(0);
                return;
            }
        }
    }

    /// Moves to the next tier that accepts completed events.
    ///
    /// Uses a two-stage search: first from current position to end, then
    /// from beginning to current position.
    pub fn move_to_completed_allowed_tier(&mut self) {
        if self.tiers.is_empty() {
            return;
        }

        let current = self.current_tier_idx.unwrap_or(0);
        let len = self.tiers.len();

        // First pass: from current to end
        for i in current..len {
            if self.tiers[i].event == AnnounceEvent::Downloading
                || self.tiers[i].event == AnnounceEvent::Completed {
                self.current_tier_idx = Some(i);
                self.current_tracker_idx = Some(0);
                return;
            }
        }

        // Second pass: from beginning to current (wrapped)
        for i in 0..current {
            if self.tiers[i].event == AnnounceEvent::Downloading
                || self.tiers[i].event == AnnounceEvent::Completed {
                self.current_tier_idx = Some(i);
                self.current_tracker_idx = Some(0);
                return;
            }
        }
    }

    /// Shuffles all URLs in each tier.
    pub fn shuffle(&mut self) {
        use rand::seq::SliceRandom;
        let mut rng = rand::thread_rng();
        for tier in &mut self.tiers {
            tier.urls.make_contiguous().shuffle(&mut rng);
        }
    }
}

impl Default for AnnounceList {
    fn default() -> Self {
        Self::new()
    }
}