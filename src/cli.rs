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
    },

    /// Show statistics about osu! collection databases
    #[command(alias = "s")]
    Stats,

    /// List missing beatmaps
    #[command(alias = "l")]
    List,
}
