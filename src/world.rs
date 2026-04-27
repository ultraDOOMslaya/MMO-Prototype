use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub pos: Vec2,
    pub vel: Vec2,
    pub last_seq: u32,
    pub hp: i32,
    pub attack_cooldown: u32,
    pub combat_timer: u32,
    pub regen_timer: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PersistedPos {
    pub x: f32,
    pub y: f32,
}

pub type Players = HashMap<u32, Player>;

pub fn load_persisted_positions(path: &Path) -> HashMap<u32, PersistedPos> {
    let Ok(bytes) = fs::read(path) else {
        return HashMap::new();
    };
    serde_json::from_slice::<HashMap<u32, PersistedPos>>(&bytes).unwrap_or_default()
}

pub fn save_persisted_positions(path: &Path, positions: &HashMap<u32, PersistedPos>) {
    let Ok(bytes) = serde_json::to_vec(positions) else {
        return;
    };
    let _ = fs::write(path, bytes);
}
