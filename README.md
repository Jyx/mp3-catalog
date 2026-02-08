# MP3 Catalog

A Rust CLI tool that scans audio files (MP3, OGG, FLAC, etc.) and generates a HTML catalog with search, filtering, and playback capabilities. The tool allows for streaming directly from a web browser.

## Features

- Responsive card-based layout
- Real-time search and filtering by artist, genre
- HTTP server for streaming playback
- M3U playlist export
- User configuration
- Parallel scanning for performance
- Incremental updates (only changed files re-parsed)

## Installation

```bash
# Build from source
cd mp3-catalog
cargo build --release

# Or use this that will make some extra sanity checks
make all
```

The binary will be installed to `$HOME/bin/mp3-catalog`.

## Usage

```bash
# Scan current directory and generate catalog
mp3-catalog

# Specify input/output directories
mp3-catalog -i /path/to/music -o /path/to/output

# Start web server on port 8080
mp3-catalog -s -p 8080

# Full scan with all options
# -i is the source where the music is located
# -o is where the database etc is stored after scanning. If nothing is
#    provided, then it will be stored at $HOME/.config/mp3-catalog/
# -t mean traverse, i.e., search for new or updated content
mp3-catalog -i ~/Music -o ~/catalog -t -s
```

## CLI Options

| Option | Short | Description |
|--------|-------|-------------|
| `--input <PATH>` | `-i` | Source directory containing audio files (default: current directory) |
| `--output <PATH>` | `-o` | Output directory for generated files (default: ~/.config/mp3-catalog/) |
| `--generate-m3u` | | Generate M3U playlist file |
| `--extract-covers` | | Extract embedded cover art to covers/ directory |
| `--traverse` | `-t` | Scan subdirectories recursively |
| `--serve` | `-s` | Start HTTP server after generating catalog |
| `--port <PORT>` | `-p` | Server port (default: 8080) |
| `--force-refresh` | | Force full re-parse, ignore database cache |
| `--serve-only` | | Skip parsing, serve existing catalog (fastest restart) |
| `--threads <N>` | `-j` | Number of parallel scanning threads (default: number of CPUs) |
| `--background-scan` | | Scan in background while server runs |
| `--help` | `-h` | Print help |
| `--version` | `-V` | Print version |

## Configuration

Settings are persisted to `~/.config/mp3-catalog/config.toml`. CLI flags override saved configuration.

Example config:

```toml
input = "/home/user/Music"
output = "/home/user/catalog"
traverse = true
serve = true
port = 8080
extract_covers = true
generate_m3u = true
```

## Output

The tool generates in the output directory:

- `index.html` - HTML catalog with search and filters
- `playlist.m3u` - M3U playlist (if --generate-m3u used)
- `tracks.db` - SQLite database with track metadata

## Supported Formats

- MP3
- OGG/Vorbis
- FLAC
- M4A (AAC)
- WAV (metadata only)

## Web Server

When started with `--serve`, the HTTP server provides:

- Browse and search tracks via web interface
- Stream audio directly in browser
- REST API for track listing and playback
- Real-time scanning status (with --background-scan)

## License

MIT
