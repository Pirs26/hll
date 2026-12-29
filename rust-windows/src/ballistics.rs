use crate::maps::MapData;

pub const GAME_UNITS_PER_METER: f64 = 100.0;
pub const MIN_RANGE_METERS: f64 = 100.0;
pub const MAX_RANGE_METERS: f64 = 1600.0;
pub const SHELL_FLIGHT_TIME_SEC: f32 = 24.5;

#[allow(dead_code)]
pub const DISPERSION_MIN_METERS: f64 = 3.0;
pub const DISPERSION_MAX_METERS: f64 = 30.0;
#[allow(dead_code)]
pub const DISPERSION_P50_METERS: f64 = 16.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Faction {
    Us,
    Ger,
    Rus,
    Gb,
    Can,
}

impl Faction {
    pub fn from_str_key(s: &str) -> Self {
        let up = s.trim().to_ascii_uppercase();
        if up.contains("GER") || up.contains("AXIS") || up.contains("AFRIKA") {
            Self::Ger
        } else if up.contains("RUS") || up.contains("SOVIET") {
            Self::Rus
        } else if up.contains("CAN") {
            Self::Can
        } else if up.contains("GB") || up.contains("BRIT") || up.contains("ALLIES") {
            Self::Gb
        } else {
            Self::Us
        }
    }

    #[allow(dead_code)]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Us => "UNITED STATES",
            Self::Ger => "GERMANY",
            Self::Rus => "SOVIET UNION",
            Self::Gb => "GREAT BRITAIN",
            Self::Can => "CANADA",
        }
    }

    pub fn gun_name(self) -> &'static str {
        match self {
            Self::Us => "M114 155mm Howitzer",
            Self::Ger => "15cm sFH 18 Howitzer",
            Self::Rus => "ML-20 152mm Howitzer",
            Self::Gb | Self::Can => "BL 5.5-inch Medium Gun",
        }
    }

    pub fn table(self) -> &'static [(f64, f64)] {
        match self {
            Self::Us | Self::Ger => &[
                (100.0, 978.0),
                (200.0, 954.0),
                (300.0, 930.0),
                (400.0, 907.0),
                (500.0, 883.0),
                (600.0, 859.0),
                (700.0, 836.0),
                (800.0, 812.0),
                (900.0, 788.0),
                (1000.0, 764.0),
                (1100.0, 741.0),
                (1200.0, 717.0),
                (1300.0, 693.0),
                (1400.0, 670.0),
                (1500.0, 646.0),
                (1600.0, 622.0),
            ],
            Self::Rus => &[
                (100.0, 1120.0),
                (200.0, 1099.0),
                (300.0, 1077.0),
                (400.0, 1056.0),
                (500.0, 1035.0),
                (600.0, 1013.0),
                (700.0, 992.0),
                (800.0, 971.0),
                (900.0, 949.0),
                (1000.0, 928.0),
                (1100.0, 907.0),
                (1200.0, 885.0),
                (1300.0, 864.0),
                (1400.0, 843.0),
                (1500.0, 821.0),
                (1600.0, 800.0),
            ],
            Self::Gb | Self::Can => &[
                (100.0, 533.0),
                (200.0, 516.0),
                (300.0, 498.0),
                (400.0, 480.0),
                (500.0, 462.0),
                (600.0, 444.0),
                (700.0, 427.0),
                (800.0, 409.0),
                (900.0, 391.0),
                (1000.0, 373.0),
                (1100.0, 356.0),
                (1200.0, 338.0),
                (1300.0, 320.0),
                (1400.0, 302.0),
                (1500.0, 284.0),
                (1600.0, 267.0),
            ],
        }
    }

    pub fn mil_bounds(self) -> (i32, i32) {
        let t = self.table();
        (t[0].1 as i32, t[t.len() - 1].1 as i32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellType {
    He,
    Smoke,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingCategory {
    Damage,
    Probability,
    DangerClose,
}

#[derive(Clone, Copy, Debug)]
pub struct ShellRingSpec {
    pub category: RingCategory,
    pub label: &'static str,
    pub short_label: &'static str,
    pub radius_meters: f64,
    pub stroke_rgba: [u8; 4],
    pub fill_rgba: [u8; 4],
    pub dashed: bool,
    pub stroke_width: f32,
    pub note: &'static str,
}

impl ShellType {
    pub fn short_name(self) -> &'static str {
        match self {
            Self::He => "HE",
            Self::Smoke => "SMOKE",
        }
    }

    pub fn full_name(self) -> &'static str {
        match self {
            Self::He => "High Explosive (HE)",
            Self::Smoke => "Smoke Screen Shell",
        }
    }

    pub fn munitions_cost(self) -> u8 {
        match self {
            Self::He => 3,
            Self::Smoke => 5,
        }
    }

    pub fn rings(self) -> &'static [ShellRingSpec] {
        match self {
            Self::He => &[
                ShellRingSpec {
                    category: RingCategory::DangerClose,
                    label: "Danger Close (Max Lethal Reach)",
                    short_label: "Danger 50m",
                    radius_meters: 50.0,
                    stroke_rgba: [239, 68, 68, 125],
                    fill_rgba: [239, 68, 68, 10],
                    dashed: true,
                    stroke_width: 1.3,
                    note: "30m max scatter + 20m kill radius",
                },
                ShellRingSpec {
                    category: RingCategory::Probability,
                    label: "100% Impact Zone (Max Dispersion)",
                    short_label: "100% Land · 30m",
                    radius_meters: 30.0,
                    stroke_rgba: [240, 180, 41, 235],
                    fill_rgba: [240, 180, 41, 16],
                    dashed: true,
                    stroke_width: 2.0,
                    note: "All shells land 3-30m from aim point",
                },
                ShellRingSpec {
                    category: RingCategory::Damage,
                    label: "HE Damage / Wound Radius",
                    short_label: "Wound · 25m",
                    radius_meters: 25.0,
                    stroke_rgba: [249, 115, 22, 225],
                    fill_rgba: [249, 115, 22, 20],
                    dashed: true,
                    stroke_width: 1.6,
                    note: "Linear damage falloff to 0 at 25m (81% hit at aim)",
                },
                ShellRingSpec {
                    category: RingCategory::Damage,
                    label: "HE Infantry Kill Radius",
                    short_label: "Kill · 20m",
                    radius_meters: 20.0,
                    stroke_rgba: [239, 68, 68, 240],
                    fill_rgba: [239, 68, 68, 36],
                    dashed: false,
                    stroke_width: 2.0,
                    note: "100+ HP lethal splash (63% kill chance at aim)",
                },
                ShellRingSpec {
                    category: RingCategory::Probability,
                    label: "50% Impact Probability Ring",
                    short_label: "50% Land · 16.5m",
                    radius_meters: 16.5,
                    stroke_rgba: [56, 189, 248, 235],
                    fill_rgba: [0, 0, 0, 0],
                    dashed: true,
                    stroke_width: 1.7,
                    note: "Half of all shells land within 16.5m",
                },
                ShellRingSpec {
                    category: RingCategory::Damage,
                    label: "Blast Core / Direct Splash",
                    short_label: "Core · 5m",
                    radius_meters: 5.0,
                    stroke_rgba: [254, 202, 202, 240],
                    fill_rgba: [239, 68, 68, 85],
                    dashed: false,
                    stroke_width: 1.6,
                    note: "Destroys trucks, garrisons & OPs (7% direct at aim)",
                },
            ],
            Self::Smoke => &[
                ShellRingSpec {
                    category: RingCategory::DangerClose,
                    label: "Max Smoke Barrage Envelope",
                    short_label: "Screen · 50m",
                    radius_meters: 50.0,
                    stroke_rgba: [203, 213, 225, 95],
                    fill_rgba: [203, 213, 225, 14],
                    dashed: true,
                    stroke_width: 1.3,
                    note: "30m scatter + 20m smoke cloud",
                },
                ShellRingSpec {
                    category: RingCategory::Probability,
                    label: "100% Impact Zone (Max Dispersion)",
                    short_label: "100% Land · 30m",
                    radius_meters: 30.0,
                    stroke_rgba: [240, 180, 41, 235],
                    fill_rgba: [240, 180, 41, 14],
                    dashed: true,
                    stroke_width: 2.0,
                    note: "All shells land 3-30m from aim point",
                },
                ShellRingSpec {
                    category: RingCategory::Damage,
                    label: "Dense Smoke Cloud Radius",
                    short_label: "Smoke · 20m",
                    radius_meters: 20.0,
                    stroke_rgba: [203, 213, 225, 235],
                    fill_rgba: [203, 213, 225, 48],
                    dashed: false,
                    stroke_width: 2.0,
                    note: "0m splash damage; ~40m diameter screen (drifts East)",
                },
                ShellRingSpec {
                    category: RingCategory::Probability,
                    label: "50% Impact Probability Ring",
                    short_label: "50% Land · 16.5m",
                    radius_meters: 16.5,
                    stroke_rgba: [56, 189, 248, 235],
                    fill_rgba: [0, 0, 0, 0],
                    dashed: true,
                    stroke_width: 1.7,
                    note: "Half of all shells land within 16.5m",
                },
            ],
        }
    }

    pub fn summary_line(self) -> &'static str {
        match self {
            Self::He => "Aim-pt: 63% kill · 81% wound · 50% land <=16.5m · Danger Close 50m",
            Self::Smoke => "0m splash dmg · 63% smoke cover at aim · 50% land <=16.5m · drifts East",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GamePoint {
    pub game_x: f64,
    pub game_y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeStatus {
    InRange,
    TooClose,
    TooFar,
}

#[derive(Clone, Copy, Debug)]
pub struct FiringSolution {
    pub distance_meters: i32,
    pub mils: Option<i32>,
    pub bearing_deg: i32,
    pub status: RangeStatus,
    #[allow(dead_code)]
    pub flight_time_sec: f32,
}

#[allow(dead_code)]
pub fn impact_probability_within(radius_meters: f64) -> f64 {
    if radius_meters <= DISPERSION_MIN_METERS {
        0.0
    } else if radius_meters >= DISPERSION_MAX_METERS {
        1.0
    } else {
        (radius_meters - DISPERSION_MIN_METERS) / (DISPERSION_MAX_METERS - DISPERSION_MIN_METERS)
    }
}

pub fn distance_to_mils(distance_meters: f64, faction: Faction) -> Option<i32> {
    if distance_meters.is_nan()
        || distance_meters < MIN_RANGE_METERS
        || distance_meters > MAX_RANGE_METERS
    {
        return None;
    }
    let table = faction.table();
    for pair in table.windows(2) {
        let (d0, m0) = pair[0];
        let (d1, m1) = pair[1];
        if distance_meters >= d0 && distance_meters <= d1 {
            let ratio = (distance_meters - d0) / (d1 - d0);
            return Some((m0 + (m1 - m0) * ratio).round() as i32);
        }
    }
    None
}

pub fn compute_bearing_deg(gun: GamePoint, target: GamePoint) -> i32 {
    let dx = target.game_x - gun.game_x;
    let dy = target.game_y - gun.game_y;
    if dx == 0.0 && dy == 0.0 {
        return 0;
    }
    let mut deg = dx.atan2(dy).to_degrees();
    if deg < 0.0 {
        deg += 360.0;
    }
    (deg.round() as i32).rem_euclid(360)
}

pub fn compute_firing_solution(
    gun: GamePoint,
    target: GamePoint,
    faction: Faction,
) -> FiringSolution {
    let dx = target.game_x - gun.game_x;
    let dy = target.game_y - gun.game_y;
    let exact_meters = dx.hypot(dy) / GAME_UNITS_PER_METER;
    let distance_meters = exact_meters.floor() as i32;
    let mils = distance_to_mils(distance_meters as f64, faction);
    let bearing_deg = compute_bearing_deg(gun, target);

    let status = if (distance_meters as f64) < MIN_RANGE_METERS {
        RangeStatus::TooClose
    } else if (distance_meters as f64) > MAX_RANGE_METERS {
        RangeStatus::TooFar
    } else {
        RangeStatus::InRange
    };

    FiringSolution {
        distance_meters,
        mils,
        bearing_deg,
        status,
        flight_time_sec: SHELL_FLIGHT_TIME_SEC,
    }
}

pub fn game_to_normalized(pt: GamePoint, map: &MapData) -> (f64, f64) {
    let w_units = map.width_meters * GAME_UNITS_PER_METER;
    let h_units = map.height_meters * GAME_UNITS_PER_METER;
    let left = -w_units / 2.0;
    let top = h_units / 2.0;
    ((pt.game_x - left) / w_units, (top - pt.game_y) / h_units)
}

pub fn normalized_to_game(nx: f64, ny: f64, map: &MapData) -> GamePoint {
    let w_units = map.width_meters * GAME_UNITS_PER_METER;
    let h_units = map.height_meters * GAME_UNITS_PER_METER;
    let left = -w_units / 2.0;
    let top = h_units / 2.0;
    GamePoint {
        game_x: left + nx * w_units,
        game_y: top - ny * h_units,
    }
}

pub fn game_to_grid_keypad(pt: GamePoint, map: &MapData) -> String {
    let (nx, ny) = game_to_normalized(pt, map);
    if !(0.0..=1.0).contains(&nx) || !(0.0..=1.0).contains(&ny) {
        return "---".to_string();
    }
    const COLS: &[u8] = b"ABCDEFGHIJ";
    let col_f = (nx * 10.0).clamp(0.0, 9.9999);
    let row_f = (ny * 10.0).clamp(0.0, 9.9999);
    let col_idx = col_f.floor() as usize;
    let row_idx = row_f.floor() as usize;

    let sub_col = (((col_f - col_idx as f64) * 3.0).floor() as usize).min(2);
    let sub_row = (((row_f - row_idx as f64) * 3.0).floor() as usize).min(2);
    let keypad = (2 - sub_row) * 3 + (sub_col + 1);

    format!("{}{}-{}", COLS[col_idx] as char, row_idx + 1, keypad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faction_boundary_and_midpoint_mils() {
        assert_eq!(distance_to_mils(100.0, Faction::Us), Some(978));
        assert_eq!(distance_to_mils(1600.0, Faction::Us), Some(622));
        assert_eq!(distance_to_mils(1000.0, Faction::Ger), Some(764));
        assert_eq!(distance_to_mils(150.0, Faction::Us), Some(966));
        assert_eq!(distance_to_mils(99.0, Faction::Us), None);
        assert_eq!(distance_to_mils(1601.0, Faction::Us), None);

        assert_eq!(distance_to_mils(100.0, Faction::Rus), Some(1120));
        assert_eq!(distance_to_mils(1600.0, Faction::Rus), Some(800));
        assert_eq!(distance_to_mils(1000.0, Faction::Rus), Some(928));

        assert_eq!(distance_to_mils(100.0, Faction::Gb), Some(533));
        assert_eq!(distance_to_mils(1600.0, Faction::Gb), Some(267));
        assert_eq!(distance_to_mils(1000.0, Faction::Can), Some(373));
    }

    #[test]
    fn cardinal_bearings() {
        let origin = GamePoint { game_x: 0.0, game_y: 0.0 };
        assert_eq!(compute_bearing_deg(origin, GamePoint { game_x: 0.0, game_y: 50000.0 }), 0);
        assert_eq!(compute_bearing_deg(origin, GamePoint { game_x: 50000.0, game_y: 0.0 }), 90);
        assert_eq!(compute_bearing_deg(origin, GamePoint { game_x: 0.0, game_y: -50000.0 }), 180);
        assert_eq!(compute_bearing_deg(origin, GamePoint { game_x: -50000.0, game_y: 0.0 }), 270);
    }

    #[test]
    fn impact_probabilities_match_hll_datamine() {
        assert!((impact_probability_within(3.0) - 0.0).abs() < 1e-9);
        assert!((impact_probability_within(16.5) - 0.5).abs() < 1e-9);
        assert!((impact_probability_within(30.0) - 1.0).abs() < 1e-9);
        assert_eq!((impact_probability_within(20.0) * 100.0).round() as i32, 63);
        assert_eq!((impact_probability_within(25.0) * 100.0).round() as i32, 81);
    }
}
