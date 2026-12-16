use async_trait::async_trait;
use readyup_core::ArtProvider;
use readyup_core::{ArtAssetType, ArtCandidate, CoreError, CoreResult};
use serde::Deserialize;

const BASE_URL: &str = "https://www.steamgriddb.com/api/v2";

pub struct SteamGridDbProvider {
    api_key: String,
    client: reqwest::Client,
}

impl SteamGridDbProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
        }
    }

    fn dimension_for(asset_type: ArtAssetType) -> &'static str {
        // SteamGridDB endpoint segments per art category (their "grids"
        // endpoint also serves box art/banners depending on dimension
        // filters; icons and heroes have their own endpoints).
        match asset_type {
            ArtAssetType::Icon => "icons",
            ArtAssetType::Banner => "grids",
            ArtAssetType::BoxArt => "grids",
            ArtAssetType::Background => "heroes",
        }
    }
}

#[derive(Deserialize)]
struct SearchResponse {
    data: Vec<SearchHit>,
}

#[derive(Deserialize)]
struct SearchHit {
    id: u64,
}

#[derive(Deserialize)]
struct AssetResponse {
    data: Vec<AssetHit>,
}

#[derive(Deserialize)]
struct AssetHit {
    url: String,
    thumb: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

#[async_trait]
impl ArtProvider for SteamGridDbProvider {
    fn name(&self) -> &'static str {
        "steamgriddb"
    }

    async fn search(&self, query: &str, asset_type: ArtAssetType) -> CoreResult<Vec<ArtCandidate>> {
        let search_url = format!("{BASE_URL}/search/autocomplete/{}", urlencoding_lite(query));
        let search: SearchResponse = self
            .client
            .get(search_url)
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(|e| CoreError::Provider(e.to_string()))?
            .json()
            .await
            .map_err(|e| CoreError::Provider(e.to_string()))?;

        let Some(game_id) = search.data.first().map(|hit| hit.id) else {
            return Ok(Vec::new());
        };

        let endpoint = Self::dimension_for(asset_type);
        let assets_url = format!("{BASE_URL}/{endpoint}/game/{game_id}");
        let assets: AssetResponse = self
            .client
            .get(assets_url)
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(|e| CoreError::Provider(e.to_string()))?
            .json()
            .await
            .map_err(|e| CoreError::Provider(e.to_string()))?;

        Ok(assets
            .data
            .into_iter()
            .map(|hit| ArtCandidate {
                thumbnail_url: hit.thumb.unwrap_or_else(|| hit.url.clone()),
                full_url: hit.url,
                width: hit.width,
                height: hit.height,
                source: "steamgriddb".to_string(),
            })
            .collect())
    }
}

/// Minimal percent-encoding for the search query path segment, avoiding a
/// dependency on a full URL-encoding crate for this one call site.
fn urlencoding_lite(input: &str) -> String {
    input
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
