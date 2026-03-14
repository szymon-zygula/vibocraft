//! Client networking bridge.
//!
//! This crate owns UDP transport and packet handling on a dedicated thread.
//! The render layer talks to it through channels only, which preserves the MVC
//! boundary and keeps Bevy-specific code out of the networking loop.

mod net;

pub use net::{
    ClientBridge, ClientChannels, ClientConfig, ClientEvent, LatestSnapshotStrategy,
    SnapshotPresentationStrategy, start_client_thread,
};
