mod downloader;

use std::path::PathBuf;
use dioxus::prelude::*;
use downloader::{DownloadQuality, DownloadRequest, DownloadResult, DownloadStage};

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

    let url_valid = downloader::is_valid_youtube_url(&url.read());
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

    rsx! {
        div { class: "page",
            div { class: "card",
                header { class: "header",
                    h1 { class: "title", "YouTube Downloader" }
                    p { class: "subtitle", "Download YouTube videos or audio streams quickly" }
                }

                form {
                    class: "form",
                    onsubmit: move |event| {
                        event.prevent_default();
                        start_download(());
                    },

                    div { class: "field",
                        label { class: "label", r#for: "yt-url", "YouTube URL" }
                        input {
                            id: "yt-url",
                            class: if !url.read().is_empty() && !url_valid { "input input-invalid" } else { "input" },
                            r#type: "url",
                            placeholder: "https://www.youtube.com/watch?v=...",
                            value: "{url}",
                            disabled: is_loading,
                            oninput: move |event| {
                                url.set(event.value());
                            },
                        }
                        if !url.read().is_empty() && !url_valid {
                            span { class: "field-hint field-hint-error",
                                "Enter a valid youtube.com or youtu.be URL"
                            }
                        }
                    }

                    div { class: "field",
                        label { class: "label", r#for: "output-dir", "Output Directory" }
                        div { class: "input-group",
                            input {
                                id: "output-dir",
                                class: "input",
                                r#type: "text",
                                placeholder: "output",
                                value: "{output_dir}",
                                disabled: is_loading,
                                oninput: move |event| {
                                    output_dir.set(event.value());
                                },
                            }
                            button {
                                class: "btn-secondary",
                                r#type: "button",
                                disabled: is_loading || is_picking_dir(),
                                onclick: browse_folder,
                                "Browse..."
                            }
                        }
                    }

                    div { class: "field-row",
                        div { class: "field",
                            label { class: "label", r#for: "quality", "Quality" }
                            select {
                                id: "quality",
                                class: "input select",
                                value: "{quality.read().as_str()}",
                                disabled: is_loading,
                                onchange: move |event| {
                                    quality.set(DownloadQuality::parse(&event.value()));
                                },
                                for option in DownloadQuality::ALL {
                                    option {
                                        value: "{option.as_str()}",
                                        selected: *quality.read() == option,
                                        "{option.label()}"
                                    }
                                }
                            }
                        }

                        div { class: "field",
                            label { class: "label", r#for: "output-file", "Output Filename (optional)" }
                            input {
                                id: "output-file",
                                class: "input",
                                r#type: "text",
                                placeholder: "Leave blank to use video title",
                                value: "{output_file}",
                                disabled: is_loading,
                                oninput: move |event| {
                                    output_file.set(event.value());
                                },
                            }
                        }
                    }

                    button {
                        class: "btn",
                        r#type: "submit",
                        disabled: !can_submit,
                        if is_loading {
                            span { class: "spinner" }
                            span { "Downloading..." }
                        } else {
                            span { "Download" }
                        }
                    }
                }

                match current_status {
                    DownloadStatus::Idle => rsx! {},
                    DownloadStatus::Running(stage) => rsx! {
                        div { class: "banner banner-info",
                            span { class: "spinner spinner-sm" }
                            span { "{stage}" }
                        }
                    },
                    DownloadStatus::Success { title, path } => rsx! {
                        div { class: "banner banner-success",
                            div { class: "banner-title", "Download completed: {title}" }
                            div { class: "banner-detail", "Saved to {path}" }
                        }
                    },
                    DownloadStatus::Error(message) => rsx! {
                        div { class: "banner banner-error",
                            div { class: "banner-title", "Download failed" }
                            div { class: "banner-detail", "{message}" }
                        }
                    },
                }

                footer { class: "footer",
                    p { "Built with Rust & Dioxus" }
                }
            }
        }
    }
}
