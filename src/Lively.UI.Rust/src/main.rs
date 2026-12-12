#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icons;
mod lively;
mod theme;
mod thumbs;
mod updater;

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Instant;

use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontId, Layout, Margin, Pos2, Rect,
    ResizeDirection, RichText, Sense, Stroke, Vec2, ViewportCommand,
};
use icons::{generate_app_icon, paint_brand_logo, paint_icon, VectorIcon};
use lively::{
    apply_property_cli, data_dir, library_root, load_layout, load_library, load_properties,
    load_settings, load_youtube_prefs, open_in_explorer, run_cmd, save_settings,
    save_youtube_prefs, LayoutEntry, LivelyProp, LivelySettings, PropKind, WallpaperItem,
    WpCategory, YoutubePrefs,
};
use theme::{
    apply_theme, load_theme, resolve_palette, save_theme, ThemePalette, UiThemeConfig,
    THEME_PRESETS,
};
use thumbs::ThumbCache;
use updater::{
    open_url, spawn_check, spawn_download_and_apply, UpdateStatus, CURRENT_VERSION, REPO_NAME,
    REPO_OWNER,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Library,
    Customize,
    AddWallpaper,
    Displays,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Themes,
    General,
    Performance,
    Wallpaper,
    AudioInput,
    System,
}

struct Toast {
    msg: String,
    created: Instant,
}

struct LivelyStudioApp {
    tab: NavTab,
    settings_tab: SettingsTab,
    settings: LivelySettings,
    yt_prefs: YoutubePrefs,
    theme_cfg: UiThemeConfig,
    palette: ThemePalette,
    items: Vec<WallpaperItem>,
    layout: Vec<LayoutEntry>,
    thumbs: ThumbCache,

    search: String,
    prop_search: String,
    settings_search: String,
    category: WpCategory,

    selected_wp: Option<WallpaperItem>,
    props: Vec<LivelyProp>,

    custom_input: String,
    paused: bool,
    desktop_icons: bool,
    confirm_delete: Option<PathBuf>,
    toast: Option<Toast>,
    last_refresh: Instant,
    quick_refresh_until: Option<Instant>,
    update_status: UpdateStatus,
    update_rx: Option<Receiver<UpdateStatus>>,
}

impl LivelyStudioApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let theme_cfg = load_theme();
        let palette = resolve_palette(&theme_cfg);
        apply_theme(&cc.egui_ctx, &palette);

        let settings = load_settings();
        let yt_prefs = load_youtube_prefs();
        let items = load_library(Some(&settings.wallpaper_dir));
        let layout = load_layout();
        let custom_input = settings.saved_url.clone();

        let mut app = Self {
            tab: NavTab::Library,
            settings_tab: SettingsTab::Themes,
            settings,
            yt_prefs,
            theme_cfg,
            palette,
            items,
            layout,
            thumbs: ThumbCache::new(cc.egui_ctx.clone()),
            search: String::new(),
            prop_search: String::new(),
            settings_search: String::new(),
            category: WpCategory::All,
            selected_wp: None,
            props: Vec::new(),
            custom_input,
            paused: false,
            desktop_icons: true,
            confirm_delete: None,
            toast: None,
            last_refresh: Instant::now(),
            quick_refresh_until: None,
            update_status: UpdateStatus::Idle,
            update_rx: None,
        };

        if app.theme_cfg.auto_check_updates {
            app.update_status = UpdateStatus::Checking;
            app.update_rx = Some(spawn_check(cc.egui_ctx.clone()));
        }

        if let Some(active) = app.find_active_item() {
            app.select_for_customize(active);
        } else if let Some(first) = app.items.iter().find(|i| i.has_properties).cloned() {
            app.select_for_customize(first);
        }
        app
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some(Toast {
            msg: msg.into(),
            created: Instant::now(),
        });
    }

    fn refresh_data(&mut self) {
        self.items = load_library(Some(&self.settings.wallpaper_dir));
        self.layout = load_layout();
        self.last_refresh = Instant::now();
    }

    fn find_active_item(&self) -> Option<WallpaperItem> {
        for entry in &self.layout {
            let p = Path::new(&entry.lively_info_path);
            if let Some(found) = self
                .items
                .iter()
                .find(|it| p == it.dir || p.parent().map(|d| d == it.dir).unwrap_or(false))
            {
                return Some(found.clone());
            }
        }
        None
    }

    fn is_active_item(&self, item: &WallpaperItem) -> bool {
        self.layout.iter().any(|entry| {
            let p = Path::new(&entry.lively_info_path);
            p == item.dir || p.parent().map(|d| d == item.dir).unwrap_or(false)
        })
    }

    fn select_for_customize(&mut self, item: WallpaperItem) {
        self.props = load_properties(&item, Some(&self.settings.wallpaper_dir));
        self.selected_wp = Some(item);
    }

    fn set_wallpaper_path(&mut self, path: &Path, label: &str) {
        let s = path.to_string_lossy().to_string();
        run_cmd(&["setwp", "--file", &s]);
        self.quick_refresh_until = Some(Instant::now() + std::time::Duration::from_secs(3));
        self.notify(format!("Applied: {label}"));
    }

    fn save_settings_and_notify(&mut self, msg: &str) {
        match save_settings(&self.settings) {
            Ok(()) => self.notify(msg),
            Err(e) => self.notify(format!("Save failed: {e}")),
        }
    }

    fn update_theme(&mut self, ctx: &egui::Context, cfg: UiThemeConfig) {
        self.theme_cfg = cfg;
        self.palette = resolve_palette(&self.theme_cfg);
        apply_theme(ctx, &self.palette);
        save_theme(&self.theme_cfg);
    }
}

impl eframe::App for LivelyStudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.thumbs.poll(ctx);

        if let Some(rx) = &self.update_rx {
            if let Ok(st) = rx.try_recv() {
                self.update_status = st;
                self.update_rx = None;
            }
        }

        let quick = self
            .quick_refresh_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);
        let poll_interval = if quick { 0.35 } else { 2.0 };
        if self.last_refresh.elapsed().as_secs_f32() > poll_interval {
            if quick {
                self.items = load_library(Some(&self.settings.wallpaper_dir));
            }
            self.layout = load_layout();
            self.last_refresh = Instant::now();
        }

        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(file) = dropped.first() {
            if let Some(path) = &file.path {
                let name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                self.set_wallpaper_path(path, &name);
            }
        }

        handle_window_resize(ctx);
        self.draw_top_bar(ctx);
        self.draw_sidebar(ctx);

        let bg = self.palette.bg;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg).inner_margin(Margin::same(18)))
            .show(ctx, |ui| match self.tab {
                NavTab::Library => self.ui_library(ui, ctx),
                NavTab::Customize => self.ui_customize(ui),
                NavTab::AddWallpaper => self.ui_add_wallpaper(ui, ctx),
                NavTab::Displays => self.ui_displays(ui),
                NavTab::Settings => self.ui_settings(ui, ctx),
            });

        self.draw_toast(ctx);

        // Subtle outer border for borderless window
        let screen = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("outer_border"),
        ))
        .rect_stroke(
            screen,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, self.palette.border),
            egui::StrokeKind::Inside,
        );
    }
}

fn handle_window_resize(ctx: &egui::Context) {
    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_max {
        return;
    }
    let rect = ctx.screen_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let m = 5.0_f32;
    let left = pos.x < rect.left() + m;
    let right = pos.x > rect.right() - m;
    let top = pos.y < rect.top() + m;
    let bottom = pos.y > rect.bottom() - m;

    let dir = match (left, right, top, bottom) {
        (true, false, true, false) => Some(ResizeDirection::NorthWest),
        (false, true, true, false) => Some(ResizeDirection::NorthEast),
        (true, false, false, true) => Some(ResizeDirection::SouthWest),
        (false, true, false, true) => Some(ResizeDirection::SouthEast),
        (true, false, false, false) => Some(ResizeDirection::West),
        (false, true, false, false) => Some(ResizeDirection::East),
        (false, false, true, false) => Some(ResizeDirection::North),
        (false, false, false, true) => Some(ResizeDirection::South),
        _ => None,
    };

    if let Some(d) = dir {
        let cursor = match d {
            ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
            ResizeDirection::East | ResizeDirection::West => CursorIcon::ResizeHorizontal,
            ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
            ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
        };
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
        }
    }
}

impl LivelyStudioApp {
    fn draw_top_bar(&mut self, ctx: &egui::Context) {
        let pal = self.palette;
        egui::TopBottomPanel::top("top_bar")
            .exact_height(48.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.surface)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(Margin::symmetric(12, 6)),
            )
            .show(ctx, |ui| {
                let bar_rect = ui.max_rect();
                let drag_resp = ui.interact(
                    bar_rect,
                    ui.id().with("titlebar_drag"),
                    Sense::click_and_drag(),
                );
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
                }

                ui.horizontal_centered(|ui| {
                    // Custom brand logo
                    let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                    paint_brand_logo(ui.painter(), logo_rect, pal.accent);

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Lively")
                            .font(FontId::proportional(16.5))
                            .strong()
                            .color(pal.text),
                    );
                    egui::Frame::new()
                        .fill(pal.accent.gamma_multiply(0.16))
                        .stroke(Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.45)))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("STUDIO")
                                    .font(FontId::proportional(10.0))
                                    .strong()
                                    .color(pal.accent),
                            );
                        });

                    if let Some(active) = self.find_active_item() {
                        ui.add_space(10.0);
                        egui::Frame::new()
                            .fill(pal.card)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(10, 3))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("●")
                                            .size(9.5)
                                            .color(Color32::from_rgb(52, 211, 153)),
                                    );
                                    ui.label(
                                        RichText::new(&active.title).size(12.0).color(pal.text),
                                    );
                                });
                            });
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Window Close button
                        if win_control_btn(ui, VectorIcon::Close, pal.text, true) {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        // Window Maximize / Restore button
                        if win_control_btn(ui, VectorIcon::Maximize, pal.text, false) {
                            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
                        }
                        // Window Minimize button
                        if win_control_btn(ui, VectorIcon::Minimize, pal.text, false) {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }

                        ui.add_space(10.0);

                        if icon_pill_button(ui, VectorIcon::Refresh, "Refresh", pal) {
                            self.refresh_data();
                            self.notify(format!("Loaded {} wallpapers", self.items.len()));
                        }

                        let pause_icon = if self.paused {
                            VectorIcon::Play
                        } else {
                            VectorIcon::Pause
                        };
                        let pause_txt = if self.paused { "Resume" } else { "Pause" };
                        if icon_pill_button(ui, pause_icon, pause_txt, pal) {
                            self.paused = !self.paused;
                            run_cmd(&["--play", if self.paused { "false" } else { "true" }]);
                            self.notify(if self.paused {
                                "Wallpapers paused"
                            } else {
                                "Wallpapers resumed"
                            });
                        }

                        if icon_pill_button(ui, VectorIcon::Shuffle, "Random", pal) {
                            run_cmd(&["setwp", "--file", "random"]);
                            self.quick_refresh_until =
                                Some(Instant::now() + std::time::Duration::from_secs(3));
                            self.notify("Applied random wallpaper");
                        }

                        if let UpdateStatus::Available(rel) = &self.update_status {
                            let lbl = format!("Update {}", rel.version);
                            if icon_pill_button(ui, VectorIcon::Sparkles, &lbl, pal) {
                                self.tab = NavTab::Settings;
                                self.settings_tab = SettingsTab::System;
                            }
                        }
                    });
                });
            });
    }

    fn draw_sidebar(&mut self, ctx: &egui::Context) {
        let pal = self.palette;
        egui::SidePanel::left("sidebar")
            .exact_width(196.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.surface)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                let nav = [
                    (NavTab::Library, VectorIcon::Grid, "Library"),
                    (NavTab::Customize, VectorIcon::Sliders, "Customize"),
                    (NavTab::AddWallpaper, VectorIcon::Plus, "Add Wallpaper"),
                    (NavTab::Displays, VectorIcon::Monitor, "Control Panel"),
                    (NavTab::Settings, VectorIcon::Gear, "Settings"),
                ];

                for (tab, icon, label) in nav {
                    let selected = self.tab == tab;
                    let t_anim =
                        ui.ctx()
                            .animate_bool_with_time(ui.id().with(label), selected, 0.16);

                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(172.0, 38.0), Sense::click());
                    let hovered = resp.hovered();

                    let bg = if selected {
                        pal.accent.gamma_multiply(0.18 * t_anim.max(0.2))
                    } else if hovered {
                        pal.card_hover
                    } else {
                        Color32::TRANSPARENT
                    };
                    let stroke = if selected {
                        Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.55))
                    } else {
                        Stroke::NONE
                    };

                    ui.painter().rect(
                        rect,
                        CornerRadius::same(8),
                        bg,
                        stroke,
                        egui::StrokeKind::Inside,
                    );

                    if selected {
                        let bar = Rect::from_min_size(
                            Pos2::new(rect.left() + 3.0, rect.top() + 8.0),
                            Vec2::new(3.0, rect.height() - 16.0),
                        );
                        ui.painter()
                            .rect_filled(bar, CornerRadius::same(2), pal.accent);
                    }

                    let icon_col = if selected { pal.accent } else { pal.muted };
                    let text_col = if selected { pal.text } else { pal.muted };
                    let icon_rect = Rect::from_center_size(
                        Pos2::new(rect.left() + 24.0, rect.center().y),
                        Vec2::splat(16.0),
                    );
                    paint_icon(ui.painter(), icon_rect, icon, icon_col);
                    ui.painter().text(
                        Pos2::new(rect.left() + 42.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(14.0),
                        text_col,
                    );

                    if resp.clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(4.0);
                }

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.add_space(2.0);
                    let (qrect, qresp) =
                        ui.allocate_exact_size(Vec2::new(172.0, 36.0), Sense::click());
                    let qhover = qresp.hovered();
                    let qcol = Color32::from_rgb(248, 113, 113);
                    ui.painter().rect(
                        qrect,
                        CornerRadius::same(8),
                        if qhover {
                            qcol.gamma_multiply(0.18)
                        } else {
                            pal.card
                        },
                        Stroke::new(1.0_f32, if qhover { qcol } else { pal.border }),
                        egui::StrokeKind::Inside,
                    );
                    let qicon_rect = Rect::from_center_size(
                        Pos2::new(qrect.left() + 24.0, qrect.center().y),
                        Vec2::splat(15.0),
                    );
                    paint_icon(ui.painter(), qicon_rect, VectorIcon::Power, qcol);
                    ui.painter().text(
                        Pos2::new(qrect.left() + 42.0, qrect.center().y),
                        egui::Align2::LEFT_CENTER,
                        "Quit Lively",
                        FontId::proportional(13.5),
                        qcol,
                    );
                    if qresp.clicked() {
                        run_cmd(&["--shutdown", "true"]);
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("{} wallpapers loaded", self.items.len()))
                            .size(11.5)
                            .color(pal.muted),
                    );
                });
            });
    }

    fn ui_library(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let pal = self.palette;
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Library").size(22.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                search_box(
                    ui,
                    &mut self.search,
                    "Search title or author...",
                    240.0,
                    pal,
                );
            });
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let cats = [
                (WpCategory::All, "All"),
                (WpCategory::Video, "Video"),
                (WpCategory::Web, "Web / Audio"),
                (WpCategory::Gif, "GIF"),
                (WpCategory::Picture, "Picture"),
                (WpCategory::App, "Apps"),
            ];
            for (cat, name) in cats {
                let active = self.category == cat;
                let btn = egui::Button::new(RichText::new(name).size(12.5).color(if active {
                    Color32::WHITE
                } else {
                    pal.muted
                }))
                .fill(if active {
                    pal.accent.gamma_multiply(0.35)
                } else {
                    pal.card
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if active { pal.accent } else { pal.border },
                ))
                .corner_radius(CornerRadius::same(14));
                if ui.add(btn).clicked() {
                    self.category = cat;
                }
            }
        });
        ui.add_space(10.0);

        if let Some(active) = self.find_active_item() {
            egui::Frame::new()
                .fill(pal.card)
                .stroke(Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.55)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (trect, _) =
                            ui.allocate_exact_size(Vec2::new(88.0, 50.0), Sense::hover());
                        if let Some(tp) = &active.thumb_path {
                            if let Some(tex) = self.thumbs.get(tp) {
                                ui.painter().image(
                                    tex.id(),
                                    trect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                ui.painter()
                                    .rect_filled(trect, CornerRadius::same(6), pal.surface);
                            }
                        } else {
                            ui.painter()
                                .rect_filled(trect, CornerRadius::same(6), pal.surface);
                        }

                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("CURRENTLY USING")
                                        .size(10.5)
                                        .strong()
                                        .color(Color32::from_rgb(52, 211, 153)),
                                );
                                ui.label(
                                    RichText::new(format!("•  {}", active.wp_type_label))
                                        .size(10.5)
                                        .color(pal.muted),
                                );
                            });
                            ui.label(
                                RichText::new(&active.title)
                                    .size(15.0)
                                    .strong()
                                    .color(pal.text),
                            );
                            let by = if !active.author.is_empty() {
                                format!("by {}", active.author)
                            } else {
                                active.desc.clone()
                            };
                            if !by.is_empty() {
                                ui.label(RichText::new(by).size(11.5).color(pal.muted));
                            }
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_pill_button(ui, VectorIcon::Refresh, "Reload", pal) {
                                run_cmd(&["setwp", "--file", "reload"]);
                                self.notify("Reloaded active wallpaper");
                            }
                            if active.has_properties
                                && icon_pill_button(ui, VectorIcon::Sliders, "Customize", pal)
                            {
                                self.select_for_customize(active.clone());
                                self.tab = NavTab::Customize;
                            }
                        });
                    });
                });
            ui.add_space(12.0);
        } else {
            ui.add_space(2.0);
        }

        let q = self.search.trim().to_lowercase();
        let filtered: Vec<WallpaperItem> = self
            .items
            .iter()
            .filter(|it| self.category == WpCategory::All || it.category == self.category)
            .filter(|it| {
                q.is_empty()
                    || it.title.to_lowercase().contains(&q)
                    || it.author.to_lowercase().contains(&q)
                    || it.desc.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        if filtered.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new(
                        "No matching wallpapers found. Drop a file here or open Add Wallpaper.",
                    )
                    .color(pal.muted),
                );
            });
            return;
        }

        let avail_w = ui.available_width();
        let min_card_w = match self.settings.tile_size {
            0 => 200.0,
            2 => 290.0,
            _ => 240.0,
        };
        let cols = ((avail_w + 14.0) / (min_card_w + 14.0)).floor().max(1.0) as usize;
        let card_w = ((avail_w - 14.0 * (cols as f32 - 1.0)) / cols as f32).max(180.0);
        let thumb_h = (card_w * 9.0 / 16.0).round();

        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("wp_cards_grid")
                .spacing(Vec2::new(14.0, 14.0))
                .show(ui, |ui| {
                    for (idx, item) in filtered.iter().enumerate() {
                        let is_active = self.is_active_item(item);
                        let card_id = ui.id().with(&item.folder_name);

                        let (rect, _) = ui
                            .allocate_exact_size(Vec2::new(card_w, thumb_h + 98.0), Sense::hover());
                        let hovered = ui.rect_contains_pointer(rect);
                        let hover_t = ctx.animate_bool_with_time(card_id, hovered, 0.14);

                        let bg = if hover_t > 0.05 {
                            pal.card_hover
                        } else {
                            pal.card
                        };
                        let border_col = if is_active {
                            pal.accent
                        } else if hover_t > 0.05 {
                            pal.accent.gamma_multiply(0.4 + 0.5 * hover_t)
                        } else {
                            pal.border
                        };

                        let painter = ui.painter();
                        painter.rect(
                            rect,
                            CornerRadius::same(10),
                            bg,
                            Stroke::new(if is_active { 2.0_f32 } else { 1.0_f32 }, border_col),
                            egui::StrokeKind::Inside,
                        );

                        let thumb_rect = Rect::from_min_size(
                            rect.min + Vec2::new(6.0, 6.0),
                            Vec2::new(card_w - 12.0, thumb_h - 6.0),
                        );
                        if let Some(tp) = &item.thumb_path {
                            if let Some(tex) = self.thumbs.get(tp) {
                                painter.image(
                                    tex.id(),
                                    thumb_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                painter.rect_filled(thumb_rect, CornerRadius::same(7), pal.surface);
                            }
                        } else {
                            painter.rect_filled(thumb_rect, CornerRadius::same(7), pal.surface);
                        }

                        let badge_rect = Rect::from_min_size(
                            thumb_rect.min + Vec2::new(6.0, 6.0),
                            Vec2::new(68.0, 19.0),
                        );
                        painter.rect_filled(
                            badge_rect,
                            CornerRadius::same(5),
                            Color32::from_rgba_unmultiplied(10, 14, 22, 205),
                        );
                        painter.text(
                            badge_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            item.wp_type_label,
                            FontId::proportional(10.5),
                            pal.accent,
                        );

                        if is_active {
                            let act_rect = Rect::from_min_size(
                                Pos2::new(thumb_rect.right() - 62.0, thumb_rect.top() + 6.0),
                                Vec2::new(56.0, 19.0),
                            );
                            painter.rect_filled(
                                act_rect,
                                CornerRadius::same(5),
                                Color32::from_rgb(16, 185, 129),
                            );
                            painter.text(
                                act_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "ACTIVE",
                                FontId::proportional(10.0),
                                Color32::from_rgb(6, 24, 18),
                            );
                        }

                        let body_rect = Rect::from_min_max(
                            Pos2::new(rect.left() + 10.0, thumb_rect.bottom() + 6.0),
                            Pos2::new(rect.right() - 10.0, rect.bottom() - 8.0),
                        );
                        let mut child = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(body_rect)
                                .layout(Layout::top_down(Align::LEFT)),
                        );
                        child.add(
                            egui::Label::new(
                                RichText::new(&item.title)
                                    .size(14.0)
                                    .strong()
                                    .color(pal.text),
                            )
                            .truncate(),
                        );
                        let sub = if !item.author.is_empty() {
                            format!("by {}", item.author)
                        } else {
                            item.desc.clone()
                        };
                        child.add(
                            egui::Label::new(
                                RichText::new(if sub.is_empty() {
                                    "Local wallpaper"
                                } else {
                                    &sub
                                })
                                .size(11.5)
                                .color(pal.muted),
                            )
                            .truncate(),
                        );
                        child.add_space(6.0);
                        child.horizontal(|ui| {
                            let set_icon = if is_active {
                                VectorIcon::Check
                            } else {
                                VectorIcon::Play
                            };
                            if small_icon_btn(
                                ui,
                                set_icon,
                                Some(if is_active { "Active" } else { "Set" }),
                                if is_active { pal.accent } else { pal.text },
                                pal,
                            ) {
                                self.set_wallpaper_path(&item.dir, &item.title);
                            }

                            if item.has_properties
                                && small_icon_btn(ui, VectorIcon::Sliders, None, pal.text, pal)
                            {
                                self.select_for_customize(item.clone());
                                self.tab = NavTab::Customize;
                            }

                            if small_icon_btn(ui, VectorIcon::Folder, None, pal.muted, pal) {
                                open_in_explorer(&item.dir);
                            }

                            if small_icon_btn(
                                ui,
                                VectorIcon::Trash,
                                None,
                                Color32::from_rgb(248, 113, 113),
                                pal,
                            ) {
                                self.confirm_delete = Some(item.dir.clone());
                            }
                        });

                        if (idx + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
        });

        if let Some(target_dir) = self.confirm_delete.clone() {
            egui::Window::new("Delete Wallpaper?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Remove this wallpaper folder from your library?");
                    ui.label(
                        RichText::new(target_dir.to_string_lossy().as_ref())
                            .size(11.0)
                            .color(pal.muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Delete").clicked() {
                            let _ = std::fs::remove_dir_all(&target_dir);
                            self.confirm_delete = None;
                            self.refresh_data();
                            self.notify("Wallpaper deleted");
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_delete = None;
                        }
                    });
                });
        }
    }

    fn ui_customize(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette;
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Customize Wallpaper").size(22.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_pill_button(ui, VectorIcon::Undo, "Restore Defaults", pal) {
                    apply_property_cli("lively_default_settings_reload", "true", None);
                    if let Some(wp) = self.selected_wp.clone() {
                        self.props = load_properties(&wp, Some(&self.settings.wallpaper_dir));
                    }
                    self.notify("Restored wallpaper defaults");
                }
                ui.add_space(6.0);
                search_box(
                    ui,
                    &mut self.prop_search,
                    "Filter properties...",
                    200.0,
                    pal,
                );
            });
        });
        ui.add_space(10.0);

        let customizable: Vec<WallpaperItem> = self
            .items
            .iter()
            .filter(|i| i.has_properties)
            .cloned()
            .collect();

        if customizable.is_empty() {
            ui.label(
                RichText::new("No customizable wallpapers (with LivelyProperties.json) found.")
                    .color(pal.muted),
            );
            return;
        }

        let current_title = self
            .selected_wp
            .as_ref()
            .map(|w| w.title.clone())
            .unwrap_or_else(|| "Select wallpaper...".to_string());

        // Selected wallpaper preview banner
        if let Some(wp) = self.selected_wp.clone() {
            egui::Frame::new()
                .fill(pal.card)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (trect, _) =
                            ui.allocate_exact_size(Vec2::new(96.0, 54.0), Sense::hover());
                        if let Some(tp) = &wp.thumb_path {
                            if let Some(tex) = self.thumbs.get(tp) {
                                ui.painter().image(
                                    tex.id(),
                                    trect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                ui.painter()
                                    .rect_filled(trect, CornerRadius::same(6), pal.surface);
                            }
                        } else {
                            ui.painter()
                                .rect_filled(trect, CornerRadius::same(6), pal.surface);
                        }

                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&wp.title).size(15.0).strong().color(pal.text));
                            let sub = if !wp.author.is_empty() {
                                format!("{}  •  by {}", wp.wp_type_label, wp.author)
                            } else {
                                wp.wp_type_label.to_string()
                            };
                            ui.label(RichText::new(sub).size(12.0).color(pal.muted));
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_pill_button(ui, VectorIcon::Play, "Apply", pal) {
                                self.set_wallpaper_path(&wp.dir, &wp.title);
                            }
                            ui.add_space(6.0);
                            egui::ComboBox::from_id_salt("cust_wp_picker")
                                .selected_text(&current_title)
                                .show_ui(ui, |ui| {
                                    for item in &customizable {
                                        let sel = self
                                            .selected_wp
                                            .as_ref()
                                            .map(|s| s.folder_name == item.folder_name)
                                            .unwrap_or(false);
                                        if ui.selectable_label(sel, &item.title).clicked() {
                                            self.select_for_customize(item.clone());
                                        }
                                    }
                                });
                        });
                    });
                });
        }
        ui.add_space(12.0);

        if self.props.is_empty() {
            ui.label("Selected wallpaper has no configurable properties.");
            return;
        }

        let pq = self.prop_search.trim().to_lowercase();
        let avail_w = ui.available_width();
        let n_cols = if avail_w >= 980.0 {
            3
        } else if avail_w >= 620.0 {
            2
        } else {
            1
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut updates: Vec<(String, String)> = Vec::new();

            let visible_indices: Vec<usize> = self
                .props
                .iter()
                .enumerate()
                .filter(|(_, prop)| {
                    pq.is_empty()
                        || prop.text.to_lowercase().contains(&pq)
                        || prop.key.to_lowercase().contains(&pq)
                })
                .map(|(idx, _)| idx)
                .collect();

            let mut render_prop = |ui: &mut egui::Ui, prop: &mut LivelyProp, col_w: f32| {
                let icon = match &prop.kind {
                    PropKind::Label => VectorIcon::Sparkles,
                    PropKind::Checkbox(_) => VectorIcon::Check,
                    PropKind::Slider { .. } => VectorIcon::Sliders,
                    PropKind::Dropdown { .. } | PropKind::FolderDropdown { .. } => VectorIcon::Grid,
                    PropKind::Color(_) => VectorIcon::Palette,
                    PropKind::Textbox(_) => VectorIcon::Gear,
                    PropKind::Button => VectorIcon::Bolt,
                };

                egui::Frame::new()
                    .fill(pal.card)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width((col_w - 22.0).max(160.0));
                        ui.set_min_height(30.0);
                        match &mut prop.kind {
                            PropKind::Label => {
                                ui.horizontal(|ui| {
                                    icon_badge(ui, icon, pal.accent, pal);
                                    ui.label(
                                        RichText::new(&prop.text)
                                            .size(13.0)
                                            .strong()
                                            .color(pal.accent),
                                    );
                                });
                            }
                            PropKind::Checkbox(val) => {
                                ui.horizontal(|ui| {
                                    icon_badge(ui, icon, pal.accent, pal);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&prop.text).size(12.5).color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if modern_toggle(ui, ui.id().with(&prop.key), val, pal) {
                                            updates.push((prop.key.clone(), val.to_string()));
                                        }
                                    });
                                });
                            }
                            PropKind::Slider {
                                value,
                                min,
                                max,
                                step,
                            } => {
                                ui.horizontal(|ui| {
                                    icon_badge(ui, icon, pal.accent, pal);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&prop.text).size(12.5).color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        egui::Frame::new()
                                            .fill(pal.surface)
                                            .corner_radius(CornerRadius::same(5))
                                            .inner_margin(Margin::symmetric(6, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(format!("{value:.1}"))
                                                        .size(11.0)
                                                        .monospace()
                                                        .color(pal.accent),
                                                );
                                            });
                                        ui.spacing_mut().slider_width =
                                            (col_w * 0.34).clamp(72.0, 150.0);
                                        let s = egui::Slider::new(value, *min..=*max)
                                            .step_by((*step).max(0.001))
                                            .show_value(false);
                                        if ui.add(s).changed() {
                                            updates.push((prop.key.clone(), format!("{value:.3}")));
                                        }
                                    });
                                });
                            }
                            PropKind::Dropdown { value, items } => {
                                let label = items
                                    .get(*value)
                                    .cloned()
                                    .unwrap_or_else(|| value.to_string());
                                ui.horizontal(|ui| {
                                    icon_badge(ui, icon, pal.accent, pal);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&prop.text).size(12.5).color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        egui::ComboBox::from_id_salt(&prop.key)
                                            .selected_text(label)
                                            .width(105.0)
                                            .show_ui(ui, |ui| {
                                                for (idx, it) in items.iter().enumerate() {
                                                    if ui
                                                        .selectable_label(*value == idx, it)
                                                        .clicked()
                                                    {
                                                        *value = idx;
                                                        updates.push((
                                                            prop.key.clone(),
                                                            idx.to_string(),
                                                        ));
                                                    }
                                                }
                                            });
                                    });
                                });
                            }
                            PropKind::FolderDropdown { value, files, .. } => {
                                ui.horizontal(|ui| {
                                    icon_badge(ui, icon, pal.accent, pal);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&prop.text).size(12.5).color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        egui::ComboBox::from_id_salt(&prop.key)
                                            .selected_text(value.as_str())
                                            .width(120.0)
                                            .show_ui(ui, |ui| {
                                                for f in files.iter() {
                                                    if ui.selectable_label(value == f, f).clicked()
                                                    {
                                                        *value = f.clone();
                                                        updates.push((prop.key.clone(), f.clone()));
                                                    }
                                                }
                                            });
                                    });
                                });
                            }
                            PropKind::Color(hex) => {
                                let mut rgb = parse_hex_color(hex);
                                ui.horizontal(|ui| {
                                    icon_badge(ui, icon, pal.accent, pal);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&prop.text).size(12.5).color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                                            *hex = format!(
                                                "#{:02x}{:02x}{:02x}",
                                                rgb[0], rgb[1], rgb[2]
                                            );
                                            updates.push((prop.key.clone(), hex.clone()));
                                        }
                                        ui.label(
                                            RichText::new(hex.as_str())
                                                .size(11.0)
                                                .monospace()
                                                .color(pal.muted),
                                        );
                                    });
                                });
                            }
                            PropKind::Textbox(txt) => {
                                ui.horizontal(|ui| {
                                    icon_badge(ui, icon, pal.accent, pal);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&prop.text).size(12.5).color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.button("Apply").clicked() {
                                            updates.push((prop.key.clone(), txt.clone()));
                                        }
                                        let r = ui.add(
                                            egui::TextEdit::singleline(txt)
                                                .desired_width((col_w * 0.35).clamp(70.0, 140.0)),
                                        );
                                        if r.lost_focus() {
                                            updates.push((prop.key.clone(), txt.clone()));
                                        }
                                    });
                                });
                            }
                            PropKind::Button => {
                                ui.horizontal(|ui| {
                                    icon_badge(ui, icon, pal.accent, pal);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&prop.text).size(12.5).color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.button("Trigger").clicked() {
                                            updates.push((prop.key.clone(), "true".to_string()));
                                        }
                                    });
                                });
                            }
                        }
                    });
                ui.add_space(5.0);
            };

            if n_cols > 1 {
                ui.columns(n_cols, |cols| {
                    for (c, col_ui) in cols.iter_mut().enumerate() {
                        let cw = col_ui.available_width();
                        for &idx in visible_indices.iter().skip(c).step_by(n_cols) {
                            render_prop(col_ui, &mut self.props[idx], cw);
                        }
                    }
                });
            } else {
                for &idx in &visible_indices {
                    let cw = ui.available_width();
                    render_prop(ui, &mut self.props[idx], cw);
                }
            }

            for (k, v) in updates {
                apply_property_cli(&k, &v, None);
            }
        });
    }

    fn ui_add_wallpaper(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let pal = self.palette;
        ui.heading(RichText::new("Add Wallpaper").size(22.0).strong());
        ui.label(
            RichText::new(
                "Import local videos, GIFs, images, HTML scenes, or apply any YouTube / web link.",
            )
            .color(pal.muted),
        );
        ui.add_space(14.0);

        let hovering_file = ctx.input(|i| !i.raw.hovered_files.is_empty());

        ui.columns(2, |cols| {
            let cw0 = cols[0].available_width();
            egui::Frame::new()
                .fill(if hovering_file {
                    pal.accent.gamma_multiply(0.14)
                } else {
                    pal.card
                })
                .stroke(Stroke::new(
                    1.5_f32,
                    if hovering_file {
                        pal.accent
                    } else {
                        pal.border
                    },
                ))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(18))
                .show(&mut cols[0], |ui| {
                    ui.set_width((cw0 - 38.0).max(200.0));
                    ui.set_min_height(190.0);
                    ui.horizontal(|ui| {
                        icon_badge(ui, VectorIcon::Folder, pal.accent, pal);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Local File or Package")
                                    .size(15.5)
                                    .strong()
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new("Drag & drop anywhere or browse from disk")
                                    .size(12.0)
                                    .color(pal.muted),
                            );
                        });
                    });
                    ui.add_space(14.0);

                    ui.horizontal_wrapped(|ui| {
                        for ext in ["MP4", "MKV", "WebM", "GIF", "PNG", "JPG", "HTML", "ZIP"] {
                            egui::Frame::new()
                                .fill(pal.surface)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(7, 3))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(ext).size(11.0).color(pal.muted));
                                });
                        }
                    });
                    ui.add_space(18.0);
                    if icon_pill_button(ui, VectorIcon::Plus, "Browse Local File...", pal) {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter(
                                "Wallpapers",
                                &[
                                    "mp4", "mkv", "webm", "mov", "avi", "gif", "png", "jpg",
                                    "jpeg", "html", "zip",
                                ],
                            )
                            .pick_file()
                        {
                            self.custom_input = path.to_string_lossy().to_string();
                            self.set_wallpaper_path(&path, "Selected file");
                        }
                    }
                });

            let cw1 = cols[1].available_width();
            egui::Frame::new()
                .fill(pal.card)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(18))
                .show(&mut cols[1], |ui| {
                    ui.set_width((cw1 - 38.0).max(200.0));
                    ui.set_min_height(190.0);
                    ui.horizontal(|ui| {
                        icon_badge(ui, VectorIcon::Sparkles, pal.accent, pal);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Web & Video Stream URL")
                                    .size(15.5)
                                    .strong()
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new("Play YouTube videos, Shadertoy, or live websites")
                                    .size(12.0)
                                    .color(pal.muted),
                            );
                        });
                    });
                    ui.add_space(14.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.custom_input)
                            .hint_text(r"https://www.youtube.com/watch?v=... or https://...")
                            .desired_width((cw1 - 46.0).max(160.0)),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let mut audio_on = !self.yt_prefs.muted;
                        if modern_toggle(ui, ui.id().with("yt_url_audio"), &mut audio_on, pal) {
                            self.yt_prefs.muted = !audio_on;
                            save_youtube_prefs(&self.yt_prefs);
                            self.notify(if audio_on {
                                "YouTube audio enabled"
                            } else {
                                "YouTube audio muted"
                            });
                        }
                        ui.label(
                            RichText::new(if audio_on { "Audio ON" } else { "Muted" })
                                .size(12.0)
                                .color(pal.muted),
                        );
                        ui.add_space(12.0);
                        ui.label(RichText::new("Quality:").size(12.0).color(pal.muted));
                        egui::ComboBox::from_id_salt("yt_url_qual")
                            .selected_text(match self.yt_prefs.quality.as_str() {
                                "1080p" => "1080p",
                                "1440p" => "2K (1440p)",
                                "2160p" => "4K (2160p)",
                                "auto" => "Auto",
                                _ => "Highest",
                            })
                            .show_ui(ui, |ui| {
                                for (k, lbl) in [
                                    ("highest", "Highest Available"),
                                    ("2160p", "4K (2160p)"),
                                    ("1440p", "2K (1440p)"),
                                    ("1080p", "1080p"),
                                    ("auto", "Auto"),
                                ] {
                                    if ui
                                        .selectable_label(self.yt_prefs.quality == k, lbl)
                                        .clicked()
                                    {
                                        self.yt_prefs.quality = k.to_string();
                                        save_youtube_prefs(&self.yt_prefs);
                                    }
                                }
                            });
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if icon_pill_button(ui, VectorIcon::Play, "Apply URL", pal)
                            && !self.custom_input.trim().is_empty()
                        {
                            let val = self.custom_input.trim().to_string();
                            self.settings.saved_url = val.clone();
                            let _ = save_settings(&self.settings);
                            run_cmd(&["setwp", "--file", &val]);
                            self.quick_refresh_until =
                                Some(Instant::now() + std::time::Duration::from_secs(3));
                            self.notify("Applied web wallpaper");
                        }
                        if icon_pill_button(ui, VectorIcon::Shuffle, "Random Library", pal) {
                            run_cmd(&["setwp", "--file", "random"]);
                            self.quick_refresh_until =
                                Some(Instant::now() + std::time::Duration::from_secs(3));
                            self.notify("Applied random wallpaper");
                        }
                    });
                });
        });

        ui.add_space(14.0);
        setting_card(
            ui,
            VectorIcon::Bolt,
            "Tip: Instant Drag & Drop",
            "You can drop any video, GIF, image, or .zip wallpaper package onto any screen in Lively Studio to apply it immediately.",
            pal,
            |ui| {
                if icon_pill_button(ui, VectorIcon::Folder, "Open Library Folder", pal) {
                    open_in_explorer(&library_root(Some(&self.settings.wallpaper_dir)));
                }
            },
        );
    }

    fn ui_displays(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette;
        ui.heading(
            RichText::new("Control Panel & Displays")
                .size(22.0)
                .strong(),
        );
        ui.add_space(12.0);

        ui.label(RichText::new("Display Arrangement").size(15.0).strong());
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (idx, flag, title, desc) in [
                (
                    0,
                    "per",
                    "Per Display",
                    "Different wallpaper on each screen",
                ),
                (
                    1,
                    "span",
                    "Span Across All",
                    "Stretch one wallpaper across all screens",
                ),
                (
                    2,
                    "duplicate",
                    "Duplicate",
                    "Mirror primary wallpaper to all screens",
                ),
            ] {
                let active = self.settings.wallpaper_arrangement == idx;
                let frame = egui::Frame::new()
                    .fill(if active {
                        pal.accent.gamma_multiply(0.16)
                    } else {
                        pal.card
                    })
                    .stroke(Stroke::new(
                        if active { 2.0_f32 } else { 1.0_f32 },
                        if active { pal.accent } else { pal.border },
                    ))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(12.0);
                frame.show(ui, |ui| {
                    ui.set_min_size(Vec2::new(175.0, 74.0));
                    ui.vertical(|ui| {
                        if ui
                            .selectable_label(active, RichText::new(title).strong())
                            .clicked()
                        {
                            self.settings.wallpaper_arrangement = idx;
                            self.save_settings_and_notify(&format!("Layout: {title}"));
                            run_cmd(&["--layout", flag]);
                        }
                        ui.label(RichText::new(desc).size(11.5).color(pal.muted));
                    });
                });
            }
        });

        ui.add_space(18.0);
        ui.label(RichText::new("Active Monitors").size(15.0).strong());
        ui.add_space(6.0);
        if self.layout.is_empty() {
            ui.label(
                RichText::new("No active wallpaper layout reported right now.").color(pal.muted),
            );
        } else {
            for entry in self.layout.clone() {
                egui::Frame::new()
                    .fill(pal.card)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Display {} — {} ({})",
                                        entry.lively_screen.index,
                                        entry.lively_screen.display_name,
                                        entry.lively_screen.bounds
                                    ))
                                    .strong(),
                                );
                                ui.label(
                                    RichText::new(&entry.lively_info_path)
                                        .size(11.0)
                                        .color(pal.muted),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let m = entry.lively_screen.index.to_string();
                                if ui.button("Close").clicked() {
                                    run_cmd(&["closewp", "--monitor", &m]);
                                    self.notify(format!(
                                        "Closed monitor {}",
                                        entry.lively_screen.index
                                    ));
                                }
                                if ui.button("Reload").clicked() {
                                    run_cmd(&["setwp", "--file", "reload", "--monitor", &m]);
                                    self.notify(format!(
                                        "Reloaded monitor {}",
                                        entry.lively_screen.index
                                    ));
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
        }

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button("Reload All").clicked() {
                run_cmd(&["setwp", "--file", "reload"]);
                self.notify("Reloaded all wallpapers");
            }
            if ui.button("Close All Wallpapers").clicked() {
                run_cmd(&["closewp", "--monitor", "-1"]);
                self.notify("Closed all wallpapers");
            }
            if ui.button("Start Screensaver").clicked() {
                run_cmd(&["screensaver", "--show", "true"]);
            }
        });
    }

    fn ui_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let pal = self.palette;
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Settings").size(22.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                search_box(
                    ui,
                    &mut self.settings_search,
                    "Search all settings...",
                    240.0,
                    pal,
                );
            });
        });
        ui.add_space(10.0);

        let sq = self.settings_search.trim().to_lowercase();

        if sq.is_empty() {
            ui.horizontal(|ui| {
                for (st, icon, name) in [
                    (SettingsTab::Themes, VectorIcon::Palette, "UI Themes"),
                    (SettingsTab::General, VectorIcon::Gear, "General"),
                    (SettingsTab::Performance, VectorIcon::Bolt, "Performance"),
                    (SettingsTab::Wallpaper, VectorIcon::Sparkles, "Wallpaper"),
                    (
                        SettingsTab::AudioInput,
                        VectorIcon::Speaker,
                        "Audio & Input",
                    ),
                    (SettingsTab::System, VectorIcon::Monitor, "System"),
                ] {
                    if icon_tab_pill(ui, icon, name, self.settings_tab == st, pal) {
                        self.settings_tab = st;
                    }
                }
            });
            ui.add_space(14.0);
        } else {
            ui.label(
                RichText::new(format!(
                    "Showing settings matching \"{}\"",
                    self.settings_search.trim()
                ))
                .size(12.5)
                .color(pal.accent),
            );
            ui.add_space(10.0);
        }

        let mut changed = false;
        let mut new_theme: Option<UiThemeConfig> = None;
        let matches = |title: &str, desc: &str| -> bool {
            sq.is_empty() || title.to_lowercase().contains(&sq) || desc.to_lowercase().contains(&sq)
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            if (sq.is_empty() && self.settings_tab == SettingsTab::Themes)
                || (!sq.is_empty()
                    && matches(
                        "theme accent color midnight obsidian emerald crimson nordic light",
                        "ui appearance",
                    ))
            {
                ui.label(
                    RichText::new("Panel Theme Presets (click any card to apply)")
                        .size(15.0)
                        .strong(),
                );
                ui.add_space(8.0);

                egui::Grid::new("theme_grid")
                    .spacing(Vec2::new(12.0, 12.0))
                    .show(ui, |ui| {
                        for (i, preset) in THEME_PRESETS.iter().enumerate() {
                            let active = self.theme_cfg.preset_id == preset.id
                                && self.theme_cfg.custom_accent.is_none();
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(205.0, 68.0), Sense::click());
                            let hovered = resp.hovered();
                            let p = ui.painter();
                            p.rect(
                                rect,
                                CornerRadius::same(10),
                                if hovered {
                                    preset.card_hover
                                } else {
                                    preset.card
                                },
                                Stroke::new(
                                    if active { 2.0_f32 } else { 1.0_f32 },
                                    if active || hovered {
                                        preset.accent
                                    } else {
                                        preset.border
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            // Color swatch bar on left
                            let swatch = Rect::from_min_size(
                                rect.min + Vec2::new(12.0, 14.0),
                                Vec2::new(10.0, 40.0),
                            );
                            p.rect_filled(swatch, CornerRadius::same(5), preset.accent);

                            p.text(
                                Pos2::new(rect.left() + 32.0, rect.top() + 24.0),
                                egui::Align2::LEFT_CENTER,
                                preset.name,
                                FontId::proportional(13.5),
                                preset.text,
                            );
                            p.text(
                                Pos2::new(rect.left() + 32.0, rect.top() + 45.0),
                                egui::Align2::LEFT_CENTER,
                                if active { "ACTIVE" } else { "Click to apply" },
                                FontId::proportional(11.0),
                                if active { preset.accent } else { preset.muted },
                            );

                            if resp.clicked() {
                                new_theme = Some(UiThemeConfig {
                                    preset_id: preset.id.to_string(),
                                    custom_accent: None,
                                    auto_check_updates: self.theme_cfg.auto_check_updates,
                                });
                            }
                            if i % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });

                ui.add_space(14.0);
                let mut rgb = self.theme_cfg.custom_accent.unwrap_or([
                    pal.accent.r(),
                    pal.accent.g(),
                    pal.accent.b(),
                ]);
                setting_card(
                    ui,
                    VectorIcon::Palette,
                    "Custom Accent Color",
                    "Override the highlight color across all panels and controls",
                    pal,
                    |ui| {
                        if ui.button("Reset").clicked() {
                            let mut cfg = self.theme_cfg.clone();
                            cfg.custom_accent = None;
                            new_theme = Some(cfg);
                        }
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            let mut cfg = self.theme_cfg.clone();
                            cfg.custom_accent = Some(rgb);
                            new_theme = Some(cfg);
                        }
                    },
                );
            }

            if (sq.is_empty() && self.settings_tab == SettingsTab::General) || !sq.is_empty() {
                if matches(
                    "Auto-check updates on launch",
                    "Check GitHub Releases automatically",
                ) {
                    let mut auto_u = self.theme_cfg.auto_check_updates;
                    if setting_toggle_card(
                        ui,
                        VectorIcon::Refresh,
                        "Auto-Check for Updates",
                        "Automatically check GitHub Releases when Lively Studio opens",
                        "st_autoupd",
                        &mut auto_u,
                        pal,
                    ) {
                        let mut cfg = self.theme_cfg.clone();
                        cfg.auto_check_updates = auto_u;
                        new_theme = Some(cfg);
                    }
                }
                if matches(
                    "Start with Windows",
                    "Launch Lively automatically on sign-in",
                ) && setting_toggle_card(
                    ui,
                    VectorIcon::Power,
                    "Start with Windows",
                    "Launch Lively automatically when you sign in",
                    "st_startup",
                    &mut self.settings.startup,
                    pal,
                ) {
                    let val = if self.settings.startup {
                        "true"
                    } else {
                        "false"
                    };
                    run_cmd(&["--startup", val]);
                    changed = true;
                }
                if matches(
                    "System Tray Icon",
                    "Show Lively icon in taskbar notification area",
                ) {
                    changed |= setting_toggle_card(
                        ui,
                        VectorIcon::Monitor,
                        "System Tray Icon",
                        "Keep quick controls accessible in the Windows tray",
                        "st_tray",
                        &mut self.settings.sys_tray_icon,
                        pal,
                    );
                }
                if matches(
                    "Add Opened Files to Library",
                    "Generate library entries automatically",
                ) {
                    changed |= setting_toggle_card(
                        ui,
                        VectorIcon::Plus,
                        "Add Opened Files to Library",
                        "Save newly opened local wallpapers into your library",
                        "st_gentile",
                        &mut self.settings.generate_tile,
                        pal,
                    );
                }
                if matches(
                    "Animated Library Thumbnails",
                    "Play GIF previews in library",
                ) {
                    changed |= setting_toggle_card(
                        ui,
                        VectorIcon::Sparkles,
                        "Animated Library Thumbnails",
                        "Enable animated tile previews in the library",
                        "st_livetile",
                        &mut self.settings.live_tile,
                        pal,
                    );
                }
                if matches(
                    "Auto-Import Dropped Files",
                    "Automatically import dragged files",
                ) {
                    changed |= setting_toggle_card(
                        ui,
                        VectorIcon::Folder,
                        "Auto-Import Dropped Files",
                        "Automatically add dragged files to your library",
                        "st_autoimp",
                        &mut self.settings.multi_file_auto_import,
                        pal,
                    );
                }
                if matches("Library Tile Size", "Adjust card density in Library") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Grid,
                        "Library Tile Size",
                        "Choose card width density in the Library grid",
                        "tile_sz",
                        &mut self.settings.tile_size,
                        &["Small", "Normal", "Large"],
                        pal,
                    );
                }
            }

            if (sq.is_empty() && self.settings_tab == SettingsTab::Performance) || !sq.is_empty() {
                if matches(
                    "Always Play Never Pause Multi Monitor Empty Screen",
                    "Keep wallpapers playing on all screens even when apps or games are open",
                ) {
                    let mut always_play = self.settings.app_fullscreen_pause == 1
                        && self.settings.app_focus_pause == 1
                        && self.settings.display_pause_settings == 0;
                    if setting_toggle_card(
                        ui,
                        VectorIcon::Play,
                        "Always Play (Never Pause)",
                        "Keep wallpapers playing on empty and secondary monitors when apps like Discord or games are open",
                        "always_play_p",
                        &mut always_play,
                        pal,
                    ) {
                        if always_play {
                            self.settings.app_fullscreen_pause = 1;
                            self.settings.app_focus_pause = 1;
                            self.settings.display_pause_settings = 0;
                            self.notify("Always Play enabled — wallpapers stay active on all screens");
                        } else {
                            self.settings.app_fullscreen_pause = 0;
                            self.settings.display_pause_settings = 0;
                            self.notify("Fullscreen pause re-enabled (Per Display)");
                        }
                        changed = true;
                    }
                }
                let rules = ["Pause", "Ignore", "Kill"];
                if matches("Focused Application", "Rule when another window is focused") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Bolt,
                        "Focused Application",
                        "Action when another app window is focused",
                        "focus_p",
                        &mut self.settings.app_focus_pause,
                        &rules,
                        pal,
                    );
                }
                if matches(
                    "Fullscreen App or Game",
                    "Pause wallpaper when playing games",
                ) {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Bolt,
                        "Fullscreen App or Game",
                        "Action when a fullscreen game or video is active",
                        "fs_p",
                        &mut self.settings.app_fullscreen_pause,
                        &rules,
                        pal,
                    );
                }
                if matches("Battery Power", "Rule when laptop runs on battery") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Bolt,
                        "Battery Power",
                        "Action when unplugged and running on battery",
                        "bat_p",
                        &mut self.settings.battery_pause,
                        &rules,
                        pal,
                    );
                }
                if matches("Power Saver Mode", "Rule when Windows Battery Saver is on") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Bolt,
                        "Power Saver Mode",
                        "Action when Windows Battery Saver is enabled",
                        "ps_p",
                        &mut self.settings.power_save_mode_pause,
                        &rules,
                        pal,
                    );
                }
                if matches("Remote Desktop", "Rule during RDP session") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Monitor,
                        "Remote Desktop",
                        "Action when connected via Remote Desktop",
                        "rdp_p",
                        &mut self.settings.remote_desktop_pause,
                        &rules,
                        pal,
                    );
                }
                if matches("Display Pause Mode", "Pause per screen or all screens") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Monitor,
                        "Display Pause Mode",
                        "Pause only the covered display or all displays",
                        "disp_p",
                        &mut self.settings.display_pause_settings,
                        &["Per Display", "All Displays"],
                        pal,
                    );
                }
                if matches(
                    "Detection Algorithm",
                    "Foreground All Windows GameMode Grid Coverage",
                ) {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Gear,
                        "Detection Algorithm",
                        "Method used to detect active or fullscreen windows",
                        "algo_p",
                        &mut self.settings.process_monitor_algorithm,
                        &["Foreground", "All Windows", "GameMode", "Grid Coverage"],
                        pal,
                    );
                }
            }

            if (sq.is_empty() && self.settings_tab == SettingsTab::Wallpaper) || !sq.is_empty() {
                if matches(
                    "YouTube Audio Mute Sound",
                    "Play or mute audio on YouTube URL wallpapers",
                ) {
                    let mut yt_audio = !self.yt_prefs.muted;
                    if setting_toggle_card(
                        ui,
                        VectorIcon::Speaker,
                        "YouTube Wallpaper Audio",
                        "Enable or mute audio when playing YouTube URL wallpapers",
                        "st_yt_audio",
                        &mut yt_audio,
                        pal,
                    ) {
                        self.yt_prefs.muted = !yt_audio;
                        save_youtube_prefs(&self.yt_prefs);
                        self.notify(if yt_audio {
                            "YouTube audio enabled (reload wallpaper to apply)"
                        } else {
                            "YouTube audio muted (reload wallpaper to apply)"
                        });
                    }
                }
                if matches(
                    "YouTube Quality 4K 1080p Highest",
                    "Resolution for YouTube URL wallpapers",
                ) {
                    let mut q_idx = match self.yt_prefs.quality.as_str() {
                        "1080p" => 1,
                        "1440p" => 2,
                        "2160p" => 3,
                        "auto" => 4,
                        _ => 0,
                    };
                    if setting_combo_card(
                        ui,
                        VectorIcon::Sparkles,
                        "YouTube Playback Quality",
                        "Force the highest possible resolution on YouTube URL wallpapers",
                        "st_yt_qual",
                        &mut q_idx,
                        &[
                            "Highest Available",
                            "1080p",
                            "2K (1440p)",
                            "4K (2160p)",
                            "Auto",
                        ],
                        pal,
                    ) {
                        self.yt_prefs.quality = match q_idx {
                            1 => "1080p",
                            2 => "1440p",
                            3 => "2160p",
                            4 => "auto",
                            _ => "highest",
                        }
                        .to_string();
                        save_youtube_prefs(&self.yt_prefs);
                        self.notify("YouTube quality saved (reload wallpaper to apply)");
                    }
                }
                if matches("Wallpaper Scaling", "None Fill Uniform Uniform Fill Auto") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Maximize,
                        "Wallpaper Scaling",
                        "How video and image wallpapers fit your display",
                        "wp_scale",
                        &mut self.settings.wallpaper_scaling,
                        &["None", "Fill", "Uniform", "Uniform Fill", "Auto"],
                        pal,
                    );
                }
                if matches("Video Player", "MPV WMF VLC hardware acceleration") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Play,
                        "Video Player",
                        "Backend engine for video wallpapers (MPV recommended)",
                        "vid_p",
                        &mut self.settings.video_player,
                        &[
                            "WMF",
                            "libVLC (legacy)",
                            "libVLC Ext",
                            "libmpv",
                            "libmpv Ext",
                            "MPV (Recommended)",
                            "VLC",
                        ],
                        pal,
                    );
                }
                if matches("Hardware GPU Video Decode", "GPU acceleration mpv") {
                    changed |= setting_toggle_card(
                        ui,
                        VectorIcon::Bolt,
                        "Hardware GPU Video Decode",
                        "Offload video decoding to GPU for lowest CPU usage",
                        "st_hwdec",
                        &mut self.settings.video_player_hw_accel,
                        pal,
                    );
                }
                if matches("Web Browser Engine", "CEF WebView2") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Grid,
                        "Web Browser Engine",
                        "Engine used for HTML and WebGL wallpapers",
                        "web_p",
                        &mut self.settings.web_browser,
                        &["CEF", "WebView2"],
                        pal,
                    );
                }
                if matches("Stream Quality", "1080p 4K Highest video stream resolution") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Sparkles,
                        "Stream Quality",
                        "Preferred resolution for online video streams",
                        "str_q",
                        &mut self.settings.stream_quality,
                        &[
                            "144p",
                            "240p",
                            "360p",
                            "480p",
                            "720p",
                            "1080p",
                            "Highest (4K+)",
                        ],
                        pal,
                    );
                }
                if matches("Video Colorspace Mode", "HDR Target Display Source") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Palette,
                        "Video Colorspace Mode",
                        "Color space / HDR tone mapping mode for MPV",
                        "cs_mode",
                        &mut self.settings.video_target_color_space_mode,
                        &["Target Display", "Source", "Source Dynamic"],
                        pal,
                    );
                }
                if sq.is_empty() {
                    ui.add_space(6.0);
                    if icon_pill_button(
                        ui,
                        VectorIcon::Refresh,
                        "Apply & Reload Running Wallpaper",
                        pal,
                    ) {
                        self.save_settings_and_notify("Saved & reloading wallpaper...");
                        run_cmd(&["setwp", "--file", "reload"]);
                    }
                }
            }

            if (sq.is_empty() && self.settings_tab == SettingsTab::AudioInput) || !sq.is_empty() {
                if matches("Global Wallpaper Volume", "Audio sound level") {
                    setting_card(
                        ui,
                        VectorIcon::Speaker,
                        "Global Wallpaper Volume",
                        "Master audio level across all active wallpapers",
                        pal,
                        |ui| {
                            ui.label(
                                RichText::new(format!("{}%", self.settings.audio_volume_global))
                                    .monospace()
                                    .color(pal.accent),
                            );
                            if ui
                                .add(
                                    egui::Slider::new(
                                        &mut self.settings.audio_volume_global,
                                        0..=100,
                                    )
                                    .show_value(false),
                                )
                                .changed()
                            {
                                let v = self.settings.audio_volume_global.to_string();
                                run_cmd(&["--volume", &v]);
                                changed = true;
                            }
                        },
                    );
                }
                if matches("Audio Only on Desktop", "Mute when focused on apps") {
                    changed |= setting_toggle_card(
                        ui,
                        VectorIcon::Speaker,
                        "Audio Only on Desktop",
                        "Mute wallpaper audio automatically when another window is focused",
                        "st_audio_dt",
                        &mut self.settings.audio_only_on_desktop,
                        pal,
                    );
                }
                if matches("Input Forwarding", "Mouse keyboard interaction") {
                    changed |= setting_combo_card(
                        ui,
                        VectorIcon::Sliders,
                        "Input Forwarding",
                        "Forward desktop mouse and keyboard events to interactive wallpapers",
                        "inp_f",
                        &mut self.settings.input_forward,
                        &["Off", "Mouse Only", "Mouse + Keyboard"],
                        pal,
                    );
                }
                if matches(
                    "Always Forward Mouse Movement",
                    "Cursor tracking everywhere",
                ) {
                    changed |= setting_toggle_card(
                        ui,
                        VectorIcon::Sliders,
                        "Always Forward Mouse Movement",
                        "Keep forwarding mouse movement even when windows are open",
                        "st_mouse_always",
                        &mut self.settings.mouse_input_mov_always,
                        pal,
                    );
                }
                if matches("Show Desktop Icons", "Hide or show Windows desktop icons")
                    && setting_toggle_card(
                        ui,
                        VectorIcon::Grid,
                        "Show Desktop Icons",
                        "Toggle visibility of Windows desktop shortcut icons",
                        "st_dt_icons",
                        &mut self.desktop_icons,
                        pal,
                    )
                {
                    run_cmd(&[
                        "--showIcons",
                        if self.desktop_icons { "true" } else { "false" },
                    ]);
                }
            }

            if (sq.is_empty() && self.settings_tab == SettingsTab::System) || !sq.is_empty() {
                if matches(
                    "Updates Version GitHub Check for Updates",
                    "Auto update release",
                ) {
                    let sub = match &self.update_status {
                        UpdateStatus::Idle => format!(
                            "Current v{CURRENT_VERSION} • github.com/{REPO_OWNER}/{REPO_NAME}"
                        ),
                        UpdateStatus::Checking => "Checking GitHub Releases...".to_string(),
                        UpdateStatus::UpToDate(v) => format!("Up to date (v{v})"),
                        UpdateStatus::Available(rel) => {
                            format!("Update available: {}", rel.version)
                        }
                        UpdateStatus::Downloading => {
                            "Downloading & installing update...".to_string()
                        }
                        UpdateStatus::Error(e) => format!("Check failed: {e}"),
                    };
                    let avail = if let UpdateStatus::Available(rel) = &self.update_status {
                        Some(rel.clone())
                    } else {
                        None
                    };
                    setting_card(
                        ui,
                        VectorIcon::Sparkles,
                        "Software Updates",
                        &sub,
                        pal,
                        |ui| {
                            if let Some(rel) = avail {
                                if let Some(dl) = rel.download_url {
                                    if icon_pill_button(ui, VectorIcon::Bolt, "Install Update", pal)
                                    {
                                        self.update_status = UpdateStatus::Downloading;
                                        self.update_rx =
                                            Some(spawn_download_and_apply(ctx.clone(), dl));
                                    }
                                }
                                if icon_pill_button(ui, VectorIcon::Folder, "Release Page", pal) {
                                    open_url(&rel.html_url);
                                }
                            }
                            if icon_pill_button(ui, VectorIcon::Refresh, "Check for Updates", pal) {
                                self.update_status = UpdateStatus::Checking;
                                self.update_rx = Some(spawn_check(ctx.clone()));
                            }
                        },
                    );
                }
                if matches("Folders & Diagnostics", "Library Logs Settings.json") {
                    setting_card(
                        ui,
                        VectorIcon::Folder,
                        "Folders & Diagnostics",
                        &library_root(Some(&self.settings.wallpaper_dir)).to_string_lossy(),
                        pal,
                        |ui| {
                            if icon_pill_button(ui, VectorIcon::Gear, "Settings.json", pal) {
                                open_in_explorer(&data_dir().join("Settings.json"));
                            }
                            if icon_pill_button(ui, VectorIcon::Folder, "Logs", pal) {
                                open_in_explorer(&data_dir().join("logs"));
                            }
                            if icon_pill_button(ui, VectorIcon::Folder, "Library", pal) {
                                open_in_explorer(&library_root(Some(&self.settings.wallpaper_dir)));
                            }
                        },
                    );
                }
                if matches("Power & Process", "Restart Shutdown Quit Lively") {
                    setting_card(
                        ui,
                        VectorIcon::Power,
                        "Lively Process Control",
                        "Restart the wallpaper engine or shut down completely",
                        pal,
                        |ui| {
                            if icon_pill_button(ui, VectorIcon::Power, "Shutdown", pal) {
                                run_cmd(&["--shutdown", "true"]);
                                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                            }
                            if icon_pill_button(ui, VectorIcon::Refresh, "Restart", pal) {
                                run_cmd(&["--restart", "true"]);
                            }
                        },
                    );
                }
            }
        });

        if let Some(cfg) = new_theme {
            self.update_theme(ctx, cfg);
            self.notify("Theme updated");
        }
        if changed {
            self.save_settings_and_notify("Settings saved");
        }
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        let Some(t) = &self.toast else {
            return;
        };
        let age = t.created.elapsed().as_secs_f32();
        if age > 2.6 {
            self.toast = None;
            return;
        }
        let alpha = if age > 2.1 {
            ((2.6 - age) / 0.5).clamp(0.0, 1.0)
        } else {
            (age / 0.15).clamp(0.0, 1.0)
        };
        ctx.request_repaint();

        let pal = self.palette;
        egui::Area::new(egui::Id::new("toast_area"))
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-18.0, -18.0))
            .show(ctx, |ui| {
                let a = (alpha * 240.0) as u8;
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(
                        pal.card.r(),
                        pal.card.g(),
                        pal.card.b(),
                        a,
                    ))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(
                            pal.accent.r(),
                            pal.accent.g(),
                            pal.accent.b(),
                            a,
                        ),
                    ))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (dot, _) =
                                ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().circle_filled(
                                dot.center(),
                                4.0_f32,
                                Color32::from_rgba_unmultiplied(
                                    pal.accent.r(),
                                    pal.accent.g(),
                                    pal.accent.b(),
                                    a,
                                ),
                            );
                            ui.add(
                                egui::Label::new(RichText::new(&t.msg).size(13.0).color(pal.text))
                                    .wrap_mode(egui::TextWrapMode::Extend),
                            );
                        });
                    });
            });
    }
}

fn win_control_btn(ui: &mut egui::Ui, icon: VectorIcon, fg: Color32, is_close: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 26.0), Sense::click());
    let hovered = resp.hovered();
    let bg = if hovered {
        if is_close {
            Color32::from_rgb(220, 38, 38)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
        }
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(13.0));
    paint_icon(
        ui.painter(),
        icon_rect,
        icon,
        if hovered && is_close {
            Color32::WHITE
        } else {
            fg
        },
    );
    resp.clicked()
}

fn icon_pill_button(ui: &mut egui::Ui, icon: VectorIcon, text: &str, pal: ThemePalette) -> bool {
    let w = 28.0 + (text.len() as f32) * 6.8;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    let hovered = resp.hovered();
    ui.painter().rect(
        rect,
        CornerRadius::same(7),
        if hovered { pal.card_hover } else { pal.card },
        Stroke::new(1.0_f32, if hovered { pal.accent } else { pal.border }),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 14.0, rect.center().y),
        Vec2::splat(12.0),
    );
    paint_icon(
        ui.painter(),
        icon_rect,
        icon,
        if hovered { pal.accent } else { pal.text },
    );
    ui.painter().text(
        Pos2::new(rect.left() + 24.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        FontId::proportional(12.0),
        pal.text,
    );
    resp.clicked()
}

fn small_icon_btn(
    ui: &mut egui::Ui,
    icon: VectorIcon,
    label: Option<&str>,
    fg: Color32,
    pal: ThemePalette,
) -> bool {
    let w = match label {
        Some(l) => 28.0 + (l.len() as f32) * 6.8,
        None => 28.0,
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    let hovered = resp.hovered();
    ui.painter().rect(
        rect,
        CornerRadius::same(6),
        if hovered { pal.card_hover } else { pal.surface },
        Stroke::new(1.0_f32, if hovered { pal.accent } else { pal.border }),
        egui::StrokeKind::Inside,
    );
    let icon_x = match label {
        Some(_) => rect.left() + 13.0,
        None => rect.center().x,
    };
    let icon_rect = Rect::from_center_size(Pos2::new(icon_x, rect.center().y), Vec2::splat(13.0));
    paint_icon(ui.painter(), icon_rect, icon, fg);
    if let Some(l) = label {
        ui.painter().text(
            Pos2::new(rect.left() + 23.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            l,
            FontId::proportional(12.0),
            fg,
        );
    }
    resp.clicked()
}

fn search_box(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32, pal: ThemePalette) {
    egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                let (ireq, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                paint_icon(ui.painter(), ireq, VectorIcon::Search, pal.muted);
                ui.add(
                    egui::TextEdit::singleline(text)
                        .hint_text(hint)
                        .frame(false)
                        .desired_width(width - 42.0),
                );
                if !text.is_empty() && small_icon_btn(ui, VectorIcon::Close, None, pal.muted, pal) {
                    text.clear();
                }
            });
        });
}

fn icon_tab_pill(
    ui: &mut egui::Ui,
    icon: VectorIcon,
    label: &str,
    active: bool,
    pal: ThemePalette,
) -> bool {
    let w = 34.0 + (label.len() as f32) * 7.1;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    let hovered = resp.hovered();
    ui.painter().rect(
        rect,
        CornerRadius::same(14),
        if active {
            pal.accent.gamma_multiply(0.28)
        } else if hovered {
            pal.card_hover
        } else {
            pal.card
        },
        Stroke::new(1.0_f32, if active { pal.accent } else { pal.border }),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 16.0, rect.center().y),
        Vec2::splat(13.0),
    );
    paint_icon(
        ui.painter(),
        icon_rect,
        icon,
        if active { pal.accent } else { pal.muted },
    );
    ui.painter().text(
        Pos2::new(rect.left() + 28.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        if active { pal.text } else { pal.muted },
    );
    resp.clicked()
}

fn icon_badge(ui: &mut egui::Ui, icon: VectorIcon, fg: Color32, pal: ThemePalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(7), pal.accent.gamma_multiply(0.14));
    let inner = Rect::from_center_size(rect.center(), Vec2::splat(15.0));
    paint_icon(ui.painter(), inner, icon, fg);
}

fn modern_toggle(ui: &mut egui::Ui, id: egui::Id, val: &mut bool, pal: ThemePalette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *val = !*val;
        changed = true;
    }
    let t = ui.ctx().animate_bool_with_time(id, *val, 0.14);
    let bg = if *val { pal.accent } else { pal.surface };
    ui.painter().rect(
        rect,
        CornerRadius::same(11),
        bg,
        Stroke::new(1.0_f32, if *val { pal.accent } else { pal.border }),
        egui::StrokeKind::Inside,
    );
    let knob_x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), t);
    ui.painter().circle_filled(
        Pos2::new(knob_x, rect.center().y),
        7.5_f32,
        if *val { Color32::WHITE } else { pal.muted },
    );
    changed
}

fn setting_card(
    ui: &mut egui::Ui,
    icon: VectorIcon,
    title: &str,
    subtitle: &str,
    pal: ThemePalette,
    right: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width() - 8.0);
            ui.horizontal(|ui| {
                icon_badge(ui, icon, pal.accent, pal);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(13.5).strong().color(pal.text));
                    ui.label(RichText::new(subtitle).size(11.5).color(pal.muted));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), right);
            });
        });
    ui.add_space(6.0);
}

fn setting_toggle_card(
    ui: &mut egui::Ui,
    icon: VectorIcon,
    title: &str,
    subtitle: &str,
    id: &str,
    val: &mut bool,
    pal: ThemePalette,
) -> bool {
    let mut changed = false;
    setting_card(ui, icon, title, subtitle, pal, |ui| {
        changed = modern_toggle(ui, ui.id().with(id), val, pal);
    });
    changed
}

fn setting_combo_card(
    ui: &mut egui::Ui,
    icon: VectorIcon,
    title: &str,
    subtitle: &str,
    id: &str,
    val: &mut i32,
    choices: &[&str],
    pal: ThemePalette,
) -> bool {
    let mut changed = false;
    let cur = choices
        .get((*val).max(0) as usize)
        .copied()
        .unwrap_or("Custom");
    setting_card(ui, icon, title, subtitle, pal, |ui| {
        egui::ComboBox::from_id_salt(id)
            .selected_text(cur)
            .show_ui(ui, |ui| {
                for (i, c) in choices.iter().enumerate() {
                    if ui.selectable_label(*val == i as i32, *c).clicked() {
                        *val = i as i32;
                        changed = true;
                    }
                }
            });
    });
    changed
}

fn parse_hex_color(s: &str) -> [u8; 3] {
    let clean = s.trim().trim_start_matches('#');
    if clean.len() >= 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(255);
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(255);
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(255);
        return [r, g, b];
    }
    [255, 255, 255]
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lively — Studio")
            .with_decorations(false)
            .with_icon(generate_app_icon())
            .with_inner_size([1040.0, 670.0])
            .with_min_inner_size([740.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Lively — Studio",
        options,
        Box::new(|cc| Ok(Box::new(LivelyStudioApp::new(cc)))),
    )
}
