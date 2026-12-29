use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapData {
    pub key: String,
    pub name: String,
    pub front: String,
    pub image: String,
    pub thumb: String,
    pub width_meters: f64,
    pub height_meters: f64,
    #[allow(dead_code)]
    pub gun_sort: String,
    pub sides: SidesData,
    pub strongpoints: Vec<Strongpoint>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SidesData {
    pub allies: SideData,
    pub axis: SideData,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SideData {
    pub name: String,
    pub faction: String,
    pub guns: Vec<GunData>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GunData {
    pub id: String,
    #[allow(dead_code)]
    pub index: usize,
    pub short_label: String,
    pub label: String,
    pub game_x: f64,
    pub game_y: f64,
    #[serde(default)]
    pub is_custom: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Strongpoint {
    #[allow(dead_code)]
    pub id: String,
    pub label: String,
    pub game_x: f64,
    pub game_y: f64,
    pub radius: f64,
    pub team: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SideKey {
    Allies,
    Axis,
}

impl MapData {
    pub fn side(&self, key: SideKey) -> &SideData {
        match key {
            SideKey::Allies => &self.sides.allies,
            SideKey::Axis => &self.sides.axis,
        }
    }

    pub fn other_side(&self, key: SideKey) -> &SideData {
        match key {
            SideKey::Allies => &self.sides.axis,
            SideKey::Axis => &self.sides.allies,
        }
    }
}

pub fn load_embedded_maps() -> Vec<MapData> {
    const RAW_JSON: &str = include_str!("../../assets/maps.json");
    serde_json::from_str(RAW_JSON).expect("Embedded assets/maps.json must be valid JSON")
}

/// Resolves the root folder containing `assets/maps/...` whether launched via
/// `cargo run` inside `rust-windows/`, from the repo root, or as a standalone `.exe`
/// placed next to an `assets/` folder.
pub fn find_assets_root() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.to_path_buf());
            for ancestor in dir.ancestors().skip(1).take(4) {
                candidates.push(ancestor.to_path_buf());
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.clone());
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.to_path_buf());
        }
    }
    let manifest_parent = Path::new(env!("CARGO_MANIFEST_DIR")).parent();
    if let Some(p) = manifest_parent {
        candidates.push(p.to_path_buf());
    }

    candidates
        .into_iter()
        .find(|dir| dir.join("assets").join("maps").is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ballistics::{game_to_grid_keypad, game_to_normalized, normalized_to_game, GamePoint};

    #[test]
    fn all_21_maps_have_valid_guns_and_images() {
        let maps = load_embedded_maps();
        assert_eq!(maps.len(), 21);

        let root = find_assets_root().expect("assets root must exist in workspace");
        for m in &maps {
            assert!(
                root.join(&m.image).is_file(),
                "Missing map image for {}: {}",
                m.key,
                m.image
            );
            assert!(
                root.join(&m.thumb).is_file(),
                "Missing thumb image for {}: {}",
                m.key,
                m.thumb
            );
            assert!(m.sides.allies.guns.len() >= 3, "{} allies guns < 3", m.key);
            assert!(m.sides.axis.guns.len() >= 3, "{} axis guns < 3", m.key);

            for g in m.sides.allies.guns.iter().chain(m.sides.axis.guns.iter()) {
                let pt = GamePoint { game_x: g.game_x, game_y: g.game_y };
                let (nx, ny) = game_to_normalized(pt, m);
                assert!((0.0..=1.0).contains(&nx) && (0.0..=1.0).contains(&ny), "Gun {} OOB on {}", g.id, m.key);
                let round_trip = normalized_to_game(nx, ny, m);
                assert!((round_trip.game_x - g.game_x).abs() < 1e-4);
                assert!((round_trip.game_y - g.game_y).abs() < 1e-4);
                assert_ne!(game_to_grid_keypad(pt, m), "---");
            }
        }
    }
}
