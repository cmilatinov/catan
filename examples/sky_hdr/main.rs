//! Writes the room's sky, `assets/sky/winter_lodge_4k.hdr`, from the developer's winter
//! lodge panorama `winter_lodge_8k.jpg` beside this file.
//!
//! `cargo run --release --example sky_hdr`
//!
//! The panorama is an 8-bit sRGB equirectangular image, so it has no light brighter
//! than white. The converter decodes it to linear light, scales it down to the size
//! the engine can show, turns it so the fireplace sits 75 degrees to one side of the
//! default camera's view (world direction -X, slightly +Z) and the room shows behind
//! the table, and lifts the warm highlights (the fire, the lamp shades, candles and
//! lanterns) up to three times, so they light the board through the sky light and
//! glow through bloom without losing their detail. The scene's Rim Light comes from
//! the fire's direction. Everything darker or cooler, the snow in the windows
//! included, is only dimmed by the room scale. The engine writes the `.meta` the
//! first time it loads the sky.

use std::f32::consts::TAU;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use image::codecs::hdr::HdrEncoder;
use image::imageops::{self, FilterType};
use image::{Rgb, Rgb32FImage};

const SOURCE: &str = "examples/sky_hdr/winter_lodge_8k.jpg";
const OUTPUT: &str = "assets/sky/winter_lodge_4k.hdr";

/// How the panorama is turned and how far its warm highlights are lifted.
struct Grade {
    /// The turn about the vertical axis, in degrees: the panorama's centre column, the
    /// fireplace, moves this far towards increasing longitude.
    yaw_degrees: f32,
    /// The written panorama's width in pixels; its height is half of it. The engine
    /// resamples the sky into cube faces of 1024 pixels, a quarter turn each, so 4096
    /// keeps every pixel it can show; the 8000-pixel source would only add size.
    width: u32,
    /// The scale of the whole room, so the background falls off behind the lamp-lit
    /// board. The scene's sky light intensity makes up the light it takes away.
    room: f32,
    highlights: Highlights,
}

/// The inverse tone map of the warm highlights. A pixel's gain grows from 1 at
/// `start` luminance to `1 + gain` at `full` and above, scaled by how warm it is:
/// none while its blue is as strong as its red, all of it once red leads blue by
/// `warm` of red.
struct Highlights {
    start: f32,
    full: f32,
    gain: f32,
    warm: f32,
}

const GRADE: Grade = Grade {
    yaw_degrees: 165.0,
    width: 4096,
    room: 0.6,
    highlights: Highlights {
        start: 0.45,
        full: 0.95,
        gain: 2.0,
        warm: 0.35,
    },
};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = image::open(root.join(SOURCE))
        .unwrap_or_else(|err| panic!("read {SOURCE}: {err}"))
        .to_rgb8();
    let mut sky = Rgb32FImage::from_fn(source.width(), source.height(), |x, y| {
        linear(source.get_pixel(x, y))
    });
    sky = imageops::resize(&sky, GRADE.width, GRADE.width / 2, FilterType::Lanczos3);
    sky = turned(&sky, GRADE.yaw_degrees);
    for pixel in sky.pixels_mut() {
        *pixel = lifted(*pixel, &GRADE.highlights, GRADE.room);
    }
    write_hdr(&sky, &root.join(OUTPUT));
}

/// The sRGB pixel in linear light.
fn linear(pixel: &Rgb<u8>) -> Rgb<f32> {
    Rgb(pixel
        .0
        .map(|channel| srgb_to_linear(f32::from(channel) / 255.0)))
}

fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// The panorama turned about the vertical axis by `degrees`: every column moves that
/// far right, wrapping round.
fn turned(sky: &Rgb32FImage, degrees: f32) -> Rgb32FImage {
    let width = sky.width();
    let shift = (degrees.to_radians() / TAU * width as f32).round() as i64;
    Rgb32FImage::from_fn(width, sky.height(), |x, y| {
        let from = (i64::from(x) - shift).rem_euclid(i64::from(width));
        *sky.get_pixel(from as u32, y)
    })
}

/// The pixel scaled by `room`, with its warm highlight lifted by [`highlight_gain`].
fn lifted(pixel: Rgb<f32>, highlights: &Highlights, room: f32) -> Rgb<f32> {
    let gain = room * highlight_gain(pixel, highlights);
    Rgb(pixel.0.map(|channel| channel.max(0.0) * gain))
}

fn highlight_gain(pixel: Rgb<f32>, highlights: &Highlights) -> f32 {
    let [red, green, blue] = pixel.0;
    let luminance = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    let brightness = smoothstep(highlights.start, highlights.full, luminance);
    let warmth = smoothstep(0.0, highlights.warm, (red - blue) / red.max(1e-4));
    1.0 + highlights.gain * brightness * brightness * warmth
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn write_hdr(sky: &Rgb32FImage, path: &Path) {
    let file = File::create(path).unwrap_or_else(|err| panic!("create {path:?}: {err}"));
    let pixels: Vec<Rgb<f32>> = sky.pixels().copied().collect();
    HdrEncoder::new(BufWriter::new(file))
        .encode(&pixels, sky.width() as usize, sky.height() as usize)
        .unwrap_or_else(|err| panic!("write {path:?}: {err}"));
}
