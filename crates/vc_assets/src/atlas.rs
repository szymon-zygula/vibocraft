use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct AtlasEntry {
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtlasManifest {
    pub atlas_path: String,
    pub entries: Vec<(String, AtlasEntry)>,
}

impl AtlasManifest {
    pub fn get(&self, name: &str) -> Option<AtlasEntry> {
        self.entries
            .iter()
            .find_map(|(entry_name, entry)| (entry_name == name).then_some(*entry))
    }
}
