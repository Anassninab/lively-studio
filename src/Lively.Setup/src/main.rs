#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, IconData, Layout, Margin, Pos2, Rect, RichText,
    Sense, Stroke, Vec2, ViewportCommand,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const BUNDLE_URL: &str =
    "https://github.com/Anassninab/lively-studio/releases/latest/download/LivelyStudio-Bundle.zip";

#[derive(Clone, Debug)]
enum InstallState {
    Ready,
    Working { step: String, progress: f32 },
    Done(PathBuf),
    Failed(String),
}

struct SetupApp {
    install_dir: String,
    desktop_shortcut: bool,
    start_menu: bool,
    launch_after: bool,
    state: InstallState,
    rx: Option<Receiver<InstallState>>,
}

impl SetupApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut v = egui::Visuals::dark();
        v.panel_fill = Color32::from_rgb(11, 14, 21);
        v.window_fill = Color32::from_rgb(15, 19, 29);
        v.widgets.inactive.bg_fill = Color32::from_rgb(21, 26, 39);
        v.widgets.hovered.bg_fill = Color32::from_rgb(28, 35, 52);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(52, 211, 153));
        cc.egui_ctx.set_visuals(v);

        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let default_dir = local.join("Programs").join("LivelyStudio");

        Self {
            install_dir: default_dir.to_string_lossy().to_string(),
            desktop_shortcut: true,
            start_menu: true,
            launch_after: true,
            state: InstallState::Ready,
            rx: None,
        }
    }

    fn start_install(&mut self, ctx: &egui::Context) {
        let dir = PathBuf::from(self.install_dir.trim());
        let desktop = self.desktop_shortcut;
        let start_menu = self.start_menu;
        let launch = self.launch_after;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.state = InstallState::Working {
            step: "Preparing installation...".to_string(),
            progress: 0.05,
        };

        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let send = |st: InstallState| {
                let _ = tx.send(st);
                ctx_c.request_repaint();
            };

            match run_install(&dir, desktop, start_menu, launch, &send) {
                Ok(()) => send(InstallState::Done(dir)),
                Err(e) => send(InstallState::Failed(e)),
            }
        });
    }
}

fn run_install(
    dir: &Path,
    desktop: bool,
    start_menu: bool,
    launch: bool,
    send: &dyn Fn(InstallState),
) -> Result<(), String> {
    // 1. Ensure .NET 9 Desktop Runtime
    send(InstallState::Working {
        step: "Checking .NET 9 Desktop Runtime...".to_string(),
        progress: 0.10,
    });
    if !has_dotnet9_desktop() {
        send(InstallState::Working {
            step: "Installing .NET 9 Desktop Runtime...".to_string(),
            progress: 0.18,
        });
        let _ = Command::new("winget")
            .args([
                "install",
                "Microsoft.DotNet.DesktopRuntime.9",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }

    // 2. Download bundle zip with live size polling
    let zip_path = std::env::temp_dir().join("LivelyStudio-Bundle.zip");
    let _ = std::fs::remove_file(&zip_path);
    send(InstallState::Working {
        step: "Downloading Lively Studio bundle...".to_string(),
        progress: 0.25,
    });

    let zip_str = zip_path.to_string_lossy().to_string();
    let mut child = Command::new("curl.exe")
        .args(["-sL", "-o", &zip_str, BUNDLE_URL])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed to start curl.exe: {e}"))?;

    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if !status.success() {
                return Err(format!("Download failed (exit code {status})"));
            }
            break;
        }
        let mb = std::fs::metadata(&zip_path)
            .map(|m| m.len() as f32 / (1024.0 * 1024.0))
            .unwrap_or(0.0);
        let prog = (0.25 + (mb / 82.0).clamp(0.0, 1.0) * 0.50).min(0.75);
        send(InstallState::Working {
            step: format!("Downloading bundle... ({mb:.1} MB)"),
            progress: prog,
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
    }

    if !zip_path.exists() || std::fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0) < 1_000_000
    {
        return Err("Downloaded bundle is missing or incomplete".to_string());
    }

    // 3. Stop running processes
    send(InstallState::Working {
        step: "Stopping running Lively processes...".to_string(),
        progress: 0.78,
    });
    for proc_name in [
        "Lively.exe",
        "Lively.UI.WinUI.exe",
        "Lively.Player.WebView2.exe",
        "Lively.Watchdog.exe",
        "mpv.exe",
    ] {
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", proc_name])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    std::thread::sleep(std::time::Duration::from_millis(350));

    // 4. Extract archive
    send(InstallState::Working {
        step: "Extracting files...".to_string(),
        progress: 0.84,
    });
    std::fs::create_dir_all(dir).map_err(|e| format!("Failed to create folder: {e}"))?;
    let dir_str = dir.to_string_lossy().to_string();
    let tar_out = Command::new("tar.exe")
        .args(["-xf", &zip_str, "-C", &dir_str])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to run tar.exe: {e}"))?;
    if !tar_out.status.success() {
        return Err(format!(
            "Extraction failed: {}",
            String::from_utf8_lossy(&tar_out.stderr)
        ));
    }

    // 5. Shortcuts
    send(InstallState::Working {
        step: "Creating shortcuts...".to_string(),
        progress: 0.94,
    });
    let exe_path = dir.join("Lively.exe");
    let ico_path = dir.join("plugins").join("UI").join("appicon.ico");
    if desktop {
        create_shortcut("Desktop", "Lively Studio.lnk", &exe_path, dir, &ico_path);
    }
    if start_menu {
        create_shortcut("StartMenu", "Lively Studio.lnk", &exe_path, dir, &ico_path);
    }

    // 6. Launch
    if launch && exe_path.exists() {
        let _ = Command::new(&exe_path).current_dir(dir).spawn();
    }

    let _ = std::fs::remove_file(&zip_path);
    Ok(())
}

fn has_dotnet9_desktop() -> bool {
    let Ok(out) = Command::new("dotnet")
        .arg("--list-runtimes")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return false;
    };
    let s = String::from_utf8_lossy(&out.stdout);
    s.contains("Microsoft.WindowsDesktop.App 9.")
}

fn create_shortcut(kind: &str, name: &str, target: &Path, workdir: &Path, icon: &Path) {
    let ps_folder = if kind == "Desktop" {
        "[Environment]::GetFolderPath('Desktop')"
    } else {
        "[Environment]::GetFolderPath('Programs')"
    };
    let t = target.to_string_lossy().replace('\'', "''");
    let w = workdir.to_string_lossy().replace('\'', "''");
    let i = icon.to_string_lossy().replace('\'', "''");
    let n = name.replace('\'', "''");
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; $p = Join-Path ({ps_folder}) '{n}'; $s = $ws.CreateShortcut($p); $s.TargetPath = '{t}'; $s.WorkingDirectory = '{w}'; if (Test-Path '{i}') {{ $s.IconLocation = '{i}' }}; $s.Save()"
    );
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(rx) = &self.rx {
            while let Ok(st) = rx.try_recv() {
                self.state = st;
            }
        }

        let accent = Color32::from_rgb(52, 211, 153);
        let violet = Color32::from_rgb(167, 139, 250);
        let border = Color32::from_rgb(35, 44, 64);

        egui::TopBottomPanel::top("setup_top")
            .exact_height(42.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(15, 19, 29))
                    .stroke(Stroke::new(1.0_f32, border))
                    .inner_margin(Margin::symmetric(12, 6)),
            )
            .show(ctx, |ui| {
                let drag =
                    ui.interact(ui.max_rect(), ui.id().with("drag"), Sense::click_and_drag());
                if drag.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                ui.horizontal_centered(|ui| {
                    let (lr, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                    paint_logo(ui.painter(), lr, accent, violet);
                    ui.label(RichText::new("Lively Studio Setup").strong().size(14.5));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("✕").clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(11, 14, 21))
                    .inner_margin(Margin::same(22)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (lr, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                    paint_logo(ui.painter(), lr, accent, violet);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Lively Studio v2.0.0").size(20.0).strong());
                        ui.label(
                            RichText::new("Modern Rust Studio UI + GPU Live Wallpaper Engine")
                                .size(12.5)
                                .color(Color32::from_rgb(148, 163, 184)),
                        );
                    });
                });
                ui.add_space(18.0);

                match &self.state {
                    InstallState::Ready => {
                        ui.label(RichText::new("Install Location").strong());
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.install_dir)
                                    .desired_width(345.0),
                            );
                            if ui.button("Browse...").clicked() {
                                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                    self.install_dir = p.to_string_lossy().to_string();
                                }
                            }
                        });
                        ui.add_space(12.0);
                        ui.checkbox(&mut self.desktop_shortcut, "Create Desktop shortcut");
                        ui.checkbox(&mut self.start_menu, "Create Start Menu shortcut");
                        ui.checkbox(&mut self.launch_after, "Launch Lively Studio after install");

                        ui.with_layout(Layout::bottom_up(Align::RIGHT), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("  Install Now  ")
                                            .strong()
                                            .color(Color32::from_rgb(8, 22, 18)),
                                    )
                                    .fill(accent)
                                    .min_size(Vec2::new(130.0, 34.0)),
                                )
                                .clicked()
                            {
                                self.start_install(ctx);
                            }
                        });
                    }
                    InstallState::Working { step, progress } => {
                        ui.add_space(18.0);
                        ui.label(RichText::new(step).size(14.0).strong());
                        ui.add_space(10.0);
                        ui.add(egui::ProgressBar::new(*progress).show_percentage());
                        ctx.request_repaint_after(std::time::Duration::from_millis(80));
                    }
                    InstallState::Done(dir) => {
                        ui.add_space(14.0);
                        ui.label(
                            RichText::new("Installation Complete!")
                                .size(17.0)
                                .strong()
                                .color(accent),
                        );
                        ui.add_space(6.0);
                        ui.label(format!("Installed to: {}", dir.to_string_lossy()));
                        ui.with_layout(Layout::bottom_up(Align::RIGHT), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("  Finish  ")
                                            .strong()
                                            .color(Color32::from_rgb(8, 22, 18)),
                                    )
                                    .fill(accent)
                                    .min_size(Vec2::new(110.0, 32.0)),
                                )
                                .clicked()
                            {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }
                        });
                    }
                    InstallState::Failed(err) => {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Installation Failed")
                                .size(16.0)
                                .strong()
                                .color(Color32::from_rgb(248, 113, 113)),
                        );
                        ui.add_space(6.0);
                        ui.label(err);
                        ui.with_layout(Layout::bottom_up(Align::RIGHT), |ui| {
                            if ui.button("Retry").clicked() {
                                self.start_install(ctx);
                            }
                        });
                    }
                }
            });

        let r = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("border"),
        ))
        .rect_stroke(
            r,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
    }
}

fn paint_logo(painter: &egui::Painter, rect: Rect, accent: Color32, violet: Color32) {
    painter.rect(
        rect,
        CornerRadius::same(7),
        Color32::from_rgb(18, 25, 40),
        Stroke::new(1.5_f32, accent),
        egui::StrokeKind::Inside,
    );
    let c = rect.center();
    let s = rect.width() * 0.27;
    let apex = Pos2::new(c.x, c.y - s * 0.85);
    painter.line_segment(
        [Pos2::new(c.x - s, c.y + s * 0.55), apex],
        Stroke::new(2.0_f32, accent),
    );
    painter.line_segment(
        [apex, Pos2::new(c.x + s, c.y + s * 0.55)],
        Stroke::new(2.0_f32, violet),
    );
    painter.circle_filled(Pos2::new(c.x, c.y + s * 0.35), s * 0.28, accent);
}

fn parse_silent_args() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().collect();
    if !args.iter().any(|a| a == "--silent") {
        return None;
    }
    if let Some(i) = args.iter().position(|a| a == "--dir") {
        if let Some(dir) = args.get(i + 1) {
            return Some(PathBuf::from(dir));
        }
    }
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    Some(local.join("Programs").join("LivelyStudio"))
}

fn main() -> eframe::Result<()> {
    if let Some(dir) = parse_silent_args() {
        let _ = run_install(&dir, false, false, true, &|_| {});
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lively Studio Setup")
            .with_decorations(false)
            .with_icon(IconData::default())
            .with_inner_size([490.0, 360.0])
            .with_resizable(false),
        ..Default::default()
    };
    eframe::run_native(
        "Lively Studio Setup",
        options,
        Box::new(|cc| Ok(Box::new(SetupApp::new(cc)))),
    )
}
