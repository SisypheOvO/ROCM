use anyhow::{Context, Result};
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::path::Path;
use std::time::Duration;
use tokio::time::sleep;

pub struct Downloader {
    client: reqwest::Client,
    songs_dir: std::path::PathBuf,
    workers: usize,
    delay: Duration,
}

impl Downloader {
    pub fn new(
        songs_dir: impl AsRef<Path>,
        proxy: Option<String>,
        workers: usize,
        delay_ms: u64,
    ) -> Result<Self> {
        let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(300));

        if let Some(proxy_url) = proxy {
            builder = builder.proxy(reqwest::Proxy::all(&proxy_url)?);
        }

        Ok(Self {
            client: builder.build()?,
            songs_dir: songs_dir.as_ref().to_path_buf(),
            workers,
            delay: Duration::from_millis(delay_ms),
        })
    }

    pub async fn download_all(&self, set_ids: &[i64], download_type: &str) -> Result<()> {
        use futures::stream::{self, StreamExt};

        std::fs::create_dir_all(&self.songs_dir)?;

        let multi = MultiProgress::new();
        let main_pb = multi.add(ProgressBar::new(set_ids.len() as u64));
        main_pb.set_style(
            ProgressStyle::default_bar()
                .template("{msg} [{bar:40}] {pos}/{len}")
                .unwrap(),
        );
        main_pb.set_message("Download Progress");

        stream::iter(set_ids)
            .map(|&set_id| {
                let client = self.client.clone();
                let songs_dir = self.songs_dir.clone();
                let pb = main_pb.clone();
                let delay = self.delay;
                let download_type = download_type.to_string();

                async move {
                    sleep(delay).await;

                    let result =
                        download_beatmapset(&client, set_id, &songs_dir, &download_type).await;

                    pb.inc(1);

                    if let Err(e) = &result {
                        eprintln!("Failed to download {}: {}", set_id, e);
                    }

                    result
                }
            })
            .buffer_unordered(self.workers)
            .collect::<Vec<_>>()
            .await;

        main_pb.finish_with_message("Download Complete");
        Ok(())
    }
}

async fn download_beatmapset(
    client: &reqwest::Client,
    set_id: i64,
    songs_dir: &Path,
    download_type: &str,
) -> Result<()> {
    let url = format!(
        "https://dl.sayobot.cn/beatmaps/download/{}/{}",
        download_type, set_id
    );

    let response = client.get(&url).send().await.context("Request failed")?;

    if !response.status().is_success() {
        anyhow::bail!("HTTP {}", response.status());
    }

    let filename = extract_filename(&response, set_id);
    let filepath = songs_dir.join(filename);

    let bytes = response.bytes().await?;
    tokio::fs::write(filepath, bytes).await?;

    Ok(())
}

fn sanitize_filename(filename: &str) -> String {
    // Replace Windows forbidden characters: < > : " / \ | ? *
    filename
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect()
}

fn extract_filename(response: &reqwest::Response, set_id: i64) -> String {
    let filename = response
        .headers()
        .get("content-disposition")
        .and_then(|v| v.to_str().ok())
        .and_then(|header| {
            // Try filename* first (RFC 5987 encoded)
            if let Some(encoded) = header.split("filename*=").nth(1) {
                let encoded = encoded.split(';').next().unwrap_or(encoded);
                // Remove utf-8'' prefix if present
                let encoded = encoded.trim_start_matches("utf-8''");
                return Some(urlencoding::decode(encoded).ok()?.into_owned());
            }

            // Fall back to filename
            if let Some(plain) = header.split("filename=").nth(1) {
                let plain = plain.split(';').next().unwrap_or(plain); 
                let plain = plain.trim_matches('"').trim();
                return Some(urlencoding::decode(plain).ok()?.into_owned());
            }

            None
        })
        .unwrap_or_else(|| format!("{}.osz", set_id));

    sanitize_filename(&filename)
}
