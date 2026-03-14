//! Bevy-based view layer.
//!
//! This crate is the `View` in the MVC split. It owns rendering, input
//! sampling, audio playback, and mapping replicated snapshots into scene state.
//! The crate depends on Bevy, but it never owns the authoritative world model.

mod mesh;
mod plugin;

pub use plugin::{VoxelClientPlugin, VoxelClientPluginConfig};
