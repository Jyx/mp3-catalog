# MP3 Catalog

A Rust CLI tool that scans MP3 files in a directory and generates a beautiful, dark-themed HTML catalog with card-based layout. Also exports M3U playlists.

## Features

- **Card-based layout**: Beautiful responsive grid displaying album artwork and track information
- **Dark theme**: Modern dark gradient design with purple/blue accents
- **Interactive filtering**: Search tracks, filter by artist and genre
- **M3U playlist export**: Standard playlist format for media players
- **Cover art support**: Displays embedded album artwork
- **Statistics**: Shows total tracks, duration, artists, and albums

## Installation

```bash
# Clone or copy the project
cd mp3-catalog

# Build in release mode
cargo build --release

# The binary will be at target/release/mp3-catalog
```

## Usage

```bash
# Scan current directory and generate catalog in ./mp3-catalog
./mp3-catalog

# Specify input and output directories
./mp3-catalog --input /path/to/music --output /path/to/output

# Extract and embed cover art
./mp3-catalog --extract-covers

# Skip M3U playlist generation
./mp3-catalog --no-m3u
```

## Output

The tool generates:
- `index.html` - Beautiful HTML catalog with search and filters
- `playlist.m3u` - M3U playlist file (unless `--no-m3u` is used)
- `covers/` - Directory with extracted cover art (if `--extract-covers` is used)

## Metadata Extracted

- Title
- Artist
- Album
- Year
- Genre
- Duration
- Track number
- Cover art

## License

MIT
