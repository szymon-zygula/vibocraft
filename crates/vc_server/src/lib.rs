//! Authoritative server runtime.
//!
//! This crate is the `Controller` for world simulation. It owns the model,
//! receives player commands over UDP, advances the simulation at a fixed tick,
//! and emits snapshots back to clients. It does not know about Bevy.

mod runtime;

pub use runtime::{ServerConfig, ServerThread, start_server_thread};
