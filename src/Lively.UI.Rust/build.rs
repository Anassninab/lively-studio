use std::path::Path;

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

fn render_prism_rgba(size: usize, greyscale: bool) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    let s = size as f32;
    let half = (s - 1.0) * 0.5;
    let corner_r = s * 0.22;
    let box_half = s * 0.47;
    let border_w = (s * 0.055).max(1.2);
    let leg_w = (s * 0.062).max(1.2);

    let emerald = if greyscale {
        [170.0_f32, 170.0, 170.0]
    } else {
        [52.0_f32, 211.0, 153.0]
    };
    let violet = if greyscale {
        [135.0_f32, 135.0, 135.0]
    } else {
        [167.0_f32, 139.0, 250.0]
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
            let qx = (fx - half).abs() - (box_half - corner_r);
            let qy = (fy - half).abs() - (box_half - corner_r);
            let sd_box =
                (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - corner_r;

            let fill_a = (0.7 - sd_box).clamp(0.0, 1.0);
            if fill_a <= 0.0 {
                continue;
            }
            let mut px = [bg_col[0], bg_col[1], bg_col[2], fill_a];
            let border_a = (border_w * 0.5 + 0.6 - sd_box.abs()).clamp(0.0, 1.0);
            if border_a > 0.0 {
                px = blend(px, [emerald[0], emerald[1], emerald[2], border_a]);
            }
            let left_a = (leg_w + 0.6 - dist_to_segment((fx, fy), left_foot, apex)).clamp(0.0, 1.0);
            if left_a > 0.0 {
                px = blend(px, [emerald[0], emerald[1], emerald[2], left_a]);
            }
            let right_a =
                (leg_w + 0.6 - dist_to_segment((fx, fy), apex, right_foot)).clamp(0.0, 1.0);
            if right_a > 0.0 {
                px = blend(px, [violet[0], violet[1], violet[2], right_a]);
            }
            let orb_a = (orb_r + 0.6 - ((fx - orb.0).powi(2) + (fy - orb.1).powi(2)).sqrt())
                .clamp(0.0, 1.0);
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

fn build_ico(sizes: &[usize], greyscale: bool) -> Vec<u8> {
    let count = sizes.len() as u16;
    let mut out = Vec::new();
    // ICONDIR
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());

    let mut images = Vec::with_capacity(sizes.len());
    for &sz in sizes {
        let rgba = render_prism_rgba(sz, greyscale);
        let xor_bytes = sz * sz * 4;
        let and_stride = ((sz + 31) / 32) * 4;
        let and_bytes = and_stride * sz;

        let mut bmp = Vec::with_capacity(40 + xor_bytes + and_bytes);
        // BITMAPINFOHEADER
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&(sz as i32).to_le_bytes());
        bmp.extend_from_slice(&((sz * 2) as i32).to_le_bytes());
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&32u16.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&(xor_bytes as u32).to_le_bytes());
        bmp.extend_from_slice(&0i32.to_le_bytes());
        bmp.extend_from_slice(&0i32.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());

        // Bottom-up BGRA rows
        for y in (0..sz).rev() {
            for x in 0..sz {
                let idx = (y * sz + x) * 4;
                bmp.push(rgba[idx + 2]);
                bmp.push(rgba[idx + 1]);
                bmp.push(rgba[idx]);
                bmp.push(rgba[idx + 3]);
            }
        }
        bmp.resize(bmp.len() + and_bytes, 0);
        images.push((sz, bmp));
    }

    let mut offset = 6 + sizes.len() * 16;
    for (sz, bmp) in &images {
        out.push(if *sz >= 256 { 0 } else { *sz as u8 });
        out.push(if *sz >= 256 { 0 } else { *sz as u8 });
        out.push(0);
        out.push(0);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(bmp.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += bmp.len();
    }
    for (_, bmp) in images {
        out.extend_from_slice(&bmp);
    }
    out
}

fn main() {
    let ico = build_ico(&[16, 32, 48, 64, 128, 256], false);
    let ico_grey = build_ico(&[16, 32, 48, 64, 128, 256], true);

    let _ = std::fs::write("appicon.ico", &ico);

    let lively_root = Path::new(r"..\Lively");
    if lively_root.exists() {
        for rel in [
            r"Lively\appicon.ico",
            r"Lively\Resources\appicon.ico",
            r"Lively.Player.WebView2\appicon.ico",
            r"Lively.Player.CefSharp\appicon.ico",
            r"Lively.Player.Vlc\appicon.ico",
            r"Lively.Utility.Watchdog\appicon.ico",
            r"Lively.UI.WinUI\appicon.ico",
        ] {
            let p = lively_root.join(rel);
            if p.parent().map(|d| d.exists()).unwrap_or(false) {
                let _ = std::fs::write(p, &ico);
            }
        }
        let grey_p = lively_root.join(r"Lively\Resources\appicon_grey.ico");
        if grey_p.parent().map(|d| d.exists()).unwrap_or(false) {
            let _ = std::fs::write(grey_p, &ico_grey);
        }
    }

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("appicon.ico");
        res.set("ProductName", "Lively Studio");
        res.set("FileDescription", "Lively Studio");
        let _ = res.compile();
    }
}
