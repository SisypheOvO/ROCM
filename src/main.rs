mod api;
mod cli;
mod config;
mod db;
mod downloader;
mod helpers;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};
use helpers::truncate;
use tracing_subscriber;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let cli = Cli::parse();
    let config = config::Config::load()?;

    println!("osu! path: {:?}", config.osu_path);

    // Load databases
    println!("Loading osu!.db...");
    let osu_hashes = db::DatabaseManager::load_osu_hashes(&config.osu_db_path())?;
    println!("Local beatmaps: {} items", osu_hashes.len());

    println!("Loading collection.db...");
    let collection_hashes =
        db::DatabaseManager::load_collection_hashes(&config.collection_db_path())?;
    println!("Collection beatmaps: {} items", collection_hashes.len());

    // Find missing beatmaps
    let missing = db::DatabaseManager::find_missing_hashes(&osu_hashes, &collection_hashes);

    if missing.is_empty() {
        println!("No missing beatmaps!");
        return Ok(());
    }

    println!("Missing beatmaps: {} items", missing.len());
    match cli.command {
        Commands::Stats => {
            show_stats(&osu_hashes, &collection_hashes, &missing);
        }

        Commands::List => {
            list_missing(&config, &missing).await?;
        }

        Commands::Download { r#type, workers, delay } => {
            download_missing(&config, &missing, &r#type, workers, delay).await?;
        }
    }

    Ok(())
}

fn show_stats(
    osu: &std::collections::HashSet<String>,
    collection: &std::collections::HashSet<String>,
    missing: &std::collections::HashSet<String>,
) {
    println!("\n=== Statistics ===");
    println!("Local beatmaps: {}", osu.len());
    println!("Collection beatmaps: {}", collection.len());
    println!("Missing beatmaps: {}", missing.len());
    println!(
        "Coverage: {:.2}%",
        (collection.len() - missing.len()) as f64 / collection.len() as f64 * 100.0
    );
}

async fn list_missing(
    config: &config::Config,
    missing: &std::collections::HashSet<String>,
) -> Result<()> {
    use futures::stream::{self, StreamExt};

    let api_token = config
        .osu_api_token
        .as_ref()
        .expect("osu_api_token must be configured");

    println!("\nFetching beatmap details from API...");
    let api_client = api::OsuApiClient::new(api_token.clone(), config.proxy.clone())?;

    let missing_vec: Vec<_> = missing.iter().cloned().collect();
    let total = missing_vec.len();

    println!("\n{:<32} | {:<40} | {:<30} | {:<12}", "Hash", "Title", "Artist", "Beatmapset ID");
    println!("{}", "=".repeat(120));

    let mut found_count = 0;

    // Process requests in parallel but output as they complete
    let mut stream = stream::iter(missing_vec.iter())
        .map(|hash| {
            let api_client = &api_client;
            let hash = hash.clone();
            async move {
                let detail = api_client.get_beatmap_detail(&hash).await.ok().flatten();
                (hash, detail)
            }
        })
        .buffer_unordered(10);

    while let Some((hash, detail)) = stream.next().await {
        if let Some(detail) = detail {
            found_count += 1;
            println!(
                "{:<32} | {:<40} | {:<30} | {:<12}",
                hash,
                truncate(&detail.title, 40),
                truncate(&detail.artist, 30),
                detail.beatmapset_id
            );
        } else {
            println!(
                "{:<32} | {:<40} | {:<30} | {:<12}",
                hash,
                "(Not found in API)",
                "-",
                "-"
            );
        }
    }

    println!("\nTotal: {} beatmaps", total);
    println!("Found in API: {} beatmaps", found_count);

    Ok(())
}

async fn download_missing(
    config: &config::Config,
    missing: &std::collections::HashSet<String>,
    download_type: &str,
    workers: usize,
    delay: u64,
) -> Result<()> {
    let api_token = config
        .osu_api_token
        .as_ref()
        .expect("osu_api_token must be configured");

    println!("\nGetting beatmapset IDs via API...");
    let api_client = api::OsuApiClient::new(api_token.clone(), config.proxy.clone())?;

    let missing_vec: Vec<_> = missing.iter().cloned().collect();
    let set_map = api_client.batch_get_beatmapset_ids(&missing_vec).await;
    let set_ids: Vec<_> = set_map.keys().copied().collect();

    println!("Need to download {} beatmapsets", set_ids.len());

    let downloader =
        downloader::Downloader::new(config.download_path(), config.proxy.clone(), workers, delay)?;

    downloader.download_all(&set_ids, download_type).await?;

    Ok(())
}
