//! Custom UI theme presets, persistence, and dynamic egui Visuals builder.

use eframe::egui::{self, Color32, CornerRadius, Stroke, Vec2};
use serde::{Deserialize, Serialize};

use crate::lively::data_dir;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct UiThemeConfig {
    pub preset_id: String,
    pub custom_accent: Option<[u8; 3]>,
    pub auto_check_updates: bool,
}

impl Default for UiThemeConfig {
    fn default() -> Self {
        Self {
            preset_id: "midnight_cyan".to_string(),
            custom_accent: None,
            auto_check_updates: true,
        }
    }
}

#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub id: &'static str,
    pub name: &'static str,
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
}

pub const THEME_PRESETS: &[ThemePalette] = &[
    ThemePalette {
        id: "midnight_cyan",
        name: "Midnight Cyan",
        dark: true,
        bg: Color32::from_rgb(11, 14, 21),
        surface: Color32::from_rgb(15, 19, 29),
        card: Color32::from_rgb(21, 26, 39),
        card_hover: Color32::from_rgb(28, 35, 52),
        border: Color32::from_rgb(35, 44, 64),
        text: Color32::from_rgb(241, 245, 249),
        muted: Color32::from_rgb(148, 163, 184),
        accent: Color32::from_rgb(56, 189, 248),
    },
    ThemePalette {
        id: "obsidian_violet",
        name: "Obsidian Violet",
        dark: true,
        bg: Color32::from_rgb(10, 10, 16),
        surface: Color32::from_rgb(15, 14, 24),
        card: Color32::from_rgb(22, 20, 34),
        card_hover: Color32::from_rgb(31, 28, 48),
        border: Color32::from_rgb(46, 40, 72),
        text: Color32::from_rgb(245, 243, 255),
        muted: Color32::from_rgb(161, 155, 190),
        accent: Color32::from_rgb(167, 139, 250),
    },
    ThemePalette {
        id: "emerald_matrix",
        name: "Emerald Matrix",
        dark: true,
        bg: Color32::from_rgb(10, 15, 14),
        surface: Color32::from_rgb(14, 21, 19),
        card: Color32::from_rgb(19, 29, 26),
        card_hover: Color32::from_rgb(26, 40, 36),
        border: Color32::from_rgb(34, 56, 49),
        text: Color32::from_rgb(236, 253, 245),
        muted: Color32::from_rgb(140, 174, 162),
        accent: Color32::from_rgb(52, 211, 153),
    },
    ThemePalette {
        id: "crimson_carbon",
        name: "Crimson Carbon",
        dark: true,
        bg: Color32::from_rgb(14, 12, 14),
        surface: Color32::from_rgb(20, 17, 20),
        card: Color32::from_rgb(28, 23, 27),
        card_hover: Color32::from_rgb(39, 31, 37),
        border: Color32::from_rgb(60, 42, 48),
        text: Color32::from_rgb(254, 242, 242),
        muted: Color32::from_rgb(180, 152, 158),
        accent: Color32::from_rgb(251, 113, 133),
    },
    ThemePalette {
        id: "nordic_frost",
        name: "Nordic Frost",
        dark: true,
        bg: Color32::from_rgb(18, 22, 29),
        surface: Color32::from_rgb(23, 28, 37),
        card: Color32::from_rgb(30, 36, 47),
        card_hover: Color32::from_rgb(38, 46, 60),
        border: Color32::from_rgb(52, 63, 82),
        text: Color32::from_rgb(236, 239, 244),
        muted: Color32::from_rgb(163, 176, 196),
        accent: Color32::from_rgb(136, 192, 208),
    },
    ThemePalette {
        id: "tokyo_night",
        name: "Tokyo Night",
        dark: true,
        bg: Color32::from_rgb(19, 20, 30),
        surface: Color32::from_rgb(26, 27, 38),
        card: Color32::from_rgb(34, 36, 54),
        card_hover: Color32::from_rgb(44, 48, 72),
        border: Color32::from_rgb(59, 66, 97),
        text: Color32::from_rgb(192, 202, 245),
        muted: Color32::from_rgb(122, 162, 247),
        accent: Color32::from_rgb(125, 207, 255),
    },
    ThemePalette {
        id: "catppuccin_mocha",
        name: "Catppuccin Mocha",
        dark: true,
        bg: Color32::from_rgb(24, 24, 37),
        surface: Color32::from_rgb(30, 30, 46),
        card: Color32::from_rgb(40, 40, 60),
        card_hover: Color32::from_rgb(52, 52, 76),
        border: Color32::from_rgb(69, 71, 90),
        text: Color32::from_rgb(205, 214, 244),
        muted: Color32::from_rgb(166, 173, 200),
        accent: Color32::from_rgb(203, 166, 247),
    },
    ThemePalette {
        id: "dracula_pro",
        name: "Dracula Pro",
        dark: true,
        bg: Color32::from_rgb(24, 25, 34),
        surface: Color32::from_rgb(33, 34, 44),
        card: Color32::from_rgb(44, 46, 60),
        card_hover: Color32::from_rgb(56, 59, 77),
        border: Color32::from_rgb(68, 71, 90),
        text: Color32::from_rgb(248, 248, 242),
        muted: Color32::from_rgb(156, 165, 198),
        accent: Color32::from_rgb(255, 121, 198),
    },
    ThemePalette {
        id: "sunset_amber",
        name: "Sunset Amber",
        dark: true,
        bg: Color32::from_rgb(18, 14, 12),
        surface: Color32::from_rgb(25, 19, 16),
        card: Color32::from_rgb(35, 27, 22),
        card_hover: Color32::from_rgb(48, 36, 29),
        border: Color32::from_rgb(68, 50, 40),
        text: Color32::from_rgb(255, 247, 237),
        muted: Color32::from_rgb(214, 180, 152),
        accent: Color32::from_rgb(251, 146, 60),
    },
    ThemePalette {
        id: "rose_quartz",
        name: "Rose Quartz",
        dark: true,
        bg: Color32::from_rgb(18, 12, 18),
        surface: Color32::from_rgb(26, 18, 26),
        card: Color32::from_rgb(36, 25, 36),
        card_hover: Color32::from_rgb(48, 34, 48),
        border: Color32::from_rgb(72, 48, 72),
        text: Color32::from_rgb(253, 242, 248),
        muted: Color32::from_rgb(206, 168, 194),
        accent: Color32::from_rgb(244, 114, 182),
    },
    ThemePalette {
        id: "oled_black",
        name: "OLED Pitch Black",
        dark: true,
        bg: Color32::from_rgb(0, 0, 0),
        surface: Color32::from_rgb(8, 9, 12),
        card: Color32::from_rgb(15, 17, 22),
        card_hover: Color32::from_rgb(24, 27, 35),
        border: Color32::from_rgb(32, 36, 46),
        text: Color32::from_rgb(248, 250, 252),
        muted: Color32::from_rgb(148, 163, 184),
        accent: Color32::from_rgb(34, 211, 238),
    },
    ThemePalette {
        id: "light_minimal",
        name: "Light Minimal",
        dark: false,
        bg: Color32::from_rgb(241, 245, 249),
        surface: Color32::from_rgb(248, 250, 252),
        card: Color32::from_rgb(255, 255, 255),
        card_hover: Color32::from_rgb(241, 245, 249),
        border: Color32::from_rgb(203, 213, 225),
        text: Color32::from_rgb(15, 23, 42),
        muted: Color32::from_rgb(100, 116, 139),
        accent: Color32::from_rgb(14, 165, 233),
    },
];

pub fn resolve_palette(cfg: &UiThemeConfig) -> ThemePalette {
    let mut p = THEME_PRESETS
        .iter()
        .find(|t| t.id == cfg.preset_id)
        .copied()
        .unwrap_or(THEME_PRESETS[0]);
    if let Some([r, g, b]) = cfg.custom_accent {
        p.accent = Color32::from_rgb(r, g, b);
    }
    p
}

pub fn load_theme() -> UiThemeConfig {
    let path = data_dir().join("rust_ui_theme.json");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_theme(cfg: &UiThemeConfig) {
    let path = data_dir().join("rust_ui_theme.json");
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(path, json);
    }
}

pub fn apply_theme(ctx: &egui::Context, p: &ThemePalette) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    style.spacing.slider_width = 210.0;
    style.animation_time = 0.14;

    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.card;
    v.override_text_color = Some(p.text);

    v.widgets.noninteractive.bg_fill = p.card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    v.widgets.inactive.bg_fill = p.card;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.inactive.corner_radius = CornerRadius::same(7);

    v.widgets.hovered.bg_fill = p.card_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.hovered.corner_radius = CornerRadius::same(7);

    v.widgets.active.bg_fill = p.accent.gamma_multiply(0.35);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.active.corner_radius = CornerRadius::same(7);

    v.selection.bg_fill = p.accent.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);

    style.visuals = v;
    ctx.set_style(style);
}
