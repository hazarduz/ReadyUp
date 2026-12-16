use std::time::Duration;

use readyup_core::{Game, GameField, MetadataProvider, MetadataRecord};

/// Per-provider timeout so a slow/offline API never blocks the local
/// heuristic pass or the rest of the enrichment pipeline.
const PROVIDER_TIMEOUT: Duration = Duration::from_secs(8);

/// Runs every registered provider concurrently and merges their records
/// into `game` in place: for each field, the highest-confidence non-empty
/// value wins, and any field the user has manually edited
/// (`manually_edited_fields`) is never touched.
pub struct MetadataAggregator {
    providers: Vec<Box<dyn MetadataProvider>>,
}

impl MetadataAggregator {
    pub fn new(providers: Vec<Box<dyn MetadataProvider>>) -> Self {
        Self { providers }
    }

    pub async fn enrich(&self, game: &mut Game) {
        let mut records: Vec<MetadataRecord> = Vec::new();
        let futures = self.providers.iter().map(|provider| {
            let game = &*game;
            async move {
                match tokio::time::timeout(PROVIDER_TIMEOUT, provider.enrich(game)).await {
                    Ok(Ok(record)) => Some(record),
                    Ok(Err(err)) => {
                        tracing::warn!(provider = provider.name(), error = %err, "metadata provider failed");
                        None
                    }
                    Err(_) => {
                        tracing::warn!(provider = provider.name(), "metadata provider timed out");
                        None
                    }
                }
            }
        });

        for record in futures::future::join_all(futures)
            .await
            .into_iter()
            .flatten()
        {
            records.push(record);
        }

        merge_records(game, &records);
    }
}

fn merge_records(game: &mut Game, records: &[MetadataRecord]) {
    if let Some(new_title) = merge_text_field(
        &game.title,
        game.manually_edited_fields.contains(&GameField::Title),
        records
            .iter()
            .filter_map(|r| r.title.as_ref().map(|v| (v, r.confidence))),
    ) {
        game.title = new_title;
    }

    apply_optional(
        &mut game.description,
        game.manually_edited_fields
            .contains(&GameField::Description),
        records
            .iter()
            .filter_map(|r| r.description.as_ref().map(|v| (v.clone(), r.confidence))),
    );
    apply_optional(
        &mut game.publisher,
        game.manually_edited_fields.contains(&GameField::Publisher),
        records
            .iter()
            .filter_map(|r| r.publisher.as_ref().map(|v| (v.clone(), r.confidence))),
    );
    apply_optional(
        &mut game.developer,
        game.manually_edited_fields.contains(&GameField::Developer),
        records
            .iter()
            .filter_map(|r| r.developer.as_ref().map(|v| (v.clone(), r.confidence))),
    );

    if !game.manually_edited_fields.contains(&GameField::Tags) {
        let mut merged_tags: Vec<String> = game.tags.clone();
        for record in records {
            for tag in &record.tags {
                if !merged_tags.contains(tag) {
                    merged_tags.push(tag.clone());
                }
            }
        }
        game.tags = merged_tags;
    }

    for record in records {
        for art in &record.art {
            let field = match art.asset_type {
                readyup_core::ArtAssetType::Icon => GameField::Icon,
                readyup_core::ArtAssetType::Banner => GameField::Banner,
                readyup_core::ArtAssetType::BoxArt => GameField::BoxArt,
                readyup_core::ArtAssetType::Background => GameField::Background,
            };
            if game.manually_edited_fields.contains(&field) {
                continue;
            }
            if game.art_of(art.asset_type).is_none() {
                game.set_art(art.clone());
            }
        }
    }
}

/// Picks the highest-confidence non-empty value and returns it (does not
/// mutate `current`; the caller decides how to apply it) since `String`
/// fields that are never `Option` (like `title`) need different handling
/// than `Option<String>` fields.
fn merge_text_field<'a>(
    current: &str,
    locked: bool,
    candidates: impl Iterator<Item = (&'a String, f32)>,
) -> Option<String> {
    if locked {
        return None;
    }
    let mut best: Option<(&str, f32)> = None;
    for (value, confidence) in candidates {
        if value.trim().is_empty() {
            continue;
        }
        if best.map(|(_, c)| confidence > c).unwrap_or(true) {
            best = Some((value, confidence));
        }
    }
    match best {
        Some((value, _)) if value != current => Some(value.to_string()),
        _ => None,
    }
}

fn apply_optional(
    current: &mut Option<String>,
    locked: bool,
    candidates: impl Iterator<Item = (String, f32)>,
) {
    if locked {
        return;
    }
    let mut best: Option<(String, f32)> = None;
    for (value, confidence) in candidates {
        if value.trim().is_empty() {
            continue;
        }
        if best.as_ref().map(|(_, c)| confidence > *c).unwrap_or(true) {
            best = Some((value, confidence));
        }
    }
    if let Some((value, _)) = best {
        *current = Some(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use readyup_core::{CoreResult, GameSource};

    struct StubProvider(MetadataRecord);

    #[async_trait]
    impl MetadataProvider for StubProvider {
        fn name(&self) -> &'static str {
            "stub"
        }
        async fn enrich(&self, _game: &Game) -> CoreResult<MetadataRecord> {
            Ok(self.0.clone())
        }
    }

    #[tokio::test]
    async fn merges_higher_confidence_description() {
        let mut game = Game::new("Celeste", "C:/g/Celeste.exe", "C:/g", GameSource::Manual);
        let aggregator = MetadataAggregator::new(vec![Box::new(StubProvider(MetadataRecord {
            provider_name: "igdb".into(),
            confidence: 0.7,
            description: Some("A climbing game.".into()),
            ..Default::default()
        }))]);

        aggregator.enrich(&mut game).await;
        assert_eq!(game.description.as_deref(), Some("A climbing game."));
    }

    #[tokio::test]
    async fn never_overwrites_manually_edited_field() {
        let mut game = Game::new("Celeste", "C:/g/Celeste.exe", "C:/g", GameSource::Manual);
        game.description = Some("My own description".into());
        game.mark_edited(GameField::Description);

        let aggregator = MetadataAggregator::new(vec![Box::new(StubProvider(MetadataRecord {
            provider_name: "igdb".into(),
            confidence: 0.9,
            description: Some("Overwritten?".into()),
            ..Default::default()
        }))]);

        aggregator.enrich(&mut game).await;
        assert_eq!(game.description.as_deref(), Some("My own description"));
    }
}
