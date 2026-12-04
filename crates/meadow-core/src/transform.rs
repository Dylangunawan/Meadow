//! WorldPainter's whole-dimension tools: Rotate, Shift, Change height, plus Delete unused layers
//! and removing a dimension. (Scale is `heightmap::resize_horizontal`.)

use rustc_hash::FxHashSet;

use crate::dimension::{Dimension, DimensionKind};
use crate::layer::LayerId;
use crate::tile::{LayerData, TILE_MASK, TILE_SIZE, local_index};
use crate::world::World;

/// Rotate a block position by quarter turns clockwise (as seen on the map, north up).
pub fn rotate_point(x: i32, y: i32, turns: u8) -> (i32, i32) {
    match turns % 4 {
        1 => (-y - 1, x),
        2 => (-x - 1, -y - 1),
        3 => (y, -x - 1),
        _ => (x, y),
    }
}

/// Rotate the dimension by quarter turns clockwise around the origin (WorldPainter: 90°
/// clockwise, 180°, 90° anticlockwise). Can't be undone.
pub fn rotate(dim: &mut Dimension, turns: u8) {
    let turns = turns % 4;
    if turns == 0 {
        return;
    }
    dim.transform_tiles(|t| {
        // The tile's corner blocks map to a new tile; local positions rotate within it.
        let (ntx, nty) = match turns {
            1 => (-t.ty - 1, t.tx),
            2 => (-t.tx - 1, -t.ty - 1),
            _ => (t.ty, -t.tx - 1),
        };
        let mut n = t.clone();
        n.tx = ntx;
        n.ty = nty;
        let src = |lx: i32, ly: i32| -> usize {
            // Inverse rotation of the local coordinate.
            let (sx, sy) = match turns {
                1 => (ly, TILE_MASK - lx),
                2 => (TILE_MASK - lx, TILE_MASK - ly),
                _ => (TILE_MASK - ly, lx),
            };
            local_index(sx, sy)
        };
        for ly in 0..TILE_SIZE {
            for lx in 0..TILE_SIZE {
                let (i, j) = (local_index(lx, ly), src(lx, ly));
                n.height[i] = t.height[j];
                n.terrain[i] = t.terrain[j];
                n.water[i] = t.water[j];
            }
        }
        for (k, (_, d)) in t.layers.iter().enumerate() {
            let out = &mut n.layers[k].1;
            for ly in 0..TILE_SIZE {
                for lx in 0..TILE_SIZE {
                    out.set(local_index(lx, ly), d.get(src(lx, ly)));
                }
            }
        }
        n
    });
}

/// Shift the dimension by whole tiles (WorldPainter's Shift). Can't be undone.
pub fn shift(dim: &mut Dimension, dx_tiles: i32, dy_tiles: i32) {
    if dx_tiles == 0 && dy_tiles == 0 {
        return;
    }
    dim.transform_tiles(|t| {
        let mut n = t.clone();
        n.tx += dx_tiles;
        n.ty += dy_tiles;
        n
    });
}

/// WorldPainter's Change height: new build limits, and terrain and water heights scaled by
/// `scale_pct` percent then shifted by `translate` blocks, clamped to the new limits.
pub fn change_height(dim: &mut Dimension, limits: meadow_blocks::BuildLimits, scale_pct: i32, translate: i32) {
    let f = scale_pct as f32 / 100.0;
    let (lo, hi) = (limits.min_y as f32, (limits.max_y - 1) as f32);
    let tr = |h: f32| (h * f + translate as f32).clamp(lo, hi);
    let old_min = dim.limits.min_y;
    dim.transform_tiles(|t| {
        let mut n = t.clone();
        for h in n.height.iter_mut() {
            *h = tr(*h);
        }
        for w in n.water.iter_mut() {
            // Dry columns keep "no water" (at or below the old floor).
            *w = if (*w as i32) <= old_min { limits.min_y as i16 } else { (*w as f32 * f + translate as f32).round().clamp(lo, hi) as i16 };
        }
        n
    });
    dim.limits = limits;
    dim.default_water_level = (dim.default_water_level as f32 * f + translate as f32).round().clamp(lo, hi) as i32;
}

/// Custom layers that hold no data in any dimension (WorldPainter's Delete unused layers).
pub fn unused_layers(world: &World) -> Vec<LayerId> {
    let mut used: FxHashSet<LayerId> = FxHashSet::default();
    for d in &world.dimensions {
        for t in d.tiles() {
            for (id, data) in &t.layers {
                let default = if *id == LayerId::BIOME { meadow_blocks::BIOME_AUTO } else { 0 };
                let empty = match data {
                    LayerData::Bits(_) => data.is_uniform(0),
                    LayerData::Bytes(_) => data.is_uniform(default),
                };
                if !empty {
                    used.insert(*id);
                }
            }
        }
    }
    world.layers.iter().filter(|l| l.id.is_custom() && !used.contains(&l.id)).map(|l| l.id).collect()
}

/// Remove a layer definition and its data everywhere.
pub fn delete_layer(world: &mut World, id: LayerId) {
    world.layers.retain(|l| l.id != id);
    for d in &mut world.dimensions {
        let coords: Vec<(i32, i32)> = d.tiles().filter(|t| t.has_layer(id)).map(|t| (t.tx, t.ty)).collect();
        for (tx, ty) in coords {
            if let Some(t) = d.tile_mut(tx, ty) {
                t.layers.retain(|(l, _)| *l != id);
            }
        }
    }
}

/// Remove the Nether or End (WorldPainter's Remove Nether… / Remove End…).
pub fn remove_dimension(world: &mut World, kind: DimensionKind) -> bool {
    if kind == DimensionKind::Overworld {
        return false;
    }
    let before = world.dimensions.len();
    world.dimensions.retain(|d| d.kind != kind);
    world.dimensions.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::NewWorld;

    #[test]
    fn rotate_shift_and_change_height() {
        let mut w = World::new(&NewWorld { hills: 0.0, ..Default::default() });
        let d = w.dimension_mut(DimensionKind::Overworld).unwrap();
        d.set_height(5, 2, 100.0);
        d.set_terrain(5, 2, 27);
        rotate(d, 1);
        let (x, y) = rotate_point(5, 2, 1);
        assert_eq!(d.height(x, y), Some(100.0));
        assert_eq!(d.terrain(x, y), Some(27));
        rotate(d, 3);
        assert_eq!(d.height(5, 2), Some(100.0));
        rotate(d, 2);
        let (x, y) = rotate_point(5, 2, 2);
        assert_eq!(d.height(x, y), Some(100.0));
        rotate(d, 2);
        shift(d, 1, -2);
        assert_eq!(d.height(5 + 128, 2 - 256), Some(100.0));
        shift(d, -1, 2);
        // Change height: double and lift by 10 into a taller world.
        let mut limits = d.limits;
        limits.max_y = 640;
        change_height(d, limits, 200, 10);
        assert_eq!(d.height(5, 2), Some(210.0));
        assert_eq!(d.limits.max_y, 640);
    }

    #[test]
    fn unused_layers_and_dimensions() {
        let mut w = World::new(&NewWorld { hills: 0.0, ..Default::default() });
        let mut def = w.layers[0].clone();
        def.id = LayerId(LayerId::FIRST_CUSTOM + 7);
        def.name = "Unused".into();
        w.layers.push(def);
        assert_eq!(unused_layers(&w), vec![LayerId(LayerId::FIRST_CUSTOM + 7)]);
        delete_layer(&mut w, LayerId(LayerId::FIRST_CUSTOM + 7));
        assert!(unused_layers(&w).is_empty());
        assert!(!remove_dimension(&mut w, DimensionKind::Overworld));
    }
}
