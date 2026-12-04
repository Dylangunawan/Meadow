//! Built-in bitmap brushes (WorldPainter's "Noise" and "Cracks"), generated procedurally.
//!
//! A bitmap brush is a square greyscale image stretched over the brush's diameter; the grey value
//! is the brush strength. Meadow draws its own images rather than shipping WorldPainter's files.

use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};

use crate::noise::{fbm2, hash2, unit};

/// Side of the generated images in pixels (odd, so there is a centre pixel).
pub const SIZE: usize = 257;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BitmapBrush {
    /// Cloudy noise that fades out towards the edge.
    Noise,
    /// A network of cracks, like dried mud.
    Cracks,
    /// An image from the custom brushes folder (index into `custom_brushes()`).
    Custom(u16),
}

/// A greyscale image loaded as a brush (WorldPainter's custom brushes).
#[derive(Debug, Clone)]
pub struct CustomBrush {
    pub name: String,
    /// The folder it came from (WorldPainter shows one panel per folder).
    pub group: String,
    pub pixels: Arc<Vec<u8>>,
}

static CUSTOM: parking_lot::RwLock<Vec<CustomBrush>> = parking_lot::RwLock::new(Vec::new());

/// Load (or replace, by group and name) a custom brush from a greyscale image; it is scaled to
/// `SIZE` x `SIZE`. Returns the brush.
pub fn add_custom_brush(name: &str, group: &str, img: &image::DynamicImage) -> BitmapBrush {
    let g = img.to_luma8();
    let g = image::imageops::resize(&g, SIZE as u32, SIZE as u32, image::imageops::FilterType::Triangle);
    let b = CustomBrush { name: name.to_string(), group: group.to_string(), pixels: Arc::new(g.into_raw()) };
    let mut list = CUSTOM.write();
    let i = match list.iter().position(|c| c.name == b.name && c.group == b.group) {
        Some(i) => {
            list[i] = b;
            i
        }
        None => {
            list.push(b);
            list.len() - 1
        }
    };
    BitmapBrush::Custom(i as u16)
}

/// All loaded custom brushes, in load order.
pub fn custom_brushes() -> Vec<(BitmapBrush, CustomBrush)> {
    CUSTOM.read().iter().enumerate().map(|(i, c)| (BitmapBrush::Custom(i as u16), c.clone())).collect()
}

/// Load every image in `dir` (and its sub-folders, one group per folder) as custom brushes.
pub fn load_custom_brushes(dir: &std::path::Path) -> usize {
    let mut n = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let group = if d == dir { "Custom brushes".to_string() } else { d.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() };
        let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| ["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff"].iter().any(|e| x.eq_ignore_ascii_case(e)))
                && let Ok(img) = image::open(&p)
            {
                let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                add_custom_brush(&name, &group, &img);
                n += 1;
            }
        }
    }
    n
}

impl BitmapBrush {
    pub const ALL: [BitmapBrush; 2] = [BitmapBrush::Noise, BitmapBrush::Cracks];

    pub fn name(self) -> String {
        match self {
            BitmapBrush::Noise => "Noise".into(),
            BitmapBrush::Cracks => "Cracks".into(),
            BitmapBrush::Custom(i) => CUSTOM.read().get(i as usize).map(|c| c.name.clone()).unwrap_or_else(|| "Custom brush".into()),
        }
    }

    /// The image, `SIZE` x `SIZE` grey values, row-major from the top (north) left.
    pub fn pixels(self) -> Arc<Vec<u8>> {
        static NOISE: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
        static CRACKS: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
        match self {
            BitmapBrush::Noise => NOISE.get_or_init(|| Arc::new(render(noise_at))).clone(),
            BitmapBrush::Cracks => CRACKS.get_or_init(|| Arc::new(render(cracks_at))).clone(),
            BitmapBrush::Custom(i) => CUSTOM.read().get(i as usize).map(|c| c.pixels.clone()).unwrap_or_else(|| Arc::new(vec![0; SIZE * SIZE])),
        }
    }

    /// Strength at `(u, v)`, each from -1 (west/north edge) to 1 (east/south edge), bilinearly
    /// interpolated. Zero outside the square.
    #[inline]
    pub fn sample(self, u: f32, v: f32) -> f32 {
        if !(-1.0..=1.0).contains(&u) || !(-1.0..=1.0).contains(&v) {
            return 0.0;
        }
        let px = self.pixels();
        let px = px.as_slice();
        let max = (SIZE - 1) as f32;
        let fx = (u + 1.0) * 0.5 * max;
        let fy = (v + 1.0) * 0.5 * max;
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(SIZE - 1), (y0 + 1).min(SIZE - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let p = |x: usize, y: usize| px[y * SIZE + x] as f32;
        let top = p(x0, y0) + (p(x1, y0) - p(x0, y0)) * tx;
        let bottom = p(x0, y1) + (p(x1, y1) - p(x0, y1)) * tx;
        (top + (bottom - top) * ty) / 255.0
    }
}

fn render(f: fn(f32, f32) -> f32) -> Vec<u8> {
    let max = (SIZE - 1) as f32;
    let mut out = Vec::with_capacity(SIZE * SIZE);
    for j in 0..SIZE {
        for i in 0..SIZE {
            let (x, y) = (i as f32 / max * 2.0 - 1.0, j as f32 / max * 2.0 - 1.0);
            out.push((f(x, y).clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    out
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Soft cloudy blob: fractal noise under a round envelope.
fn noise_at(x: f32, y: f32) -> f32 {
    let r = (x * x + y * y).sqrt();
    let n = fbm2(0x6e6f_6973, x * 2.2 + 11.3, y * 2.2 - 4.7, 5);
    let env = 1.0 - smoothstep(0.15, 0.98, r);
    ((n * 1.25 + 0.55) * env * 1.15).clamp(0.0, 1.0)
}

/// Distances to the nearest and second-nearest jittered grid point (cell units).
fn voronoi(seed: u64, x: f32, y: f32) -> (f32, f32) {
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let (mut f1, mut f2) = (f32::MAX, f32::MAX);
    for dy in -2..=2 {
        for dx in -2..=2 {
            let (gx, gy) = (cx + dx, cy + dy);
            let h = hash2(seed, gx, gy);
            let px = gx as f32 + 0.1 + 0.8 * unit(h);
            let py = gy as f32 + 0.1 + 0.8 * unit(h.rotate_left(24));
            let d = ((px - x).powi(2) + (py - y).powi(2)).sqrt();
            if d < f1 {
                f2 = f1;
                f1 = d;
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2)
}

/// Bright crack lines (cell edges) inside a ragged circle, with finer cracks in between.
fn cracks_at(x: f32, y: f32) -> f32 {
    let warp = 0.07;
    let wx = x + warp * fbm2(0x6372_6b31, x * 3.0, y * 3.0, 3);
    let wy = y + warp * fbm2(0x6372_6b32, x * 3.0 + 7.1, y * 3.0 - 2.3, 3);
    let coarse = 4.2;
    let (f1, f2) = voronoi(0x6372_6b33, wx * coarse, wy * coarse);
    let main = 1.0 - smoothstep(0.0, 0.11, f2 - f1);
    let fine = 10.0;
    let (g1, g2) = voronoi(0x6372_6b34, wx * fine + 3.3, wy * fine - 8.1);
    let thin = (1.0 - smoothstep(0.0, 0.09, g2 - g1)) * 0.45;
    // Fine cracks fade in and out so the big plates stay readable.
    let patch = smoothstep(-0.1, 0.35, fbm2(0x6372_6b35, x * 2.5, y * 2.5, 2));
    let c = main.max(thin * patch) + 0.06 * (fbm2(0x6372_6b36, x * 9.0, y * 9.0, 2) + 0.5);
    let r = (x * x + y * y).sqrt() + 0.05 * fbm2(0x6372_6b37, x * 4.0, y * 4.0, 2);
    let env = 1.0 - smoothstep(0.8, 0.97, r);
    (c * env).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitmaps_have_structure_and_fade_at_the_edge() {
        for b in BitmapBrush::ALL {
            let px = b.pixels();
            assert_eq!(px.len(), SIZE * SIZE);
            // Corners are empty, the middle has strength somewhere.
            assert_eq!(b.sample(-1.0, -1.0), 0.0, "{b:?}");
            assert_eq!(b.sample(1.0, 1.0), 0.0, "{b:?}");
            let mid: Vec<u8> = (SIZE / 4..SIZE * 3 / 4).map(|i| px[(SIZE / 2) * SIZE + i]).collect();
            let (lo, hi) = (*mid.iter().min().unwrap(), *mid.iter().max().unwrap());
            assert!(hi > 180 && hi - lo > 80, "{b:?}: {lo}..{hi}");
            assert_eq!(b.sample(1.5, 0.0), 0.0);
        }
        // Custom brushes come from images.
        let img = image::DynamicImage::ImageLuma8(image::GrayImage::from_fn(64, 64, |x, _| image::Luma([(x * 4) as u8])));
        let c = add_custom_brush("ramp", "test", &img);
        assert!(c.sample(0.9, 0.0) > c.sample(-0.9, 0.0) + 0.5);
        assert_eq!(c.name(), "ramp");
        assert!(custom_brushes().iter().any(|(b, _)| *b == c));
        // Optional: write the images out to look at them.
        if let Ok(dir) = std::env::var("MEADOW_DUMP_BRUSHES") {
            for b in BitmapBrush::ALL {
                let mut pgm = format!("P5 {SIZE} {SIZE} 255\n").into_bytes();
                pgm.extend_from_slice(&b.pixels());
                std::fs::write(std::path::Path::new(&dir).join(format!("{}.pgm", b.name())), pgm).unwrap();
            }
        }
    }
}
