use serde::{Deserialize, Serialize};

use crate::block::BlockId;

pub const CHUNK_EDGE: usize = 16;
pub const CHUNK_VOLUME: usize = CHUNK_EDGE * CHUNK_EDGE * CHUNK_EDGE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChunkCoord {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LocalBlockCoord {
    pub x: u8,
    pub y: u8,
    pub z: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BlockCoord {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chunk {
    coord: ChunkCoord,
    blocks: Vec<BlockId>,
}

impl Chunk {
    pub fn new(coord: ChunkCoord) -> Self {
        Self {
            coord,
            blocks: vec![BlockId::Air; CHUNK_VOLUME],
        }
    }

    pub const fn coord(&self) -> ChunkCoord {
        self.coord
    }

    pub fn get(&self, local: LocalBlockCoord) -> BlockId {
        self.blocks[index(local)]
    }

    pub fn set(&mut self, local: LocalBlockCoord, block: BlockId) {
        let slot = index(local);
        self.blocks[slot] = block;
    }

    pub fn blocks(&self) -> &[BlockId] {
        &self.blocks
    }
}

pub const fn world_to_chunk(value: i32) -> (i32, u8) {
    let chunk = value.div_euclid(CHUNK_EDGE as i32);
    let local = value.rem_euclid(CHUNK_EDGE as i32) as u8;
    (chunk, local)
}

pub const fn chunk_origin(coord: ChunkCoord) -> BlockCoord {
    BlockCoord {
        x: coord.x * CHUNK_EDGE as i32,
        y: coord.y * CHUNK_EDGE as i32,
        z: coord.z * CHUNK_EDGE as i32,
    }
}

pub const fn index(local: LocalBlockCoord) -> usize {
    local.y as usize * CHUNK_EDGE * CHUNK_EDGE + local.z as usize * CHUNK_EDGE + local.x as usize
}
