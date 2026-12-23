//! FantasyGenerator editor shell: dark modern chrome, atlas canvas.
//! Map is the hero; panels are flat, controls are pills, colour is semantic.

use crate::map::{MapData, Snapshot};
use crate::render::{blend, terrain_color, Layers, WATER};
use egui::{Color32, CornerRadius, Pos2, Sense, Stroke, Vec2};
use std::path::PathBuf;

const SAMPLE_ARE: &[u8] = include_bytes!("../assets/ARE.map");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    PaintKingdom,
    PaintHeight,
    Towns,
}

pub struct App {
    map: Option<MapData>,
    path_text: String,
    status: String,
    layers: Layers,
    offset: Vec2,
    zoom: f32,
    tool: Tool,
    paint_state: u32,
    brush: f32,
    height_delta: f32,
    hex_text: String,
    selected_burg: Option<u32>,
    new_town_name: String,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    stroke_snapshot_taken: bool,
    dirty: bool,
    last_paint_pos: Option<(f64, f64)>,
}

impl App {
    pub fn new(initial: Option<PathBuf>) -> App {
        let mut app = App {
            map: None,
            path_text: String::new(),
            status: String::new(),
            layers: Layers::default(),
            offset: Vec2::new(30.0, 10.0),
            zoom: 0.5,
            tool: Tool::Select,
            paint_state: 0,
            brush: 28.0,
            height_delta: 4.0,
            hex_text: String::new(),
            selected_burg: None,
            new_town_name: String::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            stroke_snapshot_taken: false,
            dirty: false,
            last_paint_pos: None,
        };
        match initial {
            Some(path) => {
                app.path_text = path.display().to_string();
                app.open(&path);
            }
            None => app.load_sample(),
        }
        app
    }

    fn load_sample(&mut self) {
        match std::str::from_utf8(SAMPLE_ARE).map_err(|e| e.to_string()).and_then(|t| {
            MapData::parse(t).map_err(|e| e.to_string())
        }) {
            Ok(map) => {
                self.status = format!("Sample loaded: {} — paint a border, then Save copy.", map.name);
                self.paint_state = map.active_states().next().map(|s| s.id).unwrap_or(0);
                self.sync_hex();
                self.map = Some(map);
                self.undo.clear();
                self.redo.clear();
            }
            Err(e) => self.status = format!("sample error: {e}"),
        }
    }

    fn open(&mut self, path: &PathBuf) {
        match MapData::load(path) {
            Ok(map) => {
                self.status = format!(
                    "{}: {} kingdoms, {} towns, {} rivers, {} routes",
                    map.name,
                    map.active_states().count(),
                    map.active_burgs().count(),
                    map.rivers.len(),
                    map.routes.len()
                );
                self.paint_state = map.active_states().next().map(|s| s.id).unwrap_or(0);
                self.map = Some(map);
                self.sync_hex();
                self.undo.clear();
                self.redo.clear();
                self.offset = Vec2::new(30.0, 10.0);
            }
            Err(e) => self.status = format!("error: {e}"),
        }
    }

    fn sync_hex(&mut self) {
        if let Some(map) = &self.map {
            if let Some(s) = map.states.iter().find(|s| s.id == self.paint_state) {
                self.hex_text = format!("#{:02x}{:02x}{:02x}", s.color[0], s.color[1], s.color[2]);
            }
        }
    }

    fn push_undo(&mut self) {
        if let Some(map) = &self.map {
            self.undo.push(map.snapshot());
            if self.undo.len() > 60 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    fn do_undo(&mut self) {
        if let (Some(map), Some(snap)) = (&mut self.map, self.undo.pop()) {
            self.redo.push(map.snapshot());
            map.restore(&snap);
            self.status = "undo".into();
        }
    }

    fn do_redo(&mut self) {
        if let (Some(map), Some(snap)) = (&mut self.map, self.redo.pop()) {
            self.undo.push(map.snapshot());
            map.restore(&snap);
            self.status = "redo".into();
        }
    }
}

fn c32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

const CHROME: Color32 = Color32::from_rgb(0x14, 0x16, 0x1A);
const PANEL: Color32 = Color32::from_rgb(0x1C, 0x1F, 0x24);
const ACCENT: Color32 = Color32::from_rgb(0xB8, 0xF4, 0x00);
const TEXT: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xED);
const MUTED: Color32 = Color32::from_rgb(0x9A, 0xA0, 0xA6);

fn theme(ctx: &egui::Context) {
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = PANEL;
    style.visuals.window_fill = PANEL;
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(12);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(12);
    style.visuals.widgets.active.corner_radius = CornerRadius::same(12);
    style.visuals.selection.bg_fill = ACCENT;
    style.visuals.selection.stroke.color = Color32::BLACK;
    ctx.set_style_of(egui::Theme::Dark, style);
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        theme(ui.ctx());

        // Keyboard shortcuts.
        let (undo, redo) = ui.input(|i| {
            (
                i.modifiers.command && i.key_pressed(egui::Key::Z) && !i.modifiers.shift,
                i.modifiers.command && (i.key_pressed(egui::Key::Y) || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
            )
        });
        if undo {
            self.do_undo();
        }
        if redo {
            self.do_redo();
        }

        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading(if self.dirty { "FantasyGenerator •" } else { "FantasyGenerator" });
                ui.label(egui::RichText::new("editor").color(MUTED));
                ui.separator();
                if ui.button("Sample: ARE").clicked() {
                    self.load_sample();
                }
                ui.label("File:");
                ui.add(egui::TextEdit::singleline(&mut self.path_text).desired_width(300.0));
                if ui.button("Open").clicked() {
                    let path = PathBuf::from(self.path_text.trim());
                    self.open(&path);
                }
                if ui.button("Undo").clicked() {
                    self.do_undo();
                }
                if ui.button("Redo").clicked() {
                    self.do_redo();
                }
                if let Some(map) = &self.map {
                    if ui.button("Save copy (.map)").clicked() {
                        let out = if self.path_text.trim().is_empty() {
                            PathBuf::from("ARE.edited.map")
                        } else {
                            PathBuf::from(self.path_text.trim()).with_extension("edited.map")
                        };
                        self.status = match map.save(&out) {
                            Ok(()) => { self.dirty = false; format!("saved {} (round-trip verified; Azgaar reload still to confirm)", out.display()) }
                            Err(e) => format!("save error: {e}"),
                        };
                    }
                    if ui.button("Export PNG").clicked() {
                        let out = PathBuf::from("fantasy-generator-export.png");
                        self.status = match crate::render::render_png(map, self.layers, 1.0, &out) {
                            Ok(()) => format!("exported {}", out.display()),
                            Err(e) => format!("export error: {e}"),
                        };
                    }
                }
            });
            ui.label(egui::RichText::new(&self.status).color(MUTED).small());
        });

        egui::Panel::left("side").default_size(272.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.label(egui::RichText::new("TOOLS").color(MUTED).small());
                ui.horizontal_wrapped(|ui| {
                    for (tool, label) in [
                        (Tool::Select, "Select"),
                        (Tool::PaintKingdom, "Paint kingdom"),
                        (Tool::PaintHeight, "Height"),
                        (Tool::Towns, "Towns"),
                    ] {
                        if ui.selectable_label(self.tool == tool, label).clicked() {
                            self.tool = tool;
                        }
                    }
                });
                if matches!(self.tool, Tool::PaintKingdom | Tool::PaintHeight) {
                    ui.add(egui::Slider::new(&mut self.brush, 5.0..=90.0).text("Brush"));
                }
                if self.tool == Tool::PaintHeight {
                    ui.add(egui::Slider::new(&mut self.height_delta, -12.0..=12.0).text("Raise / lower"));
                }
                ui.separator();
                ui.label(egui::RichText::new("LAYERS").color(MUTED).small());
                ui.checkbox(&mut self.layers.terrain, "Terrain (Islamabad)");
                ui.checkbox(&mut self.layers.kingdoms, "Kingdoms");
                ui.checkbox(&mut self.layers.borders, "Borders");
                ui.checkbox(&mut self.layers.cultures, "Cultures");
                ui.checkbox(&mut self.layers.rivers, "Rivers");
                ui.checkbox(&mut self.layers.routes, "Routes");
                ui.checkbox(&mut self.layers.towns, "Towns");
                ui.checkbox(&mut self.layers.labels, "Labels");
                ui.separator();

                if let Some(map) = &mut self.map {
                    ui.label(egui::RichText::new(format!("KINGDOMS — {}", map.name.to_uppercase())).color(MUTED).small());
                    let stats = map.state_stats();
                    let mut states: Vec<_> = map.active_states().cloned().collect();
                    states.sort_by(|a, b| a.name.cmp(&b.name));
                    for s in &states {
                        let (cells, towns) = stats.get(&s.id).copied().unwrap_or((0, 0));
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                            ui.painter().rect_filled(rect, 3.0, c32(s.color));
                            if ui
                                .selectable_label(self.paint_state == s.id, format!("{} — {cells} cells · {towns} towns", s.name))
                                .clicked()
                            {
                                self.paint_state = s.id;
                                self.hex_text =
                                    format!("#{:02x}{:02x}{:02x}", s.color[0], s.color[1], s.color[2]);
                            }
                        });
                    }
                    ui.separator();
                    ui.label("Selected kingdom name:");
                    if let Some(s) = map.states.iter_mut().find(|s| s.id == self.paint_state) {
                        let resp = ui.text_edit_singleline(&mut s.name);
                        if resp.changed() {
                            s.full_name = s.name.clone();
                        }
                    }
                    ui.label("Colour (hex, exact):");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.hex_text).desired_width(90.0));
                        if ui.button("Apply").clicked() {
                            self.undo.push(map.snapshot());
                            self.redo.clear();
                            let ok = map.set_state_color_hex(self.paint_state, &self.hex_text.clone());
                            self.status = if ok {
                                format!("colour set to {}", self.hex_text)
                            } else {
                                "invalid hex — use #rrggbb".into()
                            };
                        }
                    });

                    ui.separator();
                    ui.label(egui::RichText::new("TOWNS").color(MUTED).small());
                    ui.label("Towns tool: click map to add, click a town to select, drag selected to move.");
                    ui.horizontal(|ui| {
                        ui.label("New town name:");
                        ui.add(egui::TextEdit::singleline(&mut self.new_town_name).desired_width(90.0));
                    });
                    if let Some(id) = self.selected_burg {
                        if let Some(b) = map.burgs.iter_mut().find(|b| b.id == id && !b.removed) {
                            ui.label(format!("Selected: {} (pop {:.1}k)", b.name, b.population));
                            ui.text_edit_singleline(&mut b.name);
                        }
                        if ui.button("Delete selected town").clicked() {
                            self.undo.push(map.snapshot());
                            self.redo.clear();
                            map.delete_burg(id);
                            self.selected_burg = None;
                            self.status = "town deleted (undo available)".into();
                        }
                    }
                    ui.separator();
                    ui.label(
                        egui::RichText::new(format!(
                            "{} towns · {} rivers · {} routes · {} cultures",
                            map.active_burgs().count(),
                            map.rivers.len(),
                            map.routes.len(),
                            map.cultures.iter().filter(|c| c.id != 0).count()
                        ))
                        .color(MUTED)
                        .small(),
                    );
                }
            });
        });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(CHROME))
            .show(ui, |ui| {
                let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
                let rect = response.rect;
                // Atlas parchment sea.
                painter.rect_filled(rect, 0.0, c32(WATER[1]));

                if response.hovered() {
                    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                    if scroll != 0.0 {
                        let old = self.zoom;
                        self.zoom = (self.zoom * (1.0 + scroll * 0.0015)).clamp(0.05, 5.0);
                        if let Some(pos) = response.hover_pos() {
                            let rel = pos - rect.min - self.offset;
                            self.offset -= rel * (self.zoom / old - 1.0);
                        }
                    }
                }
                let panning = self.tool == Tool::Select
                    || ui.input(|i| i.modifiers.shift || i.pointer.middle_down());
                if response.dragged() && panning {
                    self.offset += response.drag_delta();
                }
                if response.drag_stopped() {
                    self.stroke_snapshot_taken = false;
                    self.last_paint_pos = None;
                }

                let Some(map) = &mut self.map else {
                    painter.text(rect.center(), egui::Align2::CENTER_CENTER, "No map loaded", egui::FontId::proportional(20.0), Color32::DARK_GRAY);
                    return;
                };
                let to_screen = |x: f64, y: f64| {
                    Pos2::new(
                        rect.min.x + self.offset.x + x as f32 * self.zoom,
                        rect.min.y + self.offset.y + y as f32 * self.zoom,
                    )
                };
                let to_map = |pos: Pos2| {
                    (
                        ((pos.x - rect.min.x - self.offset.x) / self.zoom) as f64,
                        ((pos.y - rect.min.y - self.offset.y) / self.zoom) as f64,
                    )
                };

                // Tool actions.
                if let Some(pos) = response.interact_pointer_pos() {
                    let (mx, my) = to_map(pos);
                    match self.tool {
                        Tool::PaintKingdom | Tool::PaintHeight => {
                            if response.dragged() || response.clicked() {
                                if !self.stroke_snapshot_taken {
                                    self.undo.push(map.snapshot());
                                    self.redo.clear();
                                    self.stroke_snapshot_taken = true;
                                }
                                // Interpolate stamps along the drag segment.
                                let from = self.last_paint_pos.unwrap_or((mx, my));
                                let dist = ((mx - from.0).powi(2) + (my - from.1).powi(2)).sqrt();
                                let steps = ((dist / (self.brush as f64 * 0.4)).ceil() as usize).clamp(1, 64);
                                let mut changed = 0;
                                for i in 1..=steps {
                                    let t = i as f64 / steps as f64;
                                    let (px, py) = (from.0 + (mx - from.0) * t, from.1 + (my - from.1) * t);
                                    changed += if self.tool == Tool::PaintKingdom {
                                        map.paint(px, py, self.brush as f64, self.paint_state)
                                    } else {
                                        map.paint_height(px, py, self.brush as f64, self.height_delta as f64 / steps as f64)
                                    };
                                }
                                self.last_paint_pos = Some((mx, my));
                                if changed == 0 {
                                    self.status = "no land cells under brush (sea?)".into();
                                }
                                if changed > 0 {
                                    self.dirty = true;
                                    self.status = format!("edited {changed} cells — Undo available");
                                }
                            }
                        }
                        Tool::Towns => {
                            if response.clicked() {
                                // Select nearest town within 14px, else add.
                                let nearest = map
                                    .active_burgs()
                                    .map(|b| (b.id, (b.x - mx).powi(2) + (b.y - my).powi(2)))
                                    .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
                                let threshold = (14.0 / self.zoom as f64).powi(2);
                                if let Some((id, d)) = nearest {
                                    if d <= threshold {
                                        self.selected_burg = Some(id);
                                    } else {
                                        self.undo.push(map.snapshot());
                                        self.redo.clear();
                                        let name = if self.new_town_name.trim().is_empty() {
                                            "Newtown".to_string()
                                        } else {
                                            self.new_town_name.trim().to_string()
                                        };
                                        self.selected_burg = map.add_burg(mx, my, name);
                                        self.status = "town added".into();
                                    }
                                }
                            } else if response.dragged() {
                                if let Some(id) = self.selected_burg {
                                    if !self.stroke_snapshot_taken {
                                        self.undo.push(map.snapshot());
                                        self.redo.clear();
                                        self.stroke_snapshot_taken = true;
                                    }
                                    map.move_burg(id, mx, my);
                                }
                            }
                        }
                        Tool::Select => {
                            if response.clicked() {
                                if let Some(cell) = map.nearest_land_cell(mx, my) {
                                    let state = map.cells[cell].state;
                                    if state != 0 {
                                        self.paint_state = state;
                                        if let Some(s) = map.states.iter().find(|s| s.id == state) {
                                            self.hex_text =
                                                format!("#{:02x}{:02x}{:02x}", s.color[0], s.color[1], s.color[2]);
                                            self.status = format!("selected kingdom {}", s.name);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Terrain + kingdoms / cultures.
                if self.layers.terrain || self.layers.kingdoms || self.layers.cultures {
                    let r = (map.spacing as f32 * 0.98 * self.zoom).max(1.0);
                    let culture_palette: [[u8; 3]; 8] = [
                        [200, 120, 120], [120, 200, 140], [120, 150, 220], [220, 190, 110],
                        [180, 130, 210], [110, 200, 200], [220, 150, 90], [160, 200, 110],
                    ];
                    for cell in &map.cells {
                        if !cell.is_land() {
                            continue;
                        }
                        let pos = to_screen(cell.x, cell.y);
                        if !rect.expand(r).contains(pos) {
                            continue;
                        }
                        let mut color = if self.layers.terrain { terrain_color(cell.height) } else { WATER[2] };
                        if self.layers.cultures && cell.is_land() && cell.culture != 0 {
                            color = culture_palette[(cell.culture as usize) % 8];
                        } else if self.layers.kingdoms && cell.is_land() && cell.state != 0 {
                            if let Some(s) = map.states.iter().find(|s| s.id == cell.state) {
                                color = blend(color, s.color, 0.28);
                            }
                        }
                        if cell.polygon.len() >= 3 {
                            let pts: Vec<Pos2> =
                                cell.polygon.iter().map(|&(x, y)| to_screen(x, y)).collect();
                            painter.add(egui::Shape::convex_polygon(pts, c32(color), Stroke::NONE));
                        } else {
                            painter.circle_filled(pos, r, c32(color));
                        }
                    }
                }
                // Borders.
                if self.layers.borders {
                    for (i, cell) in map.cells.iter().enumerate() {
                        if !cell.is_land() || cell.state == 0 {
                            continue;
                        }
                        for &n in &cell.neighbors {
                            if n <= i {
                                continue;
                            }
                            let other = &map.cells[n];
                            if other.is_land() && other.state != 0 && other.state != cell.state {
                                let mid = to_screen((cell.x + other.x) / 2.0, (cell.y + other.y) / 2.0);
                                painter.circle_filled(mid, 1.3, Color32::from_rgb(45, 40, 35));
                            }
                        }
                    }
                }
                if self.layers.routes {
                    for route in &map.routes {
                        let color = if route.group == "searoutes" {
                            Color32::from_rgb(90, 120, 180)
                        } else {
                            Color32::from_rgb(120, 85, 50)
                        };
                        for pair in route.points.windows(2) {
                            painter.line_segment(
                                [to_screen(pair[0].0, pair[0].1), to_screen(pair[1].0, pair[1].1)],
                                Stroke::new(1.0, color),
                            );
                        }
                    }
                }
                if self.layers.rivers {
                    for river in &map.rivers {
                        let pts: Vec<Pos2> = river
                            .cells
                            .iter()
                            .filter_map(|&c| map.cells.get(c))
                            .map(|c| to_screen(c.x, c.y))
                            .collect();
                        for pair in pts.windows(2) {
                            painter.line_segment([pair[0], pair[1]], Stroke::new(1.3, Color32::from_rgb(60, 110, 190)));
                        }
                    }
                }
                if self.layers.towns {
                    for burg in map.active_burgs() {
                        let pos = to_screen(burg.x, burg.y);
                        let selected = self.selected_burg == Some(burg.id);
                        if burg.capital {
                            painter.circle_filled(pos, 4.0, Color32::BLACK);
                            painter.circle_stroke(pos, 6.0, Stroke::new(1.2, Color32::WHITE));
                        } else {
                            painter.circle_filled(pos, 2.0, Color32::from_gray(35));
                        }
                        if selected {
                            painter.circle_stroke(pos, 9.0, Stroke::new(2.0, ACCENT));
                        }
                        if self.layers.labels && (burg.capital || self.zoom > 0.9) {
                            painter.text(
                                pos + Vec2::new(7.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                &burg.name,
                                egui::FontId::proportional(if burg.capital { 14.0 } else { 11.0 }),
                                Color32::from_gray(25),
                            );
                        }
                    }
                }
                if self.layers.labels {
                    for s in map.active_states() {
                        if let Some(cap) = map.burgs.iter().find(|b| b.id == s.capital_burg) {
                            painter.text(
                                to_screen(cap.x, cap.y) + Vec2::new(0.0, -22.0),
                                egui::Align2::CENTER_CENTER,
                                &s.name,
                                egui::FontId::proportional(24.0),
                                Color32::from_gray(30),
                            );
                        }
                    }
                }
                // Brush preview.
                if matches!(self.tool, Tool::PaintKingdom | Tool::PaintHeight) {
                    if let Some(pos) = response.hover_pos() {
                        painter.circle_stroke(pos, self.brush * self.zoom, Stroke::new(1.5, ACCENT));
                    }
                }
                // Compass + scale.
                let compass = Pos2::new(rect.max.x - 42.0, rect.min.y + 48.0);
                painter.circle_stroke(compass, 26.0, Stroke::new(1.0, Color32::from_gray(70)));
                painter.line_segment([compass + Vec2::new(0.0, 20.0), compass + Vec2::new(0.0, -20.0)], Stroke::new(1.5, Color32::from_gray(40)));
                painter.text(compass + Vec2::new(0.0, -34.0), egui::Align2::CENTER_CENTER, "N", egui::FontId::proportional(15.0), Color32::from_gray(40));
                let bar_y = rect.max.y - 22.0;
                let bar_x = rect.min.x + 22.0;
                let bar_w = 100.0 * self.zoom;
                painter.line_segment([Pos2::new(bar_x, bar_y), Pos2::new(bar_x + bar_w, bar_y)], Stroke::new(2.0, Color32::from_gray(40)));
                painter.text(
                    Pos2::new(bar_x + bar_w / 2.0, bar_y - 12.0),
                    egui::Align2::CENTER_CENTER,
                    "100",
                    egui::FontId::proportional(11.0),
                    Color32::from_gray(40),
                );
            });
    }
}
