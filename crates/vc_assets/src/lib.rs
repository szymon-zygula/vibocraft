//! Procedural placeholder assets for the prototype.
//!
//! The project keeps asset generation reproducible so textures and sounds can be
//! rebuilt from code instead of hand-authored binaries. Source texture concepts
//! remain separate, but generation packs them into a runtime atlas.

mod atlas;
mod generate;

pub use atlas::{AtlasEntry, AtlasManifest};
pub use generate::{ensure_generated_assets, generate_assets};
