use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Deserialize, Clone)]
struct BeatmapInfo {
    beatmapset_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
}

#[derive(Debug, Clone)]
pub struct BeatmapDetail {
    pub beatmapset_id: i64,
    pub title: String,
    pub artist: String,
}

pub struct OsuApiClient {
    client: reqwest::Client,
    token: String,
}

impl OsuApiClient {
    pub fn new(token: String, proxy: Option<String>) -> Result<Self> {
        let mut builder = reqwest::Client::builder();

        if let Some(proxy_url) = proxy {
            builder = builder.proxy(reqwest::Proxy::all(&proxy_url).context("Invalid proxy URL")?);
        }

        Ok(Self {
            client: builder.build()?,
            token,
        })
    }

    /// Get beatmapset ID by beatmap hash
    pub async fn get_beatmapset_id(&self, hash: &str) -> Result<Option<i64>> {
        let url = format!(
            "https://osu.ppy.sh/api/get_beatmaps?k={}&h={}",
            self.token, hash
        );

        let response: Vec<BeatmapInfo> = self.client.get(&url).send().await?.json().await?;

        Ok(response.first().and_then(|b| b.beatmapset_id.parse().ok()))
    }

    /// Get full beatmap details by beatmap hash
    pub async fn get_beatmap_detail(&self, hash: &str) -> Result<Option<BeatmapDetail>> {
        let url = format!(
            "https://osu.ppy.sh/api/get_beatmaps?k={}&h={}",
            self.token, hash
        );

        let response: Vec<BeatmapInfo> = self.client.get(&url).send().await?.json().await?;

        Ok(response.first().and_then(|info| {
            info.beatmapset_id.parse::<i64>().ok().map(|id| BeatmapDetail {
                beatmapset_id: id,
                title: info.title.clone(),
                artist: info.artist.clone(),
            })
        }))
    }

    /// Batch get beatmapset IDs
    pub async fn batch_get_beatmapset_ids(&self, hashes: &[String]) -> HashMap<i64, Vec<String>> {
        use futures::stream::{self, StreamExt};

        let results = stream::iter(hashes)
            .map(|hash| async move {
                let set_id = self.get_beatmapset_id(hash).await.ok().flatten();
                (hash.clone(), set_id)
            })
            .buffer_unordered(10)
            .collect::<Vec<_>>()
            .await;

        let mut map = HashMap::new();
        for (hash, set_id) in results {
            if let Some(id) = set_id {
                map.entry(id).or_insert_with(Vec::new).push(hash);
            }
        }
        map
    }
}

#[cfg(test)]
mod tests {
    /// Integration test to inspect raw API response
    ///
    /// Run with: (PowerShell) $env:OSU_API_TOKEN="your_token_here"; cargo test test_inspect_api_response -- --ignored --nocapture
    ///
    /// Run with: (Linux/Bash) OSU_API_TOKEN="your_token_here" cargo test test_inspect_api_response -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn test_inspect_api_response() {
        let token = std::env::var("OSU_API_TOKEN")
            .expect("OSU_API_TOKEN environment variable not set");

        let client = reqwest::Client::new();
        let test_hash = "c8f08438204abfcdd1a748ebfae67421";

        let url = format!(
            "https://osu.ppy.sh/api/get_beatmaps?k={}&h={}",
            token, test_hash
        );

        println!("Fetching URL: https://osu.ppy.sh/api/get_beatmaps?k=***&h={}", test_hash);

        let response = client.get(&url).send().await.expect("Request failed");
        let status = response.status();
        let body = response.text().await.expect("Failed to read response body");

        println!("\nHTTP Status: {}", status);
        println!("\nRaw JSON Response:");
        println!("{}", body);

        // Try to pretty print the JSON
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) {
            println!("\nPretty JSON:");
            println!("{}", serde_json::to_string_pretty(&json).unwrap());
        }
    }
}
