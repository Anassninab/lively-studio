//! Lively data models, Settings.json persistence, LivelyProperties.json parsing, and CLI bridge.

use std::collections::BTreeMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Lively Wallpaper")
}

pub fn lively_exe() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(p) = exe
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
        {
            let candidate = p.join("Lively.exe");
            if candidate.exists() {
                return candidate;
            }
        }
    }
    PathBuf::from(
        r"E:\APPS\Lively\src\Lively\Lively\bin\x64\Release\net9.0-windows10.0.18362.0\Lively.exe",
    )
}

pub fn run_cmd(args: &[&str]) {
    if try_fast_pipe(args) {
        return;
    }
    let exe = lively_exe();
    let _ = Command::new(exe)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

fn try_fast_pipe(args: &[&str]) -> bool {
    use std::io::Write;
    let user = std::env::var("USERNAME").unwrap_or_default();
    if user.is_empty() {
        return false;
    }
    let pipe_path = format!(r"\\.\pipe\LivelyStudioFastCmd_{user}");
    let Ok(mut f) = std::fs::OpenOptions::new().write(true).open(&pipe_path) else {
        return false;
    };
    let Ok(mut line) = serde_json::to_string(args) else {
        return false;
    };
    line.push('\n');
    f.write_all(line.as_bytes()).is_ok()
}

pub fn open_in_explorer(path: &Path) {
    let _ = Command::new("explorer.exe")
        .arg(path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WpCategory {
    All,
    Video,
    Web,
    Gif,
    Picture,
    App,
}

pub fn type_name(t: i64) -> &'static str {
    match t {
        0 => "App",
        1 => "Web",
        2 => "Web Audio",
        3 => "URL",
        4 => "Bizhawk",
        5 => "Unity",
        6 => "Godot",
        7 => "Video",
        8 => "GIF",
        9 => "Unity Audio",
        10 => "Stream",
        11 => "Picture",
        _ => "Other",
    }
}

pub fn type_category(t: i64) -> WpCategory {
    match t {
        7 | 10 => WpCategory::Video,
        1 | 2 | 3 => WpCategory::Web,
        8 => WpCategory::Gif,
        11 => WpCategory::Picture,
        _ => WpCategory::App,
    }
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawLivelyInfo {
    title: Option<String>,
    desc: Option<String>,
    author: Option<String>,
    contact: Option<String>,
    file_name: Option<String>,
    thumbnail: Option<String>,
    preview: Option<String>,
    #[serde(rename = "Type")]
    wp_type: Value,
}

#[derive(Clone, Debug)]
pub struct WallpaperItem {
    pub folder_name: String,
    pub dir: PathBuf,
    pub title: String,
    pub desc: String,
    pub author: String,
    #[allow(dead_code)]
    pub contact: String,
    #[allow(dead_code)]
    pub wp_type: i64,
    pub wp_type_label: &'static str,
    pub category: WpCategory,
    pub file_path: PathBuf,
    pub thumb_path: Option<PathBuf>,
    pub has_properties: bool,
}

pub fn library_root(settings_dir: Option<&str>) -> PathBuf {
    if let Some(s) = settings_dir {
        let p = PathBuf::from(s);
        if p.exists() {
            return p;
        }
    }
    data_dir().join("Library")
}

pub fn load_library(settings_dir: Option<&str>) -> Vec<WallpaperItem> {
    let mut items = Vec::new();
    let root = library_root(settings_dir);
    for sub in ["wallpapers", "SaveData\\wptmp"] {
        let dir = root.join(sub);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let wp_dir = entry.path();
            if !wp_dir.is_dir() {
                continue;
            }
            let info_path = wp_dir.join("LivelyInfo.json");
            let Ok(text) = std::fs::read_to_string(&info_path) else {
                continue;
            };
            let Ok(info) = serde_json::from_str::<RawLivelyInfo>(&text) else {
                continue;
            };
            let wp_type = info.wp_type.as_i64().unwrap_or(7);
            let title_str = info.title.unwrap_or_default();
            let desc_str = info.desc.unwrap_or_default();
            let author_str = info.author.unwrap_or_default();
            let contact_str = info.contact.unwrap_or_default();
            let file_name_str = info.file_name.unwrap_or_default();
            let thumb_str = info.thumbnail.unwrap_or_default();
            let preview_str = info.preview.unwrap_or_default();

            let folder_name = wp_dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let file_path = if file_name_str.is_empty() {
                wp_dir.clone()
            } else {
                wp_dir.join(&file_name_str)
            };

            let thumb_path = [
                thumb_str.as_str(),
                preview_str.as_str(),
                "thumbnail.jpg",
                "thumbnail.png",
                "preview.gif",
            ]
            .iter()
            .filter(|s| !s.is_empty())
            .map(|s| wp_dir.join(s))
            .find(|p| p.is_file());

            let props_in_dir = wp_dir.join("LivelyProperties.json").is_file();
            let props_in_savedata = root
                .join("SaveData")
                .join("wpdata")
                .join(&folder_name)
                .join("LivelyProperties.json")
                .is_file();

            items.push(WallpaperItem {
                folder_name: folder_name.clone(),
                dir: wp_dir,
                title: if title_str.is_empty() {
                    folder_name
                } else {
                    title_str
                },
                desc: desc_str,
                author: author_str,
                contact: contact_str,
                wp_type,
                wp_type_label: type_name(wp_type),
                category: type_category(wp_type),
                file_path,
                thumb_path,
                has_properties: props_in_dir || props_in_savedata,
            });
        }
    }
    // Deduplicate identical titles from repeated temp imports while keeping unique ones.
    items.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    items.dedup_by(|a, b| a.title.eq_ignore_ascii_case(&b.title));
    items
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct DisplayInfo {
    pub bounds: String,
    pub device_name: String,
    pub display_name: String,
    pub index: i32,
    pub is_primary: bool,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct LayoutEntry {
    pub lively_screen: DisplayInfo,
    pub lively_info_path: String,
}

pub fn load_layout() -> Vec<LayoutEntry> {
    let path = data_dir().join("WallpaperLayout.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LivelySettings {
    #[serde(rename = "Startup")]
    pub startup: bool,
    #[serde(rename = "SysTrayIcon")]
    pub sys_tray_icon: bool,
    #[serde(rename = "GenerateTile")]
    pub generate_tile: bool,
    #[serde(rename = "LiveTile")]
    pub live_tile: bool,
    #[serde(rename = "TileSize")]
    pub tile_size: i32,
    #[serde(rename = "MultiFileAutoImport")]
    pub multi_file_auto_import: bool,

    #[serde(rename = "AppFocusPause")]
    pub app_focus_pause: i32,
    #[serde(rename = "AppFullscreenPause")]
    pub app_fullscreen_pause: i32,
    #[serde(rename = "BatteryPause")]
    pub battery_pause: i32,
    #[serde(rename = "PowerSaveModePause")]
    pub power_save_mode_pause: i32,
    #[serde(rename = "RemoteDesktopPause")]
    pub remote_desktop_pause: i32,
    #[serde(rename = "DisplayPauseSettings")]
    pub display_pause_settings: i32,
    #[serde(rename = "ProcessMonitorAlgorithm")]
    pub process_monitor_algorithm: i32,

    #[serde(rename = "WallpaperArrangement")]
    pub wallpaper_arrangement: i32,
    #[serde(rename = "WallpaperScaling")]
    pub wallpaper_scaling: i32,
    #[serde(rename = "VideoPlayer")]
    pub video_player: i32,
    #[serde(rename = "VideoPlayerHwAccel")]
    pub video_player_hw_accel: bool,
    #[serde(rename = "GifPlayer")]
    pub gif_player: i32,
    #[serde(rename = "PicturePlayer")]
    pub picture_player: i32,
    #[serde(rename = "WebBrowser")]
    pub web_browser: i32,
    #[serde(rename = "StreamQuality")]
    pub stream_quality: i32,
    #[serde(rename = "VideoTargetColorSpaceMode")]
    pub video_target_color_space_mode: i32,

    #[serde(rename = "AudioVolumeGlobal")]
    pub audio_volume_global: i32,
    #[serde(rename = "AudioOnlyOnDesktop")]
    pub audio_only_on_desktop: bool,
    #[serde(rename = "InputForward")]
    pub input_forward: i32,
    #[serde(rename = "MouseInputMovAlways")]
    pub mouse_input_mov_always: bool,

    #[serde(rename = "WallpaperDir")]
    pub wallpaper_dir: String,
    #[serde(rename = "SavedURL")]
    pub saved_url: String,
}

impl Default for LivelySettings {
    fn default() -> Self {
        Self {
            startup: false,
            sys_tray_icon: true,
            generate_tile: true,
            live_tile: false,
            tile_size: 1,
            multi_file_auto_import: true,
            app_focus_pause: 1,
            app_fullscreen_pause: 0,
            battery_pause: 1,
            power_save_mode_pause: 1,
            remote_desktop_pause: 0,
            display_pause_settings: 0,
            process_monitor_algorithm: 3,
            wallpaper_arrangement: 0,
            wallpaper_scaling: 1,
            video_player: 5,
            video_player_hw_accel: true,
            gif_player: 2,
            picture_player: 2,
            web_browser: 1,
            stream_quality: 5,
            video_target_color_space_mode: 0,
            audio_volume_global: 75,
            audio_only_on_desktop: true,
            input_forward: 1,
            mouse_input_mov_always: true,
            wallpaper_dir: library_root(None).to_string_lossy().to_string(),
            saved_url: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct YoutubePrefs {
    pub muted: bool,
    pub quality: String,
}

impl Default for YoutubePrefs {
    fn default() -> Self {
        Self {
            muted: true,
            quality: "highest".to_string(),
        }
    }
}

pub fn load_youtube_prefs() -> YoutubePrefs {
    let path = data_dir().join("youtube_prefs.json");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_youtube_prefs(p: &YoutubePrefs) {
    let path = data_dir().join("youtube_prefs.json");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(p) {
        let _ = std::fs::write(path, text);
    }
}

pub fn load_settings() -> LivelySettings {
    let path = data_dir().join("Settings.json");
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(s) = serde_json::from_str::<LivelySettings>(&text) {
            return s;
        }
    }
    LivelySettings::default()
}

/// Merge updated fields back into Settings.json so untouched fields stay intact.
pub fn save_settings(s: &LivelySettings) -> Result<(), String> {
    let path = data_dir().join("Settings.json");
    let mut base_map: Map<String, Value> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    let updated = serde_json::to_value(s).map_err(|e| e.to_string())?;
    if let Some(obj) = updated.as_object() {
        for (k, v) in obj {
            base_map.insert(k.clone(), v.clone());
        }
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let text = serde_json::to_string_pretty(&Value::Object(base_map)).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

#[derive(Clone, Debug)]
pub enum PropKind {
    Checkbox(bool),
    Slider {
        value: f64,
        min: f64,
        max: f64,
        step: f64,
    },
    Dropdown {
        value: usize,
        items: Vec<String>,
    },
    FolderDropdown {
        value: String,
        #[allow(dead_code)]
        folder: String,
        files: Vec<String>,
    },
    Color(String),
    Textbox(String),
    Button,
    Label,
}

#[derive(Clone, Debug)]
pub struct LivelyProp {
    pub key: String,
    pub text: String,
    pub kind: PropKind,
}

pub fn properties_path(item: &WallpaperItem, settings_dir: Option<&str>) -> Option<PathBuf> {
    let root = library_root(settings_dir);
    let saved = root
        .join("SaveData")
        .join("wpdata")
        .join(&item.folder_name)
        .join("LivelyProperties.json");
    if saved.is_file() {
        return Some(saved);
    }
    let orig = item.dir.join("LivelyProperties.json");
    if orig.is_file() {
        return Some(orig);
    }
    None
}

pub fn load_properties(item: &WallpaperItem, settings_dir: Option<&str>) -> Vec<LivelyProp> {
    let Some(path) = properties_path(item, settings_dir) else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for (key, val) in map {
        let Some(obj) = val.as_object() else {
            continue;
        };
        let ptype = obj
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();
        let text = obj
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or(&key)
            .to_string();

        let kind = match ptype.as_str() {
            "checkbox" => {
                let b = obj.get("value").and_then(|v| v.as_bool()).unwrap_or(false);
                PropKind::Checkbox(b)
            }
            "slider" => {
                let value = obj.get("value").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let min = obj.get("min").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let max = obj.get("max").and_then(|v| v.as_f64()).unwrap_or(100.0);
                let step = obj.get("step").and_then(|v| v.as_f64()).unwrap_or(1.0);
                PropKind::Slider {
                    value,
                    min,
                    max,
                    step,
                }
            }
            "dropdown" => {
                let value = obj.get("value").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let items = obj
                    .get("items")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                PropKind::Dropdown { value, items }
            }
            "folderdropdown" => {
                let value = obj
                    .get("value")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let folder = obj
                    .get("folder")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let mut files = Vec::new();
                let scan_dir = item.dir.join(&folder);
                if let Ok(entries) = std::fs::read_dir(&scan_dir) {
                    for e in entries.flatten() {
                        if e.path().is_file() {
                            files.push(e.file_name().to_string_lossy().to_string());
                        }
                    }
                }
                files.sort();
                PropKind::FolderDropdown {
                    value,
                    folder,
                    files,
                }
            }
            "color" => {
                let c = obj
                    .get("value")
                    .and_then(|v| v.as_str())
                    .unwrap_or("#ffffff")
                    .to_string();
                PropKind::Color(c)
            }
            "textbox" => {
                let t = obj
                    .get("value")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                PropKind::Textbox(t)
            }
            "button" => PropKind::Button,
            "label" => PropKind::Label,
            _ => continue,
        };
        out.push(LivelyProp { key, text, kind });
    }
    let _ = BTreeMap::<String, ()>::new();
    out
}

pub fn apply_property_cli(key: &str, value_str: &str, monitor: Option<i32>) {
    let arg = format!("{key}={value_str}");
    if let Some(m) = monitor {
        let m_str = m.to_string();
        run_cmd(&["setprop", "--property", &arg, "--monitor", &m_str]);
    } else {
        run_cmd(&["setprop", "--property", &arg]);
    }
}
