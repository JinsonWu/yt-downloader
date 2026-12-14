use std::path::PathBuf;
use dioxus::prelude::*;
use yt_downloader::downloader::{
    self, DownloadQuality, DownloadRequest, DownloadResult, DownloadStage,
};

const FAVICON: Asset = asset!("/assets/favicon.ico");
const MAIN_CSS: Asset = asset!("/assets/main.css");

fn main() {
    dioxus::launch(App);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DownloadStatus {
    Idle,
    Running(DownloadStage),
    Success { title: String, path: String },
    Error(String),
}

#[component]
fn App() -> Element {
    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "stylesheet", href: MAIN_CSS }
        UrlInput {}
    }
}

#[component]
pub fn UrlInput() -> Element {
    let mut url = use_signal(String::new);
    let mut output_dir = use_signal(|| downloader::default_output_dir().display().to_string());
    let mut output_file = use_signal(String::new);
    let mut quality = use_signal(|| DownloadQuality::Best);
    let mut status = use_signal(|| DownloadStatus::Idle);
    let mut is_picking_dir = use_signal(|| false);

    let url_text = url.read().clone();
    let url_valid = downloader::is_valid_youtube_url(&url_text);
    let show_url_error = !url_text.is_empty() && !url_valid;
    let is_loading = matches!(*status.read(), DownloadStatus::Running(_));
    let can_submit = url_valid && !is_loading;

    let browse_folder = move |_| {
        if is_loading || is_picking_dir() {
            return;
        }
        is_picking_dir.set(true);
        let current_dir = output_dir.read().trim().to_string();

        spawn(async move {
            let mut dialog = rfd::AsyncFileDialog::new()
                .set_title("Select Output Directory")
                .set_can_create_directories(true);

            let candidate = PathBuf::from(&current_dir);
            if !current_dir.is_empty() && candidate.is_dir() {
                dialog = dialog.set_directory(&candidate);
            }

            if let Some(folder) = dialog.pick_folder().await {
                output_dir.set(folder.path().display().to_string());
            }
            is_picking_dir.set(false);
        });
    };

    let mut start_download = move |_| {
        if is_loading {
            return;
        }

        let current_url = url.read().trim().to_string();
        if !downloader::is_valid_youtube_url(&current_url) {
            status.set(DownloadStatus::Error(
                "Please enter a valid YouTube URL (e.g. https://www.youtube.com/watch?v=...)."
                    .to_string(),
            ));
            return;
        }

        let request = DownloadRequest {
            url: current_url,
            output_dir: output_dir.read().clone(),
            output_file: output_file.read().clone(),
            quality: *quality.read(),
        };

        status.set(DownloadStatus::Running(DownloadStage::PreparingBinaries));

        spawn(async move {
            let result = downloader::download_video(request, |stage| {
                status.set(DownloadStatus::Running(stage));
            })
            .await;

            match result {
                Ok(DownloadResult { title, output_path }) => {
                    status.set(DownloadStatus::Success {
                        title,
                        path: output_path.display().to_string(),
                    });
                }
                Err(err) => {
                    status.set(DownloadStatus::Error(err));
                }
            }
        });
    };

    let current_status = status.read().clone();
    let selected_quality = *quality.read();

    rsx! {
        div { class: "app-shell",
            div { class: "ambient-glow ambient-glow-left" }
            div { class: "ambient-glow ambient-glow-right" }

            main { class: "card",
                header { class: "header",
                    div { class: "brand-badge",
                        svg {
                            class: "brand-icon",
                            view_box: "0 0 24 24",
                            fill: "none",
                            stroke: "currentColor",
                            stroke_width: "2",
                            stroke_linecap: "round",
                            stroke_linejoin: "round",
                            polygon { points: "6 3 20 12 6 21 6 3" }
                        }
                    }
                    div { class: "header-copy",
                        h1 { class: "title", "YouTube Downloader" }
                        p { class: "subtitle", "Fast, high-quality video & audio downloads" }
                    }
                }

                form {
                    class: "form",
                    onsubmit: move |event| {
                        event.prevent_default();
                        start_download(());
                    },

                    div { class: "field",
                        div { class: "label-row",
                            label { class: "label", r#for: "yt-url", "Video URL" }
                            if url_valid {
                                span { class: "pill pill-valid", "Valid URL" }
                            } else if show_url_error {
                                span { class: "pill pill-error", "Invalid YouTube URL" }
                            }
                        }
                        div { class: "input-wrap",
                            svg {
                                class: "input-icon",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                path { d: "M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" }
                                path { d: "M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" }
                            }
                            input {
                                id: "yt-url",
                                class: if show_url_error { "input input-with-icon input-invalid" } else { "input input-with-icon" },
                                r#type: "url",
                                placeholder: "https://www.youtube.com/watch?v=...",
                                value: "{url}",
                                disabled: is_loading,
                                oninput: move |event| {
                                    url.set(event.value());
                                },
                            }
                        }
                    }

                    div { class: "field",
                        label { class: "label", "Quality" }
                        div { class: "quality-grid",
                            for option in DownloadQuality::ALL {
                                button {
                                    r#type: "button",
                                    class: if selected_quality == option {
                                        "quality-pill quality-pill-active"
                                    } else {
                                        "quality-pill"
                                    },
                                    disabled: is_loading,
                                    onclick: move |_| {
                                        quality.set(option);
                                    },
                                    "{option.label()}"
                                }
                            }
                        }
                    }

                    div { class: "field",
                        label { class: "label", r#for: "output-dir", "Save Location" }
                        div { class: "input-group",
                            div { class: "input-wrap input-wrap-grow",
                                svg {
                                    class: "input-icon",
                                    view_box: "0 0 24 24",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2",
                                    stroke_linecap: "round",
                                    stroke_linejoin: "round",
                                    path { d: "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" }
                                }
                                input {
                                    id: "output-dir",
                                    class: "input input-with-icon",
                                    r#type: "text",
                                    placeholder: "Select a folder...",
                                    value: "{output_dir}",
                                    disabled: is_loading,
                                    oninput: move |event| {
                                        output_dir.set(event.value());
                                    },
                                }
                            }
                            button {
                                class: "btn-secondary",
                                r#type: "button",
                                disabled: is_loading || is_picking_dir(),
                                onclick: browse_folder,
                                "Browse"
                            }
                        }
                    }

                    div { class: "field",
                        div { class: "label-row",
                            label { class: "label", r#for: "output-file", "Filename" }
                            span { class: "label-muted", "Optional — defaults to video title" }
                        }
                        div { class: "input-wrap",
                            svg {
                                class: "input-icon",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                path { d: "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z" }
                                path { d: "M14 2v4a2 2 0 0 0 2 2h4" }
                            }
                            input {
                                id: "output-file",
                                class: "input input-with-icon",
                                r#type: "text",
                                placeholder: if selected_quality == DownloadQuality::AudioOnly {
                                    "my-track.m4a"
                                } else {
                                    "my-video.mp4"
                                },
                                value: "{output_file}",
                                disabled: is_loading,
                                oninput: move |event| {
                                    output_file.set(event.value());
                                },
                            }
                        }
                    }

                    button {
                        class: "btn-primary",
                        r#type: "submit",
                        disabled: !can_submit,
                        if is_loading {
                            span { class: "spinner" }
                            span { "Downloading..." }
                        } else {
                            svg {
                                class: "btn-icon",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2.2",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                path { d: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" }
                                polyline { points: "7 10 12 15 17 10" }
                                line { x1: "12", y1: "15", x2: "12", y2: "3" }
                            }
                            span {
                                if selected_quality == DownloadQuality::AudioOnly {
                                    "Download Audio"
                                } else {
                                    "Download Video"
                                }
                            }
                        }
                    }
                }

                match current_status {
                    DownloadStatus::Idle => rsx! {},
                    DownloadStatus::Running(stage) => rsx! {
                        div { class: "status-card status-running",
                            div { class: "status-row",
                                span { class: "spinner spinner-sm" }
                                span { class: "status-title", "{stage}" }
                            }
                            div { class: "progress-track",
                                div { class: "progress-bar" }
                            }
                        }
                    },
                    DownloadStatus::Success { title, path } => rsx! {
                        div { class: "status-card status-success",
                            div { class: "status-row",
                                svg {
                                    class: "status-icon",
                                    view_box: "0 0 24 24",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2.2",
                                    stroke_linecap: "round",
                                    stroke_linejoin: "round",
                                    path { d: "M20 6 9 17l-5-5" }
                                }
                                div { class: "status-copy",
                                    div { class: "status-title", "Downloaded {title}" }
                                    div { class: "status-detail", "{path}" }
                                }
                            }
                        }
                    },
                    DownloadStatus::Error(message) => rsx! {
                        div { class: "status-card status-error",
                            div { class: "status-row",
                                svg {
                                    class: "status-icon",
                                    view_box: "0 0 24 24",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2.2",
                                    stroke_linecap: "round",
                                    stroke_linejoin: "round",
                                    circle { cx: "12", cy: "12", r: "10" }
                                    line { x1: "12", y1: "8", x2: "12", y2: "12" }
                                    line { x1: "12", y1: "16", x2: "12.01", y2: "16" }
                                }
                                div { class: "status-copy",
                                    div { class: "status-title", "Download failed" }
                                    div { class: "status-detail", "{message}" }
                                }
                            }
                        }
                    },
                }

                footer { class: "footer",
                    span { "Rust + Dioxus • Parallel Stream Downloader" }
                }
            }
        }
    }
}
