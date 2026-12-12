//! GitHub Releases auto-update checker and installer for Lively Studio.

use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

use eframe::egui;
use serde::Deserialize;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const REPO_OWNER: &str = "Anassninab";
pub const REPO_NAME: &str = "lively-studio";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct ReleaseInfo {
    pub version: String,
    pub html_url: String,
    pub download_url: Option<String>,
    pub notes: String,
}

#[derive(Clone, Debug)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate(String),
    Available(ReleaseInfo),
    Downloading,
    Error(String),
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    assets: Vec<GhAsset>,
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|s| s.split('-').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (major, minor, patch)
}

pub fn spawn_check(ctx: egui::Context) -> Receiver<UpdateStatus> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let url = format!("https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/releases/latest");
        let out = Command::new("curl.exe")
            .args([
                "-sL",
                "--connect-timeout",
                "6",
                "-H",
                "User-Agent: LivelyStudio",
                "-H",
                "Accept: application/vnd.github+json",
                &url,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        let status = match out {
            Ok(o) if o.status.success() => {
                let body = String::from_utf8_lossy(&o.stdout);
                if let Ok(rel) = serde_json::from_str::<GhRelease>(&body) {
                    let remote_v = parse_semver(&rel.tag_name);
                    let local_v = parse_semver(CURRENT_VERSION);
                    if remote_v > local_v {
                        let asset = rel
                            .assets
                            .iter()
                            .find(|a| {
                                let n = a.name.to_lowercase();
                                n.ends_with(".exe") || n.ends_with(".zip")
                            })
                            .map(|a| a.browser_download_url.clone());
                        UpdateStatus::Available(ReleaseInfo {
                            version: rel.tag_name,
                            html_url: rel.html_url,
                            download_url: asset,
                            notes: rel.body.unwrap_or_default(),
                        })
                    } else {
                        UpdateStatus::UpToDate(CURRENT_VERSION.to_string())
                    }
                } else if body.contains("Not Found") {
                    UpdateStatus::UpToDate(CURRENT_VERSION.to_string())
                } else {
                    UpdateStatus::Error("Invalid response from GitHub Releases".to_string())
                }
            }
            Ok(o) => UpdateStatus::Error(format!("curl exited with {}", o.status)),
            Err(e) => UpdateStatus::Error(e.to_string()),
        };

        let _ = tx.send(status);
        ctx.request_repaint();
    });
    rx
}

pub fn spawn_download_and_apply(ctx: egui::Context, url: String) -> Receiver<UpdateStatus> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let tmp = std::env::temp_dir().join("lively_studio_update.exe");
        let tmp_str = tmp.to_string_lossy().to_string();
        let out = Command::new("curl.exe")
            .args(["-sL", "-o", &tmp_str, &url])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        match out {
            Ok(o) if o.status.success() && tmp.exists() => {
                if let Ok(cur_exe) = std::env::current_exe() {
                    let cur_str = cur_exe.to_string_lossy().to_string();
                    let script = format!(
                        "ping 127.0.0.1 -n 2 > nul & move /Y \"{tmp_str}\" \"{cur_str}\" & start \"\" \"{cur_str}\""
                    );
                    let _ = Command::new("cmd.exe")
                        .args(["/C", &script])
                        .creation_flags(CREATE_NO_WINDOW)
                        .spawn();
                    std::process::exit(0);
                } else {
                    let _ = tx.send(UpdateStatus::Error(
                        "Could not locate current executable".to_string(),
                    ));
                }
            }
            Ok(_) => {
                let _ = tx.send(UpdateStatus::Error(
                    "Failed to download update asset".to_string(),
                ));
            }
            Err(e) => {
                let _ = tx.send(UpdateStatus::Error(e.to_string()));
            }
        }
        ctx.request_repaint();
    });
    rx
}

pub fn open_url(url: &str) {
    let _ = Command::new("cmd.exe")
        .args(["/C", "start", "", url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}
