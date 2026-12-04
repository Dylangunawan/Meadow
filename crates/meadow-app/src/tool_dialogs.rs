//! Pop-ups that belong to tools: the Eyedropper's list of paints under the cursor and the Text
//! tool's dialog.

use eframe::egui::{self, RichText};
use meadow_core::LayerKind;
use meadow_core::filter::FilterItem;
use meadow_core::layer::LayerId;

use crate::app::{MeadowApp, PaintKind, PickFor};

/// One thing the eyedropper found under the cursor.
#[derive(Debug, Clone)]
enum Found {
    Terrain(u8),
    Layer(LayerId),
    Biome(u8),
    AutoBiome(u8),
    Annotation(u8),
}

impl MeadowApp {
    fn found_at(&self, x: i32, y: i32) -> Vec<(String, Found)> {
        let d = self.dim();
        let mut out = Vec::new();
        let Some(t) = d.terrain(x, y) else { return out };
        out.push((format!("Terrain: {}", self.world.terrain(t).name), Found::Terrain(t)));
        for l in &self.world.layers {
            let v = d.layer_value(l.id, l.default, x, y);
            match l.kind {
                LayerKind::Biome => {
                    let name = |b: u8| meadow_blocks::biomes().by_numeric(b).map(|b| b.name.clone()).unwrap_or_else(|| format!("biome {b}"));
                    if v == meadow_blocks::BIOME_AUTO {
                        let auto = self.world.terrain(t).auto_biome;
                        out.push((format!("Auto biome: {}", name(auto)), Found::AutoBiome(auto)));
                    } else {
                        out.push((format!("Biome: {}", name(v)), Found::Biome(v)));
                    }
                }
                LayerKind::Annotations if v != 0 => {
                    out.push((format!("Annotation: {}", meadow_core::layer::annotation_color_name(v)), Found::Annotation(v)));
                }
                LayerKind::Annotations => {}
                _ if v != l.default => {
                    let amount = if l.is_bits() { String::new() } else { format!(" ({v})") };
                    out.push((format!("Layer: {}{amount}", l.name), Found::Layer(l.id)));
                }
                _ => {}
            }
        }
        out
    }

    fn use_found(&mut self, f: Found, target: PickFor) {
        match target {
            PickFor::Paint => {
                match f {
                    Found::Terrain(t) => {
                        self.terrain = t;
                        self.paint_kind = PaintKind::Terrain;
                    }
                    Found::Layer(l) => {
                        self.layer = Some(l);
                        self.paint_kind = PaintKind::Layer;
                    }
                    Found::Biome(b) | Found::AutoBiome(b) => {
                        self.biome = b;
                        self.paint_kind = PaintKind::Biome;
                    }
                    Found::Annotation(c) => {
                        self.layer = Some(LayerId::ANNOTATIONS);
                        self.annotation = c;
                        self.paint_kind = PaintKind::Layer;
                    }
                }
                self.status = format!("Paint: {}", self.paint_name());
                // Like WorldPainter, picking ends the eyedropper and goes back to painting.
                self.set_tool(crate::app::ToolChoice::SprayPaint);
            }
            PickFor::Filter { except } => {
                let item = match f {
                    Found::Terrain(t) => FilterItem::Terrain(t),
                    Found::Layer(l) => FilterItem::Layer(l),
                    Found::Biome(b) => FilterItem::Biome(b),
                    Found::AutoBiome(b) => FilterItem::AutoBiome(b),
                    Found::Annotation(c) => FilterItem::Annotation(c),
                };
                let list = if except { &mut self.filter.except_on } else { &mut self.filter.only_on };
                *list = vec![item];
                self.picking = None;
            }
            PickFor::GlobalFilter { except } => {
                let item = match f {
                    Found::Terrain(t) => FilterItem::Terrain(t),
                    Found::Layer(l) => FilterItem::Layer(l),
                    Found::Biome(b) => FilterItem::Biome(b),
                    Found::AutoBiome(b) => FilterItem::AutoBiome(b),
                    Found::Annotation(c) => FilterItem::Annotation(c),
                };
                let f = &mut self.dialogs.fill.filter;
                let list = if except { &mut f.except_on } else { &mut f.only_on };
                *list = vec![item];
                self.picking = None;
                self.dialogs.fill.open = true;
            }
        }
    }

    /// The Eyedropper's choices under the clicked column.
    pub fn eyedropper_popup(&mut self, ctx: &egui::Context) {
        if let Some(target) = self.picking
            && self.eyedrop.is_none()
        {
            let what = match target {
                PickFor::Paint => "a paint",
                _ => "a terrain, layer, biome or annotation",
            };
            egui::Area::new(egui::Id::unique("pick_banner")).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 48.0)).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(RichText::new(format!("Click on the map to select {what}. Press Esc to cancel.")).size(15.0));
                });
            });
        }
        let Some(e) = self.eyedrop.clone() else { return };
        let found = self.found_at(e.x, e.y);
        let mut chosen = None;
        let mut close = false;
        egui::Area::new(egui::Id::unique("eyedropper")).fixed_pos(e.pos + egui::vec2(8.0, 8.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(RichText::new(format!("At {}, {}", e.x, e.y)).small().weak());
                if found.is_empty() {
                    ui.label("Nothing here (outside the map)");
                }
                for (label, f) in &found {
                    if ui.button(label).clicked() {
                        chosen = Some(f.clone());
                    }
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
        if let Some(f) = chosen {
            self.eyedrop = None;
            self.use_found(f, e.target);
        } else if close {
            self.eyedrop = None;
        }
    }

    /// WorldPainter's Text dialog.
    pub fn dlg_text(&mut self, ctx: &egui::Context) {
        if self.text_tool.at.is_none() {
            return;
        }
        let mut ok = false;
        let mut cancel = false;
        let mut load_font = false;
        egui::Window::new("Text").collapsible(false).resizable(false).show(ctx, |ui| {
            let t = &mut self.text_tool;
            ui.add(egui::TextEdit::multiline(&mut t.text).desired_rows(3).hint_text("Text to write"));
            egui::Grid::new("text_grid").num_columns(2).show(ui, |ui| {
                ui.label("Font:");
                ui.horizontal(|ui| {
                    let name = t.fonts.get(t.font).map(|f| f.name.clone()).unwrap_or_else(|| "(none)".into());
                    egui::ComboBox::from_id_salt("text_font").width(200.0).selected_text(name).show_ui(ui, |ui| {
                        for (i, f) in t.fonts.iter().enumerate() {
                            ui.selectable_value(&mut t.font, i, &f.name);
                        }
                    });
                    load_font = ui.button("…").on_hover_text("Load a .ttf or .otf font file").clicked();
                    ui.toggle_value(&mut t.bold, RichText::new("B").strong()).on_hover_text("Bold");
                    ui.toggle_value(&mut t.italic, RichText::new("I").italics()).on_hover_text("Italic");
                });
                ui.end_row();
                ui.label("Size:");
                ui.add(egui::DragValue::new(&mut t.size).range(4.0..=1000.0).suffix(" blocks"));
                ui.end_row();
                ui.label("Angle:");
                ui.add(egui::Slider::new(&mut t.angle, -180.0..=180.0).suffix("°"));
                ui.end_row();
            });
            ui.horizontal(|ui| {
                ok = ui.button("OK").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if load_font
            && let Some(p) = rfd::FileDialog::new().add_filter("Font", &["ttf", "otf"]).pick_file()
            && let Err(e) = self.text_tool.add_font_file(&p)
        {
            self.error(format!("Couldn't load {}: {e}", p.display()));
        }
        if ok {
            self.draw_text();
            self.text_tool.at = None;
        } else if cancel {
            self.text_tool.at = None;
        }
    }
}
