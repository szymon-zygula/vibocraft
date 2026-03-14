//! Core game model.
//!
//! This crate is the authoritative `Model` layer in the project MVC split.
//! It intentionally depends only on general-purpose crates and contains no
//! Bevy, rendering, audio, or socket code. The server owns instances of these
//! types, while the client treats them as replicated snapshots.
//!
//! Architectural rules:
//! - World state is explicit data, not ECS state.
//! - Block and chunk coordinates stay integer-based.
//! - Continuous motion uses world-space vectors, but voxel ownership remains
//!   separate from render-space transforms.
//! - The module graph is stable enough to host tests for simulation logic.

pub mod block;
pub mod chunk;
pub mod player;
pub mod world;

pub use block::BlockId;
pub use chunk::{BlockCoord, Chunk, ChunkCoord, LocalBlockCoord};
pub use player::{PlayerCommand, PlayerId, PlayerSnapshot};
pub use world::{FlatWorldParams, World, WorldDescriptor};
