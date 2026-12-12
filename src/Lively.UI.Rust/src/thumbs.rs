//! Parallel async thumbnail loader & GPU texture cache.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use image::imageops::FilterType;

struct DecodedThumb {
    key: PathBuf,
    image: Option<ColorImage>,
}

pub struct ThumbCache {
    textures: HashMap<PathBuf, TextureHandle>,
    failed: HashSet<PathBuf>,
    pending: HashSet<PathBuf>,
    workers: Vec<Sender<PathBuf>>,
    next_worker: usize,
    res_rx: Receiver<DecodedThumb>,
}

impl ThumbCache {
    pub fn new(ctx: egui::Context) -> Self {
        let (res_tx, res_rx) = mpsc::channel::<DecodedThumb>();
        let mut workers = Vec::with_capacity(4);

        for _ in 0..4 {
            let (req_tx, req_rx) = mpsc::channel::<PathBuf>();
            let tx = res_tx.clone();
            let c = ctx.clone();
            std::thread::spawn(move || {
                while let Ok(path) = req_rx.recv() {
                    let img = decode_thumb(&path);
                    let _ = tx.send(DecodedThumb {
                        key: path,
                        image: img,
                    });
                    c.request_repaint();
                }
            });
            workers.push(req_tx);
        }

        Self {
            textures: HashMap::new(),
            failed: HashSet::new(),
            pending: HashSet::new(),
            workers,
            next_worker: 0,
            res_rx,
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(item) = self.res_rx.try_recv() {
            self.pending.remove(&item.key);
            if let Some(color_img) = item.image {
                let name = item.key.to_string_lossy().to_string();
                let tex = ctx.load_texture(name, color_img, TextureOptions::LINEAR);
                self.textures.insert(item.key, tex);
            } else {
                self.failed.insert(item.key);
            }
        }
    }

    pub fn get(&mut self, path: &Path) -> Option<&TextureHandle> {
        if let Some(tex) = self.textures.get(path) {
            return Some(tex);
        }
        if !self.failed.contains(path) && !self.pending.contains(path) {
            self.pending.insert(path.to_path_buf());
            let w = &self.workers[self.next_worker % self.workers.len()];
            self.next_worker = self.next_worker.wrapping_add(1);
            let _ = w.send(path.to_path_buf());
        }
        None
    }
}

fn decode_thumb(path: &Path) -> Option<ColorImage> {
    let img = image::open(path).ok()?;
    let resized = img.resize_to_fill(320, 180, FilterType::Triangle);
    let rgba = resized.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}
