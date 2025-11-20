mod api;
mod cli;
mod config;
mod db;
mod downloader;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};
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
            for hash in &missing {
                println!("{}", hash);
            }
        }

        Commands::Download { r#type } => {
            download_missing(&config, &missing, &r#type, cli.workers, cli.delay).await?;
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
        downloader::Downloader::new(config.songs_path(), config.proxy.clone(), workers, delay)?;

    downloader.download_all(&set_ids, download_type).await?;

    Ok(())
}
