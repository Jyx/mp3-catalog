# MP3 Catalog Makefile

.PHONY: all build install clean fmt clippy test

# Default target
all: fmt clippy build install

# Format code
fmt:
	@echo "Running cargo fmt..."
	cargo fmt

# Run clippy
clippy:
	@echo "Running cargo clippy..."
	cargo clippy --release 2>&1 | grep -v "^warning:" | head -20 || true

# Build release binary
build:
	@echo "Building release binary..."
	cargo build --release

# Install binary to $HOME/bin
install:
	@echo "Installing to $(HOME)/bin/mp3-catalog..."
	@cp target/release/mp3-catalog $(HOME)/bin/
	@echo "Done! Binary installed at $(HOME)/bin/mp3-catalog"

# Clean build artifacts
clean:
	@echo "Cleaning build artifacts..."
	cargo clean
	@echo "Cleaned!"

# Quick build without formatting/clippy (for development)
quick:
	@echo "Quick build..."
	cargo build --release
	@cp target/release/mp3-catalog $(HOME)/bin/
	@echo "Done!"

# Show help
help:
	@echo "MP3 Catalog Makefile"
	@echo ""
	@echo "Targets:"
	@echo "  all      - Format, run clippy, build and install (default)"
	@echo "  fmt      - Run cargo fmt"
	@echo "  clippy   - Run cargo clippy"
	@echo "  build    - Build release binary"
	@echo "  install  - Copy binary to \$$HOME/bin/"
	@echo "  clean    - Clean build artifacts"
	@echo "  quick    - Quick build without checks (for development)"
	@echo "  help     - Show this help"
