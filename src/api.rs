use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Deserialize)]
struct BeatmapInfo {
    beatmapset_id: String,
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
