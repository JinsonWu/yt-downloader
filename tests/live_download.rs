use yt_downloader::downloader::{
    DownloadQuality, DownloadRequest, DownloadStage, download_video,
};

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
    assert!(
        meta.len() > 10_000,
        "Output file too small: {} bytes",
        meta.len()
    );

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
