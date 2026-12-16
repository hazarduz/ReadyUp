//! `readyup-scanning` — drive/registry scanning, executable heuristics,
//! manual add, and the composite scan orchestrator. Depends only on
//! `readyup-core`; has no knowledge of the UI or of how its results are
//! persisted.

pub mod composite;
pub mod drive_scanner;
pub mod heuristics;
pub mod manual;
pub mod registry_scanner;

pub use composite::{scan_all, scan_streaming};
