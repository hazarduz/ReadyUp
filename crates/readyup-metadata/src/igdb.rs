use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use readyup_core::{CoreError, CoreResult, Game, MetadataProvider, MetadataRecord};
use serde::Deserialize;

const TOKEN_URL: &str = "https://id.twitch.tv/oauth2/token";
const IGDB_URL: &str = "https://api.igdb.com/v4/games";

struct CachedToken {
    token: String,
    expires_at: Instant,
}

/// Descriptions/publisher/developer via IGDB, which authenticates through a
/// Twitch app-access token. Optional — requires `igdb_client_id`/
/// `igdb_client_secret` in settings.
pub struct IgdbProvider {
    client_id: String,
    client_secret: String,
    client: reqwest::Client,
    token: Mutex<Option<CachedToken>>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
}

#[derive(Deserialize)]
struct IgdbGame {
    name: Option<String>,
    summary: Option<String>,
    involved_companies: Option<Vec<IgdbInvolvedCompany>>,
}

#[derive(Deserialize)]
struct IgdbInvolvedCompany {
    company: Option<IgdbCompany>,
    publisher: Option<bool>,
    developer: Option<bool>,
}

#[derive(Deserialize)]
struct IgdbCompany {
    name: Option<String>,
}

impl IgdbProvider {
    pub fn new(client_id: String, client_secret: String) -> Self {
        Self {
            client_id,
            client_secret,
            client: reqwest::Client::new(),
            token: Mutex::new(None),
        }
    }

    async fn access_token(&self) -> CoreResult<String> {
        if let Some(cached) = self.token.lock().unwrap().as_ref() {
            if cached.expires_at > Instant::now() {
                return Ok(cached.token.clone());
            }
        }

        let response: TokenResponse = self
            .client
            .post(TOKEN_URL)
            .query(&[
                ("client_id", self.client_id.as_str()),
                ("client_secret", self.client_secret.as_str()),
                ("grant_type", "client_credentials"),
            ])
            .send()
            .await
            .map_err(|e| CoreError::Provider(e.to_string()))?
            .json()
            .await
            .map_err(|e| CoreError::Provider(e.to_string()))?;

        let token = response.access_token.clone();
        *self.token.lock().unwrap() = Some(CachedToken {
            token: response.access_token,
            // Refresh a little early to avoid races right at expiry.
            expires_at: Instant::now()
                + Duration::from_secs(response.expires_in.saturating_sub(60)),
        });
        Ok(token)
    }
}

#[async_trait]
impl MetadataProvider for IgdbProvider {
    fn name(&self) -> &'static str {
        "igdb"
    }

    async fn enrich(&self, game: &Game) -> CoreResult<MetadataRecord> {
        let token = self.access_token().await?;
        let query = format!(
            "search \"{}\"; fields name,summary,involved_companies.company.name,involved_companies.publisher,involved_companies.developer; limit 1;",
            game.title.replace('"', "'")
        );

        let results: Vec<IgdbGame> = self
            .client
            .post(IGDB_URL)
            .header("Client-ID", &self.client_id)
            .bearer_auth(token)
            .body(query)
            .send()
            .await
            .map_err(|e| CoreError::Provider(e.to_string()))?
            .json()
            .await
            .map_err(|e| CoreError::Provider(e.to_string()))?;

        let Some(hit) = results.into_iter().next() else {
            return Ok(MetadataRecord {
                provider_name: self.name().to_string(),
                confidence: 0.0,
                ..Default::default()
            });
        };

        let mut publisher = None;
        let mut developer = None;
        for involved in hit.involved_companies.unwrap_or_default() {
            let Some(company_name) = involved.company.and_then(|c| c.name) else {
                continue;
            };
            if involved.publisher.unwrap_or(false) {
                publisher.get_or_insert(company_name.clone());
            }
            if involved.developer.unwrap_or(false) {
                developer.get_or_insert(company_name);
            }
        }

        Ok(MetadataRecord {
            provider_name: self.name().to_string(),
            confidence: 0.7,
            title: hit.name,
            description: hit.summary,
            publisher,
            developer,
            tags: Vec::new(),
            art: Vec::new(),
        })
    }
}
