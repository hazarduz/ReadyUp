use async_trait::async_trait;
use readyup_core::{CoreResult, Game, MetadataProvider, MetadataRecord};

/// Offline metadata: currently a light confidence-floor pass so the
/// aggregator always has at least one record to merge even fully offline.
/// Icon extraction is exposed separately as [`extract_icon_bytes`] (rather
/// than folded into `MetadataRecord`, which has no raw-bytes field) so the
/// aggregator can hand the bytes straight to `readyup_data::ArtCache`
/// without a redundant round-trip through disk.
pub struct LocalHeuristicProvider;

#[async_trait]
impl MetadataProvider for LocalHeuristicProvider {
    fn name(&self) -> &'static str {
        "local-heuristics"
    }

    async fn enrich(&self, _game: &Game) -> CoreResult<MetadataRecord> {
        Ok(MetadataRecord {
            provider_name: self.name().to_string(),
            confidence: 0.4,
            ..Default::default()
        })
    }
}

/// Extracts the icon bytes embedded in a game's executable, if any.
pub async fn extract_icon_bytes(exe_path: &str) -> Option<Vec<u8>> {
    let exe_path = exe_path.to_string();
    tokio::task::spawn_blocking(move || {
        crate::icon_extract::extract_png(std::path::Path::new(&exe_path))
    })
    .await
    .unwrap_or(None)
}
