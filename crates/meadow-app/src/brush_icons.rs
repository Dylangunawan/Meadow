//! Pictures of brushes, drawn from the brush's own strength the way WorldPainter draws its brush
//! buttons: the Brush panel's buttons, and the overlay under the cursor on the map.

use std::collections::HashMap;

use eframe::egui::{self, Color32, ColorImage, TextureFilter, TextureHandle, TextureOptions};
use meadow_core::ops::{BitmapBrush, Brush, BrushShape, Falloff};

/// One button of the brush palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BrushKind {
    pub shape: BrushShape,
    /// Ignored by bitmap brushes.
    pub falloff: Falloff,
}

const fn kind(shape: BrushShape, falloff: Falloff) -> BrushKind {
    BrushKind { shape, falloff }
}

const fn bitmap(b: BitmapBrush) -> BrushKind {
    BrushKind { shape: BrushShape::Bitmap(b), falloff: Falloff::Constant }
}

/// WorldPainter's brush palette, three per row, in its order.
pub const PALETTE: [BrushKind; 14] = [
    kind(BrushShape::Circle, Falloff::Spike),
    kind(BrushShape::Square, Falloff::Spike),
    bitmap(BitmapBrush::Noise),
    kind(BrushShape::Circle, Falloff::Linear),
    kind(BrushShape::Square, Falloff::Linear),
    bitmap(BitmapBrush::Cracks),
    kind(BrushShape::Circle, Falloff::Sine),
    kind(BrushShape::Square, Falloff::Sine),
    kind(BrushShape::Circle, Falloff::Constant),
    kind(BrushShape::Circle, Falloff::Plateau),
    kind(BrushShape::Square, Falloff::Plateau),
    kind(BrushShape::Square, Falloff::Constant),
    kind(BrushShape::Circle, Falloff::Dome),
    kind(BrushShape::Square, Falloff::Dome),
];

impl BrushKind {
    pub fn of(b: &Brush) -> BrushKind {
        match b.shape {
            BrushShape::Bitmap(_) => kind(b.shape, Falloff::Constant),
            _ => kind(b.shape, b.falloff),
        }
    }

    /// WorldPainter's names ("Sine Circle", "Noise"...).
    pub fn name(self) -> String {
        match self.shape {
            BrushShape::Circle => format!("{} Circle", self.falloff.name()),
            BrushShape::Square => format!("{} Square", self.falloff.name()),
            BrushShape::Bitmap(b) => b.name().to_string(),
        }
    }

    pub fn is_bitmap(self) -> bool {
        matches!(self.shape, BrushShape::Bitmap(_))
    }

    /// Select this brush, keeping radius, intensity and rotation.
    pub fn apply_to(self, b: &mut Brush) {
        b.shape = self.shape;
        if !self.is_bitmap() {
            b.falloff = self.falloff;
        }
    }
}

/// A `size` x `size` picture of the brush: `rgb` with the brush strength as alpha. `margin` is
/// the transparent border in pixels (WorldPainter's buttons leave one).
pub fn brush_image(kind: BrushKind, rotation: f32, size: usize, rgb: [u8; 3], margin: f32) -> ColorImage {
    let half = size as f32 / 2.0;
    let brush = Brush { radius: (half - margin).max(0.5), intensity: 1.0, shape: kind.shape, falloff: kind.falloff, roughness: 0.0, rotation };
    // 3x3 samples per pixel for smooth edges.
    const S: usize = 3;
    let mut pixels = Vec::with_capacity(size * size);
    for j in 0..size {
        for i in 0..size {
            let mut sum = 0.0;
            for sy in 0..S {
                for sx in 0..S {
                    let dx = i as f32 + (sx as f32 + 0.5) / S as f32 - half;
                    let dy = j as f32 + (sy as f32 + 0.5) / S as f32 - half;
                    sum += brush.falloff_strength(dx, dy, 0, 0);
                }
            }
            let a = (sum / (S * S) as f32 * 255.0).round() as u8;
            pixels.push(Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], a));
        }
    }
    ColorImage::new([size, size], pixels)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    kind: BrushKind,
    rotation: i32,
    size: usize,
    rgb: [u8; 3],
}

/// Texture cache for brush pictures.
#[derive(Default)]
pub struct BrushIcons {
    textures: HashMap<Key, TextureHandle>,
}

/// Resolution of the map overlay picture (scaled to the brush on screen).
const OVERLAY_SIZE: usize = 256;

impl BrushIcons {
    /// Forget all pictures (custom brushes were reloaded).
    pub fn clear(&mut self) {
        self.textures.clear();
    }

    fn get(&mut self, ctx: &egui::Context, key: Key, margin: f32) -> TextureHandle {
        if let Some(t) = self.textures.get(&key) {
            return t.clone();
        }
        // Rotating a bitmap brush makes a new thumbnail per angle; don't keep them forever.
        if self.textures.len() > 96 {
            self.textures.clear();
        }
        let img = brush_image(key.kind, key.rotation as f32, key.size, key.rgb, margin);
        let opts = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
        let t = ctx.load_texture(format!("brush {:?} {}", key.kind, key.rotation), img, opts);
        self.textures.insert(key, t.clone());
        t
    }

    /// A button picture, `px` physical pixels square, like WorldPainter's: black on light themes,
    /// light grey on dark ones.
    pub fn thumbnail(&mut self, ctx: &egui::Context, kind: BrushKind, rotation: f32, px: usize, dark: bool) -> TextureHandle {
        let rgb = if dark { [0xd0, 0xd0, 0xd0] } else { [0, 0, 0] };
        let margin = (px as f32 / 32.0).max(1.0);
        self.get(ctx, Key { kind, rotation: rotation.round() as i32, size: px, rgb }, margin)
    }

    /// The unrotated brush in white, filling the whole picture, for tinting and drawing on the map.
    pub fn overlay(&mut self, ctx: &egui::Context, kind: BrushKind) -> TextureHandle {
        self.get(ctx, Key { kind, rotation: 0, size: OVERLAY_SIZE, rgb: [255; 3] }, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_matches_worldpainter() {
        let names: Vec<String> = PALETTE.iter().map(|k| k.name()).collect();
        assert_eq!(
            names,
            [
                "Spike Circle", "Spike Square", "Noise", "Linear Circle", "Linear Square", "Cracks", "Sine Circle", "Sine Square",
                "Constant Circle", "Plateau Circle", "Plateau Square", "Constant Square", "Dome Circle", "Dome Square"
            ]
        );
        // Every brush is selectable and recognised again.
        for k in PALETTE {
            let mut b = Brush::default();
            k.apply_to(&mut b);
            assert_eq!(BrushKind::of(&b), k);
        }
    }

    #[test]
    fn pictures_show_the_strength_as_alpha() {
        let alpha = |img: &ColorImage, x: usize, y: usize| img.pixels[y * img.size[0] + x].a();
        let sine = brush_image(kind(BrushShape::Circle, Falloff::Sine), 0.0, 32, [0, 0, 0], 1.0);
        assert!(alpha(&sine, 16, 16) > 240);
        assert!(alpha(&sine, 16, 16) > alpha(&sine, 24, 16));
        assert_eq!(alpha(&sine, 0, 0), 0);
        let square = brush_image(kind(BrushShape::Square, Falloff::Constant), 0.0, 32, [0, 0, 0], 1.0);
        assert!(alpha(&square, 2, 2) > 200);
        // Rotated 45 degrees, the square's corner is empty.
        let diamond = brush_image(kind(BrushShape::Square, Falloff::Constant), 45.0, 32, [0, 0, 0], 1.0);
        assert_eq!(alpha(&diamond, 2, 2), 0);
    }
}
