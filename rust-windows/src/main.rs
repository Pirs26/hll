#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ballistics;
mod maps;

use ballistics::{
    compute_firing_solution, distance_to_mils, game_to_grid_keypad, game_to_normalized,
    normalized_to_game, Faction, GamePoint, RangeStatus, RingCategory, ShellType,
    DISPERSION_MAX_METERS, MAX_RANGE_METERS, MIN_RANGE_METERS, SHELL_FLIGHT_TIME_SEC,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke,
    TextureHandle, TextureOptions, Vec2,
};
use maps::{find_assets_root, load_embedded_maps, GunData, MapData, SideKey};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::time::Instant;

// Authentic Hell Let Loose dark tactical palette
const BG_DEEP: Color32 = Color32::from_rgb(10, 13, 12);
const BG_PANEL: Color32 = Color32::from_rgb(18, 22, 20);
const BG_CARD: Color32 = Color32::from_rgb(24, 30, 27);
const BORDER_TAC: Color32 = Color32::from_rgba_premultiplied(216, 204, 176, 44);
const GOLD: Color32 = Color32::from_rgb(216, 163, 70);
const GOLD_BRIGHT: Color32 = Color32::from_rgb(244, 190, 68);
const ALLIES_BLUE: Color32 = Color32::from_rgb(75, 143, 226);
const AXIS_RED: Color32 = Color32::from_rgb(201, 74, 63);
const CYAN: Color32 = Color32::from_rgb(56, 189, 248);
const DANGER: Color32 = Color32::from_rgb(239, 68, 68);
const TEXT_MAIN: Color32 = Color32::from_rgb(236, 230, 216);
const TEXT_MUTED: Color32 = Color32::from_rgb(154, 148, 133);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    MapSelect,
    SideSelect,
    GunSelect,
    Tactical,
}

#[derive(Clone)]
struct SavedTarget {
    id: u64,
    name: String,
    point: GamePoint,
}

struct ActiveShell {
    #[allow(dead_code)]
    id: u64,
    label: String,
    shell_type: ShellType,
    fired_at: Instant,
    duration_sec: f32,
}

struct LayerConfig {
    grid: bool,
    strongpoints: bool,
    range_arcs: bool,
    shell_radii: bool,
    probability_rings: bool,
    danger_close: bool,
    enemy_guns: bool,
}

impl Default for LayerConfig {
    fn default() -> Self {
        Self {
            grid: true,
            strongpoints: true,
            range_arcs: true,
            shell_radii: true,
            probability_rings: true,
            danger_close: true,
            enemy_guns: false,
        }
    }
}

struct HllArtyApp {
    maps: Vec<MapData>,
    assets_root: Option<PathBuf>,

    screen: Screen,
    front_filter: String,
    search_query: String,

    selected_map_idx: Option<usize>,
    selected_side: Option<SideKey>,
    active_gun_id: Option<String>,
    shell_type: ShellType,

    target: Option<GamePoint>,
    crosshair_mode: bool,
    placing_custom_gun: bool,
    legend_open: bool,

    // Map viewport pan/zoom in map-normalized space [0..1]
    zoom: f32,
    pan_center: Vec2, // normalized [0..1, 0..1] at center of viewport
    last_map_rect: Option<Rect>,

    // Custom guns & saved targets per map key
    custom_guns: HashMap<(String, SideKey), Vec<GunData>>,
    saved_targets: HashMap<String, Vec<SavedTarget>>,
    pin_name_input: String,
    next_id: u64,

    // Active timers
    shells_in_flight: Vec<ActiveShell>,

    // Side panels / modal windows
    show_manual_calc: bool,
    show_layers_panel: bool,
    show_saved_panel: bool,
    manual_faction: Faction,
    manual_dist_input: String,
    layers: LayerConfig,

    // GPU Textures cache
    map_textures: HashMap<String, TextureHandle>,
    thumb_textures: HashMap<String, TextureHandle>,
    load_errors: HashMap<String, String>,
}

impl HllArtyApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_hll_style(&cc.egui_ctx);
        let maps = load_embedded_maps();
        let assets_root = find_assets_root();

        Self {
            maps,
            assets_root,
            screen: Screen::MapSelect,
            front_filter: "ALL".to_string(),
            search_query: String::new(),
            selected_map_idx: None,
            selected_side: None,
            active_gun_id: None,
            shell_type: ShellType::He,
            target: None,
            crosshair_mode: false,
            placing_custom_gun: false,
            legend_open: true,
            zoom: 1.0,
            pan_center: Vec2::new(0.5, 0.5),
            last_map_rect: None,
            custom_guns: HashMap::new(),
            saved_targets: HashMap::new(),
            pin_name_input: String::new(),
            next_id: 1,
            shells_in_flight: Vec::new(),
            show_manual_calc: false,
            show_layers_panel: false,
            show_saved_panel: false,
            manual_faction: Faction::Us,
            manual_dist_input: "800".to_string(),
            layers: LayerConfig::default(),
            map_textures: HashMap::new(),
            thumb_textures: HashMap::new(),
            load_errors: HashMap::new(),
        }
    }

    fn current_map(&self) -> Option<&MapData> {
        self.selected_map_idx.and_then(|i| self.maps.get(i))
    }

    fn all_friendly_guns(&self) -> Vec<GunData> {
        let (Some(map), Some(side)) = (self.current_map(), self.selected_side) else {
            return Vec::new();
        };
        let mut guns = map.side(side).guns.clone();
        if let Some(customs) = self.custom_guns.get(&(map.key.clone(), side)) {
            guns.extend(customs.iter().cloned());
        }
        guns
    }

    fn active_gun(&self) -> Option<GunData> {
        let guns = self.all_friendly_guns();
        if guns.is_empty() {
            return None;
        }
        if let Some(ref id) = self.active_gun_id {
            if let Some(found) = guns.iter().find(|g| &g.id == id) {
                return Some(found.clone());
            }
        }
        Some(guns[0].clone())
    }

    fn ensure_texture(
        &mut self,
        ctx: &egui::Context,
        rel_path: &str,
        is_thumb: bool,
    ) -> Option<TextureHandle> {
        let cache = if is_thumb {
            &self.thumb_textures
        } else {
            &self.map_textures
        };
        if let Some(tex) = cache.get(rel_path) {
            return Some(tex.clone());
        }
        if self.load_errors.contains_key(rel_path) {
            return None;
        }

        let Some(ref root) = self.assets_root else {
            self.load_errors
                .insert(rel_path.to_string(), "Assets folder not found".to_string());
            return None;
        };

        let full_path = root.join(rel_path);
        match load_color_image(&full_path) {
            Ok(color_img) => {
                let handle = ctx.load_texture(rel_path, color_img, TextureOptions::LINEAR);
                if is_thumb {
                    self.thumb_textures
                        .insert(rel_path.to_string(), handle.clone());
                } else {
                    self.map_textures
                        .insert(rel_path.to_string(), handle.clone());
                }
                Some(handle)
            }
            Err(err) => {
                self.load_errors.insert(rel_path.to_string(), err);
                None
            }
        }
    }

    fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.pan_center = Vec2::new(0.5, 0.5);
    }

    fn add_custom_gun(&mut self, pt: GamePoint) {
        let (Some(map), Some(side)) = (self.current_map(), self.selected_side) else {
            return;
        };
        let key = (map.key.clone(), side);
        let entry = self.custom_guns.entry(key).or_default();
        let num = entry.len() + 1;
        let id = format!("CUSTOM_{}", self.next_id);
        self.next_id += 1;
        entry.push(GunData {
            id: id.clone(),
            index: num - 1,
            short_label: format!("C{num}"),
            label: format!("Custom Gun {num}"),
            game_x: pt.game_x.round(),
            game_y: pt.game_y.round(),
            is_custom: true,
        });
        self.active_gun_id = Some(id);
        self.placing_custom_gun = false;
    }

    fn fire_shell_timer(&mut self, grid_label: String) {
        let id = self.next_id;
        self.next_id += 1;
        self.shells_in_flight.push(ActiveShell {
            id,
            label: grid_label,
            shell_type: self.shell_type,
            fired_at: Instant::now(),
            duration_sec: SHELL_FLIGHT_TIME_SEC,
        });
        if self.shells_in_flight.len() > 8 {
            self.shells_in_flight.remove(0);
        }
    }

    fn draw_step_tracker(&self, ui: &mut egui::Ui, current_step: u8) {
        ui.horizontal(|ui| {
            let steps = [
                (1, "01 MAP"),
                (2, "02 SIDE"),
                (3, "03 GUN"),
                (4, "04 FIRE"),
            ];
            for (idx, (num, label)) in steps.iter().enumerate() {
                if idx > 0 {
                    ui.label(RichText::new("›").color(TEXT_MUTED));
                }
                let color = if *num == current_step {
                    GOLD_BRIGHT
                } else if *num < current_step {
                    TEXT_MAIN
                } else {
                    Color32::from_rgb(100, 96, 86)
                };
                ui.label(RichText::new(*label).strong().size(13.0).color(color));
            }
        });
    }

    // ==================== STEP 1: MAP SELECTION ====================
    fn ui_map_select(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("map_header")
            .frame(egui::Frame::new().fill(BG_PANEL).inner_margin(14.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("HELL LET LOOSE").size(11.0).strong().color(GOLD));
                        ui.label(
                            RichText::new("ARTILLERY FIRE SUPPORT — SELECT BATTLEFIELD")
                                .size(22.0)
                                .strong()
                                .color(TEXT_MAIN),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.draw_step_tracker(ui, 1);
                    });
                });

                // Resume banner if battery already configured
                if let (Some(map), Some(side), Some(gun)) = (
                    self.current_map().cloned(),
                    self.selected_side,
                    self.active_gun(),
                ) {
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .fill(Color32::from_rgba_premultiplied(216, 163, 70, 28))
                        .stroke(Stroke::new(1.0_f32, GOLD))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "ACTIVE BATTERY:  {} · {} · {}",
                                        map.name,
                                        map.side(side).name,
                                        gun.label
                                    ))
                                    .strong()
                                    .color(TEXT_MAIN),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("RESUME ›")
                                                        .strong()
                                                        .color(BG_DEEP),
                                                )
                                                .fill(GOLD_BRIGHT),
                                            )
                                            .clicked()
                                        {
                                            self.screen = Screen::Tactical;
                                        }
                                    },
                                );
                            });
                        });
                }

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search_query)
                            .hint_text("Search battlefield (e.g. Carentan, Kursk, Omaha)...")
                            .desired_width(280.0),
                    );
                    for (key, label) in [
                        ("ALL", "ALL (21)"),
                        ("Western Front", "WESTERN"),
                        ("Eastern Front", "EASTERN"),
                        ("North Africa", "NORTH AFRICA"),
                    ] {
                        let active = self.front_filter == key;
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .strong()
                                .color(if active { GOLD_BRIGHT } else { TEXT_MUTED }),
                        )
                        .fill(if active {
                            Color32::from_rgba_premultiplied(216, 163, 70, 42)
                        } else {
                            BG_CARD
                        })
                        .stroke(Stroke::new(1.0_f32, if active { GOLD } else { BORDER_TAC }));
                        if ui.add(btn).clicked() {
                            self.front_filter = key.to_string();
                        }
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_DEEP).inner_margin(14.0))
            .show(ctx, |ui| {
                let q = self.search_query.trim().to_ascii_lowercase();
                let filtered: Vec<usize> = self
                    .maps
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| {
                        if self.front_filter != "ALL" && m.front != self.front_filter {
                            return false;
                        }
                        if q.is_empty() {
                            return true;
                        }
                        m.name.to_ascii_lowercase().contains(&q)
                            || m.front.to_ascii_lowercase().contains(&q)
                            || m.sides.allies.name.to_ascii_lowercase().contains(&q)
                            || m.sides.axis.name.to_ascii_lowercase().contains(&q)
                    })
                    .map(|(i, _)| i)
                    .collect();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    let avail_w = ui.available_width();
                    let cols = ((avail_w / 240.0).floor() as usize).clamp(2, 5);
                    let spacing = 10.0;
                    let card_w = (avail_w - spacing * (cols as f32 - 1.0)) / cols as f32;
                    let card_h = 132.0;

                    for chunk in filtered.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = spacing;
                            for &idx in chunk {
                                let map_clone = self.maps[idx].clone();
                                let thumb = self.ensure_texture(ctx, &map_clone.thumb, true);
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(card_w, card_h),
                                    Sense::click(),
                                );

                                let painter = ui.painter_at(rect);
                                painter.rect_filled(rect, 3.0, BG_CARD);
                                if let Some(tex) = thumb {
                                    painter.image(
                                        tex.id(),
                                        rect,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 130),
                                    );
                                }
                                // Dark tactical readability overlay
                                painter.rect_filled(
                                    Rect::from_min_max(
                                        Pos2::new(rect.left(), rect.top() + card_h * 0.35),
                                        rect.max,
                                    ),
                                    0.0,
                                    Color32::from_rgba_unmultiplied(10, 13, 12, 210),
                                );
                                painter.rect_stroke(
                                    rect,
                                    3.0,
                                    Stroke::new(
                                        if resp.hovered() { 1.8 } else { 1.0_f32 },
                                        if resp.hovered() { GOLD_BRIGHT } else { BORDER_TAC },
                                    ),
                                    egui::StrokeKind::Inside,
                                );

                                painter.text(
                                    Pos2::new(rect.left() + 10.0, rect.bottom() - 56.0),
                                    Align2::LEFT_TOP,
                                    map_clone.front.to_ascii_uppercase(),
                                    FontId::proportional(10.5),
                                    GOLD,
                                );
                                painter.text(
                                    Pos2::new(rect.left() + 10.0, rect.bottom() - 40.0),
                                    Align2::LEFT_TOP,
                                    map_clone.name.to_ascii_uppercase(),
                                    FontId::proportional(17.5),
                                    TEXT_MAIN,
                                );
                                painter.text(
                                    Pos2::new(rect.left() + 10.0, rect.bottom() - 18.0),
                                    Align2::LEFT_TOP,
                                    format!(
                                        "{} vs {}",
                                        map_clone.sides.allies.name, map_clone.sides.axis.name
                                    ),
                                    FontId::proportional(11.0),
                                    TEXT_MUTED,
                                );

                                if resp.clicked() {
                                    let changed = self.selected_map_idx != Some(idx);
                                    self.selected_map_idx = Some(idx);
                                    if changed {
                                        self.target = None;
                                        self.active_gun_id = None;
                                        self.reset_view();
                                    }
                                    self.screen = Screen::SideSelect;
                                }
                            }
                        });
                        ui.add_space(spacing);
                    }
                });
            });
    }

    // ==================== STEP 2: SIDE SELECTION ====================
    fn ui_side_select(&mut self, ctx: &egui::Context) {
        let Some(map) = self.current_map().cloned() else {
            self.screen = Screen::MapSelect;
            return;
        };

        egui::TopBottomPanel::top("side_header")
            .frame(egui::Frame::new().fill(BG_PANEL).inner_margin(14.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("‹ MAPS").strong()).clicked() {
                        self.screen = Screen::MapSelect;
                    }
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("STEP 02 · DEPLOYMENT").size(11.0).strong().color(GOLD));
                        ui.label(
                            RichText::new(format!("{} — SELECT SIDE", map.name.to_ascii_uppercase()))
                                .size(22.0)
                                .strong()
                                .color(TEXT_MAIN),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.draw_step_tracker(ui, 2);
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_DEEP).inner_margin(24.0))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(
                            "CHOOSE YOUR FACTION TO LOAD ITS ARTILLERY BATTERY & BALLISTIC TABLE",
                        )
                        .color(TEXT_MUTED)
                        .size(13.0),
                    );
                });
                ui.add_space(20.0);

                ui.columns(2, |cols| {
                    for (col_idx, side_key) in [(0, SideKey::Allies), (1, SideKey::Axis)] {
                        let side = map.side(side_key);
                        let faction = Faction::from_str_key(&side.faction);
                        let (max_mil, min_mil) = faction.mil_bounds();
                        let accent = if side_key == SideKey::Allies {
                            ALLIES_BLUE
                        } else {
                            AXIS_RED
                        };

                        cols[col_idx].vertical_centered_justified(|ui| {
                            let frame = egui::Frame::new()
                                .fill(BG_CARD)
                                .stroke(Stroke::new(2.0_f32, accent))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(22.0);
                            frame.show(ui, |ui| {
                                ui.label(
                                    RichText::new(if side_key == SideKey::Allies {
                                        "ALLIED FORCES"
                                    } else {
                                        "AXIS FORCES"
                                    })
                                    .strong()
                                    .color(accent)
                                    .size(13.0),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&side.name)
                                        .strong()
                                        .size(28.0)
                                        .color(TEXT_MAIN),
                                );
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(format!("Weapon: {}", faction.gun_name()))
                                        .color(TEXT_MUTED),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "Ballistics: {max_mil}–{min_mil} MIL (100–1,600m)"
                                    ))
                                    .monospace()
                                    .color(TEXT_MAIN),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "HQ Battery: {} Static Guns",
                                        side.guns.len()
                                    ))
                                    .color(TEXT_MUTED),
                                );
                                ui.add_space(16.0);
                                if ui
                                    .add_sized(
                                        Vec2::new(ui.available_width(), 40.0),
                                        egui::Button::new(
                                            RichText::new(format!("DEPLOY AS {} ›", side.name))
                                                .strong()
                                                .size(15.0)
                                                .color(BG_DEEP),
                                        )
                                        .fill(GOLD_BRIGHT),
                                    )
                                    .clicked()
                                {
                                    let changed = self.selected_side != Some(side_key);
                                    self.selected_side = Some(side_key);
                                    self.manual_faction = faction;
                                    if changed {
                                        self.active_gun_id =
                                            side.guns.first().map(|g| g.id.clone());
                                    }
                                    self.screen = Screen::GunSelect;
                                }
                            });
                        });
                    }
                });
            });
    }

    // ==================== STEP 3: GUN SELECTION ====================
    fn ui_gun_select(&mut self, ctx: &egui::Context) {
        let (Some(map), Some(side_key)) = (self.current_map().cloned(), self.selected_side) else {
            self.screen = Screen::MapSelect;
            return;
        };
        let side = map.side(side_key);
        let faction = Faction::from_str_key(&side.faction);
        let (max_mil, min_mil) = faction.mil_bounds();
        let accent = if side_key == SideKey::Allies {
            ALLIES_BLUE
        } else {
            AXIS_RED
        };

        egui::TopBottomPanel::top("gun_header")
            .frame(egui::Frame::new().fill(BG_PANEL).inner_margin(14.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("‹ SIDE").strong()).clicked() {
                        self.screen = Screen::SideSelect;
                    }
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} · {}",
                                map.name.to_ascii_uppercase(),
                                side.name
                            ))
                            .size(11.0)
                            .strong()
                            .color(accent),
                        );
                        ui.label(
                            RichText::new("SELECT ARTILLERY GUN")
                                .size(22.0)
                                .strong()
                                .color(TEXT_MAIN),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.draw_step_tracker(ui, 3);
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_DEEP).inner_margin(20.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_max_width(760.0);

                    egui::Frame::new()
                        .fill(BG_PANEL)
                        .stroke(Stroke::new(1.0_f32, GOLD))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(12.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(faction.gun_name())
                                            .strong()
                                            .size(17.0)
                                            .color(TEXT_MAIN),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} · Static Artillery Range 100m – 1,600m",
                                            side.name
                                        ))
                                        .color(TEXT_MUTED),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!("{max_mil}–{min_mil} MIL"))
                                                .monospace()
                                                .strong()
                                                .color(GOLD_BRIGHT),
                                        );
                                    },
                                );
                            });
                        });

                    ui.add_space(14.0);
                    ui.label(
                        RichText::new("STATIC HQ ARTILLERY POSITIONS")
                            .strong()
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(6.0);

                    for gun in &side.guns {
                        let grid = game_to_grid_keypad(
                            GamePoint {
                                game_x: gun.game_x,
                                game_y: gun.game_y,
                            },
                            &map,
                        );
                        egui::Frame::new()
                            .fill(BG_CARD)
                            .stroke(Stroke::new(1.0_f32, BORDER_TAC))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(12.0)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&gun.short_label)
                                            .strong()
                                            .size(18.0)
                                            .color(accent),
                                    );
                                    ui.add_space(10.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(&gun.label)
                                                .strong()
                                                .size(16.0)
                                                .color(TEXT_MAIN),
                                        );
                                        ui.label(
                                            RichText::new(format!("GRID {grid} · HQ BATTERY"))
                                                .monospace()
                                                .size(12.0)
                                                .color(TEXT_MUTED),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("SELECT ›")
                                                            .strong()
                                                            .color(BG_DEEP),
                                                    )
                                                    .fill(GOLD_BRIGHT),
                                                )
                                                .clicked()
                                            {
                                                self.active_gun_id = Some(gun.id.clone());
                                                self.placing_custom_gun = false;
                                                self.screen = Screen::Tactical;
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(6.0);
                    }

                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("BUILDABLE / CUSTOM STATIC GUNS (UPDATE 19+)")
                            .strong()
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(6.0);

                    let customs = self
                        .custom_guns
                        .get(&(map.key.clone(), side_key))
                        .cloned()
                        .unwrap_or_default();
                    let mut remove_id: Option<String> = None;
                    for cg in &customs {
                        let grid = game_to_grid_keypad(
                            GamePoint {
                                game_x: cg.game_x,
                                game_y: cg.game_y,
                            },
                            &map,
                        );
                        egui::Frame::new()
                            .fill(BG_CARD)
                            .stroke(Stroke::new(1.0_f32, GOLD))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(10.0)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&cg.short_label)
                                            .strong()
                                            .size(17.0)
                                            .color(GOLD_BRIGHT),
                                    );
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(&cg.label).strong().color(TEXT_MAIN));
                                        ui.label(
                                            RichText::new(format!("GRID {grid} · CUSTOM GUN"))
                                                .monospace()
                                                .size(11.5)
                                                .color(TEXT_MUTED),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.button("SELECT ›").clicked() {
                                                self.active_gun_id = Some(cg.id.clone());
                                                self.placing_custom_gun = false;
                                                self.screen = Screen::Tactical;
                                            }
                                            if ui
                                                .button(RichText::new("✕").color(DANGER))
                                                .clicked()
                                            {
                                                remove_id = Some(cg.id.clone());
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(5.0);
                    }
                    if let Some(id) = remove_id {
                        if let Some(list) = self.custom_guns.get_mut(&(map.key.clone(), side_key)) {
                            list.retain(|g| g.id != id);
                        }
                    }

                    if ui
                        .add_sized(
                            Vec2::new(ui.available_width(), 38.0),
                            egui::Button::new(
                                RichText::new("+ PLACE CUSTOM STATIC GUN ON MAP")
                                    .strong()
                                    .color(GOLD_BRIGHT),
                            )
                            .fill(Color32::from_rgba_premultiplied(216, 163, 70, 22))
                            .stroke(Stroke::new(1.0_f32, GOLD)),
                        )
                        .clicked()
                    {
                        self.placing_custom_gun = true;
                        self.screen = Screen::Tactical;
                    }
                });
            });
    }

    // ==================== STEP 4: TACTICAL MAP & FIRING HUD ====================
    fn ui_tactical(&mut self, ctx: &egui::Context) {
        let (Some(map), Some(side_key), Some(active_gun)) = (
            self.current_map().cloned(),
            self.selected_side,
            self.active_gun(),
        ) else {
            self.screen = Screen::MapSelect;
            return;
        };

        let side = map.side(side_key).clone();
        let faction = Faction::from_str_key(&side.faction);
        let accent = if side_key == SideKey::Allies {
            ALLIES_BLUE
        } else {
            AXIS_RED
        };

        // Prune expired splashed timers (keep splash alert visible for 3s)
        let now = Instant::now();
        self.shells_in_flight
            .retain(|s| now.duration_since(s.fired_at).as_secs_f32() < s.duration_sec + 3.0);
        if !self.shells_in_flight.is_empty() {
            ctx.request_repaint();
        }

        // --- TOP BREADCRUMB & TOOL BAR ---
        egui::TopBottomPanel::top("tac_top")
            .frame(egui::Frame::new().fill(BG_PANEL).inner_margin(8.0))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(RichText::new(map.name.to_ascii_uppercase()).strong())
                        .on_hover_text("Change Map (Step 1)")
                        .clicked()
                    {
                        self.screen = Screen::MapSelect;
                    }
                    ui.label(RichText::new("›").color(TEXT_MUTED));
                    if ui
                        .add(
                            egui::Button::new(RichText::new(&side.name).strong().color(accent))
                                .stroke(Stroke::new(1.0_f32, accent)),
                        )
                        .on_hover_text("Change Side (Step 2)")
                        .clicked()
                    {
                        self.screen = Screen::SideSelect;
                    }
                    ui.label(RichText::new("›").color(TEXT_MUTED));
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(&active_gun.label)
                                    .strong()
                                    .color(GOLD_BRIGHT),
                            )
                            .stroke(Stroke::new(1.0_f32, GOLD)),
                        )
                        .on_hover_text("Change Artillery Gun (Step 3)")
                        .clicked()
                    {
                        self.screen = Screen::GunSelect;
                    }

                    ui.separator();

                    // Shell Type Toggle (HE vs Smoke)
                    for (st, lbl, dot) in [
                        (ShellType::He, "HE · 3M", DANGER),
                        (ShellType::Smoke, "SMOKE · 5M", Color32::from_rgb(203, 213, 225)),
                    ] {
                        let active = self.shell_type == st;
                        let btn = egui::Button::new(
                            RichText::new(format!("● {lbl}"))
                                .strong()
                                .color(if active { GOLD_BRIGHT } else { dot }),
                        )
                        .fill(if active {
                            Color32::from_rgba_premultiplied(244, 190, 68, 45)
                        } else {
                            BG_CARD
                        })
                        .stroke(Stroke::new(1.0_f32, if active { GOLD_BRIGHT } else { BORDER_TAC }));
                        if ui.add(btn).clicked() {
                            self.shell_type = st;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .selectable_label(self.show_manual_calc, "MANUAL CALC")
                            .clicked()
                        {
                            self.manual_faction = faction;
                            self.show_manual_calc = !self.show_manual_calc;
                        }
                        if ui
                            .selectable_label(self.show_layers_panel, "LAYERS & RADII")
                            .clicked()
                        {
                            self.show_layers_panel = !self.show_layers_panel;
                        }
                        let saved_cnt = self
                            .saved_targets
                            .get(&map.key)
                            .map(|v| v.len())
                            .unwrap_or(0);
                        if ui
                            .selectable_label(
                                self.show_saved_panel,
                                format!("SAVED ({saved_cnt})"),
                            )
                            .clicked()
                        {
                            self.show_saved_panel = !self.show_saved_panel;
                        }
                    });
                });
            });

        // Compute active target point (live center in Crosshair Mode, else clicked target)
        let active_point = if self.crosshair_mode {
            Some(normalized_to_game(
                self.pan_center.x as f64,
                self.pan_center.y as f64,
                &map,
            ))
        } else {
            self.target
        };

        // --- BOTTOM STICKY FIRING SOLUTION HUD ---
        egui::TopBottomPanel::bottom("tac_hud")
            .frame(egui::Frame::new().fill(BG_PANEL).inner_margin(10.0))
            .show(ctx, |ui| {
                let sol = active_point.map(|pt| {
                    compute_firing_solution(
                        GamePoint {
                            game_x: active_gun.game_x,
                            game_y: active_gun.game_y,
                        },
                        pt,
                        faction,
                    )
                });
                let grid_str = active_point
                    .map(|pt| game_to_grid_keypad(pt, &map))
                    .unwrap_or_else(|| "---".to_string());

                ui.horizontal(|ui| {
                    // ELEVATION MIL BOX
                    egui::Frame::new()
                        .fill(BG_DEEP)
                        .stroke(Stroke::new(1.0_f32, BORDER_TAC))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(egui::Margin::symmetric(14, 6))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("ELEVATION").size(10.5).color(TEXT_MUTED));
                                let (val_str, col) = match sol {
                                    Some(s) if s.mils.is_some() => {
                                        (format!("{} MIL", s.mils.unwrap()), GOLD_BRIGHT)
                                    }
                                    Some(_) => ("OUT OF RANGE".to_string(), DANGER),
                                    None => ("--- MIL".to_string(), TEXT_MUTED),
                                };
                                ui.label(
                                    RichText::new(val_str)
                                        .monospace()
                                        .strong()
                                        .size(28.0)
                                        .color(col),
                                );
                            });
                        });

                    // BEARING DEG BOX
                    egui::Frame::new()
                        .fill(BG_DEEP)
                        .stroke(Stroke::new(1.0_f32, BORDER_TAC))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(egui::Margin::symmetric(14, 6))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("BEARING").size(10.5).color(TEXT_MUTED));
                                let b_str = match sol {
                                    Some(s) => format!("{:03}°", s.bearing_deg),
                                    None => "---°".to_string(),
                                };
                                ui.label(
                                    RichText::new(b_str)
                                        .monospace()
                                        .strong()
                                        .size(28.0)
                                        .color(CYAN),
                                );
                            });
                        });

                    // DISTANCE / GRID / TIME BOX
                    egui::Frame::new()
                        .fill(BG_DEEP)
                        .stroke(Stroke::new(1.0_f32, BORDER_TAC))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                let dist_txt = sol
                                    .map(|s| format!("{} m", s.distance_meters))
                                    .unwrap_or_else(|| "---".to_string());
                                ui.label(
                                    RichText::new(format!("DIST:  {dist_txt}"))
                                        .monospace()
                                        .size(13.0)
                                        .color(TEXT_MAIN),
                                );
                                ui.label(
                                    RichText::new(format!("GRID:  {grid_str}"))
                                        .monospace()
                                        .size(13.0)
                                        .color(TEXT_MAIN),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "FLIGHT: {:.1}s  ({})",
                                        SHELL_FLIGHT_TIME_SEC,
                                        self.shell_type.short_name()
                                    ))
                                    .monospace()
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                                );
                            });
                        });

                    // FIRE TIMER BUTTON
                    let can_fire = sol.map(|s| s.mils.is_some()).unwrap_or(false);
                    if ui
                        .add_enabled(
                            can_fire,
                            egui::Button::new(
                                RichText::new("FIRE\n24.5s")
                                    .strong()
                                    .size(16.0)
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(168, 44, 36))
                            .min_size(Vec2::new(78.0, 56.0)),
                        )
                        .clicked()
                    {
                        self.fire_shell_timer(grid_str.clone());
                    }

                    // Quick Pin / Clear / Crosshair Lock
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(self.target.is_some(), egui::Button::new("CLEAR"))
                            .clicked()
                        {
                            self.target = None;
                        }
                        if self.crosshair_mode {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("LOCK RETICLE")
                                            .strong()
                                            .color(BG_DEEP),
                                    )
                                    .fill(GOLD_BRIGHT),
                                )
                                .clicked()
                            {
                                self.target = active_point;
                                self.crosshair_mode = false;
                            }
                        }
                        if ui
                            .add_enabled(self.target.is_some(), egui::Button::new("★ PIN TARGET"))
                            .clicked()
                        {
                            if let Some(pt) = self.target {
                                let label = if self.pin_name_input.trim().is_empty() {
                                    format!("Target {grid_str}")
                                } else {
                                    self.pin_name_input.trim().to_string()
                                };
                                let id = self.next_id;
                                self.next_id += 1;
                                self.saved_targets
                                    .entry(map.key.clone())
                                    .or_default()
                                    .push(SavedTarget {
                                        id,
                                        name: label,
                                        point: pt,
                                    });
                                self.pin_name_input.clear();
                            }
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.pin_name_input)
                                .hint_text("Pin label...")
                                .desired_width(110.0),
                        );
                    });
                });

                if let Some(s) = sol {
                    if s.status != RangeStatus::InRange {
                        ui.add_space(4.0);
                        let msg = match s.status {
                            RangeStatus::TooClose => format!(
                                "⚠ TARGET TOO CLOSE ({}m < 100m MIN RANGE)",
                                s.distance_meters
                            ),
                            RangeStatus::TooFar => format!(
                                "⚠ TARGET OUT OF RANGE ({}m > 1,600m MAX RANGE)",
                                s.distance_meters
                            ),
                            RangeStatus::InRange => String::new(),
                        };
                        ui.label(RichText::new(msg).strong().color(DANGER));
                    }
                }

                // ALL-GUNS LIVE COMPARISON STRIP
                ui.add_space(6.0);
                let friendly_guns = self.all_friendly_guns();
                egui::ScrollArea::horizontal()
                    .id_salt("gun_strip_scroll")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for g in &friendly_guns {
                                let is_active = g.id == active_gun.id;
                                let summary = if let Some(pt) = active_point {
                                    let s = compute_firing_solution(
                                        GamePoint {
                                            game_x: g.game_x,
                                            game_y: g.game_y,
                                        },
                                        pt,
                                        faction,
                                    );
                                    match s.mils {
                                        Some(m) => format!("{}  |  {} MIL · {}°", g.short_label, m, s.bearing_deg),
                                        None => format!("{}  |  OUT", g.short_label),
                                    }
                                } else {
                                    format!("{}  |  ---", g.short_label)
                                };
                                let btn = egui::Button::new(
                                    RichText::new(summary).monospace().size(12.0).color(
                                        if is_active { GOLD_BRIGHT } else { TEXT_MAIN },
                                    ),
                                )
                                .fill(if is_active {
                                    Color32::from_rgba_premultiplied(244, 190, 68, 36)
                                } else {
                                    BG_CARD
                                })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if is_active { GOLD_BRIGHT } else { BORDER_TAC },
                                ));
                                if ui.add(btn).clicked() {
                                    self.active_gun_id = Some(g.id.clone());
                                }
                            }
                        });
                    });
            });

        // --- OPTIONAL SIDE PANEL: LAYERS & SHELL RADII ---
        if self.show_layers_panel {
            egui::SidePanel::right("layers_panel")
                .default_width(310.0)
                .frame(egui::Frame::new().fill(BG_PANEL).inner_margin(12.0))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label(
                            RichText::new("TACTICAL LAYERS & SHELL RADII")
                                .strong()
                                .size(15.0)
                                .color(GOLD_BRIGHT),
                        );
                        ui.separator();
                        ui.checkbox(&mut self.layers.grid, "A–J / 1–10 Grid & Keypad");
                        ui.checkbox(&mut self.layers.strongpoints, "Warfare Strongpoints");
                        ui.checkbox(&mut self.layers.range_arcs, "Gun Min (100m) / Max (1600m) Range");
                        ui.checkbox(&mut self.layers.shell_radii, "Shell Damage / Effect Radii");
                        ui.checkbox(
                            &mut self.layers.probability_rings,
                            "Impact Probability Rings (50% / 100%)",
                        );
                        ui.checkbox(
                            &mut self.layers.danger_close,
                            "Danger Close / Max Envelope (50m)",
                        );
                        ui.checkbox(
                            &mut self.layers.enemy_guns,
                            "Enemy HQ Guns (Counter-Battery)",
                        );

                        ui.add_space(12.0);
                        for st in [ShellType::He, ShellType::Smoke] {
                            egui::Frame::new()
                                .fill(BG_DEEP)
                                .stroke(Stroke::new(1.0_f32, BORDER_TAC))
                                .corner_radius(CornerRadius::same(3))
                                .inner_margin(8.0)
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} ({} MUN · {:.1}s)",
                                            st.full_name(),
                                            st.munitions_cost(),
                                            SHELL_FLIGHT_TIME_SEC
                                        ))
                                        .strong()
                                        .color(GOLD_BRIGHT),
                                    );
                                    ui.label(
                                        RichText::new(st.summary_line())
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                    ui.add_space(4.0);
                                    for r in st.rings() {
                                        let c = Color32::from_rgba_unmultiplied(
                                            r.stroke_rgba[0],
                                            r.stroke_rgba[1],
                                            r.stroke_rgba[2],
                                            255,
                                        );
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("●").color(c));
                                            ui.label(RichText::new(r.label).size(12.0));
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{:.1}m",
                                                            r.radius_meters
                                                        ))
                                                        .monospace()
                                                        .strong(),
                                                    );
                                                },
                                            );
                                        });
                                        ui.label(
                                            RichText::new(format!("   {}", r.note))
                                                .size(10.5)
                                                .color(TEXT_MUTED),
                                        );
                                    }
                                });
                            ui.add_space(8.0);
                        }
                    });
                });
        }

        // --- OPTIONAL SIDE PANEL: SAVED TARGETS ---
        if self.show_saved_panel {
            egui::SidePanel::left("saved_panel")
                .default_width(250.0)
                .frame(egui::Frame::new().fill(BG_PANEL).inner_margin(12.0))
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(format!("SAVED TARGETS — {}", map.name.to_ascii_uppercase()))
                            .strong()
                            .color(GOLD_BRIGHT),
                    );
                    ui.separator();
                    let list = self
                        .saved_targets
                        .get(&map.key)
                        .cloned()
                        .unwrap_or_default();
                    if list.is_empty() {
                        ui.label(
                            RichText::new(
                                "No pinned targets yet.\nClick a target on the map and press ★ PIN TARGET.",
                            )
                            .color(TEXT_MUTED),
                        );
                    }
                    let mut del_id: Option<u64> = None;
                    for st in list {
                        let s = compute_firing_solution(
                            GamePoint {
                                game_x: active_gun.game_x,
                                game_y: active_gun.game_y,
                            },
                            st.point,
                            faction,
                        );
                        let g = game_to_grid_keypad(st.point, &map);
                        egui::Frame::new()
                            .fill(BG_CARD)
                            .stroke(Stroke::new(1.0_f32, BORDER_TAC))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(8.0)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        if ui
                                            .link(RichText::new(&st.name).strong().color(GOLD_BRIGHT))
                                            .clicked()
                                        {
                                            self.target = Some(st.point);
                                            self.crosshair_mode = false;
                                            let (nx, ny) = game_to_normalized(st.point, &map);
                                            self.pan_center = Vec2::new(nx as f32, ny as f32);
                                            self.zoom = self.zoom.max(2.6);
                                        }
                                        let m_txt = s
                                            .mils
                                            .map(|m| format!("{m} MIL · {}° · {}m", s.bearing_deg, s.distance_meters))
                                            .unwrap_or_else(|| "OUT OF RANGE".to_string());
                                        ui.label(
                                            RichText::new(format!("{g} · {m_txt}"))
                                                .monospace()
                                                .size(11.0)
                                                .color(TEXT_MUTED),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .button(RichText::new("✕").color(DANGER))
                                                .clicked()
                                            {
                                                del_id = Some(st.id);
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(5.0);
                    }
                    if let Some(id) = del_id {
                        if let Some(v) = self.saved_targets.get_mut(&map.key) {
                            v.retain(|x| x.id != id);
                        }
                    }
                });
        }

        // --- FLOATING MANUAL DISTANCE CALCULATOR WINDOW ---
        if self.show_manual_calc {
            let mut open = self.show_manual_calc;
            egui::Window::new("MANUAL DISTANCE → MIL CALCULATOR")
                .open(&mut open)
                .resizable(false)
                .default_width(320.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        for (f, lbl) in [
                            (Faction::Us, "US / GER"),
                            (Faction::Rus, "SOVIET"),
                            (Faction::Gb, "UK / CAN"),
                        ] {
                            let active = self.manual_faction == f
                                || (f == Faction::Us && self.manual_faction == Faction::Ger)
                                || (f == Faction::Gb && self.manual_faction == Faction::Can);
                            if ui.selectable_label(active, lbl).clicked() {
                                self.manual_faction = f;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Distance (m):");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.manual_dist_input)
                                .desired_width(90.0),
                        );
                        let dist: f64 = self.manual_dist_input.trim().parse().unwrap_or(0.0);
                        let mil_txt = distance_to_mils(dist, self.manual_faction)
                            .map(|m| format!("{m} MIL"))
                            .unwrap_or_else(|| "OUT".to_string());
                        ui.label(
                            RichText::new(mil_txt)
                                .monospace()
                                .strong()
                                .size(24.0)
                                .color(GOLD_BRIGHT),
                        );
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        for delta in [-50, -25, -10, 10, 25, 50] {
                            let lbl = if delta > 0 {
                                format!("+{delta}")
                            } else {
                                format!("{delta}")
                            };
                            if ui.button(lbl).clicked() {
                                let cur: i32 = self.manual_dist_input.trim().parse().unwrap_or(0);
                                let next = (cur + delta).clamp(0, 2000);
                                self.manual_dist_input = next.to_string();
                            }
                        }
                    });
                });
            self.show_manual_calc = open;
        }

        // --- CENTRAL INTERACTIVE TACTICAL MAP CANVAS ---
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(7, 9, 8)).inner_margin(0.0))
            .show(ctx, |ui| {
                let tex = self.ensure_texture(ctx, &map.image, false);
                let avail = ui.available_rect_before_wrap();
                self.last_map_rect = Some(avail);
                let resp = ui.allocate_rect(avail, Sense::click_and_drag());

                let base_size = avail.width().min(avail.height()).max(64.0);
                let map_px = base_size * self.zoom;

                let norm_to_screen = |nx: f64, ny: f64, zoom: f32, pan: Vec2| -> Pos2 {
                    let px = base_size * zoom;
                    let origin = avail.center() - Vec2::new(pan.x * px, pan.y * px);
                    Pos2::new(origin.x + nx as f32 * px, origin.y + ny as f32 * px)
                };

                let screen_to_norm = |pos: Pos2, zoom: f32, pan: Vec2| -> (f64, f64) {
                    let px = base_size * zoom;
                    let origin = avail.center() - Vec2::new(pan.x * px, pan.y * px);
                    (((pos.x - origin.x) / px) as f64, ((pos.y - origin.y) / px) as f64)
                };

                // Handle scroll-wheel zoom anchored at cursor
                if resp.hovered() {
                    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                    if scroll.abs() > 0.1 {
                        let cursor = ui
                            .input(|i| i.pointer.hover_pos())
                            .unwrap_or(avail.center());
                        let (anchor_nx, anchor_ny) = screen_to_norm(cursor, self.zoom, self.pan_center);
                        let factor = (1.0 + scroll * 0.0022).clamp(0.7, 1.4);
                        self.zoom = (self.zoom * factor).clamp(0.85, 14.0);
                        let new_px = base_size * self.zoom;
                        let offset_from_center = cursor - avail.center();
                        self.pan_center = Vec2::new(
                            anchor_nx as f32 - offset_from_center.x / new_px,
                            anchor_ny as f32 - offset_from_center.y / new_px,
                        );
                    }
                }

                // Handle pan drag
                if resp.dragged() {
                    let delta = resp.drag_delta();
                    let cur_px = base_size * self.zoom;
                    self.pan_center -= delta / cur_px;
                }
                self.pan_center.x = self.pan_center.x.clamp(-0.15, 1.15);
                self.pan_center.y = self.pan_center.y.clamp(-0.15, 1.15);

                // Handle click to target or place custom gun
                if resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let (nx, ny) = screen_to_norm(pos, self.zoom, self.pan_center);
                        if (0.0..=1.0).contains(&nx) && (0.0..=1.0).contains(&ny) {
                            let clicked_pt = normalized_to_game(nx, ny, &map);
                            if self.placing_custom_gun {
                                self.add_custom_gun(clicked_pt);
                            } else if self.crosshair_mode {
                                self.pan_center = Vec2::new(nx as f32, ny as f32);
                            } else {
                                // Check if user clicked a friendly gun first
                                let mut picked_gun = None;
                                for g in self.all_friendly_guns() {
                                    let (gnx, gny) = game_to_normalized(
                                        GamePoint {
                                            game_x: g.game_x,
                                            game_y: g.game_y,
                                        },
                                        &map,
                                    );
                                    let gp = norm_to_screen(gnx, gny, self.zoom, self.pan_center);
                                    if gp.distance(pos) < 16.0 {
                                        picked_gun = Some(g.id);
                                        break;
                                    }
                                }
                                if let Some(gid) = picked_gun {
                                    self.active_gun_id = Some(gid);
                                } else {
                                    self.target = Some(clicked_pt);
                                }
                            }
                        }
                    }
                }

                // --- PAINT MAP + TACTICAL OVERLAYS ---
                let painter = ui.painter_at(avail);
                let top_left = norm_to_screen(0.0, 0.0, self.zoom, self.pan_center);
                let bot_right = norm_to_screen(1.0, 1.0, self.zoom, self.pan_center);
                let map_rect = Rect::from_min_max(top_left, bot_right);

                if let Some(t) = tex {
                    painter.image(
                        t.id(),
                        map_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    painter.rect_filled(map_rect, 0.0, BG_CARD);
                    painter.text(
                        avail.center(),
                        Align2::CENTER_CENTER,
                        "Map texture missing (check assets/maps/*.webp)",
                        FontId::proportional(16.0),
                        DANGER,
                    );
                }

                let px_per_meter = (map_px as f64 / map.width_meters) as f32;

                // 1. Grid + 3x3 Keypad Subgrid
                if self.layers.grid {
                    if self.zoom >= 2.2 {
                        for i in 1..30 {
                            if i % 3 == 0 {
                                continue;
                            }
                            let f = i as f64 / 30.0;
                            let p1 = norm_to_screen(f, 0.0, self.zoom, self.pan_center);
                            let p2 = norm_to_screen(f, 1.0, self.zoom, self.pan_center);
                            painter.line_segment(
                                [p1, p2],
                                Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(232, 226, 210, 40)),
                            );
                            let h1 = norm_to_screen(0.0, f, self.zoom, self.pan_center);
                            let h2 = norm_to_screen(1.0, f, self.zoom, self.pan_center);
                            painter.line_segment(
                                [h1, h2],
                                Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(232, 226, 210, 40)),
                            );
                        }
                    }
                    for i in 0..=10 {
                        let f = i as f64 / 10.0;
                        let is_sector = i % 2 == 0;
                        let stroke = if is_sector {
                            Stroke::new(1.4_f32, Color32::from_rgba_unmultiplied(244, 190, 68, 95))
                        } else {
                            Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(232, 226, 210, 55))
                        };
                        let p1 = norm_to_screen(f, 0.0, self.zoom, self.pan_center);
                        let p2 = norm_to_screen(f, 1.0, self.zoom, self.pan_center);
                        painter.line_segment([p1, p2], stroke);
                        let h1 = norm_to_screen(0.0, f, self.zoom, self.pan_center);
                        let h2 = norm_to_screen(1.0, f, self.zoom, self.pan_center);
                        painter.line_segment([h1, h2], stroke);
                    }

                    // Edge coordinate rulers (A-J along top, 1-10 along left)
                    const COLS: &[u8] = b"ABCDEFGHIJ";
                    for i in 0..10 {
                        let mid = (i as f64 + 0.5) / 10.0;
                        let top_p = norm_to_screen(mid, 0.0, self.zoom, self.pan_center);
                        if top_p.x >= avail.left() && top_p.x <= avail.right() {
                            painter.text(
                                Pos2::new(top_p.x, avail.top() + 10.0),
                                Align2::CENTER_CENTER,
                                (COLS[i] as char).to_string(),
                                FontId::proportional(11.5),
                                TEXT_MAIN,
                            );
                        }
                        let left_p = norm_to_screen(0.0, mid, self.zoom, self.pan_center);
                        if left_p.y >= avail.top() && left_p.y <= avail.bottom() {
                            painter.text(
                                Pos2::new(avail.left() + 11.0, left_p.y),
                                Align2::CENTER_CENTER,
                                format!("{}", i + 1),
                                FontId::proportional(11.5),
                                TEXT_MAIN,
                            );
                        }
                    }
                }

                // 2. Active Gun Range Circles (100m min, 1600m max)
                if self.layers.range_arcs {
                    let (gnx, gny) = game_to_normalized(
                        GamePoint {
                            game_x: active_gun.game_x,
                            game_y: active_gun.game_y,
                        },
                        &map,
                    );
                    let gp = norm_to_screen(gnx, gny, self.zoom, self.pan_center);
                    draw_dashed_circle(
                        &painter,
                        gp,
                        MIN_RANGE_METERS as f32 * px_per_meter,
                        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(239, 68, 68, 160)),
                        28,
                    );
                    draw_dashed_circle(
                        &painter,
                        gp,
                        MAX_RANGE_METERS as f32 * px_per_meter,
                        Stroke::new(1.8_f32, Color32::from_rgba_unmultiplied(244, 190, 68, 150)),
                        96,
                    );
                }

                // 3. Strongpoints
                if self.layers.strongpoints {
                    for sp in &map.strongpoints {
                        let (nx, ny) = game_to_normalized(
                            GamePoint {
                                game_x: sp.game_x,
                                game_y: sp.game_y,
                            },
                            &map,
                        );
                        let center = norm_to_screen(nx, ny, self.zoom, self.pan_center);
                        let r_px = (sp.radius / 100.0) as f32 * px_per_meter;
                        let stroke_col = match sp.team.as_str() {
                            "ger" => Color32::from_rgba_unmultiplied(201, 74, 63, 145),
                            "neu" => Color32::from_rgba_unmultiplied(236, 230, 216, 120),
                            _ => Color32::from_rgba_unmultiplied(75, 143, 226, 145),
                        };
                        painter.circle_stroke(center, r_px, Stroke::new(1.4_f32, stroke_col));
                        painter.circle_filled(center, 2.5, stroke_col);
                        if !sp.label.is_empty() && self.zoom >= 1.0 {
                            painter.text(
                                Pos2::new(center.x, center.y + r_px + 9.0),
                                Align2::CENTER_TOP,
                                &sp.label,
                                FontId::proportional((9.5 * self.zoom.sqrt()).clamp(9.5, 14.0)),
                                TEXT_MAIN,
                            );
                        }
                    }
                }

                // 4. Saved Target Pins
                if let Some(saved) = self.saved_targets.get(&map.key) {
                    for st in saved {
                        let (nx, ny) = game_to_normalized(st.point, &map);
                        let p = norm_to_screen(nx, ny, self.zoom, self.pan_center);
                        painter.circle_stroke(p, 7.0, Stroke::new(1.6_f32, GOLD_BRIGHT));
                        painter.circle_filled(p, 2.5, GOLD_BRIGHT);
                        painter.text(
                            Pos2::new(p.x, p.y - 11.0),
                            Align2::CENTER_BOTTOM,
                            &st.name,
                            FontId::proportional(11.0),
                            GOLD_BRIGHT,
                        );
                    }
                }

                // 5. Enemy & Friendly Guns
                if self.layers.enemy_guns {
                    let enemy_col = if side_key == SideKey::Allies {
                        AXIS_RED
                    } else {
                        ALLIES_BLUE
                    };
                    for eg in &map.other_side(side_key).guns {
                        let (nx, ny) = game_to_normalized(
                            GamePoint {
                                game_x: eg.game_x,
                                game_y: eg.game_y,
                            },
                            &map,
                        );
                        let p = norm_to_screen(nx, ny, self.zoom, self.pan_center);
                        painter.circle_stroke(p, 7.0, Stroke::new(1.5_f32, enemy_col));
                        painter.circle_filled(p, 3.5, enemy_col);
                    }
                }

                for g in self.all_friendly_guns() {
                    let (nx, ny) = game_to_normalized(
                        GamePoint {
                            game_x: g.game_x,
                            game_y: g.game_y,
                        },
                        &map,
                    );
                    let p = norm_to_screen(nx, ny, self.zoom, self.pan_center);
                    let is_active = g.id == active_gun.id;
                    let ring_col = if is_active {
                        GOLD_BRIGHT
                    } else if g.is_custom {
                        GOLD
                    } else {
                        accent
                    };
                    let r = if is_active { 10.0 } else { 7.0 };
                    painter.circle_filled(
                        p,
                        r,
                        Color32::from_rgba_unmultiplied(10, 13, 12, 175),
                    );
                    painter.circle_stroke(
                        p,
                        r,
                        Stroke::new(if is_active { 2.4 } else { 1.6_f32 }, ring_col),
                    );
                    painter.circle_filled(p, if is_active { 4.5 } else { 3.2 }, ring_col);

                    if is_active {
                        if let Some(tp_game) = active_point {
                            let (tnx, tny) = game_to_normalized(tp_game, &map);
                            let tp = norm_to_screen(tnx, tny, self.zoom, self.pan_center);
                            let dir = (tp - p).normalized();
                            painter.line_segment(
                                [p, p + dir * 18.0],
                                Stroke::new(2.5_f32, GOLD_BRIGHT),
                            );
                        }
                    }

                    painter.text(
                        Pos2::new(p.x, p.y - r - 3.0),
                        Align2::CENTER_BOTTOM,
                        &g.short_label,
                        FontId::proportional(11.5),
                        Color32::WHITE,
                    );
                }

                // 6. Trajectory Line & Shell Damage/Probability Radii Rings
                if let Some(tp_game) = active_point {
                    let (tnx, tny) = game_to_normalized(tp_game, &map);
                    let tp = norm_to_screen(tnx, tny, self.zoom, self.pan_center);

                    let (gnx, gny) = game_to_normalized(
                        GamePoint {
                            game_x: active_gun.game_x,
                            game_y: active_gun.game_y,
                        },
                        &map,
                    );
                    let gp = norm_to_screen(gnx, gny, self.zoom, self.pan_center);

                    let diff = tp - gp;
                    let dist_px = diff.length();
                    let disp_px = DISPERSION_MAX_METERS as f32 * px_per_meter;
                    if dist_px > disp_px + 4.0 {
                        let end = gp + diff.normalized() * (dist_px - disp_px);
                        draw_dashed_line(
                            &painter,
                            gp,
                            end,
                            Stroke::new(2.0_f32, GOLD_BRIGHT),
                            10.0,
                            6.0,
                        );
                    }

                    // Render HE or Smoke damage & probability rings
                    for ring in self.shell_type.rings() {
                        match ring.category {
                            RingCategory::Damage if !self.layers.shell_radii => continue,
                            RingCategory::Probability if !self.layers.probability_rings => continue,
                            RingCategory::DangerClose if !self.layers.danger_close => continue,
                            _ => {}
                        }
                        let r_px = ring.radius_meters as f32 * px_per_meter;
                        let fill = Color32::from_rgba_unmultiplied(
                            ring.fill_rgba[0],
                            ring.fill_rgba[1],
                            ring.fill_rgba[2],
                            ring.fill_rgba[3],
                        );
                        let stroke_c = Color32::from_rgba_unmultiplied(
                            ring.stroke_rgba[0],
                            ring.stroke_rgba[1],
                            ring.stroke_rgba[2],
                            ring.stroke_rgba[3],
                        );
                        if ring.fill_rgba[3] > 0 {
                            painter.circle_filled(tp, r_px, fill);
                        }
                        if ring.dashed {
                            draw_dashed_circle(
                                &painter,
                                tp,
                                r_px,
                                Stroke::new(ring.stroke_width, stroke_c),
                                40,
                            );
                        } else {
                            painter.circle_stroke(tp, r_px, Stroke::new(ring.stroke_width, stroke_c));
                        }
                    }

                    // Center target crosshair
                    let arm = 9.0;
                    painter.line_segment(
                        [Pos2::new(tp.x - arm, tp.y), Pos2::new(tp.x + arm, tp.y)],
                        Stroke::new(1.8_f32, Color32::WHITE),
                    );
                    painter.line_segment(
                        [Pos2::new(tp.x, tp.y - arm), Pos2::new(tp.x, tp.y + arm)],
                        Stroke::new(1.8_f32, Color32::WHITE),
                    );
                    painter.circle_filled(tp, 2.8, GOLD_BRIGHT);
                }

                // Center Fixed Reticle when Crosshair Precision Mode is enabled
                if self.crosshair_mode {
                    let c = avail.center();
                    painter.circle_stroke(c, 24.0, Stroke::new(2.0_f32, GOLD_BRIGHT));
                    painter.line_segment(
                        [Pos2::new(c.x - 32.0, c.y), Pos2::new(c.x + 32.0, c.y)],
                        Stroke::new(1.5_f32, Color32::WHITE),
                    );
                    painter.line_segment(
                        [Pos2::new(c.x, c.y - 32.0), Pos2::new(c.x, c.y + 32.0)],
                        Stroke::new(1.5_f32, Color32::WHITE),
                    );
                    painter.circle_filled(c, 3.0, DANGER);
                }

                // --- FLOATING ON-MAP CONTROLS (Zoom, Crosshair, Legend, Timers) ---
                egui::Area::new(egui::Id::new("map_floating_right"))
                    .fixed_pos(Pos2::new(avail.right() - 56.0, avail.center().y - 105.0))
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(12, 16, 14, 225))
                            .stroke(Stroke::new(1.0_f32, BORDER_TAC))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(5.0)
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    if ui.add_sized(Vec2::splat(34.0), egui::Button::new("+")).clicked() {
                                        self.zoom = (self.zoom * 1.4).clamp(0.85, 14.0);
                                    }
                                    ui.label(
                                        RichText::new(format!("{:.1}×", self.zoom))
                                            .monospace()
                                            .size(10.5)
                                            .color(TEXT_MUTED),
                                    );
                                    if ui.add_sized(Vec2::splat(34.0), egui::Button::new("−")).clicked() {
                                        self.zoom = (self.zoom / 1.4).clamp(0.85, 14.0);
                                    }
                                    if ui
                                        .add_sized(Vec2::splat(34.0), egui::Button::new("FIT"))
                                        .on_hover_text("Reset Map Zoom")
                                        .clicked()
                                    {
                                        self.reset_view();
                                    }
                                    let ch_btn = egui::Button::new(
                                        RichText::new("⊕").color(if self.crosshair_mode {
                                            BG_DEEP
                                        } else {
                                            TEXT_MAIN
                                        }),
                                    )
                                    .fill(if self.crosshair_mode { GOLD_BRIGHT } else { BG_CARD });
                                    if ui
                                        .add_sized(Vec2::splat(34.0), ch_btn)
                                        .on_hover_text("Toggle Precision Crosshair Mode")
                                        .clicked()
                                    {
                                        self.crosshair_mode = !self.crosshair_mode;
                                    }
                                    let cg_btn = egui::Button::new(
                                        RichText::new("+G").color(if self.placing_custom_gun {
                                            BG_DEEP
                                        } else {
                                            GOLD_BRIGHT
                                        }),
                                    )
                                    .fill(if self.placing_custom_gun {
                                        GOLD_BRIGHT
                                    } else {
                                        BG_CARD
                                    });
                                    if ui
                                        .add_sized(Vec2::splat(34.0), cg_btn)
                                        .on_hover_text("Click Map to Place Custom Static Gun")
                                        .clicked()
                                    {
                                        self.placing_custom_gun = !self.placing_custom_gun;
                                    }
                                });
                            });
                    });

                // Floating Shell Radii & Probability Legend (Top-Left of map)
                egui::Area::new(egui::Id::new("map_shell_legend"))
                    .fixed_pos(Pos2::new(avail.left() + 26.0, avail.top() + 24.0))
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(12, 16, 14, 228))
                            .stroke(Stroke::new(1.0_f32, BORDER_TAC))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(7.0)
                            .show(ui, |ui| {
                                if ui
                                    .button(
                                        RichText::new(if self.legend_open {
                                            format!("{} RADII & PROB ▴", self.shell_type.short_name())
                                        } else {
                                            format!("{} RADII & PROB ▾", self.shell_type.short_name())
                                        })
                                        .strong()
                                        .size(11.5)
                                        .color(GOLD_BRIGHT),
                                    )
                                    .clicked()
                                {
                                    self.legend_open = !self.legend_open;
                                }
                                if self.legend_open {
                                    ui.add_space(4.0);
                                    for r in self.shell_type.rings() {
                                        let c = Color32::from_rgba_unmultiplied(
                                            r.stroke_rgba[0],
                                            r.stroke_rgba[1],
                                            r.stroke_rgba[2],
                                            255,
                                        );
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("●").color(c).size(11.0));
                                            ui.label(
                                                RichText::new(r.short_label)
                                                    .size(11.0)
                                                    .color(TEXT_MAIN),
                                            );
                                        });
                                    }
                                    ui.add_space(3.0);
                                    ui.label(
                                        RichText::new(self.shell_type.summary_line())
                                            .monospace()
                                            .size(10.0)
                                            .color(GOLD_BRIGHT),
                                    );
                                }
                            });
                    });

                // Custom gun placement banner
                if self.placing_custom_gun {
                    egui::Area::new(egui::Id::new("place_gun_banner"))
                        .fixed_pos(Pos2::new(avail.center().x - 140.0, avail.top() + 24.0))
                        .show(ctx, |ui| {
                            egui::Frame::new()
                                .fill(GOLD_BRIGHT)
                                .corner_radius(CornerRadius::same(3))
                                .inner_margin(egui::Margin::symmetric(14, 6))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("CLICK ON MAP TO PLACE CUSTOM STATIC GUN")
                                            .strong()
                                            .color(BG_DEEP),
                                    );
                                });
                        });
                }

                // Active Impact Countdown Timers (Top-Right)
                if !self.shells_in_flight.is_empty() {
                    egui::Area::new(egui::Id::new("impact_timers_area"))
                        .fixed_pos(Pos2::new(avail.right() - 185.0, avail.top() + 24.0))
                        .show(ctx, |ui| {
                            for s in &self.shells_in_flight {
                                let elapsed = now.duration_since(s.fired_at).as_secs_f32();
                                let rem = (s.duration_sec - elapsed).max(0.0);
                                let splashed = rem <= 0.01;
                                egui::Frame::new()
                                    .fill(if splashed {
                                        Color32::from_rgb(148, 28, 28)
                                    } else {
                                        Color32::from_rgba_unmultiplied(12, 16, 14, 232)
                                    })
                                    .stroke(Stroke::new(1.2_f32, if splashed { DANGER } else { GOLD }))
                                    .corner_radius(CornerRadius::same(3))
                                    .inner_margin(6.0)
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} · {}",
                                                    s.shell_type.short_name(),
                                                    s.label
                                                ))
                                                .monospace()
                                                .size(11.5),
                                            );
                                            ui.label(
                                                RichText::new(if splashed {
                                                    "SPLASH!".to_string()
                                                } else {
                                                    format!("{rem:.1}s")
                                                })
                                                .monospace()
                                                .strong()
                                                .color(if splashed {
                                                    Color32::WHITE
                                                } else {
                                                    GOLD_BRIGHT
                                                }),
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        });
                }
            });
    }
}

impl eframe::App for HllArtyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        match self.screen {
            Screen::MapSelect => self.ui_map_select(ctx),
            Screen::SideSelect => self.ui_side_select(ctx),
            Screen::GunSelect => self.ui_gun_select(ctx),
            Screen::Tactical => self.ui_tactical(ctx),
        }
    }
}

fn configure_hll_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_PANEL;
    visuals.panel_fill = BG_PANEL;
    visuals.extreme_bg_color = BG_DEEP;
    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_MAIN);
    visuals.widgets.inactive.bg_fill = BG_CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_TAC);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(34, 42, 38);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, GOLD);
    visuals.widgets.active.bg_fill = Color32::from_rgb(44, 52, 46);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, GOLD_BRIGHT);
    visuals.selection.bg_fill = Color32::from_rgba_premultiplied(216, 163, 70, 65);
    visuals.selection.stroke = Stroke::new(1.0_f32, GOLD_BRIGHT);
    ctx.set_visuals(visuals);
}

fn load_color_image(path: &Path) -> Result<egui::ColorImage, String> {
    let dyn_img = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let rgba = dyn_img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

fn draw_dashed_circle(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    stroke: Stroke,
    segments: usize,
) {
    if radius < 1.5 {
        return;
    }
    for i in 0..segments {
        if i % 2 == 1 {
            continue;
        }
        let a0 = (i as f32 / segments as f32) * TAU;
        let a1 = ((i + 1) as f32 / segments as f32) * TAU;
        let p0 = center + Vec2::new(a0.cos(), a0.sin()) * radius;
        let p1 = center + Vec2::new(a1.cos(), a1.sin()) * radius;
        painter.line_segment([p0, p1], stroke);
    }
}

fn draw_dashed_line(
    painter: &egui::Painter,
    start: Pos2,
    end: Pos2,
    stroke: Stroke,
    dash_len: f32,
    gap_len: f32,
) {
    let diff = end - start;
    let total = diff.length();
    if total < 1.0 {
        return;
    }
    let dir = diff / total;
    let mut dist = 0.0;
    while dist < total {
        let seg_end = (dist + dash_len).min(total);
        painter.line_segment([start + dir * dist, start + dir * seg_end], stroke);
        dist += dash_len + gap_len;
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("HLL Artillery — Fire Support Calculator")
            .with_inner_size([1280.0, 840.0])
            .with_min_inner_size([860.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "HLL Artillery — Fire Support Calculator",
        options,
        Box::new(|cc| Ok(Box::new(HllArtyApp::new(cc)))),
    )
}
