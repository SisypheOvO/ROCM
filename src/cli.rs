use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "osu-collection-manager")]
#[command(about = "osu! collection manager", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Number of concurrent downloads
    #[arg(short, long, default_value_t = 5)]
    pub workers: usize,

    /// Download delay (milliseconds)
    #[arg(short, long, default_value_t = 1000)]
    pub delay: u64,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Download missing beatmaps from collection
    Download {
        /// types: full, novideo, mini
        #[arg(short, long, default_value = "novideo")]
        r#type: String,
    },

    /// Show statistics about osu! collection databases
    Stats,

    /// List missing beatmaps
    List,
}
