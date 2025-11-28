<!-- Markdownlint-disable MD028 MD033 -->

# ROCM - Rust osu! Collection Manager

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.70+-orange.svg)](https://www.rust-lang.org/)

A concise and efficient tool for managing osu! collections, detecting and downloading missing beatmaps, delete missing beatmaps from collection.db (TODO). Using Sayobot as download source with multi-threaded support.

collection.db originally stores beatmap hashes, and removes them when you remove beatmaps from one collection in osu! client, but does not remove them if you delete beatmaps directly. This leads to missing beatmaps in your collections.

ROCM helps you

- analyze your collection.db file.
- identify and download these missing beatmaps efficiently.
- delete missing beatmaps from collection.db (TODO).
- Select part of collections to download/delete missing beatmaps (TODO).

## ✨ Features

- 🚀 Built on [osynic_osudb](https://github.com/osynicite/osynic_osudb) high-performance parser
- 📊 Automatic analysis of osu!.db and collection.db
- 🔍 Precise identification of missing beatmaps in collections
- ⚡ Async concurrent downloads with rate limiting
- 📈 Real-time progress display

## 📦 Installation

```bash
git clone https://github.com/yourusername/osu-collection-manager
cd osu-collection-manager
cargo build --release
```

## ⚙️ Configuration

Create `config.toml` in the project root or `<your-config-path>/ROCM/`:

```toml
osu_path = "C:/osu!"                    # osu! installation path
osu_api_token = "your_api_token_here"   # osu! API Token (v1)
proxy = "http://127.0.0.1:7890"         # Optional: proxy address
workers = 5                              # Optional: concurrent downloads
delay_ms = 1000                          # Optional: download delay (ms)
download_dir = "D:/osu!/Songs"           # Optional: download directory (defaults to <osu_path>/Songs)
```

**Configuration File Path**:

| Platform | Value | Example |
|---|---|---|
| Linux | `$XDG_CONFIG_HOME` or `$HOME`/.config | /home/alice/.config |
| macOS | `$HOME`/Library/Application Support | /Users/Alice/Library/Application Support |
| Windows | `{FOLDERID_RoamingAppData}` | C:\Users\Alice\AppData\Roaming |

**How to Get API Token**: osu! website → Account Settings → OAuth → Legacy API → Create new application

> [!IMPORTANT]
> REMEMBER: DO NOT SHARE YOUR API TOKEN WITH ANYONE ELSE.

> [!NOTE]
>
> Valid osu! API Token required to fetch beatmap info from hashes
>
> Download source is Sayobot, fast access in China
>
> Set reasonable workers and delay to avoid rate limiting

## 🚀 Usage

### View Statistics

```bash
cargo run -- stats
```

### List Missing Beatmaps

```bash
cargo run -- list
```

### Download Missing Beatmaps

```bash
# Download three types of beatmaps
cargo run -- download --type <full|novideo|mini>

# Custom workers and delay
cargo run -- download --type novideo --workers 10 --delay 500
```

## 📝 Example Output

```plaintext
osu! path: "C:\\osu!"
Loading osu!.db...
Local beatmaps: 15432
Loading collection.db...
Collection beatmaps: 2847
Missing beatmaps: 156

Fetching beatmapset IDs via API...
Need to download 89 beatmapsets

Download progress [████████████████████████████] 89/89
Download complete
```

## 🛠️ Command Line Options

```plaintext
osu-collection-manager <COMMAND>

Commands:
  stats     Display statistics
  list      List missing beatmaps
  download  Download missing beatmaps
  help      Print help information

Global Options:
  -h, --help  Show help information

Download Command Options:
  -t, --type <TYPE>        Download type: full, novideo, mini [default: novideo]
  -w, --workers <WORKERS>  Concurrent downloads [default: 5]
  -d, --delay <DELAY>      Download delay in ms [default: 1000]
  -h, --help               Show help information for download command typically
```

## Project Structure

```plaintext
  src/
  ├── main.rs          # Entry point and main workflow
  ├── api.rs           # API client
  ├── cli.rs           # Command line argument definitions
  ├── config.rs        # Configuration management
  ├── db.rs            # Database operations
  ├── downloader.rs    # Download functionality
  └── helpers.rs       # Helper functions
```

## 🙏 Acknowledgments

- [osynic_osudb](https://github.com/osynicite/osynic_osudb) - Excellent osu!/collection/scores db parser library
- [Sayobot](https://osu.sayobot.cn/) - Beatmap download service provider

## TODO

- [x] Add more detailed output for the List command.
- [x] Add configuration option for path to downloaded beatmaps.
- [x] Fix -h command - moved workers and delay options to download subcommand.
- [x] Enrich find_osu_path function to cover more installation scenarios (e.g. different OS).
- [ ] Add command to remove missing beatmaps from collection.db.
- [ ] Add option to backup collection.db before making changes.
- [ ] for download command:
  - [ ] Add option to verify downloaded beatmaps.
  - [ ] Add option to skip already downloaded beatmaps.
  - [ ] Add option to configure download url (for mirrors).
