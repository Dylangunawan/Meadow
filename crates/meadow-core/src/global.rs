//! WorldPainter's Global Operations (Ctrl+G): whole-dimension fills, resets and height changes,
//! each through the filter.

use serde::{Deserialize, Serialize};

use crate::biome::AutoBiomes;
use crate::dimension::Dimension;
use crate::filter::{PreparedFilter, SELECTION};
use crate::layer::{DataSize, LayerId};
use crate::noise::{hash3, unit};
use crate::terrain::TerrainId;
use crate::tile::{TILE_SHIFT, TILE_SIZE, local_index};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeightOp {
    RaiseTo,
    RaiseBy,
    LowerTo,
    LowerBy,
    SetTo,
}

impl HeightOp {
    pub const ALL: [HeightOp; 5] = [HeightOp::RaiseTo, HeightOp::RaiseBy, HeightOp::LowerTo, HeightOp::LowerBy, HeightOp::SetTo];
    pub fn label(self) -> &'static str {
        match self {
            HeightOp::RaiseTo => "raise terrain height to",
            HeightOp::RaiseBy => "raise terrain height by",
            HeightOp::LowerTo => "lower terrain height to",
            HeightOp::LowerBy => "lower terrain height by",
            HeightOp::SetTo => "set terrain height to",
        }
    }
}

#[derive(Debug, Clone)]
pub enum GlobalOp {
    FillTerrain(TerrainId),
    /// For nibble layers `value` is 1..=15; bit layers ignore it.
    FillLayer { layer: LayerId, data: DataSize, value: u8 },
    RemoveLayer { layer: LayerId, data: DataSize, default: u8 },
    InvertLayer { layer: LayerId, data: DataSize },
    FillBiome(u8),
    ResetBiomes,
    MakeBiomesPermanent(AutoBiomes),
    /// Back to the default water level, no lava.
    ResetWater,
    /// Terrain (and frost) back to the theme.
    ResetTerrain,
    AddToSelection,
    RemoveFromSelection,
    Height { op: HeightOp, value: i32 },
}

impl GlobalOp {
    pub fn describe(&self) -> &'static str {
        match self {
            GlobalOp::FillTerrain(_) => "Fill with terrain",
            GlobalOp::FillLayer { .. } => "Fill with layer",
            GlobalOp::RemoveLayer { .. } => "Remove layer",
            GlobalOp::InvertLayer { .. } => "Invert layer",
            GlobalOp::FillBiome(_) => "Fill with biome",
            GlobalOp::ResetBiomes => "Reset biomes to automatic",
            GlobalOp::MakeBiomesPermanent(_) => "Make automatic biomes permanent",
            GlobalOp::ResetWater => "Reset water and lava",
            GlobalOp::ResetTerrain => "Reset terrain to theme",
            GlobalOp::AddToSelection => "Add to selection",
            GlobalOp::RemoveFromSelection => "Remove from selection",
            GlobalOp::Height { .. } => "Change terrain height",
        }
    }
}

/// Apply a global operation to the whole dimension through `filter`. Returns the number of
/// columns changed. `seed` varies the random draws WorldPainter uses for partial strengths.
pub fn apply(dim: &mut Dimension, op: &GlobalOp, filter: Option<&PreparedFilter>, seed: u64) -> usize {
    let snap = dim.snapshot();
    let theme = dim.theme();
    let (min_y, max_y) = (dim.limits.min_y as f32, (dim.limits.max_y - 1) as f32);
    let default_water = dim.default_water_level as i16;
    let mut changed = 0;
    for (tx, ty) in snap.tile_coords() {
        let (ox, oy) = (tx << TILE_SHIFT, ty << TILE_SHIFT);
        // Strengths from the unmodified dimension.
        let mut strength = vec![1f32; (TILE_SIZE * TILE_SIZE) as usize];
        let mut auto = Vec::new();
        for ly in 0..TILE_SIZE {
            for lx in 0..TILE_SIZE {
                let (x, y) = (ox + lx, oy + ly);
                let i = local_index(lx, ly);
                if let Some(f) = filter {
                    strength[i] = f.modify(&snap, x, y, 1.0);
                }
                if let GlobalOp::MakeBiomesPermanent(a) = op {
                    auto.push(a.at(&snap, x, y));
                }
            }
        }
        let Some(t) = dim.tile_mut(tx, ty) else { continue };
        for ly in 0..TILE_SIZE {
            for lx in 0..TILE_SIZE {
                let i = local_index(lx, ly);
                let s = strength[i];
                if s <= 0.0 {
                    continue;
                }
                let (x, y) = (ox + lx, oy + ly);
                // WorldPainter's rule for on/off changes at partial strength.
                let hit = s > 0.95 || unit(hash3(seed, x, y, 0x61)) < s;
                let did = match op {
                    GlobalOp::FillTerrain(id) => hit && std::mem::replace(&mut t.terrain[i], *id) != *id,
                    GlobalOp::FillLayer { layer, data, value } => match data {
                        DataSize::Bit => hit && set_if(t.layer_mut(*layer, true, 0), i, |v| v == 0, 1),
                        _ => {
                            let v = (s * *value as f32) as u8;
                            v > 0 && set_if(t.layer_mut(*layer, false, 0), i, |cur| cur < v, v)
                        }
                    },
                    GlobalOp::RemoveLayer { layer, data, default } => {
                        if !t.has_layer(*layer) {
                            false
                        } else {
                            match data {
                                DataSize::Bit => hit && set_if(t.layer_mut(*layer, true, 0), i, |v| v != 0, 0),
                                DataSize::Nibble => {
                                    let cur = t.layer_value(*layer, i, 0);
                                    let v = cur.min(15 - (s * 15.0) as u8);
                                    v != cur && set_if(t.layer_mut(*layer, false, 0), i, |_| true, v)
                                }
                                DataSize::Byte => hit && set_if(t.layer_mut(*layer, false, *default), i, |v| v != *default, *default),
                            }
                        }
                    }
                    GlobalOp::InvertLayer { layer, data } => {
                        hit && match data {
                            DataSize::Bit => {
                                let d = t.layer_mut(*layer, true, 0);
                                let v = d.get(i);
                                d.set(i, 1 - v.min(1));
                                true
                            }
                            _ => {
                                let max = data.max();
                                let d = t.layer_mut(*layer, false, 0);
                                let v = d.get(i);
                                d.set(i, max - v.min(max));
                                true
                            }
                        }
                    }
                    GlobalOp::FillBiome(b) => hit && set_if(t.layer_mut(LayerId::BIOME, false, meadow_blocks::BIOME_AUTO), i, |v| v != *b, *b),
                    GlobalOp::ResetBiomes => {
                        hit && t.has_layer(LayerId::BIOME)
                            && set_if(t.layer_mut(LayerId::BIOME, false, meadow_blocks::BIOME_AUTO), i, |v| v != meadow_blocks::BIOME_AUTO, meadow_blocks::BIOME_AUTO)
                    }
                    GlobalOp::MakeBiomesPermanent(_) => {
                        let a = auto[i];
                        hit && set_if(t.layer_mut(LayerId::BIOME, false, meadow_blocks::BIOME_AUTO), i, |v| v == meadow_blocks::BIOME_AUTO, a)
                    }
                    GlobalOp::ResetWater => {
                        if hit {
                            let lava = t.has_layer(LayerId::LAVA) && t.layer_value(LayerId::LAVA, i, 0) != 0;
                            if lava {
                                t.layer_mut(LayerId::LAVA, true, 0).set(i, 0);
                            }
                            std::mem::replace(&mut t.water[i], default_water) != default_water || lava
                        } else {
                            false
                        }
                    }
                    GlobalOp::ResetTerrain => {
                        if hit {
                            let before = t.terrain[i];
                            theme.apply(t, i);
                            before != t.terrain[i]
                        } else {
                            false
                        }
                    }
                    GlobalOp::AddToSelection => hit && set_if(t.layer_mut(SELECTION, true, 0), i, |v| v == 0, 1),
                    GlobalOp::RemoveFromSelection => hit && t.has_layer(SELECTION) && set_if(t.layer_mut(SELECTION, true, 0), i, |v| v != 0, 0),
                    GlobalOp::Height { op, value } => {
                        let cur = t.height[i];
                        let target = *value as f32;
                        let lerp = |to: f32| if s < 1.0 { s * to + (1.0 - s) * cur } else { to };
                        let new = match op {
                            HeightOp::RaiseTo if cur < target => lerp(target),
                            HeightOp::LowerTo if cur > target => lerp(target),
                            HeightOp::SetTo => lerp(target),
                            HeightOp::RaiseBy => cur + s * target,
                            HeightOp::LowerBy => cur - s * target,
                            _ => cur,
                        }
                        .clamp(min_y, max_y);
                        new != cur && {
                            t.height[i] = new;
                            true
                        }
                    }
                };
                if did {
                    changed += 1;
                }
            }
        }
    }
    changed
}

fn set_if(d: &mut crate::tile::LayerData, i: usize, cond: impl Fn(u8) -> bool, v: u8) -> bool {
    if cond(d.get(i)) {
        d.set(i, v);
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::Filter;
    use crate::world::{NewWorld, World};

    #[test]
    fn global_operations() {
        let mut w = World::new(&NewWorld { hills: 0.0, ..Default::default() });
        let kind = crate::DimensionKind::Overworld;
        let auto = AutoBiomes::new(&w);
        let d = w.dimension_mut(kind).unwrap();
        let ground = d.int_height(0, 0).unwrap();
        for x in 0..10 {
            d.set_height(x, 0, (ground + 20) as f32);
        }
        // Only on high ground: fill terrain there, nowhere else.
        let f = Filter { above: Some(ground + 10), ..Default::default() };
        let pf = f.prepare(&w);
        let d = w.dimension_mut(kind).unwrap();
        let n = apply(d, &GlobalOp::FillTerrain(27), Some(&pf), 1);
        assert_eq!(n, 10);
        assert_eq!(d.terrain(5, 0), Some(27));
        assert_ne!(d.terrain(5, 5), Some(27));
        // Heights: raise to, lower by.
        apply(d, &GlobalOp::Height { op: HeightOp::RaiseTo, value: ground + 5 }, None, 1);
        assert_eq!(d.int_height(5, 5), Some(ground + 5));
        assert_eq!(d.int_height(5, 0), Some(ground + 20));
        apply(d, &GlobalOp::Height { op: HeightOp::LowerBy, value: 2 }, None, 1);
        assert_eq!(d.int_height(5, 5), Some(ground + 3));
        // Layers: fill, invert, remove.
        let lid = LayerId::DECIDUOUS;
        apply(d, &GlobalOp::FillLayer { layer: lid, data: DataSize::Nibble, value: 10 }, None, 1);
        assert_eq!(d.layer_value(lid, 0, 3, 3), 10);
        apply(d, &GlobalOp::InvertLayer { layer: lid, data: DataSize::Nibble }, None, 1);
        assert_eq!(d.layer_value(lid, 0, 3, 3), 5);
        apply(d, &GlobalOp::RemoveLayer { layer: lid, data: DataSize::Nibble, default: 0 }, None, 1);
        assert_eq!(d.layer_value(lid, 0, 3, 3), 0);
        // Biomes: permanent auto biomes, then reset.
        apply(d, &GlobalOp::MakeBiomesPermanent(auto), None, 1);
        assert_ne!(d.layer_value(LayerId::BIOME, meadow_blocks::BIOME_AUTO, 3, 3), meadow_blocks::BIOME_AUTO);
        apply(d, &GlobalOp::ResetBiomes, None, 1);
        assert_eq!(d.layer_value(LayerId::BIOME, meadow_blocks::BIOME_AUTO, 3, 3), meadow_blocks::BIOME_AUTO);
        // Selection.
        apply(d, &GlobalOp::AddToSelection, Some(&pf), 1);
        assert!(crate::filter::in_selection(d, 5, 0) && !crate::filter::in_selection(d, 5, 5));
    }
}
