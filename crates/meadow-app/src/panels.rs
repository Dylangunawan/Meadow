//! Side panel contents.

use eframe::egui::{self, Color32, RichText};
use meadow_core::layer::{DataSize, GroundCoverSettings, LayerDef, LayerId, LayerKind, ObjectLayerSettings, PlantLayerSettings, TerrainOverlaySettings};
use meadow_core::mask::{CustomMask, MaskNode};

use crate::app::{MeadowApp, PaintKind, ToolChoice};

fn swatch(ui: &mut egui::Ui, c: [u8; 3]) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
    ui.painter().rect_stroke(r, 2.0, egui::Stroke::new(1.0, Color32::from_black_alpha(120)), egui::StrokeKind::Inside);
}

pub fn new_layer(name: &str, kind: LayerKind, data: DataSize, color: [u8; 3]) -> LayerDef {
    LayerDef { id: LayerId(0), name: name.into(), description: String::new(), kind, data, default: 0, color, priority: 50, hidden: false }
}

impl MeadowApp {
    pub fn panel_tools(&mut self, ui: &mut egui::Ui) {
        use crate::app::PaletteEntry;
        let has_selection = meadow_core::selection::has_selection(self.dim());
        let w = ((ui.available_width() - 12.0) / 4.0).max(48.0);
        // WorldPainter's tool grid, 4 columns, in its order.
        egui::Grid::new("wp_tools").num_columns(4).spacing([4.0, 4.0]).show(ui, |ui| {
            for (k, entry) in ToolChoice::PALETTE.iter().enumerate() {
                match *entry {
                    PaletteEntry::Tool(t) => {
                        let info = t.info().unwrap();
                        let enabled = t != ToolChoice::CopySelection || has_selection;
                        let r = ui.add_enabled(enabled, egui::Button::selectable(self.tool == t, info.name).min_size(egui::vec2(w, 24.0)));
                        if r.on_hover_text(info.tip).on_disabled_hover_text("Make a selection first (Select tool)").clicked() {
                            self.set_tool(t);
                        }
                    }
                    PaletteEntry::GlobalOps => {
                        if ui.add(egui::Button::new("Global ops").min_size(egui::vec2(w, 24.0))).on_hover_text("Global operations: fill, clear or reset the whole map through a filter (Ctrl+G)").clicked() {
                            self.dialogs.fill.open = true;
                        }
                    }
                    PaletteEntry::ClearSelection => {
                        if ui.add_enabled(has_selection, egui::Button::new("Clear sel.").min_size(egui::vec2(w, 24.0))).on_hover_text("Clear Selection").clicked() {
                            self.clear_selection();
                        }
                    }
                }
                if k % 4 == 3 {
                    ui.end_row();
                }
            }
        });
        ui.label(RichText::new("Meadow extras").small().weak());
        egui::Grid::new("meadow_tools").num_columns(4).spacing([4.0, 4.0]).show(ui, |ui| {
            for (k, info) in ToolChoice::EXTRAS.iter().enumerate() {
                if ui.add(egui::Button::selectable(self.tool == info.tool, info.name).min_size(egui::vec2(w, 24.0))).on_hover_text(info.tip).clicked() {
                    self.set_tool(info.tool);
                }
                if k % 4 == 3 {
                    ui.end_row();
                }
            }
        });
        ui.separator();
        self.tool_settings(ui);
    }

    /// WorldPainter's Tool Settings: what the tool does, and its options.
    fn tool_settings(&mut self, ui: &mut egui::Ui) {
        let bullets = |ui: &mut egui::Ui, lines: &[&str]| {
            for l in lines {
                ui.label(RichText::new(format!("• {l}")).small());
            }
        };
        let title = match self.tool {
            ToolChoice::None => "No tool".to_string(),
            t => t.info().map(|i| i.tip.split(':').next().unwrap_or(i.name).to_string()).unwrap_or_else(|| t.name().to_string()),
        };
        ui.label(RichText::new(title).strong());
        let paint_line = |app: &Self, ui: &mut egui::Ui| {
            ui.label(format!("Paint: {}", app.paint_name()));
        };
        match self.tool {
            ToolChoice::SprayPaint => {
                paint_line(self, ui);
                bullets(ui, &[
                    "Left-click to spray paint the selected paint",
                    "Right-click with a layer to remove the layer",
                    "Right-click with a terrain to reset to the theme",
                    "Right-click with a biome to reset to auto biome",
                ]);
            }
            ToolChoice::Pencil => {
                paint_line(self, ui);
                bullets(ui, &["Drag for freeform lines", "Click for dots", "Shift+click for straight lines", "Hold Ctrl for 45 degree angles", "Right mouse button undoes"]);
            }
            ToolChoice::Fill => {
                paint_line(self, ui);
                ui.radio_value(&mut self.opts.fill_raise, false, "Apply paint");
                bullets(ui, &["Left-click to fill with the selected paint", "Right-click with a layer to remove the layer", "Right-click with a terrain to reset to the theme", "Right-click with a biome to reset to auto biome"]);
                ui.radio_value(&mut self.opts.fill_raise, true, "Raise terrain");
                ui.add_enabled_ui(self.opts.fill_raise, |ui| {
                    ui.indent("fill_raise", |ui| {
                        if ui.checkbox(&mut self.opts.fill_raise_theme, "Apply theme").changed() && self.opts.fill_raise_theme {
                            self.opts.fill_raise_paint = false;
                        }
                        if ui.checkbox(&mut self.opts.fill_raise_paint, "Apply paint").changed() && self.opts.fill_raise_paint {
                            self.opts.fill_raise_theme = false;
                        }
                    });
                });
                bullets(ui, &["Click to raise the terrain of a bounded area to its level plus one"]);
            }
            ToolChoice::Text => {
                paint_line(self, ui);
                bullets(ui, &["Click to write text with the selected paint, its top-left corner at the cursor"]);
            }
            ToolChoice::Flood => bullets(ui, &["Left-click on dry land to flood it with water, or on water to raise it", "Right-click on water to lower it", "Click on lava to turn it into water"]),
            ToolChoice::FloodLava => bullets(ui, &["Left-click on dry land to flood it with lava, or on lava to raise it", "Right-click on lava to lower it", "Click on water to turn it into lava"]),
            ToolChoice::Sponge => bullets(ui, &["Left-click to remove water and lava", "Right-click to reset to the default fluid type and height"]),
            ToolChoice::Eyedropper => bullets(ui, &["Click the map to pick the terrain, layer, biome or annotation there as the paint", "Esc to cancel"]),
            ToolChoice::Height => {
                bullets(ui, &["Left-click to raise the terrain", "Right-click to lower the terrain", "Stays within the filter's height range"]);
                ui.checkbox(&mut self.opts.theme_height, "Apply theme");
            }
            ToolChoice::Flatten => {
                bullets(ui, &["Click to flatten the surrounding terrain to the level at that location"]);
                use meadow_core::ops::FlattenMode;
                ui.radio_value(&mut self.opts.flatten_mode, FlattenMode::Both, "Flatten in both directions");
                ui.radio_value(&mut self.opts.flatten_mode, FlattenMode::RaiseOnly, "Only raise terrain");
                ui.radio_value(&mut self.opts.flatten_mode, FlattenMode::LowerOnly, "Only lower terrain");
                ui.checkbox(&mut self.opts.theme_flatten, "Apply theme");
            }
            ToolChoice::Smooth => {
                bullets(ui, &["Click to smooth the terrain out"]);
                ui.checkbox(&mut self.opts.theme_smooth, "Apply theme");
            }
            ToolChoice::RaiseMountain => {
                bullets(ui, &["Left-click to raise a mountain in the shape of the brush with its base at bedrock", "Right-click to dig a hole in the shape of the brush with its base at the build limit"]);
                ui.checkbox(&mut self.opts.theme_mountain, "Apply theme");
            }
            ToolChoice::Spawn => bullets(ui, &["Click to set the location of the initial spawn point"]),
            ToolChoice::RaisePyramid => bullets(ui, &["Click to raise a four-sided sandstone pyramid from the ground"]),
            ToolChoice::RaiseRotatedPyramid => bullets(ui, &["Click to raise a 45° rotated four-sided sandstone pyramid from the ground"]),
            ToolChoice::EditSelection => bullets(ui, &["Left-click to add to the selection", "Right-click to remove from the selection"]),
            ToolChoice::CopySelection => {
                bullets(ui, &["Click to copy the selection with its top-left corner at the cursor"]);
                let c = &mut self.opts.copy;
                ui.label("Copy:");
                ui.indent("copy_what", |ui| {
                    ui.checkbox(&mut c.terrain_height, "terrain height");
                    ui.checkbox(&mut c.terrain_type, "terrain type");
                    ui.checkbox(&mut c.fluids, "fluid height and type");
                    ui.checkbox(&mut c.layers, "layers");
                    ui.checkbox(&mut c.biomes, "biomes");
                    ui.checkbox(&mut c.annotations, "annotations");
                });
                ui.label("Options:");
                ui.indent("copy_opts", |ui| {
                    ui.checkbox(&mut c.blend_edges, "blend edges (slow!)");
                    ui.checkbox(&mut c.create_new_tiles, "create new tiles");
                    ui.checkbox(&mut c.remove_existing, "remove existing layers");
                });
            }
            ToolChoice::SetHeight => {
                ui.horizontal(|ui| {
                    ui.label("Target height");
                    let l = self.dim().limits;
                    ui.add(egui::DragValue::new(&mut self.height_level).range(l.min_y as f32..=(l.max_y - 1) as f32));
                    if let Some((x, y)) = self.map.hover
                        && ui.small_button("pick").on_hover_text("Use the height under the cursor").clicked()
                    {
                        self.height_level = self.dim().height(x, y).unwrap_or(self.height_level);
                    }
                });
            }
            ToolChoice::WaterLevel => {
                ui.horizontal(|ui| {
                    ui.label("Water level");
                    let l = self.dim().limits;
                    ui.add(egui::DragValue::new(&mut self.water_level).range(l.min_y..=l.max_y - 1));
                });
            }
            ToolChoice::Tiles => {
                ui.horizontal(|ui| {
                    ui.label("New tile height");
                    ui.add(egui::DragValue::new(&mut self.height_level));
                });
            }
            ToolChoice::None => {
                ui.label(RichText::new("No tool selected (Esc).").small().weak());
            }
            _ => {}
        }
    }

    /// WorldPainter's brush palette (pictures of each brush, three per row) and brush settings.
    pub fn panel_brush(&mut self, ui: &mut egui::Ui) {
        use crate::brush_icons::{BrushKind, PALETTE};
        const ICON: f32 = 32.0;
        let ctx = ui.ctx().clone();
        let px = (ICON * ctx.pixels_per_point()).round() as usize;
        let dark = ui.visuals().dark_mode;
        let current = BrushKind::of(&self.brush);
        ui.scope(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(2.0, 2.0);
            egui::Grid::new("brushes").num_columns(3).spacing([2.0, 2.0]).show(ui, |ui| {
                for (i, kind) in PALETTE.into_iter().enumerate() {
                    let selected = kind == current;
                    // Like WorldPainter, only the selected bitmap brush is drawn rotated.
                    let rotation = if selected && kind.is_bitmap() { self.brush.rotation } else { 0.0 };
                    let tex = self.brush_icons.thumbnail(&ctx, kind, rotation, px, dark);
                    let image = egui::Image::new(&tex).fit_to_exact_size(egui::vec2(ICON, ICON));
                    if ui.add(egui::Button::image(image).selected(selected)).on_hover_text(kind.name()).clicked() {
                        kind.apply_to(&mut self.brush);
                    }
                    if i % 3 == 2 {
                        ui.end_row();
                    }
                }
            });
        });
        // Custom brushes, one group per folder (WorldPainter shows each in its own panel).
        let custom = meadow_core::brushes::custom_brushes();
        let mut groups: Vec<String> = custom.iter().map(|(_, c)| c.group.clone()).collect();
        groups.dedup();
        for group in groups {
            ui.label(RichText::new(&group).small().weak());
            ui.scope(|ui| {
                ui.spacing_mut().button_padding = egui::vec2(2.0, 2.0);
                egui::Grid::new(("custom_brushes", &group)).num_columns(3).spacing([2.0, 2.0]).show(ui, |ui| {
                    for (k, (b, _)) in custom.iter().filter(|(_, c)| c.group == group).enumerate() {
                        let kind = BrushKind { shape: meadow_core::ops::BrushShape::Bitmap(*b), falloff: meadow_core::ops::Falloff::Constant };
                        let selected = kind == current;
                        let rotation = if selected { self.brush.rotation } else { 0.0 };
                        let tex = self.brush_icons.thumbnail(&ctx, kind, rotation, px, dark);
                        let image = egui::Image::new(&tex).fit_to_exact_size(egui::vec2(ICON, ICON));
                        if ui.add(egui::Button::image(image).selected(selected)).on_hover_text(kind.name()).clicked() {
                            kind.apply_to(&mut self.brush);
                        }
                        if k % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            });
        }
        ui.label(RichText::new(current.name()).small().weak());
        ui.separator();
        egui::Grid::new("brush_settings").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Intensity");
            let mut pct = (self.brush.intensity * 100.0).round();
            if ui.add(egui::Slider::new(&mut pct, 2.0..=100.0).suffix(" %")).on_hover_text("Keys 1–9 set 10–90 %, 0 sets 100 %").changed() {
                self.brush.intensity = pct / 100.0;
            }
            ui.end_row();
            ui.label("Rotation");
            ui.add(egui::Slider::new(&mut self.brush.rotation, -180.0..=180.0).suffix("°").step_by(1.0)).on_hover_text("Alt + mouse wheel");
            ui.end_row();
            ui.label("Radius");
            ui.add(egui::Slider::new(&mut self.brush.radius, 0.0..=crate::map2d::MAX_RADIUS).step_by(1.0)).on_hover_text("Mouse wheel (Shift: by one)");
            ui.end_row();
            ui.label("Roughness");
            ui.add(egui::Slider::new(&mut self.brush.roughness, 0.0..=1.0)).on_hover_text("Meadow extra: noisy brush edges");
            ui.end_row();
        });
        // WorldPainter's "Options": the filter (paint tools and the other tools each have one).
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Options").strong());
            ui.label(RichText::new(if self.tool.is_paint_tool() { "(paint tools)" } else { "(other tools)" }).small().weak())
                .on_hover_text("Like WorldPainter, paint tools and the other tools each keep their own brush, intensity, rotation and filter");
        });
        if self.tool.uses_filter() || self.tool == ToolChoice::None {
            let limits = (self.dim().limits.min_y, self.dim().limits.max_y);
            let world = std::mem::take(&mut self.filter);
            let mut f = world;
            let action = crate::filter_ui::filter_ui(ui, &mut f, &self.world, limits, "brush_filter");
            self.filter = f;
            if let crate::filter_ui::FilterAction::PickOnMap { except } = action {
                self.picking = Some(crate::app::PickFor::Filter { except });
                self.status = "Click on the map to select a terrain, layer, biome or annotation. Press Esc to cancel.".into();
            }
            if self.active_mask().is_some() {
                ui.checkbox(&mut self.mask_overlay, "Highlight the mask on the map");
            }
        } else {
            ui.label(RichText::new("This tool has no filter.").small().weak());
        }
    }

    pub fn panel_terrain(&mut self, ui: &mut egui::Ui) {
        let mut export_terrain = None;
        let mut edit = None;
        let mut select = None;
        ui.horizontal_wrapped(|ui| {
            for t in &self.world.terrains {
                if t.custom && t.name.starts_with("Custom ") && t.strata.len() == 1 && t.strata[0].material == meadow_core::terrain::Material::Block(meadow_blocks::StateId::parse("stone")) {
                    continue; // unused custom slot
                }
                let sel = self.terrain == t.id && self.paint_kind == PaintKind::Terrain;
                let c = t.color;
                let (rect, r) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                let stroke = if sel { egui::Stroke::new(2.5, ui.visuals().selection.stroke.color) } else { egui::Stroke::new(1.0, Color32::from_black_alpha(140)) };
                ui.painter().rect_filled(rect.shrink(2.0), 3.0, Color32::from_rgb(c[0], c[1], c[2]));
                ui.painter().rect_stroke(rect.shrink(1.0), 3.0, stroke, egui::StrokeKind::Inside);
                let r = r.on_hover_text(&t.name);
                if r.clicked() {
                    select = Some(t.id);
                }
                if t.custom {
                    r.context_menu(|ui| {
                        if ui.button("Edit custom terrain…").clicked() {
                            edit = Some(t.id);
                            ui.close();
                        }
                        if ui.button("Export to file…").clicked() {
                            export_terrain = Some(t.id);
                            ui.close();
                        }
                    });
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.world.terrain(self.terrain).name).strong());
            if ui.small_button("+ Custom terrain").on_hover_text("Build a terrain from any blocks, including Conquest Reforged and imported mod blocks").clicked() {
                edit = Some(255);
            }
        });
        if let Some(id) = select {
            self.terrain = id;
            self.select_paint(PaintKind::Terrain);
        }
        if let Some(id) = edit {
            self.dialogs.terrain_editor.open_for(&self.world, id);
        }
        if let Some(id) = export_terrain
            && let Some(p) = rfd::FileDialog::new()
                .add_filter("Meadow terrain", &[crate::world_dialogs::files::TERRAIN_EXT])
                .set_file_name(format!("{}.{}", self.world.terrain(id).name, crate::world_dialogs::files::TERRAIN_EXT))
                .save_file()
        {
            match crate::world_dialogs::files::export_terrain(&self.world, id, &p) {
                Ok(()) => self.toast(format!("Exported {}", p.display())),
                Err(e) => self.error(e),
            }
        }
    }

    pub fn panel_layers(&mut self, ui: &mut egui::Ui) {
        let mut select = None;
        let mut edit = None;
        let mut remove = None;
        let mut toggle_overlay = None;
        let mut solo_change = None;
        let mut export_layer = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Show · Solo").small().weak());
            egui::ComboBox::from_id_salt("terrain_mode").selected_text(self.settings.terrain_mode.name()).show_ui(ui, |ui| {
                for m in crate::map2d::TerrainMode::ALL {
                    ui.selectable_value(&mut self.settings.terrain_mode, m, m.name());
                }
            });
        });
        for l in &self.world.layers {
            if matches!(l.kind, LayerKind::Biome | LayerKind::PaintedMask | LayerKind::Populate) {
                continue;
            }
            ui.horizontal(|ui| {
                let mut shown = !self.hidden_layers.contains(&l.id);
                if ui.checkbox(&mut shown, "").on_hover_text("Show: whether or not to display this layer").changed() {
                    toggle_overlay = Some(l.id);
                }
                let mut solo = self.solo_layer == Some(l.id);
                if ui.checkbox(&mut solo, "").on_hover_text("Solo: display only this layer").changed() {
                    solo_change = Some(solo.then_some(l.id));
                }
                swatch(ui, l.color);
                let sel = self.layer == Some(l.id) && self.paint_kind == PaintKind::Layer;
                let r = ui.selectable_label(sel, &l.name).on_hover_text(&l.description);
                if r.clicked() {
                    select = Some(l.id);
                }
                if l.id.is_custom() {
                    if ui.small_button("edit").on_hover_text("Edit layer & 3D preview").clicked() {
                        edit = Some(l.id);
                    }
                    r.context_menu(|ui| {
                        if ui.button("Edit…").clicked() {
                            edit = Some(l.id);
                            ui.close();
                        }
                        if ui.button("Export to file…").clicked() {
                            export_layer = Some(l.id);
                            ui.close();
                        }
                        if ui.button("Delete layer").clicked() {
                            remove = Some(l.id);
                            ui.close();
                        }
                    });
                } else if matches!(l.kind, LayerKind::Trees(_)) && ui.small_button("3D").on_hover_text("Preview in 3D").clicked() {
                    edit = Some(l.id);
                }
            });
        }
        if let Some(solo) = solo_change {
            self.solo_layer = solo;
        }
        if let Some(id) = export_layer
            && let Some(p) = rfd::FileDialog::new()
                .add_filter("Meadow layer", &[crate::world_dialogs::files::LAYER_EXT])
                .set_file_name(format!("{}.{}", self.world.layer(id).map(|l| l.name.as_str()).unwrap_or("layer"), crate::world_dialogs::files::LAYER_EXT))
                .save_file()
        {
            match crate::world_dialogs::files::export_layer(&self.world, id, &p) {
                Ok(()) => self.toast(format!("Exported {}", p.display())),
                Err(e) => self.error(e),
            }
        }
        if let Some(id) = toggle_overlay {
            if let Some(i) = self.hidden_layers.iter().position(|x| *x == id) {
                self.hidden_layers.remove(i);
            } else {
                self.hidden_layers.push(id);
            }
        }
        if let Some(id) = select {
            self.layer = Some(id);
            self.select_paint(PaintKind::Layer);
            self.hidden_layers.retain(|x| *x != id);
        }
        if let Some(id) = remove {
            self.world.remove_layer(id);
            if self.layer == Some(id) {
                self.layer = None;
            }
            self.defs_changed();
        }
        if let Some(id) = edit {
            self.dialogs.layer_editor.open = Some(id);
            if let Some(p) = &mut self.preview {
                p.dirty = true;
                p.mode = crate::view3d::PreviewMode::Placement;
            }
        }
        ui.separator();
        ui.menu_button("+ New layer", |ui| {
            let mut added = None;
            if ui.button("Custom objects (schematics: trees, rocks, cliffs…)").clicked() {
                added = Some(new_layer("Objects", LayerKind::CustomObjects(ObjectLayerSettings::default()), DataSize::Nibble, [150, 110, 70]));
            }
            if ui.button("Plants").clicked() {
                let plants = vec![
                    meadow_core::layer::PlantEntry::single(meadow_blocks::StateId::parse("short_grass"), 10),
                    meadow_core::layer::PlantEntry::single(meadow_blocks::StateId::parse("poppy"), 1),
                ];
                added = Some(new_layer("Plants", LayerKind::Plants(PlantLayerSettings { plants, density: 0.5, only_on_terrain: Vec::new() }), DataSize::Nibble, [90, 200, 90]));
            }
            if ui.button("Ground cover (blocks on top)").clicked() {
                added = Some(new_layer(
                    "Ground cover",
                    LayerKind::GroundCover(GroundCoverSettings { block: meadow_blocks::StateId::parse("moss_carpet"), thickness: 1, noisy_edge: false }),
                    DataSize::Bit,
                    [120, 160, 60],
                ));
            }
            if ui.button("Terrain overlay (replace surface blocks)").clicked() {
                added = Some(new_layer(
                    "Overlay",
                    LayerKind::TerrainOverlay(TerrainOverlaySettings { block: meadow_blocks::StateId::parse("coarse_dirt"), depth: 1 }),
                    DataSize::Bit,
                    [140, 100, 60],
                ));
            }
            if let Some(def) = added {
                let id = self.world.add_layer(def);
                self.layer = Some(id);
                self.paint_kind = PaintKind::Layer;
                self.dialogs.layer_editor.open = Some(id);
                self.defs_changed();
                ui.close();
            }
        });
    }

    pub fn panel_masks(&mut self, ui: &mut egui::Ui) {
        let mut remove = None;
        let mut edit = None;
        let mut toggle = None;
        let current = self.active_mask();
        for (i, m) in self.world.masks.iter().enumerate() {
            ui.horizontal(|ui| {
                swatch(ui, m.color);
                let active = current == Some(i);
                let r = ui.selectable_label(active, &m.name).on_hover_text(format!("{}\nClick to limit the brush to this mask (filter: only on)", m.node.describe()));
                if r.clicked() {
                    toggle = Some(if active { None } else { Some(i) });
                }
                if ui.small_button("edit").clicked() {
                    edit = Some(i);
                }
                if ui.small_button("x").on_hover_text("Delete").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(t) = toggle {
            self.set_mask_filter(t);
        }
        if let Some(i) = remove {
            self.world.masks.remove(i);
            // Drop filter items that pointed at this mask and renumber the later ones.
            for f in [&mut self.filter, &mut self.other_filter] {
                for list in [&mut f.only_on, &mut f.except_on] {
                    list.retain(|it| !matches!(it, meadow_core::filter::FilterItem::Mask(m) if *m == i));
                    for it in list.iter_mut() {
                        if let meadow_core::filter::FilterItem::Mask(m) = it
                            && *m > i
                        {
                            *m -= 1;
                        }
                    }
                }
            }
            self.defs_changed();
        }
        if let Some(i) = edit {
            self.dialogs.mask_editor.open_for(&self.world, Some(i));
        }
        if self.world.masks.is_empty() {
            ui.label(RichText::new("Masks restrict brushes and fills: by height, slope, terrain, layers, water, noise, images or hand painting, combined with and/or/not.").small().weak());
        }
        ui.horizontal(|ui| {
            if ui.button("+ New mask…").clicked() {
                self.dialogs.mask_editor.open_for(&self.world, None);
            }
            if ui.button("From image…").clicked() {
                self.dialogs.mask_from_image();
            }
        });
        ui.horizontal(|ui| {
            if ui.button("+ Painted mask").on_hover_text("A mask you paint by hand with the Paint mask tool").clicked() {
                let n = self.world.layers.iter().filter(|l| matches!(l.kind, LayerKind::PaintedMask)).count() + 1;
                let mut def = new_layer(&format!("Painted mask {n}"), LayerKind::PaintedMask, DataSize::Byte, [255, 60, 60]);
                def.hidden = true;
                let id = self.world.add_layer(def);
                self.world.masks.push(CustomMask { name: format!("Painted mask {n}"), node: MaskNode::Painted(id), color: [255, 60, 60], invert: false });
                self.set_mask_filter(Some(self.world.masks.len() - 1));
                self.paint_mask_layer = Some(id);
                self.set_tool(ToolChoice::Mask);
                self.defs_changed();
            }
        });
        if self.tool == ToolChoice::Mask {
            let names: Vec<(LayerId, String)> =
                self.world.layers.iter().filter(|l| matches!(l.kind, LayerKind::PaintedMask)).map(|l| (l.id, l.name.clone())).collect();
            egui::ComboBox::from_id_salt("paintmask")
                .selected_text(self.paint_mask_layer.and_then(|id| names.iter().find(|n| n.0 == id)).map(|n| n.1.clone()).unwrap_or_else(|| "Select…".into()))
                .show_ui(ui, |ui| {
                    for (id, n) in &names {
                        ui.selectable_value(&mut self.paint_mask_layer, Some(*id), n);
                    }
                });
        }
    }

    pub fn panel_biomes(&mut self, ui: &mut egui::Ui) {
        let filter_id = egui::Id::unique("biome_filter");
        let mut filter: String = ui.data_mut(|d| d.get_temp(filter_id).unwrap_or_default());
        ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Search biomes"));
        ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
        let f = filter.to_lowercase();
        egui::ScrollArea::vertical().id_salt("biomes").max_height(260.0).show(ui, |ui| {
            for b in &meadow_blocks::biomes().list {
                if !f.is_empty() && !b.name.to_lowercase().contains(&f) {
                    continue;
                }
                ui.horizontal(|ui| {
                    swatch(ui, b.color);
                    if ui.selectable_label(self.biome == b.numeric && self.paint_kind == PaintKind::Biome, &b.name).clicked() {
                        self.biome = b.numeric;
                        self.select_paint(PaintKind::Biome);
                        self.settings.show_biomes = true;
                    }
                });
            }
        });
    }

    pub fn panel_info(&mut self, ui: &mut egui::Ui) {
        let d = self.dim();
        let (lo, hi) = d.tiles().fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(t.min_height()), b.max(t.max_height())));
        egui::Grid::new("info").num_columns(2).show(ui, |ui| {
            ui.label("World");
            ui.label(&self.world.name);
            ui.end_row();
            ui.label("Tiles");
            ui.label(format!("{} ({} blocks²)", d.tile_count(), d.tile_count() * 128 * 128));
            ui.end_row();
            ui.label("Build limits");
            ui.label(format!("{} .. {}", d.limits.min_y, d.limits.max_y));
            ui.end_row();
            if lo <= hi {
                ui.label("Heights");
                ui.label(format!("{lo:.0} .. {hi:.0}"));
                ui.end_row();
            }
            ui.label("Export target");
            ui.label(self.world.export.version.label());
            ui.end_row();
            ui.label("Blocks known");
            ui.label(format!("{}", meadow_blocks::registry().read().len()));
            ui.end_row();
        });
    }
}
