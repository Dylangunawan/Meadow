//! WorldPainter's Text tool: write text on the map with the current paint. Click the map, then
//! choose the text, font, size, bold, italic and angle; the text's top-left corner goes where
//! you clicked.

use std::path::PathBuf;

use ab_glyph::{Font, FontArc, PxScale, ScaleFont, point};

/// A font the Text tool can use.
#[derive(Clone)]
pub struct FontChoice {
    pub name: String,
    pub font: FontArc,
}

/// The fonts egui ships with, plus any `.ttf`/`.otf` in the usual system font folders.
pub fn available_fonts() -> Vec<FontChoice> {
    let mut out = Vec::new();
    for (name, data) in eframe::egui::FontDefinitions::default().font_data {
        if name.contains("emoji") || name.contains("Emoji") {
            continue;
        }
        if let Ok(f) = FontArc::try_from_vec((*data.font).as_ref().to_vec()) {
            out.push(FontChoice { name: format!("{name} (built in)"), font: f });
        }
    }
    let mut dirs: Vec<PathBuf> = vec!["/usr/share/fonts".into(), "/usr/local/share/fonts".into(), "/Library/Fonts".into(), "/System/Library/Fonts".into()];
    if let Some(windir) = std::env::var_os("WINDIR") {
        dirs.push(PathBuf::from(windir).join("Fonts"));
    }
    if let Some(home) = directories::BaseDirs::new() {
        dirs.push(home.home_dir().join(".fonts"));
        dirs.push(home.home_dir().join(".local/share/fonts"));
        dirs.push(home.home_dir().join("Library/Fonts"));
    }
    let mut files = Vec::new();
    for d in dirs {
        collect_fonts(&d, 0, &mut files);
    }
    files.sort();
    files.dedup();
    for p in files.into_iter().take(400) {
        if let Some(f) = std::fs::read(&p).ok().and_then(|b| FontArc::try_from_vec(b).ok()) {
            let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            out.push(FontChoice { name, font: f });
        }
    }
    out
}

fn collect_fonts(dir: &std::path::Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 4 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_fonts(&p, depth + 1, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ttf") || x.eq_ignore_ascii_case("otf")) {
            out.push(p);
        }
    }
}

/// The Text tool's settings and dialog state.
#[derive(Default)]
pub struct TextTool {
    /// Where to write (top-left corner); `Some` while the dialog is open.
    pub at: Option<(i32, i32)>,
    pub text: String,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    /// Degrees, anticlockwise.
    pub angle: f32,
    pub font: usize,
    pub fonts: Vec<FontChoice>,
}

impl TextTool {
    pub fn open_at(&mut self, x: i32, y: i32) {
        if self.fonts.is_empty() {
            self.fonts = available_fonts();
        }
        if self.size <= 0.0 {
            self.size = 24.0;
        }
        self.at = Some((x, y));
    }

    pub fn add_font_file(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let font = FontArc::try_from_vec(bytes).map_err(|e| e.to_string())?;
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        self.fonts.push(FontChoice { name, font });
        self.font = self.fonts.len() - 1;
        Ok(())
    }

    /// The columns (relative to the top-left corner) the text covers, at `size` blocks per line.
    pub fn rasterize(&self) -> Vec<(i32, i32)> {
        let Some(choice) = self.fonts.get(self.font) else { return Vec::new() };
        rasterize(&choice.font, &self.text, self.size, self.bold, self.italic, self.angle)
    }
}

/// Rasterize `text` (several lines allowed) at `size` pixels per em. Bold thickens strokes by a
/// pixel; italic slants by 12 degrees; `angle` rotates anticlockwise around the top-left corner.
pub fn rasterize(font: &FontArc, text: &str, size: f32, bold: bool, italic: bool, angle: f32) -> Vec<(i32, i32)> {
    let scale = PxScale::from(size.max(1.0));
    let sf = font.as_scaled(scale);
    let line_h = sf.height() + sf.line_gap();
    let mut cover: rustc_hash::FxHashMap<(i32, i32), f32> = Default::default();
    for (row, line) in text.lines().enumerate() {
        let mut x = 0.0;
        let mut prev = None;
        let base = sf.ascent() + row as f32 * line_h;
        for ch in line.chars() {
            let id = font.glyph_id(ch);
            if let Some(p) = prev {
                x += sf.kern(p, id);
            }
            let g = id.with_scale_and_position(scale, point(x, base));
            x += sf.h_advance(id);
            prev = Some(id);
            if let Some(o) = font.outline_glyph(g) {
                let b = o.px_bounds();
                o.draw(|gx, gy, c| {
                    if c > 0.0 {
                        let e = cover.entry((b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32)).or_insert(0.0);
                        *e = e.max(c);
                    }
                });
            }
        }
    }
    let mut pts: Vec<(i32, i32)> = cover.into_iter().filter(|(_, c)| *c >= 0.5).map(|(p, _)| p).collect();
    if bold {
        let set: rustc_hash::FxHashSet<(i32, i32)> = pts.iter().copied().collect();
        for &(x, y) in set.iter() {
            for (dx, dy) in [(1, 0), (0, 1), (1, 1)] {
                if !set.contains(&(x + dx, y + dy)) {
                    pts.push((x + dx, y + dy));
                }
            }
        }
    }
    let (sin, cos) = (-angle.to_radians()).sin_cos();
    let shear = if italic { 12f32.to_radians().tan() } else { 0.0 };
    let mut out: rustc_hash::FxHashSet<(i32, i32)> = Default::default();
    for (x, y) in pts {
        // Slant around the baseline of the first line, then rotate around the corner.
        let xf = x as f32 + (sf.ascent() - y as f32) * shear;
        let yf = y as f32;
        let (rx, ry) = (xf * cos - yf * sin, xf * sin + yf * cos);
        out.insert((rx.round() as i32, ry.round() as i32));
    }
    let mut v: Vec<(i32, i32)> = out.into_iter().collect();
    v.sort_unstable();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_covers_columns_and_rotates() {
        let fonts = available_fonts();
        let f = &fonts.first().expect("egui's built-in fonts").font;
        let a = rasterize(f, "Hi", 24.0, false, false, 0.0);
        assert!(a.len() > 50, "{}", a.len());
        // Wider than tall for "Hi" at 0 degrees; taller than wide at 90.
        let span = |v: &[(i32, i32)]| {
            let (x0, x1) = (v.iter().map(|p| p.0).min().unwrap(), v.iter().map(|p| p.0).max().unwrap());
            let (y0, y1) = (v.iter().map(|p| p.1).min().unwrap(), v.iter().map(|p| p.1).max().unwrap());
            (x1 - x0, y1 - y0)
        };
        let (w, h) = span(&a);
        let r = rasterize(f, "Hi", 24.0, false, false, 90.0);
        let (w2, h2) = span(&r);
        assert!((w2 - h).abs() <= 2 && (h2 - w).abs() <= 2, "{w}x{h} vs {w2}x{h2}");
        assert!(rasterize(f, "Hi", 24.0, true, false, 0.0).len() > a.len());
    }
}
