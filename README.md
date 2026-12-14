# yt-downloader

A lightweight desktop YouTube downloader built with **Rust**, **Dioxus**, and **yt-dlp**.

## Features

- **Selectable Quality**: Download in Best available, 1080p (High), 720p (Medium), 480p (Low), or **Audio only (M4A)**.
- **Fast Parallel Downloads**: Downloads video and audio streams concurrently via `tokio::join!` before muxing with `ffmpeg`.
- **Automatic Binary Setup & Recovery**: Automatically provisions `yt-dlp` and `ffmpeg` in `libs/` on first run, and automatically updates `yt-dlp` and retries if YouTube extractor changes cause a fetch failure.
- **Safe File Handling**: Defaults to the sanitized video title when no filename is given, auto-appends `.mp4` / `.m4a`, deduplicates existing filenames (`video (1).mp4`) so `ffmpeg` never hangs on overwrite prompts, and cleans up temporary stream files even on failure.
- **Live Status & Error Feedback**: Displays each download stage (`Preparing`, `Fetching`, `Downloading`, `Combining`) and clear inline validation/error banners.

---

## Prerequisites

- [Rust](https://rustup.rs/) (edition 2024 / Rust 1.85+)
- **Optional** (for hot-reload development and packaging standalone apps):
  ```bash
  cargo install dioxus-cli
  ```

> `yt-dlp` and `ffmpeg` do **not** need to be installed globally—the app automatically downloads and manages them in the `libs/` directory.

---

## Running the App

### 1. Run Directly with Cargo

```bash
# Development build
cargo run

# Optimized release build
cargo run --release
```

### 2. Development Mode with Hot Reload (`dx`)

```bash
dx serve --platform desktop
```

---

## Usage Examples

1. **Download a video in best quality**:
   - Paste a YouTube URL (supports `youtube.com/watch`, `youtu.be`, `m.youtube.com`, `music.youtube.com`, and `youtube.com/shorts`).
   - Keep Quality set to **Best available** and leave **Output Filename** blank to save as `output/<Video Title>.mp4`.
2. **Download a smaller resolution (1080p / 720p / 480p)**:
   - Choose `1080p (High)`, `720p (Medium)`, or `480p (Low)` from the **Quality** dropdown.
3. **Extract audio only**:
   - Select **Audio only (M4A)** to download only the best audio stream without downloading or muxing video.
4. **Save to a custom folder and filename**:
   - Click **Browse...** next to **Output Directory** to choose a folder in Finder / Explorer (or type a path directly), and optionally enter an **Output Filename** (e.g. `my-clip.mp4`). If the directory doesn't exist yet, it will be created automatically.

---

## Wrapping Up as a Standalone Application

You can package `yt-downloader` into a native desktop application bundle using `dx bundle` (recommended, using Dioxus 0.6) or build a standalone binary.

### macOS (`.app` and `.dmg`)

```bash
# Build a macOS .app bundle
dx bundle --platform desktop --release --package-types macos --out-dir dist

# Build a distributable .dmg installer
dx bundle --platform desktop --release --package-types dmg --out-dir dist
```

Then open or copy `dist/YouTube Downloader.app` into `/Applications`.

> **Alternative with `cargo-bundle`** (uses `[package.metadata.bundle]` in `Cargo.toml`):
> ```bash
> cargo install cargo-bundle
> cargo bundle --release
> ```

### Windows (`.msi` / `.exe`)

```bash
# Windows MSI installer
dx bundle --platform desktop --release --package-types msi --out-dir dist

# Windows NSIS .exe installer
dx bundle --platform desktop --release --package-types nsis --out-dir dist
```

### Linux (`.deb`, `.rpm`, `.AppImage`)

```bash
# Debian / Ubuntu package
dx bundle --platform desktop --release --package-types deb --out-dir dist

# Fedora / RHEL package
dx bundle --platform desktop --release --package-types rpm --out-dir dist

# Portable AppImage
dx bundle --platform desktop --release --package-types appimage --out-dir dist
```

### Standalone Release Binary (No Installer)

If you just want a single executable binary without packaging an installer:

```bash
cargo build --release
./target/release/yt-downloader
```

---

## Testing & Linting

### Unit Tests (Fast, Offline)

Tests URL validation, filename sanitization, default directory resolution, filename deduplication, and quality parsing:

```bash
cargo test
```

### Real-Case Live Download Test (Network Required)

Downloads a short public YouTube video end-to-end into a temporary directory, verifies all download stages and output file size, and confirms no temporary files remain:

```bash
cargo test real_youtube_download_and_cleanup -- --ignored --nocapture
```

### Clippy Linting

```bash
cargo clippy --all-targets -- -D warnings
```

---

## Project Structure

```text
.
├── src/
│   ├── lib.rs           # Library exports for shared modules and integration tests
│   ├── main.rs          # Dioxus desktop UI, state management, and event handlers
│   └── downloader.rs    # Download pipeline, binary discovery, URL validation, and sanitization
├── tests/
│   ├── downloader_unit.rs  # Fast, offline unit tests
│   └── live_download.rs    # Ignored end-to-end live YouTube download test
├── assets/
│   ├── main.css         # Application stylesheet and animations
│   ├── icon.icns        # macOS Retina application icon
│   ├── icon.png         # 1024x1024 application icon
│   └── favicon.ico      # Multi-size favicon / Windows icon
├── libs/                # Auto-managed yt-dlp and ffmpeg binaries (gitignored)
├── output/              # Default download & cache directory (gitignored)
├── Cargo.toml           # Dependencies, features, and bundle metadata
└── Dioxus.toml          # Dioxus and bundle configuration
```

---

## Troubleshooting

- **YouTube fetch error (e.g. "The page needs to be reloaded" / SABR warning)**:
  The app automatically attempts to update `yt-dlp` and retry. You can also update the bundled binary manually:
  ```bash
  ./libs/yt-dlp -U
  ```
- **macOS says the `.app` is from an unidentified developer**:
  Right-click the `.app` and select **Open**, or remove the quarantine attribute for local builds:
  ```bash
  xattr -cr "dist/YouTube Downloader.app"
  ```

## License

See [LICENSE](LICENSE).
