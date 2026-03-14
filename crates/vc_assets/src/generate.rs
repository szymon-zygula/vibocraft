use std::{
    f32::consts::TAU,
    fs,
    path::{Path, PathBuf},
};

use anyhow::Context;
use hound::{SampleFormat, WavSpec, WavWriter};
use image::{ImageBuffer, Rgba};

use crate::{AtlasEntry, AtlasManifest};

const TILE_SIZE: u32 = 16;
const ATLAS_COLUMNS: u32 = 4;

pub fn ensure_generated_assets(root: impl AsRef<Path>) -> anyhow::Result<AtlasManifest> {
    generate_assets(root)
}

pub fn generate_assets(root: impl AsRef<Path>) -> anyhow::Result<AtlasManifest> {
    let root = root.as_ref();
    let texture_dir = root.join("generated/textures");
    let sound_dir = root.join("generated/sounds");

    fs::create_dir_all(&texture_dir).context("create texture directory")?;
    fs::create_dir_all(&sound_dir).context("create sound directory")?;

    let atlas = build_atlas();
    atlas
        .image
        .save(texture_dir.join("terrain_atlas.png"))
        .context("write terrain atlas")?;

    let manifest = default_manifest();
    fs::write(
        texture_dir.join("terrain_atlas.txt"),
        manifest_to_text(&manifest),
    )
    .context("write atlas metadata")?;

    write_tone(sound_dir.join("step.wav"), 170.0, 0.06, 0.18)?;
    write_tone(sound_dir.join("jump.wav"), 280.0, 0.10, 0.20)?;
    write_tone(sound_dir.join("land.wav"), 120.0, 0.08, 0.25)?;

    Ok(manifest)
}

fn manifest_to_text(manifest: &AtlasManifest) -> String {
    let mut out = String::new();

    for (name, entry) in &manifest.entries {
        out.push_str(&format!(
            "{name} {} {} {} {}\n",
            entry.uv_min[0], entry.uv_min[1], entry.uv_max[0], entry.uv_max[1]
        ));
    }

    out
}

fn write_tone(
    path: PathBuf,
    frequency_hz: f32,
    duration_seconds: f32,
    volume: f32,
) -> anyhow::Result<()> {
    let spec = WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let sample_count = (spec.sample_rate as f32 * duration_seconds) as usize;
    let mut writer = WavWriter::create(path, spec).context("create wav file")?;

    for index in 0..sample_count {
        let progress = index as f32 / sample_count as f32;
        let envelope = 1.0 - progress;
        let sample = (frequency_hz * TAU * index as f32 / spec.sample_rate as f32).sin();
        let crunch = ((frequency_hz * 0.5) * TAU * index as f32 / spec.sample_rate as f32).sin();
        let mixed = (sample * 0.8 + crunch * 0.2) * envelope * volume;
        writer
            .write_sample((mixed * i16::MAX as f32) as i16)
            .context("write wav sample")?;
    }

    writer.finalize().context("finalize wav file")?;
    Ok(())
}

struct AtlasImage {
    image: ImageBuffer<Rgba<u8>, Vec<u8>>,
}

fn build_atlas() -> AtlasImage {
    let rows = 1;
    let width = TILE_SIZE * ATLAS_COLUMNS;
    let height = TILE_SIZE * rows;
    let mut image = ImageBuffer::from_pixel(width, height, Rgba([255, 0, 255, 255]));

    paint_tile(&mut image, 0, grass_top);
    paint_tile(&mut image, 1, dirt);
    paint_tile(&mut image, 2, stone);
    paint_tile(&mut image, 3, grass_side);

    AtlasImage { image }
}

fn paint_tile(
    image: &mut ImageBuffer<Rgba<u8>, Vec<u8>>,
    tile_index: u32,
    pixel: fn(u32, u32) -> Rgba<u8>,
) {
    let start_x = tile_index * TILE_SIZE;

    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            image.put_pixel(start_x + x, y, pixel(x, y));
        }
    }
}

fn grass_top(x: u32, y: u32) -> Rgba<u8> {
    let highlight = ((x * 7 + y * 11) % 17) as u8;
    Rgba([
        72u8.saturating_add(highlight / 8),
        142u8.saturating_add(highlight / 5),
        58u8.saturating_add(highlight / 10),
        255,
    ])
}

fn grass_side(x: u32, y: u32) -> Rgba<u8> {
    let grass_depth = TILE_SIZE / 2;
    if y < grass_depth {
        let variance = ((x * 9 + y * 5) % 15) as u8;
        return Rgba([
            80u8.saturating_add(variance / 6),
            144u8.saturating_add(variance / 4),
            62u8.saturating_add(variance / 8),
            255,
        ]);
    }

    let blend_band = 3;
    if y < grass_depth + blend_band {
        let dirt_pixel = dirt(x, y);
        let variance = ((x * 7 + y * 3) % 11) as u8;
        let grass_pixel = [
            78u8.saturating_add(variance / 5),
            136u8.saturating_add(variance / 3),
            60u8.saturating_add(variance / 7),
        ];
        let blend = (y - grass_depth + 1) as u16;
        let weight = (blend_band + 1) as u16;
        let red =
            (((grass_pixel[0] as u16) * (weight - blend)) + (dirt_pixel[0] as u16) * blend)
                / weight;
        let green =
            (((grass_pixel[1] as u16) * (weight - blend)) + (dirt_pixel[1] as u16) * blend)
                / weight;
        let blue =
            (((grass_pixel[2] as u16) * (weight - blend)) + (dirt_pixel[2] as u16) * blend)
                / weight;
        return Rgba([
            red as u8,
            green as u8,
            blue as u8,
            255,
        ]);
    }

    dirt(x, y)
}

fn dirt(x: u32, y: u32) -> Rgba<u8> {
    let variance = (((x * 13 + y * 7) % 19) as u8).saturating_sub(9);
    Rgba([
        95u8.saturating_add(variance / 3),
        78u8.saturating_add(variance / 4),
        60u8.saturating_add(variance / 5),
        255,
    ])
}

fn stone(x: u32, y: u32) -> Rgba<u8> {
    let variance = ((x * 5 + y * 11) % 23) as u8;
    let shade = 105u8.saturating_add(variance / 3);
    Rgba([shade, shade, shade.saturating_add(3), 255])
}

fn default_manifest() -> AtlasManifest {
    let atlas_path = "generated/textures/terrain_atlas.png".to_string();
    let tile_uv = |index: u32| {
        let tile_width = 1.0 / ATLAS_COLUMNS as f32;
        let min_x = index as f32 * tile_width;
        let max_x = min_x + tile_width;
        AtlasEntry {
            uv_min: [min_x, 0.0],
            uv_max: [max_x, 1.0],
        }
    };

    AtlasManifest {
        atlas_path,
        entries: vec![
            ("grass_top".to_string(), tile_uv(0)),
            ("dirt".to_string(), tile_uv(1)),
            ("stone".to_string(), tile_uv(2)),
            ("grass_side".to_string(), tile_uv(3)),
        ],
    }
}
