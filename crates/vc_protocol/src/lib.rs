//! Network protocol shared by the client and server.
//!
//! The protocol crate is the seam between the `Controller` layer and the
//! authoritative `Model`. Transport details live elsewhere; this crate only
//! defines channel identifiers and serializable messages.

pub mod channel;
pub mod message;

pub use channel::{ClientChannel, ServerChannel};
pub use message::{
    ClientMessage, ServerMessage, SnapshotEnvelope, VoxelChannelConfig, WORLD_PROTOCOL_ID,
};
