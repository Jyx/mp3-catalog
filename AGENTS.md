# AGENTS.md - Coding Guidelines for MP3 Catalog

## Project Overview

A Rust CLI tool that generates HTML catalogs and M3U playlists from MP3, ogg and similar files. Features an web server for playback from a web-browser.

## Build Commands

```bash
# Full build with formatting and linting, always use this!
make all                    # Format + clippy + build + install

# Direct cargo commands
cargo build --release       # Build release binary
cargo run -- [args]         # Run with arguments
cargo test                  # Run all tests
cargo test <test_name>      # Run single test
cargo fmt                   # Format code
cargo clippy --release      # Run linter
```

## Code Style Guidelines

### Imports

Order imports in three groups separated by blank lines:
1. Standard library (`std::`)
2. External crates
3. Internal modules (`crate::`)

```rust
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::models::Track;
```

### Naming Conventions

- **Types**: PascalCase (`Track`, `Database`, `Cache`)
- **Functions/Variables**: snake_case (`scan_directory`, `track_number`)
- **Constants**: UPPER_SNAKE_CASE (`CACHE_VERSION`)
- **Modules**: snake_case (`html_generator`, `m3u_generator`)
- **Struct fields**: snake_case
- **CLI args**: snake_case with hyphens in CLI (`no_m3u` → `--no-m3u`)

### Types and Error Handling

- Use `anyhow::Result<T>` for error propagation
- Add context to errors: `.context("message")` or `.with_context(|| format!("..."))`
- Use `Option<T>` for nullable fields
- Use `#[derive(Debug, Clone)]` for data structs
- Use `#[derive(Serialize, Deserialize)]` for JSON/cache types

### Function Style

- Keep functions focused and under 50 lines when possible
- Document public APIs with `///` doc comments
- Use early returns for error cases
- Prefer functional style (iterators) over loops when clear

```rust
/// Parse an MP3 file and extract metadata
pub fn parse_mp3(path: &Path) -> Result<Track> {
    let filename = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    // ...
}
```

### Async Patterns

- Use `#[tokio::main]` for async main
- Return `Result<()>` from async functions
- Use `Arc<AppState>` for shared state
- Handlers return `Result<Json<T>, StatusCode>`

### Database (SQLite)

- Use rusqlite with bundled feature
- Use `?1`, `?2` for parameterized queries (not `$1`)
- Use `params![]` macro for query parameters
- Include proper indexes on searchable columns

### CLI Design

- Use clap derive macros for argument parsing
- Provide sensible defaults
- Use kebab-case for long args (`--extract-covers`)
- Use short single-letter flags where appropriate (`-p`, `-s`)
- Configuration persists to `~/.config/mp3-catalog/config.toml`
- CLI flags override saved configuration values

### CLI Parameters (clap)

Implemented flags:
- `-i, --input <PATH>` - Source directory
- `-o, --output <PATH>` - Output directory
- `--generate-m3u` - Generate playlist
- `--extract-covers` - Extract album artwork
- `-t, --traverse` - Recursive subdirectory scanning
- `-s, --serve` - Start HTTP server
- `-p, --port <PORT>` - Server port (default: 8080)
- `--force-refresh` - Force re-parse, ignore cache
- `--serve-only` - Skip parsing, serve existing
- `-j, --threads <N>` - Parallel threads
- `--background-scan` - Scan while serving

## Architecture

- `main.rs` - CLI parsing and orchestration
- `config.rs` - Persistent configuration management
- `parser.rs` - Audio metadata extraction
- `models.rs` - Core data structures
- `db.rs` - SQLite database operations
- `scanner.rs` - Parallel file scanning
- `server.rs` - Axum HTTP server
- `html_generator.rs` - Static HTML generation
- `m3u_generator.rs` - Playlist generation

## Testing

```bash
# Run tests
cargo test

# Run specific test
cargo test test_name

# Run with output
cargo test -- --nocapture
```

## Code Review Checklist

- [ ] Code formatted with `cargo fmt`
- [ ] No clippy warnings or errors
- [ ] Error handling uses `anyhow::Result`
- [ ] Imports grouped correctly
- [ ] Public functions have doc comments
- [ ] Variable names are descriptive
- [ ] No unwrap() without justification
