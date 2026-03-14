//! Vibocraft prototype application.
//!
//! This binary wires the project together without collapsing the boundaries:
//! - `vc_model` contains the authoritative world and player state types.
//! - `vc_server` owns the simulation thread and fixed-tick controller logic.
//! - `vc_client` owns UDP communication on a dedicated client networking thread.
//! - `vc_render_bevy` is the view layer and should only see snapshots and input.
//! - `vc_assets` generates placeholder runtime assets reproducibly.
//!
//! Singleplayer still uses a real client/server path over loopback UDP. That
//! keeps protocol design, authority rules, and threading consistent with future
//! multiplayer support.

use std::path::PathBuf;

use anyhow::Context;
use bevy::{image::ImagePlugin, prelude::*};

use vc_client::{ClientConfig, start_client_thread};
use vc_render_bevy::{VoxelClientPlugin, VoxelClientPluginConfig};
use vc_server::{ServerConfig, start_server_thread};

fn main() -> anyhow::Result<()> {
    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .context("resolve workspace root")?;
    let assets_root = workspace_root.join("assets");

    vc_assets::ensure_generated_assets(&assets_root)?;

    let mut server = start_server_thread(ServerConfig::default())?;
    let mut client = start_client_thread(ClientConfig::default())?;

    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: assets_root.display().to_string(),
            ..default()
        })
        .set(ImagePlugin::default_nearest()))
        .add_plugins(VoxelClientPlugin::new(
            VoxelClientPluginConfig {
                asset_root: assets_root,
            },
            client.channels.clone(),
        ))
        .run();

    client.shutdown();
    server.shutdown();
    Ok(())
}
