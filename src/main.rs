mod api;
mod cli;
mod config;
mod db;
mod downloader;
mod helpers;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands, RemoveAction};
use helpers::{parse_range, truncate};
use tracing_subscriber;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let cli = Cli::parse();
    let config = config::Config::load()?;

    println!("osu! path: {:?}", config.osu.path);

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

        Commands::Download {
            r#type,
            workers,
            delay,
        } => {
            download_missing(&config, &missing, &r#type, workers, delay).await?;
        }

        Commands::Remove { action } => {
            remove_hashes(&config, &missing, action).await?;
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
    use indicatif::{ProgressBar, ProgressStyle};
    use std::collections::HashMap;

    let api_token = config
        .osu
        .api_token
        .as_ref()
        .expect("osu_api_token must be configured");

    let api_client = api::OsuApiClient::new(api_token.clone(), config.network.proxy.clone())?;

    // Convert to vec and sort for consistent ordering across runs
    let mut missing_vec: Vec<_> = missing.iter().cloned().collect();
    missing_vec.sort();
    let total = missing_vec.len();

    // Create a single progress bar for overall progress
    let pb = ProgressBar::new(total as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("\n{msg} [{bar:40}] {pos}/{len}")
            .unwrap(),
    );
    pb.set_message("Fetching beatmap details from API");

    // Collect results with progress indication
    let mut results_map: HashMap<String, Option<api::BeatmapDetail>> = HashMap::new();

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
        results_map.insert(hash, detail);
        pb.inc(1);
    }

    pb.finish_with_message("Completed");

    // Now print the complete table in order
    println!(
        "\n{:<5} | {:<12} | {:<40} | {:<30} | {:<32}",
        "No.", "Beatmapset ID", "Title", "Artist", "Hash"
    );
    println!("{}", "=".repeat(125));

    let mut found_count = 0;
    for (idx, hash) in missing_vec.iter().enumerate() {
        let current_idx = idx + 1;
        if let Some(detail_opt) = results_map.get(hash) {
            if let Some(detail) = detail_opt {
                found_count += 1;
                println!(
                    "{:<5} | {:<12} | {:<40} | {:<30} | {:<32}",
                    current_idx,
                    detail.beatmapset_id,
                    truncate(&detail.title, 40),
                    truncate(&detail.artist, 30),
                    truncate(hash, 32)
                );
            } else {
                println!(
                    "{:<5} | {:<12} | {:<40} | {:<30} | {:<32}",
                    current_idx,
                    "(Not found)",
                    "-",
                    "-",
                    truncate(hash, 32)
                );
            }
        }
    }

    println!("\nTotal: {} beatmaps", total);
    println!("Found in API: {} beatmaps", found_count);
    println!("Not found: {} beatmaps", total - found_count);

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
        .osu
        .api_token
        .as_ref()
        .expect("osu_api_token must be configured");

    println!("\nGetting beatmapset IDs via API...");
    let api_client = api::OsuApiClient::new(api_token.clone(), config.network.proxy.clone())?;

    let mut missing_vec: Vec<_> = missing.iter().cloned().collect();
    missing_vec.sort();
    let set_map = api_client.batch_get_beatmapset_ids(&missing_vec).await;
    let set_ids: Vec<_> = set_map.keys().copied().collect();

    println!("Need to download {} beatmapsets", set_ids.len());

    let downloader =
        downloader::Downloader::new(config.download_path(), config.network.proxy.clone(), workers, delay)?;

    downloader.download_all(&set_ids, download_type).await?;

    Ok(())
}

async fn remove_hashes(
    config: &config::Config,
    missing: &std::collections::HashSet<String>,
    action: RemoveAction,
) -> Result<()> {
    use futures::stream::{self, StreamExt};

    let api_token = config
        .osu
        .api_token
        .as_ref()
        .expect("osu_api_token must be configured");

    // Determine which hashes to remove based on the action
    let hashes_to_remove: std::collections::HashSet<String> = match action {
        RemoveAction::ById { ids } => {
            use indicatif::{ProgressBar, ProgressStyle};

            let api_client = api::OsuApiClient::new(api_token.clone(), config.network.proxy.clone())?;

            let mut missing_vec: Vec<_> = missing.iter().cloned().collect();
            missing_vec.sort();
            let total = missing_vec.len();

            // Create progress bar
            let pb = ProgressBar::new(total as u64);
            pb.set_style(
                ProgressStyle::default_bar()
                    .template("\n{msg} [{bar:40}] {pos}/{len}")
                    .unwrap()
            );
            pb.set_message("Searching for beatmapset IDs in API");

            let mut hashes = std::collections::HashSet::new();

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
                    if ids.contains(&detail.beatmapset_id) {
                        hashes.insert(hash);
                    }
                }
                pb.inc(1);
            }

            pb.finish_with_message("Completed");

            if hashes.is_empty() {
                println!("No hashes found for the specified beatmapset IDs");
                return Ok(());
            }

            println!(
                "Found {} hashes for beatmapset IDs: {:?}",
                hashes.len(),
                ids
            );
            hashes
        }

        RemoveAction::Range { range } => {
            use indicatif::{ProgressBar, ProgressStyle};
            use std::collections::HashMap;

            let api_client = api::OsuApiClient::new(api_token.clone(), config.network.proxy.clone())?;

            let mut missing_vec: Vec<_> = missing.iter().cloned().collect();
            missing_vec.sort();
            let total = missing_vec.len();

            // Create progress bar
            let pb = ProgressBar::new(total as u64);
            pb.set_style(
                ProgressStyle::default_bar()
                    .template("\n{msg} [{bar:40}] {pos}/{len}")
                    .unwrap()
            );
            pb.set_message("Fetching beatmap details from API");

            // Collect results concurrently but maintain order (same as list command)
            let mut results_map: HashMap<String, Option<api::BeatmapDetail>> = HashMap::new();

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
                results_map.insert(hash, detail);
                pb.inc(1);
            }

            pb.finish_with_message("Completed");

            // Parse range string (e.g., "1-5", "3,7,9", "1-5,10-15")
            let indices = parse_range(&range)?;

            let mut hashes = std::collections::HashSet::new();

            for idx in indices {
                if idx > 0 && idx <= missing_vec.len() {
                    let hash = &missing_vec[idx - 1];
                    if let Some(detail_opt) = results_map.get(hash) {
                        if let Some(detail) = detail_opt {
                            println!(
                                "Adding entry #{}: {} - {} (beatmapset {})",
                                idx, detail.title, detail.artist, detail.beatmapset_id
                            );
                        } else {
                            println!("Adding entry #{}: not-found hash {}", idx, hash);
                        }
                        hashes.insert(hash.clone());
                    }
                } else {
                    println!(
                        "Warning: Index {} is out of range (1-{})",
                        idx,
                        missing_vec.len()
                    );
                }
            }

            if hashes.is_empty() {
                println!("No hashes found for the specified range");
                return Ok(());
            }

            println!("Total {} hashes to remove", hashes.len());
            hashes
        }

        RemoveAction::All { yes } => {
            if !yes {
                println!(
                    "\nThis will remove ALL {} missing beatmap hashes from collection.db",
                    missing.len()
                );
                print!("Are you sure? (y/N): ");
                use std::io::{self, Write};
                io::stdout().flush()?;

                let mut input = String::new();
                io::stdin().read_line(&mut input)?;

                if input.trim().to_lowercase() != "y" {
                    println!("Operation cancelled");
                    return Ok(());
                }
            }

            missing.clone()
        }

        RemoveAction::NotFound { yes } => {
            use indicatif::{ProgressBar, ProgressStyle};

            let api_client = api::OsuApiClient::new(api_token.clone(), config.network.proxy.clone())?;

            let mut missing_vec: Vec<_> = missing.iter().cloned().collect();
            missing_vec.sort();
            let total = missing_vec.len();

            // Create progress bar
            let pb = ProgressBar::new(total as u64);
            pb.set_style(
                ProgressStyle::default_bar()
                    .template("\n{msg} [{bar:40}] {pos}/{len}")
                    .unwrap()
            );
            pb.set_message("Identifying not-found hashes in API");

            let mut not_found_hashes = std::collections::HashSet::new();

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
                if detail.is_none() {
                    not_found_hashes.insert(hash);
                }
                pb.inc(1);
            }

            pb.finish_with_message("Completed");

            if not_found_hashes.is_empty() {
                println!("No not-found hashes to remove");
                return Ok(());
            }

            println!("Found {} hashes not in API", not_found_hashes.len());

            if !yes {
                print!("Remove these hashes? (y/N): ");
                use std::io::{self, Write};
                io::stdout().flush()?;

                let mut input = String::new();
                io::stdin().read_line(&mut input)?;

                if input.trim().to_lowercase() != "y" {
                    println!("Operation cancelled");
                    return Ok(());
                }
            }

            not_found_hashes
        }
    };

    // Create backup
    println!("\nCreating backup of collection.db...");
    let backup_path = db::DatabaseManager::backup_collection_db(&config.collection_db_path())?;
    println!("Backup created: {:?}", backup_path);

    // Load and modify collection.db
    println!("Loading collection.db...");
    let mut collection_db = db::DatabaseManager::load_collection_db(&config.collection_db_path())?;

    println!(
        "Removing {} unique beatmap hashes from all collections...",
        hashes_to_remove.len()
    );
    let total_entries_removed =
        db::DatabaseManager::remove_hashes_from_collections(&mut collection_db, &hashes_to_remove);

    if total_entries_removed == 0 {
        println!("No hashes were removed (they may not exist in any collection)");
        return Ok(());
    }

    // Save modified collection.db
    println!("Saving collection.db...");
    db::DatabaseManager::save_collection_db(&collection_db, &config.collection_db_path())?;

    println!(
        "\n✓ Successfully removed {} unique beatmap(s) from collection.db",
        hashes_to_remove.len()
    );
    println!(
        "  Total entries removed: {} (some beatmaps were in multiple collections)",
        total_entries_removed
    );
    println!("Backup saved to: {:?}", backup_path);

    Ok(())
}
