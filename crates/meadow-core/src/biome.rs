//! Automatic biomes: the biome a column gets when none is painted. Shared by the exporter, the
//! map, the filter and Global Operations ("make automatic biomes permanent").

use crate::dimension::{Dimension, DimensionKind};
use crate::layer::{LayerId, LayerKind, TreeKind};
use crate::world::World;

/// The world's tree layers, in the order they decide the biome.
pub fn tree_layers(world: &World) -> Vec<(LayerId, TreeKind)> {
    world
        .layers
        .iter()
        .filter_map(|l| match &l.kind {
            LayerKind::Trees(k) => Some((l.id, *k)),
            _ => None,
        })
        .collect()
}

/// The automatic biome for a column: oceans and rivers by water depth, forests by tree layer,
/// snowy variants under frost, otherwise the terrain's own biome.
#[allow(clippy::too_many_arguments)]
pub fn auto_biome_with(
    kind: DimensionKind,
    default_biome: u8,
    terrain_biome: u8,
    top: i32,
    water: i32,
    frost: bool,
    tree_layers: &[(LayerId, TreeKind)],
    lv: &dyn Fn(LayerId, u8) -> u8,
) -> u8 {
    match kind {
        DimensionKind::Nether | DimensionKind::End => return default_biome,
        DimensionKind::Overworld => {}
    }
    if water > top {
        let deep = water - top > 20;
        return match (deep, frost) {
            (true, true) => 50,
            (true, false) => 24,
            (false, true) => 10,
            (false, false) => {
                if lv(LayerId::SWAMP, 0) > 0 {
                    6
                } else if lv(LayerId::MANGROVE, 0) > 0 {
                    247
                } else {
                    0
                }
            }
        };
    }
    for (id, kind) in tree_layers {
        if lv(*id, 0) > 0 {
            return match kind {
                TreeKind::Deciduous => 4,
                TreeKind::Pine if frost => 30,
                TreeKind::Pine => 5,
                TreeKind::Jungle => 21,
                TreeKind::Swamp => 6,
                TreeKind::Mangrove => 247,
                TreeKind::Cherry => 246,
                TreeKind::PaleOak => 245,
            };
        }
    }
    if frost && matches!(terrain_biome, 1 | 4 | 129) {
        return 12;
    }
    terrain_biome
}

/// The automatic biome at a column (ignoring any painted biome).
pub fn auto_biome_at(world: &World, trees: &[(LayerId, TreeKind)], dim: &Dimension, x: i32, y: i32) -> u8 {
    let Some(t) = dim.terrain(x, y) else { return dim.default_biome };
    let top = dim.int_height(x, y).unwrap_or(0);
    let water = dim.water(x, y).unwrap_or(i32::MIN);
    let lv = |l: LayerId, d: u8| dim.layer_value(l, d, x, y);
    let frost = lv(LayerId::FROST, 0) != 0;
    auto_biome_with(dim.kind, dim.default_biome, world.terrain(t).auto_biome, top, water, frost, trees, &lv)
}

/// What computing automatic biomes needs from the world, gathered once.
#[derive(Debug, Clone, Default)]
pub struct AutoBiomes {
    terrain_biomes: Vec<u8>,
    trees: Vec<(LayerId, TreeKind)>,
}

impl AutoBiomes {
    pub fn new(world: &World) -> AutoBiomes {
        AutoBiomes { terrain_biomes: world.terrains.iter().map(|t| t.auto_biome).collect(), trees: tree_layers(world) }
    }

    /// The automatic biome at a column (ignoring any painted biome).
    pub fn at(&self, d: &Dimension, x: i32, y: i32) -> u8 {
        let Some(t) = d.terrain(x, y) else { return d.default_biome };
        let lv = |l: LayerId, def: u8| d.layer_value(l, def, x, y);
        auto_biome_with(
            d.kind,
            d.default_biome,
            self.terrain_biomes.get(t as usize).copied().unwrap_or(1),
            d.int_height(x, y).unwrap_or(0),
            d.water(x, y).unwrap_or(i32::MIN),
            lv(LayerId::FROST, 0) != 0,
            &self.trees,
            &lv,
        )
    }
}
