use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::Vec2;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};

use crate::noise;

const RIPPLE_SIZE: usize = 256;

pub fn data_image(width: usize, height: usize, format: TextureFormat, data: Vec<u8>, repeat: bool) -> Image {
    let size = Extent3d { width: width as u32, height: height as u32, depth_or_array_layers: 1 };
    let mut image = Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::all());
    image.texture_descriptor.usage |= TextureUsages::COPY_DST;
    let mode = if repeat { ImageAddressMode::Repeat } else { ImageAddressMode::ClampToEdge };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: mode,
        address_mode_v: mode,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

pub fn ripples() -> Image {
    let swell = |at: Vec2| {
        let octave = |cells: i32, seed: u32| noise::wrapped(at * cells as f32, seed, cells);
        octave(6, 1) * 0.55 + octave(13, 2) * 0.30 + octave(29, 3) * 0.15
    };
    let lace = |at: Vec2| {
        let bend = Vec2::new(noise::wrapped(at * 9.0, 5, 9), noise::wrapped(at * 9.0, 6, 9)) * 0.9;
        let bubbles =
            |cells: i32, seed: u32| noise::cells(at * cells as f32 + bend, seed, cells).min(0.6) / 0.6;
        1.0 - (bubbles(11, 8) * 0.62 + bubbles(27, 9) * 0.38)
    };
    let step = 1.0 / RIPPLE_SIZE as f32;
    let mut level: Vec<[f32; 4]> = (0..RIPPLE_SIZE * RIPPLE_SIZE)
        .map(|i| {
            let at = Vec2::new((i % RIPPLE_SIZE) as f32, (i / RIPPLE_SIZE) as f32) * step;
            let here = swell(at);
            let slope = Vec2::new(swell(at + Vec2::X * step), swell(at + Vec2::Y * step)) - here;
            let slope = (slope * 12.0 + 0.5).clamp(Vec2::ZERO, Vec2::ONE);
            [slope.x, slope.y, here, lace(at)]
        })
        .collect();

    let mut data = Vec::with_capacity(RIPPLE_SIZE * RIPPLE_SIZE * 6);
    let mut size = RIPPLE_SIZE;
    let mut levels = 0;
    loop {
        data.extend(level.iter().flatten().map(|v| (v * 255.0).round() as u8));
        levels += 1;
        if size == 1 {
            break;
        }
        let half = size / 2;
        level = (0..half * half)
            .map(|i| {
                let (x, y) = (i % half * 2, i / half * 2);
                let texel = |dx: usize, dy: usize| level[(y + dy) * size + x + dx];
                let four = [texel(0, 0), texel(1, 0), texel(0, 1), texel(1, 1)];
                std::array::from_fn(|c| four.iter().map(|t| t[c]).sum::<f32>() / 4.0)
            })
            .collect();
        size = half;
    }
    let base = vec![0; RIPPLE_SIZE * RIPPLE_SIZE * 4];
    let mut image = data_image(RIPPLE_SIZE, RIPPLE_SIZE, TextureFormat::Rgba8Unorm, base, true);
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image
}
