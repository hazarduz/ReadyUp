//! `readyup-core` — domain models and service contracts shared by every
//! other ReadyUp crate. Contains no platform-specific (Windows) APIs and no
//! I/O; everything else depends on this crate, never the reverse.

pub mod models;
pub mod scan_cache;
pub mod traits;

pub use models::*;
pub use scan_cache::{ScanCache, ScanCacheEntry};
pub use traits::*;
