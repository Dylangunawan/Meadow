//! The filter editor: WorldPainter's brush "Options" (inside/outside selection, at or above /
//! at or below with feather, only on / except on, slope). Used under the brush and in Global
//! Operations.

use eframe::egui::{self, RichText};
use meadow_core::World;
use meadow_core::filter::{Compare, Filter, FilterItem, SelectionFilter};
use meadow_core::layer::{DataSize, LayerKind};

/// Something the caller must do after the editor ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterAction {
    None,
    /// "Select on Map": let the user click a column to add to only on (or `except` on).
    PickOnMap { except: bool },
}

/// Edit `f`. `limits` are the dimension's build limits (min y, max y exclusive).
pub fn filter_ui(ui: &mut egui::Ui, f: &mut Filter, world: &World, limits: (i32, i32), salt: &str) -> FilterAction {
    let mut action = FilterAction::None;
    let (lo, hi) = (limits.0, limits.1 - 1);
    ui.push_id(salt, |ui| {
        ui.horizontal(|ui| {
            let mut inside = f.selection == SelectionFilter::Inside;
            let mut outside = f.selection == SelectionFilter::Outside;
            if ui.checkbox(&mut inside, "inside selection").changed() {
                f.selection = if inside { SelectionFilter::Inside } else { SelectionFilter::Everywhere };
            }
            if ui.checkbox(&mut outside, "outside selection").changed() {
                f.selection = if outside { SelectionFilter::Outside } else { SelectionFilter::Everywhere };
            }
        });
        egui::Grid::new("filter_grid").num_columns(2).spacing([6.0, 3.0]).show(ui, |ui| {
            height_row(ui, "at or above", &mut f.above, 62, lo, hi);
            ui.end_row();
            height_row(ui, "at or below", &mut f.below, 100, lo, hi);
            ui.end_row();
            ui.label("");
            ui.add_enabled(f.above.is_some() || f.below.is_some(), egui::Checkbox::new(&mut f.feather, "feather"))
                .on_hover_text("Fade out over four blocks instead of stopping dead at the height");
            ui.end_row();
            for except in [false, true] {
                let list = if except { &mut f.except_on } else { &mut f.only_on };
                let mut on = !list.is_empty();
                let label = if except { "except on" } else { "only on" };
                let resp = ui.checkbox(&mut on, label);
                if resp.changed() && !on {
                    list.clear();
                }
                ui.horizontal(|ui| {
                    let text = if list.is_empty() {
                        "…".to_string()
                    } else if list.len() == 1 {
                        list[0].describe(world)
                    } else {
                        format!("{} (any of {})", list.iter().map(|i| i.describe(world)).collect::<Vec<_>>().join(", "), list.len())
                    };
                    ui.menu_button(RichText::new(truncate(&text, 34)), |ui| {
                        let mut chosen = None;
                        let mut pick = false;
                        item_menu(ui, world, &mut chosen, &mut pick);
                        if !list.is_empty() {
                            ui.separator();
                            ui.menu_button("Add Another", |ui| {
                                let mut extra = None;
                                item_menu(ui, world, &mut extra, &mut pick);
                                if let Some(it) = extra {
                                    if !list.contains(&it) {
                                        list.push(it);
                                    }
                                    ui.close();
                                }
                            });
                        }
                        if let Some(it) = chosen {
                            *list = vec![it];
                            ui.close();
                        }
                        if pick {
                            action = FilterAction::PickOnMap { except };
                            ui.close();
                        }
                    })
                    .response
                    .on_hover_text(text);
                });
                ui.end_row();
            }
            let mut slope_on = f.slope.is_some();
            if ui.checkbox(&mut slope_on, "slope").changed() {
                f.slope = slope_on.then_some((30.0, true));
            }
            ui.horizontal(|ui| {
                ui.add_enabled_ui(slope_on, |ui| {
                    let (mut deg, mut above) = f.slope.unwrap_or((30.0, true));
                    egui::ComboBox::from_id_salt("slope_dir").width(64.0).selected_text(if above { "above" } else { "below" }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut above, true, "above");
                        ui.selectable_value(&mut above, false, "below");
                    });
                    ui.add(egui::DragValue::new(&mut deg).range(0.0..=90.0).speed(0.5).suffix("°"));
                    ui.label("degrees");
                    if slope_on {
                        f.slope = Some((deg, above));
                    }
                });
            });
            ui.end_row();
        });
    });
    action
}

fn height_row(ui: &mut egui::Ui, label: &str, v: &mut Option<i32>, default: i32, lo: i32, hi: i32) {
    let mut on = v.is_some();
    if ui.checkbox(&mut on, label).changed() {
        *v = on.then_some(default.clamp(lo, hi));
    }
    let mut n = v.unwrap_or(default);
    if ui.add_enabled(on, egui::DragValue::new(&mut n).range(lo..=hi)).changed() && on {
        *v = Some(n);
    }
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}

/// The "only on"/"except on" menu: Water, Lava, Land, Select on Map, Terrain, Layer, Biome,
/// Auto Biomes, Annotations, and Meadow's custom masks.
pub fn item_menu(ui: &mut egui::Ui, world: &World, chosen: &mut Option<FilterItem>, pick: &mut bool) {
    if ui.button("Water").clicked() {
        *chosen = Some(FilterItem::Water);
    }
    if ui.button("Lava").clicked() {
        *chosen = Some(FilterItem::Lava);
    }
    if ui.button("Land").clicked() {
        *chosen = Some(FilterItem::Land);
    }
    if ui.button("Select on Map").on_hover_text("Click the map to pick a terrain, layer, biome or annotation").clicked() {
        *pick = true;
    }
    ui.separator();
    ui.menu_button("Terrain", |ui| {
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for (i, t) in world.terrains.iter().enumerate() {
                if t.name.is_empty() {
                    continue;
                }
                if ui.button(&t.name).clicked() {
                    *chosen = Some(FilterItem::Terrain(i as u8));
                }
            }
        });
    });
    ui.menu_button("Layer", |ui| {
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for l in &world.layers {
                if matches!(l.kind, LayerKind::Biome | LayerKind::Annotations) {
                    continue;
                }
                if l.data == DataSize::Bit {
                    if ui.button(&l.name).clicked() {
                        *chosen = Some(FilterItem::Layer(l.id));
                    }
                } else {
                    ui.menu_button(&l.name, |ui| {
                        if ui.button("Any amount").clicked() {
                            *chosen = Some(FilterItem::Layer(l.id));
                        }
                        let id = ui.scope_id().with(("layer_value", l.id.0));
                        let mut v: u8 = ui.data(|d| d.get_temp(id)).unwrap_or(8);
                        ui.horizontal(|ui| {
                            ui.label("value");
                            ui.add(egui::DragValue::new(&mut v).range(1..=l.data.max()));
                        });
                        ui.data_mut(|d| d.insert_temp(id, v));
                        for (c, name) in [(Compare::Equal, "equal to"), (Compare::AtLeast, "at least"), (Compare::AtMost, "at most")] {
                            if ui.button(format!("{name} {v}")).clicked() {
                                *chosen = Some(FilterItem::LayerValue { layer: l.id, value: v, compare: c });
                            }
                        }
                    });
                }
            }
        });
    });
    let biomes = &meadow_blocks::biomes().list;
    ui.menu_button("Biome", |ui| {
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for b in biomes {
                if ui.button(&b.name).clicked() {
                    *chosen = Some(FilterItem::Biome(b.numeric));
                }
            }
        });
    });
    ui.menu_button("Auto Biomes", |ui| {
        if ui.button("All Auto Biomes").clicked() {
            *chosen = Some(FilterItem::AllAutoBiomes);
        }
        let mut used: Vec<u8> = world.terrains.iter().filter(|t| !t.name.is_empty()).map(|t| t.auto_biome).collect();
        used.sort_unstable();
        used.dedup();
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for b in used {
                let name = meadow_blocks::biomes().by_numeric(b).map(|b| b.name.clone()).unwrap_or_else(|| format!("biome {b}"));
                if ui.button(name).clicked() {
                    *chosen = Some(FilterItem::AutoBiome(b));
                }
            }
        });
    });
    ui.menu_button("Annotations", |ui| {
        if ui.button("All Annotations").clicked() {
            *chosen = Some(FilterItem::AllAnnotations);
        }
        for v in 1..=15u8 {
            if ui.button(format!("{} Annotations", meadow_core::layer::annotation_color_name(v))).clicked() {
                *chosen = Some(FilterItem::Annotation(v));
            }
        }
    });
    if !world.masks.is_empty() {
        ui.menu_button("Custom mask", |ui| {
            for (i, m) in world.masks.iter().enumerate() {
                if ui.button(&m.name).clicked() {
                    *chosen = Some(FilterItem::Mask(i));
                }
            }
        });
    }
}
