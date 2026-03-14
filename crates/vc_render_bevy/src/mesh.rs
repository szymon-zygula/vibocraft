use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};

use vc_assets::AtlasManifest;
use vc_model::{BlockCoord, BlockId, Chunk, World};

pub trait ChunkMesher: Send + Sync + 'static {
    fn build_chunk_mesh(&self, world: &World, chunk: &Chunk, atlas: &AtlasManifest)
    -> Option<Mesh>;
}

#[derive(Default)]
pub struct VisibleFaceMesher;

impl ChunkMesher for VisibleFaceMesher {
    fn build_chunk_mesh(
        &self,
        world: &World,
        chunk: &Chunk,
        atlas: &AtlasManifest,
    ) -> Option<Mesh> {
        let mut positions = Vec::<[f32; 3]>::new();
        let mut normals = Vec::<[f32; 3]>::new();
        let mut uvs = Vec::<[f32; 2]>::new();
        let mut indices = Vec::<u32>::new();

        let origin = vc_model::chunk::chunk_origin(chunk.coord());

        for local_y in 0..vc_model::chunk::CHUNK_EDGE {
            for local_z in 0..vc_model::chunk::CHUNK_EDGE {
                for local_x in 0..vc_model::chunk::CHUNK_EDGE {
                    let local = vc_model::LocalBlockCoord {
                        x: local_x as u8,
                        y: local_y as u8,
                        z: local_z as u8,
                    };
                    let block = chunk.get(local);
                    if !block.is_solid() {
                        continue;
                    }

                    let world_block = BlockCoord {
                        x: origin.x + local_x as i32,
                        y: origin.y + local_y as i32,
                        z: origin.z + local_z as i32,
                    };

                    for face in FACES {
                        let neighbor = BlockCoord {
                            x: world_block.x + face.offset[0],
                            y: world_block.y + face.offset[1],
                            z: world_block.z + face.offset[2],
                        };

                        if world.get_block(neighbor).is_solid() {
                            continue;
                        }

                        let tile = atlas
                            .get((face.texture_name)(block))
                            .expect("atlas entry should exist for each block face");
                        let base = positions.len() as u32;

                        for vertex in face.vertices {
                            positions.push([
                                world_block.x as f32 + vertex[0],
                                world_block.y as f32 + vertex[1],
                                world_block.z as f32 + vertex[2],
                            ]);
                            normals.push(face.normal);
                        }

                        uvs.extend_from_slice(&[
                            [tile.uv_min[0], tile.uv_max[1]],
                            [tile.uv_max[0], tile.uv_max[1]],
                            [tile.uv_max[0], tile.uv_min[1]],
                            [tile.uv_min[0], tile.uv_min[1]],
                        ]);

                        indices.extend_from_slice(&[
                            base,
                            base + 1,
                            base + 2,
                            base,
                            base + 2,
                            base + 3,
                        ]);
                    }
                }
            }
        }

        if positions.is_empty() {
            return None;
        }

        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.insert_indices(Indices::U32(indices));
        Some(mesh)
    }
}

struct Face {
    offset: [i32; 3],
    normal: [f32; 3],
    vertices: [[f32; 3]; 4],
    texture_name: fn(BlockId) -> &'static str,
}

const FACES: &[Face] = &[
    Face {
        offset: [0, 1, 0],
        normal: [0.0, 1.0, 0.0],
        vertices: [
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        texture_name: top_texture,
    },
    Face {
        offset: [0, -1, 0],
        normal: [0.0, -1.0, 0.0],
        vertices: [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
        texture_name: bottom_texture,
    },
    Face {
        offset: [0, 0, -1],
        normal: [0.0, 0.0, -1.0],
        vertices: [
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
        texture_name: side_texture,
    },
    Face {
        offset: [0, 0, 1],
        normal: [0.0, 0.0, 1.0],
        vertices: [
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ],
        texture_name: side_texture,
    },
    Face {
        offset: [-1, 0, 0],
        normal: [-1.0, 0.0, 0.0],
        vertices: [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
        ],
        texture_name: side_texture,
    },
    Face {
        offset: [1, 0, 0],
        normal: [1.0, 0.0, 0.0],
        vertices: [
            [1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
        ],
        texture_name: side_texture,
    },
];

fn top_texture(block: BlockId) -> &'static str {
    match block {
        BlockId::Grass => "grass_top",
        BlockId::Dirt => "dirt",
        BlockId::Stone => "stone",
        BlockId::Air => "grass_top",
    }
}

fn bottom_texture(block: BlockId) -> &'static str {
    match block {
        BlockId::Grass | BlockId::Dirt => "dirt",
        BlockId::Stone => "stone",
        BlockId::Air => "dirt",
    }
}

fn side_texture(block: BlockId) -> &'static str {
    match block {
        BlockId::Grass => "grass_side",
        BlockId::Dirt => "dirt",
        BlockId::Stone => "stone",
        BlockId::Air => "grass_side",
    }
}
