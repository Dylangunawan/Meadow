//! WorldPainter's selection: Edit Selection paints it (see `ops::Tool::Select`), Copy Selection
//! copies everything inside it to another place, Clear Selection removes it, and the filter's
//! "inside/outside selection" restricts other tools to it.

use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

use crate::dimension::Dimension;
use crate::filter::{SELECTION, in_selection};
use crate::layer::LayerId;
use crate::tile::{LayerData, TILE_MASK, TILE_SHIFT, TILE_SIZE, local_index};

/// What Copy Selection copies (WorldPainter's Copy Selection options).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CopyOptions {
    pub terrain_height: bool,
    pub terrain_type: bool,
    /// Water/lava level and lava.
    pub fluids: bool,
    pub layers: bool,
    pub biomes: bool,
    pub annotations: bool,
    /// Blend the copy into its surroundings over 16 blocks from the selection's edge.
    pub blend_edges: bool,
    /// Add tiles where the copy lands outside the map.
    pub create_new_tiles: bool,
    /// Clear the destination's layers first.
    pub remove_existing: bool,
}

impl Default for CopyOptions {
    fn default() -> Self {
        CopyOptions {
            terrain_height: true,
            terrain_type: true,
            fluids: true,
            layers: true,
            biomes: true,
            annotations: false,
            blend_edges: false,
            create_new_tiles: false,
            remove_existing: false,
        }
    }
}

/// Inclusive-exclusive block bounds `(x0, y0, x1, y1)` of the selection.
pub fn bounds(dim: &Dimension) -> Option<(i32, i32, i32, i32)> {
    let mut b: Option<(i32, i32, i32, i32)> = None;
    for t in dim.tiles() {
        let (tx, ty) = (t.tx, t.ty);
        let Some(data) = t.layer(SELECTION) else { continue };
        if data.is_uniform(0) {
            continue;
        }
        for ly in 0..TILE_SIZE {
            for lx in 0..TILE_SIZE {
                if data.get(local_index(lx, ly)) != 0 {
                    let (x, y) = ((tx << TILE_SHIFT) + lx, (ty << TILE_SHIFT) + ly);
                    b = Some(match b {
                        None => (x, y, x + 1, y + 1),
                        Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)),
                    });
                }
            }
        }
    }
    b
}

pub fn has_selection(dim: &Dimension) -> bool {
    dim.tiles().any(|t| t.layer(SELECTION).is_some_and(|d| !d.is_uniform(0)))
}

/// Remove the whole selection.
pub fn clear(dim: &mut Dimension) {
    let coords: Vec<(i32, i32)> = dim.tiles().filter(|t| t.has_layer(SELECTION)).map(|t| (t.tx, t.ty)).collect();
    for (tx, ty) in coords {
        if let Some(t) = dim.tile_mut(tx, ty) {
            t.layers.retain(|(id, _)| *id != SELECTION);
        }
    }
}

/// Distance (in blocks, capped at `cap`) from each selected column to the nearest unselected one.
fn edge_distances(dim: &Dimension, b: (i32, i32, i32, i32), cap: i32) -> FxHashMap<(i32, i32), f32> {
    let mut out = FxHashMap::default();
    for y in b.1..b.3 {
        for x in b.0..b.2 {
            if !in_selection(dim, x, y) {
                continue;
            }
            let mut best = cap as f32;
            'search: for r in 1..=cap {
                for dy in -r..=r {
                    for dx in -r..=r {
                        if dx.abs() != r && dy.abs() != r {
                            continue;
                        }
                        if !in_selection(dim, x + dx, y + dy) {
                            best = best.min(((dx * dx + dy * dy) as f32).sqrt());
                        }
                    }
                }
                if best <= r as f32 {
                    break 'search;
                }
            }
            out.insert((x, y), best);
        }
    }
    out
}

fn default_of(id: LayerId) -> u8 {
    if id == LayerId::BIOME { meadow_blocks::BIOME_AUTO } else { 0 }
}

/// One column's copyable data.
struct Column {
    height: f32,
    terrain: u8,
    water: i16,
    layers: Vec<(LayerId, bool, u8)>,
}

/// WorldPainter's Copy Selection: copy the selected columns so the selection's top-left corner
/// lands at `(tx, ty)`. Returns the number of columns written.
pub fn copy(dim: &mut Dimension, tx: i32, ty: i32, o: &CopyOptions) -> usize {
    let Some(b) = bounds(dim) else { return 0 };
    let (dx, dy) = (tx - b.0, ty - b.1);
    if dx == 0 && dy == 0 {
        return 0;
    }
    // Read everything first, so overlapping source and destination work.
    let mut cols = Vec::new();
    for y in b.1..b.3 {
        for x in b.0..b.2 {
            if !in_selection(dim, x, y) {
                continue;
            }
            let Some(t) = dim.tile(x >> TILE_SHIFT, y >> TILE_SHIFT) else { continue };
            let i = local_index(x & TILE_MASK, y & TILE_MASK);
            let layers = t
                .layers
                .iter()
                .filter(|(id, _)| *id != SELECTION)
                .map(|(id, d)| (*id, matches!(d, LayerData::Bits(_)), d.get(i)))
                .collect();
            cols.push(((x, y), Column { height: t.height[i], terrain: t.terrain[i], water: t.water[i], layers }));
        }
    }
    let dist = if o.blend_edges { edge_distances(dim, b, 16) } else { FxHashMap::default() };
    let base_height = dim.height_or_min(tx, ty);
    let mut n = 0;
    for ((x, y), c) in cols {
        let (x2, y2) = (x + dx, y + dy);
        if o.create_new_tiles {
            dim.ensure_tile(x2 >> TILE_SHIFT, y2 >> TILE_SHIFT, base_height);
        }
        let blend = dist.get(&(x, y)).map(|&d| if d < 16.0 { 0.5 - (d / (16.0 / std::f32::consts::PI)).cos() / 2.0 } else { 1.0 }).unwrap_or(1.0);
        // Discrete things are copied when a random draw is under the blend factor.
        let take = blend >= 1.0 || crate::noise::unit(crate::noise::hash2(0xc0b1, x2, y2)) < blend;
        let Some(t) = dim.tile_mut(x2 >> TILE_SHIFT, y2 >> TILE_SHIFT) else { continue };
        let i = local_index(x2 & TILE_MASK, y2 & TILE_MASK);
        if o.terrain_height {
            t.height[i] = t.height[i] + (c.height - t.height[i]) * blend;
        }
        if take {
            if o.terrain_type {
                t.terrain[i] = c.terrain;
            }
            if o.fluids {
                t.water[i] = c.water;
            }
            if o.remove_existing {
                for (id, d) in t.layers.iter_mut() {
                    let keep = *id == SELECTION || *id == LayerId::BIOME || *id == LayerId::ANNOTATIONS || (*id == LayerId::LAVA && !o.fluids);
                    if !keep {
                        d.set(i, default_of(*id));
                    }
                }
            }
            if o.fluids && !c.layers.iter().any(|(id, _, _)| *id == LayerId::LAVA) && t.has_layer(LayerId::LAVA) {
                t.layer_mut(LayerId::LAVA, true, 0).set(i, 0);
            }
            for &(id, bits, v) in &c.layers {
                let wanted = match id {
                    LayerId::BIOME => o.biomes,
                    LayerId::ANNOTATIONS => o.annotations,
                    LayerId::LAVA => o.fluids,
                    _ => o.layers,
                };
                if wanted && (v != default_of(id) || t.has_layer(id)) {
                    t.layer_mut(id, bits, default_of(id)).set(i, v);
                }
            }
        }
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::{Brush, Stroke, Tool, apply};

    fn dim() -> Dimension {
        let w = crate::world::World::new(&crate::world::NewWorld { hills: 0.0, ..Default::default() });
        w.dimension(crate::DimensionKind::Overworld).unwrap().clone()
    }

    #[test]
    fn select_copy_and_clear() {
        let mut d = dim();
        assert!(!has_selection(&d));
        let b = Brush { radius: 3.0, ..Default::default() };
        apply(&mut d, &Tool::Select { remove: false }, &b, 10.5, 10.5, 1.0, None, &mut Stroke::default());
        assert!(in_selection(&d, 10, 10) && in_selection(&d, 12, 10) && !in_selection(&d, 14, 10));
        let bb = bounds(&d).unwrap();
        assert_eq!((bb.2 - bb.0, bb.3 - bb.1), (7, 7));
        // Mark the source, copy it 40 blocks east.
        d.set_height(10, 10, 99.0);
        d.set_terrain(10, 10, 5);
        let n = copy(&mut d, bb.0 + 40, bb.1, &CopyOptions::default());
        assert_eq!(n, 29); // a radius-3 circle
        assert_eq!(d.height(50, 10), Some(99.0));
        assert_eq!(d.terrain(50, 10), Some(5));
        // Remove part of the selection, then clear it.
        apply(&mut d, &Tool::Select { remove: true }, &Brush { radius: 1.0, ..Default::default() }, 10.5, 10.5, 1.0, None, &mut Stroke::default());
        assert!(!in_selection(&d, 10, 10) && in_selection(&d, 12, 10));
        clear(&mut d);
        assert!(!has_selection(&d) && bounds(&d).is_none());
    }
}
