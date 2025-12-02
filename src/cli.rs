use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "osu-collection-manager")]
#[command(about = "osu! collection manager", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Download missing beatmaps from collection
    #[command(alias = "d")]
    Download {
        /// types: full, novideo, mini
        #[arg(short, long, default_value = "novideo")]
        r#type: String,

        /// Number of concurrent downloads
        #[arg(short, long, default_value_t = 5)]
        workers: usize,

        /// Download delay (milliseconds)
        #[arg(short, long, default_value_t = 1000)]
        delay: u64,

        /// Skip already downloaded beatmaps
        #[arg(short = 's', long)]
        skip_existing: bool,
    },

    /// Show statistics about osu! collection databases
    #[command(alias = "s")]
    Stats,

    /// List missing beatmaps
    #[command(alias = "l")]
    List,

    /// Remove missing beatmap hashes from collection.db
    #[command(alias = "r")]
    Remove {
        #[command(subcommand)]
        action: RemoveAction,
    },
}

#[derive(Subcommand)]
pub enum RemoveAction {
    /// Remove by beatmapset ID(s)
    ById {
        /// Beatmapset IDs to remove (comma-separated or multiple arguments)
        #[arg(required = true)]
        ids: Vec<i64>,
    },

    /// Remove by number range from list output
    Range {
        /// Range specification (e.g., "1-5", "3,7,9", "1-5,10-15")
        #[arg(required = true)]
        range: String,
    },

    /// Remove all missing beatmap hashes
    All {
        /// Skip confirmation prompt
        #[arg(short, long)]
        yes: bool,
    },

    /// Remove hashes that are not found in API
    NotFound {
        /// Skip confirmation prompt
        #[arg(short, long)]
        yes: bool,
    },
}
