use anyhow::{Context, Result};
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::path::Path;
use std::time::Duration;
use tokio::time::sleep;

pub struct Downloader {
    client: reqwest::Client,
    download_path: std::path::PathBuf,
    workers: usize,
    delay: Duration,
}

impl Downloader {
    pub fn new(
        download_path: impl AsRef<Path>,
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
            download_path: download_path.as_ref().to_path_buf(),
            workers,
            delay: Duration::from_millis(delay_ms),
        })
    }

    pub async fn download_all(&self, set_ids: &[i64], download_type: &str, skip_existing: bool) -> Result<()> {
        use futures::stream::{self, StreamExt};

        std::fs::create_dir_all(&self.download_path)?;

        // Filter out already downloaded beatmaps if skip_existing is enabled
        let set_ids_to_download: Vec<i64> = if skip_existing {
            println!("Checking download path: {:?}", self.download_path);
            let mut filtered = Vec::new();
            let mut skipped_count = 0;

            for &set_id in set_ids {
                if !beatmapset_exists(&self.download_path, set_id) {
                    filtered.push(set_id);
                } else {
                    skipped_count += 1;
                }
            }

            if skipped_count > 0 {
                println!("Skipping {} already downloaded beatmapsets", skipped_count);
            }
            if !filtered.is_empty() {
                println!("Will download {} beatmapsets", filtered.len());
            }

            filtered
        } else {
            set_ids.to_vec()
        };

        if set_ids_to_download.is_empty() {
            println!("All beatmapsets are already downloaded!");
            return Ok(());
        }

        let multi = MultiProgress::new();
        let main_pb = multi.add(ProgressBar::new(set_ids_to_download.len() as u64));
        main_pb.set_style(
            ProgressStyle::default_bar()
                .template("{msg} [{bar:40}] {pos}/{len}")
                .unwrap(),
        );
        main_pb.set_message("Download Progress");

        stream::iter(set_ids_to_download)
            .map(|set_id| {
                let client = self.client.clone();
                let download_path = self.download_path.clone();
                let pb = main_pb.clone();
                let delay = self.delay;
                let download_type = download_type.to_string();

                async move {
                    sleep(delay).await;

                    let result =
                        download_beatmapset(&client, set_id, &download_path, &download_type).await;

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
    download_path: &Path,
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
    let filepath = download_path.join(filename);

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

/// Check if a beatmapset already exists in the download directory
fn beatmapset_exists(download_path: &Path, set_id: i64) -> bool {
    if !download_path.exists() {
        return false;
    }

    let Ok(entries) = std::fs::read_dir(download_path) else {
        return false;
    };

    let set_id_str = set_id.to_string();

    for entry in entries.flatten() {
        if let Some(filename) = entry.file_name().to_str() {
            // Check if it's an .osz file and contains the set_id
            if filename.ends_with(".osz") && filename.contains(&set_id_str) {
                return true;
            }
        }
    }

    false
}
