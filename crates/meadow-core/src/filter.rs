//! WorldPainter's brush filter (the "Options" under the brush, also used by Global Operations):
//! inside/outside the selection, at or above / at or below a height (with feathering), only on /
//! except on terrains, layers, biomes, fluids or annotations, and above/below a slope. Meadow adds
//! "only on a custom mask".
//!
//! Semantics follow WorldPainter's `DefaultFilter.modifyStrength`.

use serde::{Deserialize, Serialize};

use crate::dimension::Dimension;
use crate::layer::LayerId;
use crate::mask::CustomMask;
use crate::terrain::TerrainId;
use crate::biome::AutoBiomes;
use crate::world::World;

/// Selection data lives in tiles under this id. It has no layer definition, so it is never
/// exported or listed with the other layers.
pub const SELECTION: LayerId = LayerId(99);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SelectionFilter {
    #[default]
    Everywhere,
    Inside,
    Outside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Compare {
    Equal,
    AtLeast,
    AtMost,
}

/// Something "only on" / "except on" can test for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FilterItem {
    Water,
    Lava,
    Land,
    Terrain(TerrainId),
    /// Any non-zero value of a layer.
    Layer(LayerId),
    /// A nibble/byte layer compared with a value.
    LayerValue { layer: LayerId, value: u8, compare: Compare },
    Biome(u8),
    /// The automatic biome (only where no biome is painted).
    AutoBiome(u8),
    AllAutoBiomes,
    AllAnnotations,
    Annotation(u8),
    /// Meadow extra: a custom mask (index into the world's masks), strength above one half.
    Mask(usize),
}

impl FilterItem {
    pub fn describe(&self, world: &World) -> String {
        let layer_name = |l: LayerId| world.layer(l).map(|d| d.name.clone()).unwrap_or_else(|| format!("layer {}", l.0));
        let biome_name = |b: u8| meadow_blocks::biomes().by_numeric(b).map(|b| b.name.clone()).unwrap_or_else(|| format!("biome {b}"));
        match self {
            FilterItem::Water => "Water".into(),
            FilterItem::Lava => "Lava".into(),
            FilterItem::Land => "Land".into(),
            FilterItem::Terrain(t) => world.terrain(*t).name.clone(),
            FilterItem::Layer(l) => layer_name(*l),
            FilterItem::LayerValue { layer, value, compare } => {
                let op = match compare {
                    Compare::Equal => "=",
                    Compare::AtLeast => "≥",
                    Compare::AtMost => "≤",
                };
                format!("{} {op} {value}", layer_name(*layer))
            }
            FilterItem::Biome(b) => biome_name(*b),
            FilterItem::AutoBiome(b) => format!("Auto {}", biome_name(*b)),
            FilterItem::AllAutoBiomes => "All auto biomes".into(),
            FilterItem::AllAnnotations => "All annotations".into(),
            FilterItem::Annotation(c) => format!("{} annotations", crate::layer::annotation_color_name(*c)),
            FilterItem::Mask(i) => format!("Mask: {}", world.masks.get(*i).map(|m| m.name.as_str()).unwrap_or("?")),
        }
    }
}

/// The filter's settings, as edited in the UI and saved with the app settings.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub selection: SelectionFilter,
    /// "at or above"
    pub above: Option<i32>,
    /// "at or below"
    pub below: Option<i32>,
    /// Fade out over 4 blocks instead of a hard cut at the height limits.
    pub feather: bool,
    /// Any of these (empty = off).
    pub only_on: Vec<FilterItem>,
    /// None of these.
    pub except_on: Vec<FilterItem>,
    /// Slope in degrees and whether the terrain must be steeper (true) or flatter.
    pub slope: Option<(f32, bool)>,
}

impl Filter {
    pub fn is_active(&self) -> bool {
        self.selection != SelectionFilter::Everywhere
            || self.above.is_some()
            || self.below.is_some()
            || !self.only_on.is_empty()
            || !self.except_on.is_empty()
            || self.slope.is_some()
    }

    /// Resolve against a world (auto biomes, masks) for fast evaluation.
    pub fn prepare(&self, world: &World) -> PreparedFilter {
        let prep = |items: &[FilterItem]| -> Vec<Test> {
            items
                .iter()
                .map(|it| match it {
                    FilterItem::Water => Test::Water,
                    FilterItem::Lava => Test::Lava,
                    FilterItem::Land => Test::Land,
                    FilterItem::Terrain(t) => Test::Terrain(*t),
                    FilterItem::Layer(l) => Test::Layer(*l),
                    FilterItem::LayerValue { layer, value, compare } => Test::LayerValue { layer: *layer, value: *value, compare: *compare },
                    FilterItem::Biome(b) => Test::Biome(*b),
                    FilterItem::AutoBiome(b) => Test::AutoBiome(*b),
                    FilterItem::AllAutoBiomes => Test::AllAutoBiomes,
                    FilterItem::AllAnnotations => Test::Annotation(None),
                    FilterItem::Annotation(c) => Test::Annotation(Some(*c)),
                    FilterItem::Mask(i) => Test::Mask(world.masks.get(*i).cloned()),
                })
                .collect()
        };
        PreparedFilter {
            auto: AutoBiomes::new(world),
            selection: self.selection,
            above: self.above,
            below: self.below,
            feather: self.feather,
            only_on: prep(&self.only_on),
            except_on: prep(&self.except_on),
            slope: self.slope.map(|(deg, above)| (deg.clamp(0.0, 90.0).to_radians().tan(), above)),
        }
    }
}

#[derive(Debug, Clone)]
enum Test {
    Water,
    Lava,
    Land,
    Terrain(TerrainId),
    Layer(LayerId),
    LayerValue { layer: LayerId, value: u8, compare: Compare },
    Biome(u8),
    AutoBiome(u8),
    AllAutoBiomes,
    Annotation(Option<u8>),
    Mask(Option<CustomMask>),
}

impl Test {
    fn matches(&self, auto: &AutoBiomes, d: &Dimension, x: i32, y: i32) -> bool {
        let fluid = || match (d.water(x, y), d.int_height(x, y)) {
            (Some(w), Some(h)) => w > h,
            _ => false,
        };
        let lava = || d.layer_value(LayerId::LAVA, 0, x, y) != 0;
        let biome = || d.layer_value(LayerId::BIOME, meadow_blocks::BIOME_AUTO, x, y);
        match self {
            Test::Water => fluid() && !lava(),
            Test::Lava => fluid() && lava(),
            Test::Land => !fluid(),
            Test::Terrain(t) => d.terrain(x, y) == Some(*t),
            Test::Layer(layer) => d.layer_value(*layer, 0, x, y) != 0,
            Test::LayerValue { layer, value, compare } => {
                let v = d.layer_value(*layer, 0, x, y);
                match compare {
                    Compare::Equal => v == *value,
                    Compare::AtLeast => v >= *value,
                    Compare::AtMost => v <= *value,
                }
            }
            Test::Biome(b) => biome() == *b,
            Test::AutoBiome(b) => biome() == meadow_blocks::BIOME_AUTO && auto.at(d, x, y) == *b,
            Test::AllAutoBiomes => biome() == meadow_blocks::BIOME_AUTO,
            Test::Annotation(c) => {
                let v = d.layer_value(LayerId::ANNOTATIONS, 0, x, y);
                match c {
                    None => v != 0,
                    Some(c) => v == *c,
                }
            }
            Test::Mask(m) => m.as_ref().is_some_and(|m| m.eval(d, x, y) > 0.5),
        }
    }
}

/// A filter resolved against a world, ready to evaluate per column.
#[derive(Debug, Clone)]
pub struct PreparedFilter {
    auto: AutoBiomes,
    selection: SelectionFilter,
    above: Option<i32>,
    below: Option<i32>,
    feather: bool,
    only_on: Vec<Test>,
    except_on: Vec<Test>,
    /// tan(angle) and whether steeper passes.
    slope: Option<(f32, bool)>,
}

pub fn in_selection(d: &Dimension, x: i32, y: i32) -> bool {
    d.layer_value(SELECTION, 0, x, y) != 0
}

/// Gradient (rise over run) like WorldPainter's `Dimension.getSlope`: the larger of the
/// east-west and north-south central differences.
pub fn gradient(d: &Dimension, x: i32, y: i32) -> f32 {
    let h = |x, y| d.height(x, y);
    let (Some(c), e, w, n, s) = (h(x, y), h(x + 1, y), h(x - 1, y), h(x, y - 1), h(x, y + 1)) else { return 0.0 };
    let ew = (e.unwrap_or(c) - w.unwrap_or(c)).abs() / 2.0;
    let ns = (s.unwrap_or(c) - n.unwrap_or(c)).abs() / 2.0;
    ew.max(ns)
}

impl PreparedFilter {
    /// A filter that only lets a custom mask through (Meadow's mask filters and scripts).
    pub fn from_mask(mask: CustomMask) -> PreparedFilter {
        PreparedFilter {
            auto: AutoBiomes::default(),
            selection: SelectionFilter::Everywhere,
            above: None,
            below: None,
            feather: false,
            only_on: vec![Test::Mask(Some(mask))],
            except_on: Vec::new(),
            slope: None,
        }
    }

    /// The filter's height range, for tools (Height) that clamp to it.
    pub fn height_range(&self) -> (Option<i32>, Option<i32>) {
        (self.above, self.below)
    }

    /// WorldPainter's `modifyStrength`: the strength after filtering.
    pub fn modify(&self, d: &Dimension, x: i32, y: i32, strength: f32) -> f32 {
        if strength <= 0.0 {
            return 0.0;
        }
        match self.selection {
            SelectionFilter::Everywhere => {}
            SelectionFilter::Inside if !in_selection(d, x, y) => return 0.0,
            SelectionFilter::Outside if in_selection(d, x, y) => return 0.0,
            _ => {}
        }
        if self.except_on.iter().any(|t| t.matches(&self.auto, d, x, y)) {
            return 0.0;
        }
        if !self.only_on.is_empty() && !self.only_on.iter().any(|t| t.matches(&self.auto, d, x, y)) {
            return 0.0;
        }
        if self.above.is_some() || self.below.is_some() {
            let level = d.int_height(x, y).unwrap_or(i32::MIN);
            let fade = |dist: i32| if self.feather { ((1.0 - dist as f32 / 4.0) * strength).max(0.0) } else { 0.0 };
            match (self.above, self.below) {
                (Some(a), None) if level < a => return fade(a - level),
                (None, Some(b)) if level > b => return fade(level - b),
                (Some(a), Some(b)) if b >= a && (level < a || level > b) => {
                    // Between: fade on whichever side we're out.
                    return if self.feather { ((1.0 - (a - level) as f32 / 4.0).min(1.0 - (level - b) as f32 / 4.0) * strength).max(0.0) } else { 0.0 };
                }
                (Some(a), Some(b)) if b < a && level > b && level < a => {
                    // Outside the gap between below and above.
                    return if self.feather { ((1.0 - (level - b) as f32 / 4.0).max(1.0 - (a - level) as f32 / 4.0) * strength).max(0.0) } else { 0.0 };
                }
                _ => {}
            }
        }
        if let Some((tan, steeper)) = self.slope {
            let g = gradient(d, x, y);
            if if steeper { g < tan } else { g > tan } {
                return 0.0;
            }
        }
        strength
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{NewWorld, World};

    fn world() -> World {
        let mut w = World::new(&NewWorld { hills: 0.0, ..Default::default() });
        let d = w.dimension_mut(crate::DimensionKind::Overworld).unwrap();
        // A ramp: height = 60 + x for x in 0..20.
        for x in 0..20 {
            for y in 0..4 {
                d.set_height(x, y, 60.0 + x as f32);
            }
        }
        w
    }

    #[test]
    fn height_range_and_feather() {
        let w = world();
        let d = w.dimension(crate::DimensionKind::Overworld).unwrap();
        let f = Filter { above: Some(70), ..Default::default() }.prepare(&w);
        assert_eq!(f.modify(d, 9, 1, 1.0), 0.0); // 69 < 70
        assert_eq!(f.modify(d, 10, 1, 1.0), 1.0);
        let f = Filter { above: Some(70), feather: true, ..Default::default() }.prepare(&w);
        assert!((f.modify(d, 9, 1, 1.0) - 0.75).abs() < 1e-6);
        assert_eq!(f.modify(d, 5, 1, 1.0), 0.0);
        // Between 65 and 70.
        let f = Filter { above: Some(65), below: Some(70), ..Default::default() }.prepare(&w);
        assert_eq!(f.modify(d, 4, 1, 1.0), 0.0);
        assert_eq!(f.modify(d, 7, 1, 1.0), 1.0);
        assert_eq!(f.modify(d, 11, 1, 1.0), 0.0);
        // Outside 65..70 (above > below).
        let f = Filter { above: Some(70), below: Some(65), ..Default::default() }.prepare(&w);
        assert_eq!(f.modify(d, 4, 1, 1.0), 1.0);
        assert_eq!(f.modify(d, 7, 1, 1.0), 0.0);
        assert_eq!(f.modify(d, 11, 1, 1.0), 1.0);
    }

    #[test]
    fn slope_selection_and_items() {
        let mut w = world();
        // The ramp rises one block per block: 45 degrees.
        let f = Filter { slope: Some((30.0, true)), ..Default::default() }.prepare(&w);
        let d = w.dimension(crate::DimensionKind::Overworld).unwrap();
        assert_eq!(f.modify(d, 10, 1, 1.0), 1.0);
        assert_eq!(f.modify(d, 10, 50, 1.0), 0.0); // flat elsewhere
        let f = Filter { slope: Some((30.0, false)), ..Default::default() }.prepare(&w);
        assert_eq!(f.modify(d, 10, 1, 1.0), 0.0);
        // Selection.
        let d = w.dimension_mut(crate::DimensionKind::Overworld).unwrap();
        d.set_layer_value(SELECTION, true, 0, 3, 3, 1);
        let inside = Filter { selection: SelectionFilter::Inside, ..Default::default() }.prepare(&w);
        let outside = Filter { selection: SelectionFilter::Outside, ..Default::default() }.prepare(&w);
        let d = w.dimension(crate::DimensionKind::Overworld).unwrap();
        assert_eq!(inside.modify(d, 3, 3, 1.0), 1.0);
        assert_eq!(inside.modify(d, 4, 3, 1.0), 0.0);
        assert_eq!(outside.modify(d, 3, 3, 1.0), 0.0);
        // Only on land, except on a terrain; any of several.
        let t = d.terrain(3, 3).unwrap();
        let land = Filter { only_on: vec![FilterItem::Water, FilterItem::Land], ..Default::default() }.prepare(&w);
        assert_eq!(land.modify(d, 3, 3, 0.5), 0.5);
        let not_t = Filter { except_on: vec![FilterItem::Terrain(t)], ..Default::default() }.prepare(&w);
        assert_eq!(not_t.modify(d, 3, 3, 1.0), 0.0);
        let water = Filter { only_on: vec![FilterItem::Water], ..Default::default() }.prepare(&w);
        assert_eq!(water.modify(d, 3, 3, 1.0), 0.0);
        // Auto biome: nothing painted, so the terrain's automatic biome counts.
        let auto = w.terrain(t).auto_biome;
        let f = Filter { only_on: vec![FilterItem::AutoBiome(auto)], ..Default::default() }.prepare(&w);
        assert_eq!(f.modify(d, 3, 3, 1.0), 1.0);
    }
}
