use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

pub type PlayerId = u64;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PlayerCommand {
    pub sequence: u32,
    pub movement: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub jump: bool,
}

impl Default for PlayerCommand {
    fn default() -> Self {
        Self {
            sequence: 0,
            movement: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            jump: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerSnapshot {
    pub id: PlayerId,
    pub position: Vec3,
    pub velocity: Vec3,
    pub orientation: Quat,
    pub on_ground: bool,
}

impl PlayerSnapshot {
    pub fn new(id: PlayerId, position: Vec3) -> Self {
        Self {
            id,
            position,
            velocity: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            on_ground: false,
        }
    }
}
