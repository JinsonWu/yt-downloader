use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use yt_dlp::Youtube;
use yt_dlp::fetcher::deps::{Libraries, LibraryInstaller};
use yt_dlp::model::format_selector::{VideoCodecPreference, VideoQuality};

const DEFAULT_OUTPUT_DIR: &str = "output";
const LIBRARIES_DIR: &str = "libs";
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(6000);

/// Returns a writable default output directory (`~/Downloads` when available, else `"output"`).
pub fn default_output_dir() -> PathBuf {
    if let Some(home) = user_home_dir() {
        let downloads = home.join("Downloads");
        if downloads.is_dir() {
            return downloads;
        }
        return home.join(DEFAULT_OUTPUT_DIR);
    }
    PathBuf::from(DEFAULT_OUTPUT_DIR)
}

/// Returns a writable directory for storing `yt-dlp` and `ffmpeg` binaries.
/// Uses local `./libs` if it already exists and is writable (e.g. dev mode),
/// otherwise falls back to the user's application support/data directory so
/// bundled `.app` / `.dmg` installs work when launched from `/Applications`.
pub fn resolve_libraries_dir() -> PathBuf {
    let local = PathBuf::from(LIBRARIES_DIR);
    if local.is_dir() && is_dir_writable(&local) {
        return local;
    }

    #[cfg(target_os = "macos")]
    if let Some(home) = user_home_dir() {
        return home
            .join("Library")
            .join("Application Support")
            .join("yt-downloader")
            .join(LIBRARIES_DIR);
    }

    #[cfg(target_os = "windows")]
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        if !local_app_data.trim().is_empty() {
            return PathBuf::from(local_app_data)
                .join("yt-downloader")
                .join(LIBRARIES_DIR);
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("yt-downloader").join(LIBRARIES_DIR);
            }
        }
        if let Some(home) = user_home_dir() {
            return home
                .join(".local")
                .join("share")
                .join("yt-downloader")
                .join(LIBRARIES_DIR);
        }
    }

    local
}

fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn is_dir_writable(dir: &Path) -> bool {
    std::fs::metadata(dir)
        .map(|m| !m.permissions().readonly())
        .unwrap_or(false)
}

fn executable_name(base: &str) -> String {
    if cfg!(target_os = "windows") {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

/// Searches `libs_dir`, bundled app resources, common system binary folders
/// (such as Homebrew on macOS, which GUI `.app` bundles do not inherit in `PATH`),
/// and `PATH` for an existing executable.
pub fn find_existing_binary(name: &str, libs_dir: &Path) -> Option<PathBuf> {
    let exe_name = executable_name(name);

    // 1. Primary libs directory
    let in_libs = libs_dir.join(&exe_name);
    if in_libs.is_file() {
        return Some(in_libs);
    }

    // 2. Next to current executable or inside macOS .app Contents/Resources/libs
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(exe_dir) = current_exe.parent() {
            let candidates = [
                exe_dir.join(&exe_name),
                exe_dir.join(LIBRARIES_DIR).join(&exe_name),
                exe_dir.join("../Resources").join(&exe_name),
                exe_dir.join("../Resources").join(LIBRARIES_DIR).join(&exe_name),
            ];
            for candidate in candidates {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    // 3. System PATH
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(&exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    // 4. Common platform install locations (GUI apps on macOS often have a minimal PATH)
    #[cfg(target_os = "macos")]
    let common_dirs = [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/opt/local/bin",
        "/usr/bin",
    ];
    #[cfg(all(unix, not(target_os = "macos")))]
    let common_dirs = ["/usr/local/bin", "/usr/bin", "/snap/bin"];
    #[cfg(target_os = "windows")]
    let common_dirs: [&str; 0] = [];

    for dir in common_dirs {
        let candidate = Path::new(dir).join(&exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

async fn ensure_libraries() -> Result<Libraries, String> {
    let libs_dir = resolve_libraries_dir();
    tokio::fs::create_dir_all(&libs_dir).await.map_err(|e| {
        format!(
            "Failed to create binaries directory '{}': {e}",
            libs_dir.display()
        )
    })?;

    let installer = LibraryInstaller::new(libs_dir.clone());

    let yt_dlp_path = match find_existing_binary("yt-dlp", &libs_dir) {
        Some(path) => path,
        None => installer.install_youtube(None).await.map_err(|e| {
            format!(
                "Could not find or download yt-dlp ({e}). Install it via Homebrew (`brew install yt-dlp`) or place it in '{}'.",
                libs_dir.display()
            )
        })?,
    };

    let ffmpeg_path = match find_existing_binary("ffmpeg", &libs_dir) {
        Some(path) => path,
        None => installer.install_ffmpeg(None).await.map_err(|e| {
            format!(
                "Could not find or download ffmpeg ({e}). Install it via Homebrew (`brew install ffmpeg`) or place it in '{}'.",
                libs_dir.display()
            )
        })?,
    };

    Ok(Libraries::new(yt_dlp_path, ffmpeg_path))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadQuality {
    Best,
    High1080p,
    Medium720p,
    Low480p,
    AudioOnly,
}

impl DownloadQuality {
    pub const ALL: [Self; 5] = [
        Self::Best,
        Self::High1080p,
        Self::Medium720p,
        Self::Low480p,
        Self::AudioOnly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Best => "Best",
            Self::High1080p => "1080p",
            Self::Medium720p => "720p",
            Self::Low480p => "480p",
            Self::AudioOnly => "Audio M4A",
        }
    }

    fn to_video_quality(self) -> Option<VideoQuality> {
        match self {
            Self::Best => Some(VideoQuality::Best),
            Self::High1080p => Some(VideoQuality::High),
            Self::Medium720p => Some(VideoQuality::Medium),
            Self::Low480p => Some(VideoQuality::Low),
            Self::AudioOnly => None,
        }
    }

    fn default_extension(self) -> &'static str {
        match self {
            Self::AudioOnly => "m4a",
            _ => "mp4",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadStage {
    PreparingBinaries,
    FetchingInfo,
    UpdatingDownloader,
    DownloadingStreams { title: String },
    CombiningStreams { title: String },
}

impl fmt::Display for DownloadStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PreparingBinaries => write!(f, "Preparing yt-dlp and ffmpeg..."),
            Self::FetchingInfo => write!(f, "Fetching video information..."),
            Self::UpdatingDownloader => write!(f, "Updating yt-dlp and retrying..."),
            Self::DownloadingStreams { title } => {
                write!(f, "Downloading \"{title}\"...")
            }
            Self::CombiningStreams { title } => {
                write!(f, "Combining audio & video for \"{title}\"...")
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub url: String,
    pub output_dir: String,
    pub output_file: String,
    pub quality: DownloadQuality,
}

#[derive(Debug, Clone)]
pub struct DownloadResult {
    pub title: String,
    pub output_path: PathBuf,
}

/// Validates that `input` is an HTTP(S) YouTube URL with a non-empty path.
pub fn is_valid_youtube_url(input: &str) -> bool {
    let trimmed = input.trim();
    let rest = if let Some(r) = trimmed.strip_prefix("https://") {
        r
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        r
    } else {
        return false;
    };

    if rest.is_empty() || rest.chars().any(char::is_whitespace) {
        return false;
    }

    let (host_and_port, path_and_query) = match rest.split_once('/') {
        Some((h, p)) => (h, p),
        None => return false,
    };

    let host = host_and_port
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    let is_youtube_host = matches!(
        host.as_str(),
        "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "music.youtube.com"
            | "youtu.be"
            | "www.youtu.be"
    );

    if !is_youtube_host {
        return false;
    }

    let path_only = path_and_query.split(['?', '#']).next().unwrap_or("");
    if host.ends_with("youtu.be") {
        !path_only.is_empty()
    } else {
        !path_and_query.trim_matches('/').is_empty()
    }
}

/// Sanitizes a filename (removing directory separators and filesystem-unsafe characters)
/// and ensures it has an appropriate extension.
pub fn resolve_filename(requested: &str, fallback_title: &str, default_ext: &str) -> String {
    let raw = if requested.trim().is_empty() {
        fallback_title
    } else {
        requested
    };

    let sanitized: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();

    let sanitized = sanitized.trim_matches(|c| c == '.' || c == ' ').to_string();
    let base = if sanitized.is_empty() {
        "video".to_string()
    } else {
        sanitized
    };

    let path = Path::new(&base);
    if path.extension().and_then(|e| e.to_str()).is_some_and(|e| !e.is_empty()) {
        base
    } else {
        format!("{base}.{default_ext}")
    }
}

/// Resolves the output directory, falling back to [`default_output_dir`] if blank.
pub fn resolve_output_dir(requested: &str) -> PathBuf {
    let trimmed = requested.trim();
    if trimmed.is_empty() {
        default_output_dir()
    } else {
        PathBuf::from(trimmed)
    }
}

/// Returns a filename inside `dir` that does not already exist on disk, avoiding
/// ffmpeg interactive overwrite prompts that would otherwise hang.
pub fn unique_filename_in_dir(dir: &Path, filename: &str) -> String {
    let candidate = dir.join(filename);
    if !candidate.exists() {
        return filename.to_string();
    }

    let path = Path::new(filename);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video");
    let ext = path.extension().and_then(|e| e.to_str());

    for index in 1..10_000 {
        let next_name = match ext {
            Some(ext) if !ext.is_empty() => format!("{stem} ({index}).{ext}"),
            _ => format!("{stem} ({index})"),
        };
        if !dir.join(&next_name).exists() {
            return next_name;
        }
    }

    filename.to_string()
}

/// Downloads a YouTube video (or audio-only stream) according to `request`, reporting
/// progress stages via `on_stage`.
pub async fn download_video(
    request: DownloadRequest,
    mut on_stage: impl FnMut(DownloadStage),
) -> Result<DownloadResult, String> {
    let url = request.url.trim().to_string();
    if !is_valid_youtube_url(&url) {
        return Err("Please enter a valid YouTube URL.".to_string());
    }

    let output_dir = resolve_output_dir(&request.output_dir);
    tokio::fs::create_dir_all(&output_dir)
        .await
        .map_err(|e| format!("Failed to create output directory '{}': {e}", output_dir.display()))?;

    on_stage(DownloadStage::PreparingBinaries);

    let libraries = ensure_libraries().await?;
    let mut fetcher = Youtube::new(libraries, &output_dir)
        .map_err(|e| format!("Failed to initialize downloader: {e}"))?;
    fetcher.with_timeout(DOWNLOAD_TIMEOUT);

    on_stage(DownloadStage::FetchingInfo);

    let video = match fetcher.fetch_video_infos(url.clone()).await {
        Ok(video) => video,
        Err(first_err) => {
            on_stage(DownloadStage::UpdatingDownloader);
            if fetcher.update_downloader().await.is_ok() {
                on_stage(DownloadStage::FetchingInfo);
                fetcher
                    .fetch_video_infos(url)
                    .await
                    .map_err(|e| format!("Failed to fetch video info: {e}"))?
            } else {
                return Err(format!("Failed to fetch video info: {first_err}"));
            }
        }
    };

    let title = video.title.clone();
    let requested_filename = resolve_filename(
        &request.output_file,
        &title,
        request.quality.default_extension(),
    );
    let final_filename = unique_filename_in_dir(&output_dir, &requested_filename);

    let audio_format = video
        .best_audio_format()
        .ok_or_else(|| "No audio stream found for this video.".to_string())?;

    if request.quality == DownloadQuality::AudioOnly {
        on_stage(DownloadStage::DownloadingStreams {
            title: title.clone(),
        });

        let output_path = fetcher
            .download_format(audio_format, &final_filename)
            .await
            .map_err(|e| format!("Failed to download audio stream: {e}"))?;

        return Ok(DownloadResult { title, output_path });
    }

    let video_quality = request
        .quality
        .to_video_quality()
        .unwrap_or(VideoQuality::Best);

    let video_format = video
        .select_video_format(video_quality, VideoCodecPreference::Any)
        .or_else(|| video.best_video_format())
        .ok_or_else(|| "No video stream found for this video.".to_string())?;

    let temp_audio_name = format!("temp_audio_{}.m4a", video.id);
    let temp_video_name = format!("temp_video_{}.mp4", video.id);
    let temp_audio_path = output_dir.join(&temp_audio_name);
    let temp_video_path = output_dir.join(&temp_video_name);

    on_stage(DownloadStage::DownloadingStreams {
        title: title.clone(),
    });

    // Download audio and video streams concurrently for faster downloads.
    let (audio_res, video_res) = tokio::join!(
        fetcher.download_format(audio_format, &temp_audio_name),
        fetcher.download_format(video_format, &temp_video_name),
    );

    if let Err(e) = audio_res {
        cleanup_temp_files(&temp_audio_path, &temp_video_path).await;
        return Err(format!("Failed to download audio stream: {e}"));
    }
    if let Err(e) = video_res {
        cleanup_temp_files(&temp_audio_path, &temp_video_path).await;
        return Err(format!("Failed to download video stream: {e}"));
    }

    on_stage(DownloadStage::CombiningStreams {
        title: title.clone(),
    });

    let combine_res = fetcher
        .combine_audio_and_video(&temp_audio_name, &temp_video_name, &final_filename)
        .await;

    // Always clean up temporary files from the output directory, whether combine succeeded or failed.
    cleanup_temp_files(&temp_audio_path, &temp_video_path).await;

    let output_path = combine_res.map_err(|e| format!("Failed to combine audio and video: {e}"))?;

    Ok(DownloadResult { title, output_path })
}

async fn cleanup_temp_files(audio_path: &Path, video_path: &Path) {
    let _ = tokio::fs::remove_file(audio_path).await;
    let _ = tokio::fs::remove_file(video_path).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_youtube_urls() {
        assert!(is_valid_youtube_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert!(is_valid_youtube_url("https://youtu.be/dQw4w9WgXcQ"));
        assert!(is_valid_youtube_url("http://m.youtube.com/watch?v=abc123"));
        assert!(is_valid_youtube_url("https://music.youtube.com/watch?v=abc123"));
        assert!(is_valid_youtube_url("https://youtube.com/shorts/abc123"));
        assert!(is_valid_youtube_url("  https://youtu.be/dQw4w9WgXcQ  "));

        assert!(!is_valid_youtube_url(""));
        assert!(!is_valid_youtube_url("youtube.com/watch?v=abc"));
        assert!(!is_valid_youtube_url("https://evil.com/?youtube.com"));
        assert!(!is_valid_youtube_url("https://youtu.be/"));
        assert!(!is_valid_youtube_url("https://www.youtube.com/"));
        assert!(!is_valid_youtube_url("https://www.youtube.com/watch?v=a b"));
    }

    #[test]
    fn sanitizes_and_resolves_filenames() {
        assert_eq!(
            resolve_filename("my-video.mp4", "Fallback", "mp4"),
            "my-video.mp4"
        );
        assert_eq!(
            resolve_filename("my-video", "Fallback", "mp4"),
            "my-video.mp4"
        );
        assert_eq!(
            resolve_filename("", "Cool: Video / 2026?", "mp4"),
            "Cool_ Video _ 2026_.mp4"
        );
        assert_eq!(
            resolve_filename("   ", "Audio Track", "m4a"),
            "Audio Track.m4a"
        );
        assert_eq!(resolve_filename("...", "", "mp4"), "video.mp4");
    }

    #[test]
    fn resolves_default_output_dir() {
        assert_eq!(resolve_output_dir(""), default_output_dir());
        assert_eq!(resolve_output_dir("   "), default_output_dir());
        assert_eq!(resolve_output_dir("/tmp/videos"), PathBuf::from("/tmp/videos"));
    }

    #[test]
    fn deduplicates_existing_filenames() {
        let dir = std::env::temp_dir().join(format!(
            "yt_downloader_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        assert_eq!(unique_filename_in_dir(&dir, "clip.mp4"), "clip.mp4");

        std::fs::write(dir.join("clip.mp4"), b"").unwrap();
        assert_eq!(unique_filename_in_dir(&dir, "clip.mp4"), "clip (1).mp4");

        std::fs::write(dir.join("clip (1).mp4"), b"").unwrap();
        assert_eq!(unique_filename_in_dir(&dir, "clip.mp4"), "clip (2).mp4");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finds_binary_in_libs_dir() {
        let dir = std::env::temp_dir().join(format!(
            "yt_downloader_bin_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let fake_bin = dir.join(executable_name("yt-dlp-fake-test"));
        std::fs::write(&fake_bin, b"").unwrap();

        assert_eq!(find_existing_binary("yt-dlp-fake-test", &dir), Some(fake_bin));
        assert_eq!(find_existing_binary("definitely-missing-bin-xyz", &dir), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    #[ignore = "requires network access and downloads a real YouTube video"]
    async fn real_youtube_download_and_cleanup() {
        let test_dir = std::env::temp_dir().join(format!(
            "yt_downloader_real_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&test_dir);

        let request = DownloadRequest {
            url: "https://www.youtube.com/watch?v=jNQXAC9IVRw".to_string(),
            output_dir: test_dir.to_string_lossy().to_string(),
            output_file: String::new(),
            quality: DownloadQuality::Low480p,
        };

        let mut stages = Vec::new();
        let result = download_video(request, |stage| {
            println!("Stage: {stage}");
            stages.push(stage);
        })
        .await;

        let res = match result {
            Ok(r) => r,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&test_dir);
                panic!("Real download failed: {e}");
            }
        };

        println!("Downloaded '{}' -> {}", res.title, res.output_path.display());
        assert!(res.output_path.exists(), "Output file must exist");
        let meta = std::fs::metadata(&res.output_path).unwrap();
        assert!(meta.len() > 10_000, "Output file too small: {} bytes", meta.len());

        // Verify all expected stages fired
        assert!(stages.iter().any(|s| matches!(s, DownloadStage::PreparingBinaries)));
        assert!(stages.iter().any(|s| matches!(s, DownloadStage::FetchingInfo)));
        assert!(stages.iter().any(|s| matches!(s, DownloadStage::DownloadingStreams { .. })));
        assert!(stages.iter().any(|s| matches!(s, DownloadStage::CombiningStreams { .. })));

        // Verify no temp files were left behind
        for entry in std::fs::read_dir(&test_dir).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().to_string();
            assert!(
                !name.starts_with("temp_audio_") && !name.starts_with("temp_video_"),
                "Leftover temp file found: {name}"
            );
        }

        let _ = std::fs::remove_dir_all(&test_dir);
    }
}
