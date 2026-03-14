use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{
    block::BlockId,
    chunk::{
        BlockCoord, CHUNK_EDGE, Chunk, ChunkCoord, LocalBlockCoord, chunk_origin, world_to_chunk,
    },
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct FlatWorldParams {
    pub width_blocks: u32,
    pub depth_blocks: u32,
    pub ground_height: u32,
    pub world_height: u32,
}

impl Default for FlatWorldParams {
    fn default() -> Self {
        Self {
            width_blocks: 256,
            depth_blocks: 256,
            ground_height: 4,
            world_height: 16,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct WorldDescriptor {
    pub chunk_edge: u8,
    pub width_blocks: u32,
    pub depth_blocks: u32,
    pub ground_height: u32,
    pub world_height: u32,
}

#[derive(Debug, Clone)]
pub struct World {
    descriptor: WorldDescriptor,
    chunks: HashMap<ChunkCoord, Chunk>,
}

impl World {
    pub fn generate_flat(params: FlatWorldParams) -> Self {
        let descriptor = WorldDescriptor {
            chunk_edge: CHUNK_EDGE as u8,
            width_blocks: params.width_blocks,
            depth_blocks: params.depth_blocks,
            ground_height: params.ground_height,
            world_height: params.world_height,
        };

        let chunk_x_count = params.width_blocks.div_ceil(CHUNK_EDGE as u32);
        let chunk_z_count = params.depth_blocks.div_ceil(CHUNK_EDGE as u32);
        let chunk_y_count = params.world_height.div_ceil(CHUNK_EDGE as u32);

        let mut chunks = HashMap::new();

        for chunk_y in 0..chunk_y_count {
            for chunk_z in 0..chunk_z_count {
                for chunk_x in 0..chunk_x_count {
                    let coord = ChunkCoord {
                        x: chunk_x as i32,
                        y: chunk_y as i32,
                        z: chunk_z as i32,
                    };
                    let mut chunk = Chunk::new(coord);
                    let origin = chunk_origin(coord);

                    for local_y in 0..CHUNK_EDGE {
                        for local_z in 0..CHUNK_EDGE {
                            for local_x in 0..CHUNK_EDGE {
                                let world = BlockCoord {
                                    x: origin.x + local_x as i32,
                                    y: origin.y + local_y as i32,
                                    z: origin.z + local_z as i32,
                                };

                                let within_bounds = world.x >= 0
                                    && world.z >= 0
                                    && world.x < params.width_blocks as i32
                                    && world.z < params.depth_blocks as i32
                                    && world.y >= 0
                                    && world.y < params.world_height as i32;

                                if !within_bounds {
                                    continue;
                                }

                                let block = match world.y {
                                    y if y < params.ground_height as i32 - 1 => BlockId::Dirt,
                                    y if y == params.ground_height as i32 - 1 => BlockId::Grass,
                                    _ => BlockId::Air,
                                };

                                if block.is_solid() {
                                    chunk.set(
                                        LocalBlockCoord {
                                            x: local_x as u8,
                                            y: local_y as u8,
                                            z: local_z as u8,
                                        },
                                        block,
                                    );
                                }
                            }
                        }
                    }

                    chunks.insert(coord, chunk);
                }
            }
        }

        Self { descriptor, chunks }
    }

    pub const fn descriptor(&self) -> WorldDescriptor {
        self.descriptor
    }

    pub fn chunks(&self) -> impl Iterator<Item = &Chunk> {
        self.chunks.values()
    }

    pub fn get_block(&self, coord: BlockCoord) -> BlockId {
        if coord.x < 0
            || coord.y < 0
            || coord.z < 0
            || coord.x >= self.descriptor.width_blocks as i32
            || coord.z >= self.descriptor.depth_blocks as i32
            || coord.y >= self.descriptor.world_height as i32
        {
            return BlockId::Air;
        }

        let (chunk_x, local_x) = world_to_chunk(coord.x);
        let (chunk_y, local_y) = world_to_chunk(coord.y);
        let (chunk_z, local_z) = world_to_chunk(coord.z);
        let chunk_coord = ChunkCoord {
            x: chunk_x,
            y: chunk_y,
            z: chunk_z,
        };

        self.chunks
            .get(&chunk_coord)
            .map(|chunk| {
                chunk.get(LocalBlockCoord {
                    x: local_x,
                    y: local_y,
                    z: local_z,
                })
            })
            .unwrap_or(BlockId::Air)
    }
}
