use anyhow::Result;
use osynic_osudb::prelude::*;
use std::collections::HashSet;
use std::path::Path;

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
}
