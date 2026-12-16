use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Cached fingerprint of a scanned directory, used by `readyup-scanning` to
/// skip unchanged directories on subsequent scans. Persisted by
/// `readyup-data::ScanCacheStore`; this crate only defines the shape.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScanCacheEntry {
    pub modified_unix_secs: i64,
    pub entry_count: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanCache {
    pub directories: HashMap<String, ScanCacheEntry>,
}

impl ScanCache {
    /// Returns true (and records the new fingerprint) if `dir` has changed
    /// since the last scan, or hasn't been scanned before.
    pub fn mark_and_check_changed(
        &mut self,
        dir: &str,
        modified_unix_secs: i64,
        entry_count: u64,
    ) -> bool {
        let fresh = ScanCacheEntry {
            modified_unix_secs,
            entry_count,
        };
        let changed = self.directories.get(dir) != Some(&fresh);
        self.directories.insert(dir.to_string(), fresh);
        changed
    }
}
