//! WorldPainter's whole-dimension dialogs: Change height, Rotate, Shift, Delete unused layers,
//! remove Nether/End, and the image / height map exports.

use eframe::egui::{self, RichText};
use meadow_blocks::BuildLimits;
use meadow_core::DimensionKind;
use meadow_core::layer::LayerId;

use crate::app::MeadowApp;

#[derive(Default)]
pub struct WorldOps {
    pub change_height: bool,
    ch_limits: Option<BuildLimits>,
    ch_scale_on: bool,
    ch_scale: i32,
    ch_shift_on: bool,
    ch_shift: i32,
    pub rotate: bool,
    rotate_turns: u8,
    pub shift: bool,
    shift_x: i32,
    shift_y: i32,
    pub delete_layers: bool,
    delete_sel: Vec<(LayerId, bool)>,
    pub remove_dim: Option<DimensionKind>,
    pub export_image: bool,
    pub export_heightmap: bool,
    /// 0: full range stretched to 16 bits, 1: 1:1, 2: 1:256.
    hm_mode: u8,
}

const UNDO_NOTE: &str = "This operation cannot be undone!";

impl MeadowApp {
    pub fn dlg_world_ops(&mut self, ctx: &egui::Context) {
        self.dlg_change_height(ctx);
        self.dlg_rotate(ctx);
        self.dlg_shift(ctx);
        self.dlg_delete_layers(ctx);
        self.dlg_remove_dim(ctx);
        self.dlg_export_image(ctx);
    }

    fn dlg_change_height(&mut self, ctx: &egui::Context) {
        if !self.dialogs.world_ops.change_height {
            return;
        }
        let cur = self.dim().limits;
        let (lo, hi) = {
            let d = self.dim();
            d.tiles().fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(t.min_height()), b.max(t.max_height())))
        };
        let mut open = true;
        let mut ok = false;
        egui::Window::new("Change Height").open(&mut open).collapsible(false).show(ctx, |ui| {
            let o = &mut self.dialogs.world_ops;
            if o.ch_limits.is_none() {
                o.ch_limits = Some(cur);
                o.ch_scale = 100;
            }
            let limits = o.ch_limits.as_mut().unwrap();
            egui::Grid::new("ch").num_columns(2).show(ui, |ui| {
                ui.label("Current build limits:");
                ui.label(format!("{} – {}", cur.min_y, cur.max_y - 1));
                ui.end_row();
                ui.label("New build limits:");
                crate::dialogs::limits_picker(ui, "ch_limits", limits);
                ui.end_row();
                ui.label("Terrain and water levels:");
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut o.ch_scale_on, "Scale");
                        ui.add_enabled(o.ch_scale_on, egui::DragValue::new(&mut o.ch_scale).range(1..=1000).suffix(" %"));
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut o.ch_shift_on, "Shift");
                        ui.add_enabled(o.ch_shift_on, egui::DragValue::new(&mut o.ch_shift).range(-4096..=4096).suffix(" blocks"));
                    });
                    ui.label(RichText::new("(If both are enabled scale will be applied first, then shift.)").small().weak());
                });
                ui.end_row();
                let (s, t) = (if o.ch_scale_on { o.ch_scale } else { 100 }, if o.ch_shift_on { o.ch_shift } else { 0 });
                let tr = |h: f32| (h * s as f32 / 100.0 + t as f32).round() as i32;
                if lo <= hi {
                    ui.label("Current height range in use:");
                    ui.label(format!("{} – {}", lo.round() as i32, hi.round() as i32));
                    ui.end_row();
                    ui.label("New height range in use:");
                    let (nl, nh) = (tr(lo), tr(hi));
                    let cut = nl < limits.min_y || nh > limits.max_y - 1;
                    ui.label(RichText::new(format!("{nl} – {nh}{}", if cut { "  (top and/or bottom cut off!)" } else { "" })).strong());
                    ui.end_row();
                }
            });
            ui.label(RichText::new(UNDO_NOTE).italics());
            ok = ui.button("OK").clicked();
        });
        if ok {
            let o = &mut self.dialogs.world_ops;
            let limits = o.ch_limits.take().unwrap_or(cur);
            let (s, t) = (if o.ch_scale_on { o.ch_scale } else { 100 }, if o.ch_shift_on { o.ch_shift } else { 0 });
            let d = self.dim_mut();
            meadow_core::transform::change_height(d, limits, s, t);
            self.after_world_transform("Changed the height");
            open = false;
        }
        if !open {
            self.dialogs.world_ops.change_height = false;
            self.dialogs.world_ops.ch_limits = None;
        }
    }

    fn dlg_rotate(&mut self, ctx: &egui::Context) {
        if !self.dialogs.world_ops.rotate {
            return;
        }
        let mut open = true;
        let mut ok = false;
        egui::Window::new("Rotate").open(&mut open).collapsible(false).show(ctx, |ui| {
            let o = &mut self.dialogs.world_ops;
            if o.rotate_turns == 0 {
                o.rotate_turns = 1;
            }
            ui.label("Choose a rotation angle and press the Rotate button to rotate the dimension:");
            ui.radio_value(&mut o.rotate_turns, 1, "90 degrees clockwise");
            ui.radio_value(&mut o.rotate_turns, 2, "180 degrees");
            ui.radio_value(&mut o.rotate_turns, 3, "90 degrees anticlockwise");
            ui.label(RichText::new(UNDO_NOTE).italics());
            ok = ui.button("Rotate").clicked();
        });
        if ok {
            let turns = self.dialogs.world_ops.rotate_turns;
            meadow_core::transform::rotate(self.dim_mut(), turns);
            if self.dim == DimensionKind::Overworld {
                self.world.spawn = meadow_core::transform::rotate_point(self.world.spawn.0, self.world.spawn.1, turns);
            }
            self.after_world_transform("Rotated");
            open = false;
        }
        if !open {
            self.dialogs.world_ops.rotate = false;
        }
    }

    fn dlg_shift(&mut self, ctx: &egui::Context) {
        if !self.dialogs.world_ops.shift {
            return;
        }
        let mut open = true;
        let mut ok = false;
        egui::Window::new("Shift").open(&mut open).collapsible(false).show(ctx, |ui| {
            let o = &mut self.dialogs.world_ops;
            ui.label("Choose a shift amount and press the Shift button to shift the dimension horizontally (by whole tiles of 128 blocks):");
            egui::Grid::new("shift").num_columns(3).show(ui, |ui| {
                ui.label("X axis:");
                ui.add(egui::DragValue::new(&mut o.shift_x).range(-1000..=1000).suffix(" tiles"));
                ui.label(RichText::new("(negative values shift west; positive values shift east)").small().weak());
                ui.end_row();
                ui.label("Z axis:");
                ui.add(egui::DragValue::new(&mut o.shift_y).range(-1000..=1000).suffix(" tiles"));
                ui.label(RichText::new("(negative values shift north; positive values shift south)").small().weak());
                ui.end_row();
            });
            ui.label(RichText::new(UNDO_NOTE).italics());
            ok = ui.button("Shift").clicked();
        });
        if ok {
            let (dx, dy) = (self.dialogs.world_ops.shift_x, self.dialogs.world_ops.shift_y);
            meadow_core::transform::shift(self.dim_mut(), dx, dy);
            if self.dim == DimensionKind::Overworld {
                self.world.spawn = (self.world.spawn.0 + dx * 128, self.world.spawn.1 + dy * 128);
            }
            self.after_world_transform("Shifted");
            open = false;
        }
        if !open {
            self.dialogs.world_ops.shift = false;
        }
    }

    fn after_world_transform(&mut self, what: &str) {
        self.world.dirty = true;
        self.map.clear_cache();
        self.frame_map = true;
        if let Some(v) = &mut self.view3d {
            v.refocus();
        }
        self.defs_changed();
        self.status = format!("{what}; undo history cleared");
    }

    fn dlg_delete_layers(&mut self, ctx: &egui::Context) {
        if !self.dialogs.world_ops.delete_layers {
            return;
        }
        if self.dialogs.world_ops.delete_sel.is_empty() {
            let unused = meadow_core::transform::unused_layers(&self.world);
            if unused.is_empty() {
                self.status = "There are no unused custom layers".into();
                self.dialogs.world_ops.delete_layers = false;
                return;
            }
            self.dialogs.world_ops.delete_sel = unused.into_iter().map(|l| (l, true)).collect();
        }
        let mut open = true;
        let mut ok = false;
        egui::Window::new("Delete Unused Layers").open(&mut open).collapsible(false).show(ctx, |ui| {
            ui.label("The following layers will be deleted. Deselect any layers which you do not want to be deleted:");
            for (id, on) in self.dialogs.world_ops.delete_sel.iter_mut() {
                let name = self.world.layer(*id).map(|l| l.name.clone()).unwrap_or_default();
                ui.checkbox(on, name);
            }
            ok = ui.button("Delete Selected Layers").clicked();
        });
        if ok {
            let sel: Vec<LayerId> = self.dialogs.world_ops.delete_sel.iter().filter(|(_, on)| *on).map(|(l, _)| *l).collect();
            for l in &sel {
                meadow_core::transform::delete_layer(&mut self.world, *l);
            }
            self.status = format!("Deleted {} layers", sel.len());
            self.defs_changed();
            open = false;
        }
        if !open {
            self.dialogs.world_ops.delete_layers = false;
            self.dialogs.world_ops.delete_sel.clear();
        }
    }

    fn dlg_remove_dim(&mut self, ctx: &egui::Context) {
        let Some(kind) = self.dialogs.world_ops.remove_dim else { return };
        let mut open = true;
        let mut ok = false;
        egui::Window::new(format!("Remove {}", kind.name())).open(&mut open).collapsible(false).show(ctx, |ui| {
            ui.label(format!("Are you sure you want to remove the {}? Everything in it will be lost.", kind.name()));
            ui.label(RichText::new(UNDO_NOTE).italics());
            ok = ui.button(format!("Remove {}", kind.name())).clicked();
        });
        if ok {
            if self.dim == kind {
                self.dim = DimensionKind::Overworld;
                self.frame_map = true;
            }
            meadow_core::transform::remove_dimension(&mut self.world, kind);
            self.world.dirty = true;
            self.map.clear_cache();
            self.status = format!("Removed the {}", kind.name());
            open = false;
        }
        if !open {
            self.dialogs.world_ops.remove_dim = None;
        }
    }

    /// View › World history: the edits in this dimension that can be undone and redone.
    pub fn dlg_history(&mut self, ctx: &egui::Context) {
        if !self.dialogs.history {
            return;
        }
        let mut open = true;
        let (undo, redo) = {
            let d = self.dim();
            (d.undo_names(), d.redo_names())
        };
        let mut steps: i32 = 0;
        egui::Window::new("World History").open(&mut open).default_width(320.0).show(ctx, |ui| {
            ui.label(RichText::new(format!("{} edits in the {}. Click one to go back or forward to it.", undo.len() + redo.len(), self.dim.name())).small().weak());
            egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                for (k, name) in redo.iter().enumerate().rev() {
                    if ui.add(egui::Button::new(RichText::new(format!("↷ {name}")).weak()).frame(false)).on_hover_text("Redo up to here").clicked() {
                        steps = k as i32 + 1;
                    }
                }
                ui.label(RichText::new("— now —").strong());
                for (k, name) in undo.iter().enumerate().rev() {
                    let back = (undo.len() - k) as i32;
                    if ui.add(egui::Button::new(name.as_str()).frame(false)).on_hover_text("Undo back to before this").clicked() {
                        steps = -back;
                    }
                }
            });
        });
        for _ in 0..steps.unsigned_abs() {
            if steps < 0 { self.undo() } else { self.redo() }
        }
        if !open {
            self.dialogs.history = false;
        }
    }

    /// File › Export › as image / as height map.
    fn dlg_export_image(&mut self, ctx: &egui::Context) {
        let o = &mut self.dialogs.world_ops;
        if o.export_heightmap {
            let mut open = true;
            let mut go = false;
            egui::Window::new("Export Height Map").open(&mut open).collapsible(false).show(ctx, |ui| {
                ui.label("Export the terrain height as a 16-bit greyscale PNG (one pixel per block).");
                ui.radio_value(&mut o.hm_mode, 1, "1:1 — grey value = height − lowest build limit");
                ui.radio_value(&mut o.hm_mode, 2, "1:256 high resolution — (height − lowest limit) × 256, keeps fractions");
                ui.radio_value(&mut o.hm_mode, 0, "Full range — the build limits stretched over 0–65535");
                go = ui.button("Export…").clicked();
            });
            let mode = o.hm_mode;
            if go {
                open = false;
                if let Some(p) = rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name(format!("{}-heightmap.png", self.world.name)).save_file() {
                    let r = match mode {
                        1 => meadow_core::heightmap::export_png16_scaled(self.dim(), &p, 1.0),
                        2 => meadow_core::heightmap::export_png16_scaled(self.dim(), &p, 256.0),
                        _ => meadow_core::heightmap::export_png16(self.dim(), &p),
                    };
                    match r {
                        Ok(()) => self.toast(format!("Exported {}", p.display())),
                        Err(e) => self.error(format!("Export failed: {e}")),
                    }
                }
            }
            if !open {
                self.dialogs.world_ops.export_heightmap = false;
            }
        }
        if self.dialogs.world_ops.export_image {
            self.dialogs.world_ops.export_image = false;
            if let Some(p) = rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name(format!("{}.png", self.world.name)).save_file() {
                match self.map.export_image(&self.world, self.dim(), &self.map_style(), &p) {
                    Ok((w, h)) => self.toast(format!("Exported a {w} × {h} image to {}", p.display())),
                    Err(e) => self.error(format!("Export failed: {e}")),
                }
            }
        }
    }
}

/// Files for sharing layers and custom terrains between worlds (WorldPainter's Import › Layer /
/// Custom Terrain(s) from file).
pub mod files {
    use std::path::Path;

    use meadow_core::World;
    use meadow_core::layer::{LayerDef, LayerId};
    use meadow_core::terrain::TerrainDef;

    pub const LAYER_EXT: &str = "meadowlayer";
    pub const TERRAIN_EXT: &str = "meadowterrain";

    fn write(path: &Path, json: String) -> Result<(), String> {
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn export_layer(world: &World, id: LayerId, path: &Path) -> Result<(), String> {
        let def = world.layer(id).ok_or("no such layer")?;
        write(path, serde_json::to_string_pretty(def).map_err(|e| e.to_string())?)
    }

    /// Add a layer from a file; returns its new id.
    pub fn import_layer(world: &mut World, path: &Path) -> Result<LayerId, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let def: LayerDef = serde_json::from_str(&text).map_err(|e| format!("not a Meadow layer file: {e}"))?;
        if !def.id.is_custom() {
            return Err("built-in layers can't be imported".into());
        }
        Ok(world.add_layer(def))
    }

    pub fn export_terrain(world: &World, id: u8, path: &Path) -> Result<(), String> {
        write(path, serde_json::to_string_pretty(world.terrain(id)).map_err(|e| e.to_string())?)
    }

    /// Put a custom terrain from a file into the first free custom slot; returns the slot.
    pub fn import_terrain(world: &mut World, path: &Path) -> Result<u8, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut def: TerrainDef = serde_json::from_str(&text).map_err(|e| format!("not a Meadow terrain file: {e}"))?;
        let slot = (0..96)
            .filter_map(meadow_core::terrain::custom_slot_index)
            .find(|i| world.terrains.get(*i as usize).is_some_and(|t| t.name.starts_with("Custom ")))
            .ok_or("all custom terrain slots are in use")?;
        def.id = slot;
        def.custom = true;
        world.terrains[slot as usize] = def;
        world.dirty = true;
        Ok(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::files::*;
    use meadow_core::World;
    use meadow_core::layer::LayerId;
    use meadow_core::world::NewWorld;

    #[test]
    fn layer_and_terrain_files_round_trip() {
        let dir = std::env::temp_dir().join(format!("meadow-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = World::new(&NewWorld::default());
        let mut def = a.layers.iter().find(|l| l.id == LayerId::DECIDUOUS).unwrap().clone();
        def.name = "My trees".into();
        let id = a.add_layer(def);
        let lp = dir.join("l.meadowlayer");
        export_layer(&a, id, &lp).unwrap();
        let tp = dir.join("t.meadowterrain");
        export_terrain(&a, 27, &tp).unwrap();
        let mut b = World::new(&NewWorld::default());
        let nid = import_layer(&mut b, &lp).unwrap();
        assert_eq!(b.layer(nid).unwrap().name, "My trees");
        let slot = import_terrain(&mut b, &tp).unwrap();
        assert!(b.terrain(slot).custom);
        assert_eq!(b.terrain(slot).name, a.terrain(27).name);
        std::fs::remove_dir_all(dir).ok();
    }
}
