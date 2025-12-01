use anyhow::{Context, Result};
use osynic_osudb::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub struct DatabaseManager;

impl DatabaseManager {
    /// Read all beatmap hashes from osu!.db
    pub fn load_osu_hashes(path: &Path) -> Result<HashSet<String>> {
        let osu_db = OsuDB::from_file(path)?;

        Ok(osu_db.beatmaps.into_iter().filter_map(|b| b.hash).collect())
    }

    /// Read all beatmap hashes from collection.db
    pub fn load_collection_hashes(path: &Path) -> Result<HashSet<String>> {
        let collection_db = CollectionDB::from_file(path)?;

        Ok(collection_db
            .collections
            .into_iter()
            .flat_map(|c| c.beatmap_hashes)
            .filter_map(|h| h)
            .collect())
    }

    /// Find missing beatmaps in collection
    pub fn find_missing_hashes(
        osu_hashes: &HashSet<String>,
        collection_hashes: &HashSet<String>,
    ) -> HashSet<String> {
        collection_hashes.difference(osu_hashes).cloned().collect()
    }

    /// Load collection.db for modification
    pub fn load_collection_db(path: &Path) -> Result<CollectionDB> {
        CollectionDB::from_file(path).context("Failed to load collection.db")
    }

    /// Remove specified hashes from collection.db
    pub fn remove_hashes_from_collections(
        collection_db: &mut CollectionDB,
        hashes_to_remove: &HashSet<String>,
    ) -> usize {
        let mut total_removed = 0;

        for collection in &mut collection_db.collections {
            let original_len = collection.beatmap_hashes.len();

            collection.beatmap_hashes.retain(|hash_opt| {
                if let Some(hash) = hash_opt {
                    !hashes_to_remove.contains(hash)
                } else {
                    true
                }
            });

            total_removed += original_len - collection.beatmap_hashes.len();
        }

        total_removed
    }

    /// Save collection.db to file
    pub fn save_collection_db(collection_db: &CollectionDB, path: &Path) -> Result<()> {
        collection_db
            .to_file(path)
            .context("Failed to save collection.db")
    }

    /// Create a backup of collection.db
    pub fn backup_collection_db(path: &Path) -> Result<PathBuf> {
        use std::fs;

        let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let backup_path = path.with_file_name(format!("collection.db.backup.{}", timestamp));

        fs::copy(path, &backup_path)
            .context("Failed to create backup")?;

        Ok(backup_path)
    }
}
