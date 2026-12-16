//! `readyup-metadata` — local heuristics, icon extraction, SteamGridDB art
//! search, IGDB text metadata, and the aggregator that merges provider
//! output into a `Game` without ever clobbering a manually edited field.

pub mod aggregator;
pub mod icon_extract;
pub mod igdb;
pub mod local_provider;
pub mod steamgriddb;

pub use aggregator::MetadataAggregator;
pub use igdb::IgdbProvider;
pub use local_provider::{extract_icon_bytes, LocalHeuristicProvider};
pub use steamgriddb::SteamGridDbProvider;
