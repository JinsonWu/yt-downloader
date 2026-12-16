use std::path::PathBuf;
use yt_downloader::downloader::{
    default_output_dir, find_existing_binary, is_valid_youtube_url, move_file, resolve_filename,
    resolve_output_dir, temp_work_dir, unique_filename_in_dir,
};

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

    let bin_name = if cfg!(target_os = "windows") {
        "yt-dlp-fake-test.exe"
    } else {
        "yt-dlp-fake-test"
    };
    let fake_bin = dir.join(bin_name);
    std::fs::write(&fake_bin, b"").unwrap();

    assert_eq!(find_existing_binary("yt-dlp-fake-test", &dir), Some(fake_bin));
    assert_eq!(find_existing_binary("definitely-missing-bin-xyz", &dir), None);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn temp_work_dir_lives_inside_system_temp() {
    let work_dir = temp_work_dir();
    assert!(work_dir.starts_with(std::env::temp_dir()));
    assert_eq!(work_dir.file_name().and_then(|n| n.to_str()), Some("yt-downloader"));
}

#[tokio::test]
async fn moves_staged_file_to_output_dir() {
    let base = std::env::temp_dir().join(format!(
        "yt_downloader_move_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let src_dir = base.join("stage");
    let dst_dir = base.join("out");
    std::fs::create_dir_all(&src_dir).unwrap();
    std::fs::create_dir_all(&dst_dir).unwrap();

    let src = src_dir.join("staged.mp4");
    let dst = dst_dir.join("final.mp4");
    std::fs::write(&src, b"video-bytes").unwrap();

    move_file(&src, &dst).await.unwrap();

    assert!(!src.exists());
    assert_eq!(std::fs::read(&dst).unwrap(), b"video-bytes");

    let _ = std::fs::remove_dir_all(&base);
}
