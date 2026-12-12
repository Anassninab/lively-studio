//! Custom procedural app logo & crisp vector icons painted directly via egui::Painter.

use eframe::egui::{self, Color32, CornerRadius, IconData, Painter, Pos2, Rect, Stroke, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorIcon {
    Grid,
    Sliders,
    Plus,
    Monitor,
    Gear,
    Power,
    Folder,
    Trash,
    Play,
    Check,
    Pause,
    Shuffle,
    Refresh,
    Minimize,
    Maximize,
    Close,
    Palette,
    Bolt,
    Speaker,
    Search,
    Sparkles,
    Undo,
}

fn dist_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len2 = dx * dx + dy * dy;
    if len2 <= 1e-6 {
        return ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt();
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0);
    let proj = (a.0 + t * dx, a.1 + t * dy);
    ((p.0 - proj.0).powi(2) + (p.1 - proj.1).powi(2)).sqrt()
}

fn blend(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let sa = src[3];
    let da = dst[3];
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-5 {
        return [0.0; 4];
    }
    [
        (src[0] * sa + dst[0] * da * (1.0 - sa)) / out_a,
        (src[1] * sa + dst[1] * da * (1.0 - sa)) / out_a,
        (src[2] * sa + dst[2] * da * (1.0 - sa)) / out_a,
        out_a,
    ]
}

/// Renders the exact Lively Studio prism logo (dark rounded square + emerald/cyan border + cyan-violet legs + center orb).
pub fn render_prism_rgba(size: usize, greyscale: bool) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    let s = size as f32;
    let half = (s - 1.0) * 0.5;
    let corner_r = s * 0.22;
    let box_half = s * 0.47;
    let border_w = (s * 0.055).max(1.2);
    let leg_w = (s * 0.062).max(1.2);

    let emerald = if greyscale {
        [170.0, 170.0, 170.0]
    } else {
        [52.0, 211.0, 153.0]
    };
    let violet = if greyscale {
        [135.0, 135.0, 135.0]
    } else {
        [167.0, 139.0, 250.0]
    };
    let bg_col = if greyscale {
        [24.0_f32, 26.0, 30.0]
    } else {
        [18.0_f32, 25.0, 40.0]
    };

    let apex = (half, half - s * 0.19);
    let left_foot = (half - s * 0.20, half + s * 0.16);
    let right_foot = (half + s * 0.20, half + s * 0.16);
    let orb = (half, half + s * 0.08);
    let orb_r = (s * 0.085).max(1.6);

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32;
            let fy = y as f32;

            // Signed distance to rounded rectangle
            let qx = (fx - half).abs() - (box_half - corner_r);
            let qy = (fy - half).abs() - (box_half - corner_r);
            let sd_box =
                (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - corner_r;

            let fill_a = (0.7 - sd_box).clamp(0.0, 1.0);
            if fill_a <= 0.0 {
                continue;
            }

            let mut px = [bg_col[0], bg_col[1], bg_col[2], fill_a];

            // Border stroke
            let border_a = (border_w * 0.5 + 0.6 - sd_box.abs()).clamp(0.0, 1.0);
            if border_a > 0.0 {
                px = blend(px, [emerald[0], emerald[1], emerald[2], border_a]);
            }

            // Left leg (emerald)
            let d_left = dist_to_segment((fx, fy), left_foot, apex);
            let left_a = (leg_w + 0.6 - d_left).clamp(0.0, 1.0);
            if left_a > 0.0 {
                px = blend(px, [emerald[0], emerald[1], emerald[2], left_a]);
            }

            // Right leg (violet)
            let d_right = dist_to_segment((fx, fy), apex, right_foot);
            let right_a = (leg_w + 0.6 - d_right).clamp(0.0, 1.0);
            if right_a > 0.0 {
                px = blend(px, [violet[0], violet[1], violet[2], right_a]);
            }

            // Center orb (emerald)
            let d_orb = ((fx - orb.0).powi(2) + (fy - orb.1).powi(2)).sqrt();
            let orb_a = (orb_r + 0.6 - d_orb).clamp(0.0, 1.0);
            if orb_a > 0.0 {
                px = blend(px, [emerald[0], emerald[1], emerald[2], orb_a]);
            }

            let idx = (y * size + x) * 4;
            rgba[idx] = px[0].clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = px[1].clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = px[2].clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = (px[3] * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
    rgba
}

/// Generates a 64x64 RGBA rounded-square prism logo for taskbar & Alt+Tab.
pub fn generate_app_icon() -> IconData {
    let size = 64usize;
    IconData {
        rgba: render_prism_rgba(size, false),
        width: size as u32,
        height: size as u32,
    }
}

/// Draws the custom Lively Studio brand emblem inside `rect`.
pub fn paint_brand_logo(painter: &Painter, rect: Rect, accent: Color32) {
    let bg = Color32::from_rgb(20, 30, 48);
    painter.rect(
        rect,
        CornerRadius::same(7),
        bg,
        Stroke::new(1.2_f32, accent),
        egui::StrokeKind::Inside,
    );
    let c = rect.center();
    let s = rect.width() * 0.27;
    // Layered prism waves
    let p1 = [
        Pos2::new(c.x - s, c.y + s * 0.5),
        Pos2::new(c.x - s * 0.15, c.y - s * 0.85),
        Pos2::new(c.x + s * 0.95, c.y + s * 0.5),
    ];
    painter.line_segment([p1[0], p1[1]], Stroke::new(2.0_f32, accent));
    painter.line_segment(
        [p1[1], p1[2]],
        Stroke::new(2.0_f32, Color32::from_rgb(167, 139, 250)),
    );
    painter.circle_filled(Pos2::new(c.x, c.y + s * 0.35), s * 0.28, accent);
}

pub fn paint_icon(painter: &Painter, rect: Rect, icon: VectorIcon, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.38;
    let stroke = Stroke::new(1.55_f32, color);

    match icon {
        VectorIcon::Grid => {
            let g = r * 0.85;
            let sz = g * 0.78;
            let off = g * 0.55;
            for (dx, dy) in [(-off, -off), (off, -off), (-off, off), (off, off)] {
                let box_r = Rect::from_center_size(Pos2::new(c.x + dx, c.y + dy), Vec2::splat(sz));
                painter.rect_stroke(
                    box_r,
                    CornerRadius::same(2),
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
        }
        VectorIcon::Sliders => {
            for (dy, knob_x) in [(-r * 0.6, -r * 0.3), (0.0, r * 0.35), (r * 0.6, -r * 0.15)] {
                let y = c.y + dy;
                painter.line_segment([Pos2::new(c.x - r, y), Pos2::new(c.x + r, y)], stroke);
                painter.circle_filled(Pos2::new(c.x + knob_x, y), 2.3_f32, color);
            }
        }
        VectorIcon::Plus => {
            painter.line_segment(
                [Pos2::new(c.x - r * 0.8, c.y), Pos2::new(c.x + r * 0.8, c.y)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - r * 0.8), Pos2::new(c.x, c.y + r * 0.8)],
                stroke,
            );
        }
        VectorIcon::Monitor => {
            let screen =
                Rect::from_center_size(Pos2::new(c.x, c.y - r * 0.15), Vec2::new(r * 1.9, r * 1.3));
            painter.rect_stroke(
                screen,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, screen.bottom()),
                    Pos2::new(c.x, c.y + r * 0.85),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.55, c.y + r * 0.85),
                    Pos2::new(c.x + r * 0.55, c.y + r * 0.85),
                ],
                stroke,
            );
        }
        VectorIcon::Gear => {
            painter.circle_stroke(c, r * 0.45, stroke);
            let outer = r * 0.85;
            for i in 0..6 {
                let a = (i as f32) * std::f32::consts::TAU / 6.0;
                let p0 = Pos2::new(c.x + a.cos() * (r * 0.55), c.y + a.sin() * (r * 0.55));
                let p1 = Pos2::new(c.x + a.cos() * outer, c.y + a.sin() * outer);
                painter.line_segment([p0, p1], Stroke::new(1.9_f32, color));
            }
        }
        VectorIcon::Power => {
            // Open top arc + vertical stem
            let segs = 18;
            let start = -std::f32::consts::FRAC_PI_2 + 0.55;
            let end = std::f32::consts::TAU - std::f32::consts::FRAC_PI_2 - 0.55;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let t = i as f32 / segs as f32;
                let a = start + (end - start) * t;
                pts.push(Pos2::new(
                    c.x + a.cos() * r * 0.85,
                    c.y + a.sin() * r * 0.85,
                ));
            }
            painter.add(egui::Shape::line(pts, stroke));
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.95),
                    Pos2::new(c.x, c.y - r * 0.05),
                ],
                stroke,
            );
        }
        VectorIcon::Folder => {
            let body = Rect::from_center_size(
                Pos2::new(c.x, c.y + r * 0.12),
                Vec2::new(r * 1.8, r * 1.25),
            );
            painter.rect_stroke(
                body,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [
                    Pos2::new(body.left() + 1.0, body.top()),
                    Pos2::new(body.left() + r * 0.75, body.top() - r * 0.25),
                ],
                stroke,
            );
        }
        VectorIcon::Trash => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, c.y - r * 0.5),
                    Pos2::new(c.x + r * 0.75, c.y - r * 0.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.3, c.y - r * 0.8),
                    Pos2::new(c.x + r * 0.3, c.y - r * 0.8),
                ],
                stroke,
            );
            let bin =
                Rect::from_center_size(Pos2::new(c.x, c.y + r * 0.2), Vec2::new(r * 1.1, r * 1.25));
            painter.rect_stroke(bin, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
        }
        VectorIcon::Play => {
            let pts = vec![
                Pos2::new(c.x - r * 0.45, c.y - r * 0.7),
                Pos2::new(c.x + r * 0.7, c.y),
                Pos2::new(c.x - r * 0.45, c.y + r * 0.7),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        VectorIcon::Check => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.65, c.y),
                    Pos2::new(c.x - r * 0.15, c.y + r * 0.55),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.15, c.y + r * 0.55),
                    Pos2::new(c.x + r * 0.75, c.y - r * 0.55),
                ],
                stroke,
            );
        }
        VectorIcon::Pause => {
            let h = r * 0.75;
            let dx = r * 0.36;
            painter.line_segment(
                [Pos2::new(c.x - dx, c.y - h), Pos2::new(c.x - dx, c.y + h)],
                Stroke::new(2.0_f32, color),
            );
            painter.line_segment(
                [Pos2::new(c.x + dx, c.y - h), Pos2::new(c.x + dx, c.y + h)],
                Stroke::new(2.0_f32, color),
            );
        }
        VectorIcon::Shuffle => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, c.y - r * 0.45),
                    Pos2::new(c.x + r * 0.75, c.y + r * 0.45),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, c.y + r * 0.45),
                    Pos2::new(c.x + r * 0.75, c.y - r * 0.45),
                ],
                stroke,
            );
        }
        VectorIcon::Refresh => {
            let segs = 16;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = (i as f32 / segs as f32) * std::f32::consts::TAU * 0.78 - 0.5;
                pts.push(Pos2::new(
                    c.x + a.cos() * r * 0.75,
                    c.y + a.sin() * r * 0.75,
                ));
            }
            painter.add(egui::Shape::line(pts, stroke));
        }
        VectorIcon::Minimize => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, c.y),
                    Pos2::new(c.x + r * 0.75, c.y),
                ],
                Stroke::new(1.4_f32, color),
            );
        }
        VectorIcon::Maximize => {
            let box_r = Rect::from_center_size(c, Vec2::splat(r * 1.35));
            painter.rect_stroke(
                box_r,
                CornerRadius::same(1),
                Stroke::new(1.3_f32, color),
                egui::StrokeKind::Middle,
            );
        }
        VectorIcon::Close => {
            let d = r * 0.65;
            let st = Stroke::new(1.5_f32, color);
            painter.line_segment(
                [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
                st,
            );
        }
        VectorIcon::Palette => {
            painter.circle_stroke(c, r * 0.82, stroke);
            painter.circle_filled(Pos2::new(c.x - r * 0.35, c.y - r * 0.2), 1.8_f32, color);
            painter.circle_filled(Pos2::new(c.x + r * 0.25, c.y - r * 0.32), 1.8_f32, color);
            painter.circle_filled(Pos2::new(c.x + r * 0.35, c.y + r * 0.18), 1.8_f32, color);
        }
        VectorIcon::Bolt => {
            let pts = vec![
                Pos2::new(c.x + r * 0.15, c.y - r * 0.9),
                Pos2::new(c.x - r * 0.55, c.y + r * 0.08),
                Pos2::new(c.x + r * 0.05, c.y + r * 0.08),
                Pos2::new(c.x - r * 0.15, c.y + r * 0.9),
                Pos2::new(c.x + r * 0.55, c.y - r * 0.08),
                Pos2::new(c.x - r * 0.05, c.y - r * 0.08),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        VectorIcon::Speaker => {
            let cone = vec![
                Pos2::new(c.x - r * 0.65, c.y - r * 0.28),
                Pos2::new(c.x - r * 0.25, c.y - r * 0.28),
                Pos2::new(c.x + r * 0.22, c.y - r * 0.68),
                Pos2::new(c.x + r * 0.22, c.y + r * 0.68),
                Pos2::new(c.x - r * 0.25, c.y + r * 0.28),
                Pos2::new(c.x - r * 0.65, c.y + r * 0.28),
                Pos2::new(c.x - r * 0.65, c.y - r * 0.28),
            ];
            painter.add(egui::Shape::line(cone, stroke));
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.52, c.y - r * 0.32),
                    Pos2::new(c.x + r * 0.52, c.y + r * 0.32),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.78, c.y - r * 0.55),
                    Pos2::new(c.x + r * 0.78, c.y + r * 0.55),
                ],
                stroke,
            );
        }
        VectorIcon::Search => {
            let sc = Pos2::new(c.x - r * 0.15, c.y - r * 0.15);
            painter.circle_stroke(sc, r * 0.55, stroke);
            painter.line_segment(
                [
                    Pos2::new(sc.x + r * 0.4, sc.y + r * 0.4),
                    Pos2::new(c.x + r * 0.85, c.y + r * 0.85),
                ],
                stroke,
            );
        }
        VectorIcon::Sparkles => {
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.85),
                    Pos2::new(c.x, c.y + r * 0.85),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.85, c.y),
                    Pos2::new(c.x + r * 0.85, c.y),
                ],
                stroke,
            );
            let d = r * 0.45;
            painter.line_segment(
                [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
                stroke,
            );
        }
        VectorIcon::Undo => {
            let segs = 14;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = (i as f32 / segs as f32) * std::f32::consts::TAU * 0.75 + 0.3;
                pts.push(Pos2::new(c.x + a.cos() * r * 0.7, c.y + a.sin() * r * 0.7));
            }
            painter.add(egui::Shape::line(pts, stroke));
        }
    }
}
