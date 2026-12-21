//! Writes the placeholder faces of the development cards that have no art yet: road
//! building, year of plenty, monopoly and victory point. Each is the knight card's frame
//! around an illustration area in the card's colour, with a gold hexagon in the middle
//! and the card's name across the top, where the knight card has its title.
//!
//! `cargo run --release --example card_faces`
//!
//! The faces are written as `assets/card_<name>.png` at the knight card's size, so real
//! art can replace them file for file. The engine writes each face's `.meta` the first
//! time it loads the assets.

use std::path::Path;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};

/// A placeholder face: the file it is written to, the name on it and its colour.
struct Face {
    file: &'static str,
    name: &'static str,
    colour: Rgba<u8>,
}

const FACES: [Face; 4] = [
    Face {
        file: "card_road_building",
        name: "ROAD BUILDING",
        colour: Rgba([178, 128, 86, 255]),
    },
    Face {
        file: "card_year_of_plenty",
        name: "YEAR OF PLENTY",
        colour: Rgba([140, 196, 106, 255]),
    },
    Face {
        file: "card_monopoly",
        name: "MONOPOLY",
        colour: Rgba([160, 128, 206, 255]),
    },
    Face {
        file: "card_victory_point",
        name: "VICTORY POINT",
        colour: Rgba([236, 190, 84, 255]),
    },
];

const GOLD: Rgba<u8> = Rgba([232, 186, 92, 255]);
const INK: Rgba<u8> = Rgba([41, 32, 18, 255]);

/// The knight card's illustration area, in the pixels of its 1024-pixel art, with a
/// pixel to spare on every side so none of the red shows.
const FIELD_LEFT: f32 = 131.0;
const FIELD_RIGHT: f32 = 895.0;
const FIELD_TOP: f32 = 58.0;
const FIELD_BOTTOM: f32 = 965.0;
/// The middle of the knight card's title, and the tallest a name is set.
const TITLE_CENTRE: f32 = 128.0;
const TITLE_SIZE: f32 = 96.0;
/// The space kept between a name and the field's sides.
const TITLE_MARGIN: f32 = 40.0;
/// How far the name's strokes are thickened on each side, which sets it in bold.
const TITLE_WEIGHT: i32 = 3;
/// How much the field darkens from its centre to its corners.
const VIGNETTE: f32 = 0.35;

fn main() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let knight = image::open(assets.join("card_knight.png"))
        .expect("open card_knight.png")
        .to_rgba8();
    let font = FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).expect("the font");
    for face in &FACES {
        let mut card = field(&knight, face.colour);
        title(&mut card, &font, face.name);
        let path = assets.join(format!("{}.png", face.file));
        card.save(&path)
            .unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
        println!("wrote {}", path.display());
    }
}

/// The knight card with its illustration area filled with `colour`, darkening towards
/// the corners, and a gold hexagon outline in the middle.
fn field(knight: &RgbaImage, colour: Rgba<u8>) -> RgbaImage {
    RgbaImage::from_fn(knight.width(), knight.height(), |x, y| {
        let art = *knight.get_pixel(x, y);
        if art.0[3] == 0 {
            // Clear, with no colour, so it adds nothing where the HUD blends the face.
            return Rgba([0, 0, 0, 0]);
        }
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let in_field =
            (FIELD_LEFT..FIELD_RIGHT).contains(&x) && (FIELD_TOP..FIELD_BOTTOM).contains(&y);
        if !in_field {
            return art;
        }
        let across = (x - FIELD_LEFT) / (FIELD_RIGHT - FIELD_LEFT) - 0.5;
        let down = (y - FIELD_TOP) / (FIELD_BOTTOM - FIELD_TOP) - 0.5;
        if (0.17..0.21).contains(&hexagon_distance(across, down * 1.19)) {
            return GOLD;
        }
        shade(
            colour,
            1.0 - VIGNETTE * (across * across + down * down) * 2.0,
        )
    })
}

/// The hexagonal norm of an offset, for a pointy-topped hexagon.
fn hexagon_distance(x: f32, y: f32) -> f32 {
    let (x, y) = (x.abs(), y.abs());
    (x * 3.0_f32.sqrt() * 0.5 + y * 0.5).max(y)
}

fn shade(colour: Rgba<u8>, amount: f32) -> Rgba<u8> {
    let channel = |value: u8| (f32::from(value) * amount).round().clamp(0.0, 255.0) as u8;
    let Rgba([r, g, b, a]) = colour;
    Rgba([channel(r), channel(g), channel(b), a])
}

/// Sets `name` in bold ink across the top of the field, as large as fits.
fn title(card: &mut RgbaImage, font: &FontRef<'_>, name: &str) {
    let room = FIELD_RIGHT - FIELD_LEFT - 2.0 * TITLE_MARGIN;
    let width = line_width(font, name, TITLE_SIZE);
    let size = TITLE_SIZE * (room / width).min(1.0);
    let scaled = font.as_scaled(PxScale::from(size));
    let left = (FIELD_LEFT + FIELD_RIGHT - line_width(font, name, size)) * 0.5;
    let baseline = TITLE_CENTRE + (scaled.ascent() + scaled.descent()) * 0.5;
    let mut caret = left;
    for character in name.chars() {
        let id = scaled.glyph_id(character);
        let glyph = id.with_scale_and_position(size, ab_glyph::point(caret, baseline));
        caret += scaled.h_advance(id);
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            outline.draw(|x, y, coverage| {
                let x = bounds.min.x as i32 + x as i32;
                let y = bounds.min.y as i32 + y as i32;
                stamp(card, x, y, coverage);
            });
        }
    }
}

/// The advance width of `name` set at `size`.
fn line_width(font: &FontRef<'_>, name: &str, size: f32) -> f32 {
    let scaled = font.as_scaled(PxScale::from(size));
    name.chars()
        .map(|character| scaled.h_advance(scaled.glyph_id(character)))
        .sum()
}

/// Inks a disc of `TITLE_WEIGHT` around one pixel of a glyph covered by `coverage`.
fn stamp(card: &mut RgbaImage, x: i32, y: i32, coverage: f32) {
    for dy in -TITLE_WEIGHT..=TITLE_WEIGHT {
        for dx in -TITLE_WEIGHT..=TITLE_WEIGHT {
            if dx * dx + dy * dy <= TITLE_WEIGHT * TITLE_WEIGHT {
                ink(card, x + dx, y + dy, coverage);
            }
        }
    }
}

/// Blends ink over the pixel at `x`, `y` by `coverage`, keeping the darkest blend.
fn ink(card: &mut RgbaImage, x: i32, y: i32, coverage: f32) {
    let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
        return;
    };
    if x >= card.width() || y >= card.height() {
        return;
    }
    let pixel = card.get_pixel_mut(x, y);
    let blend = |under: u8, over: u8| {
        let mixed = f32::from(under) + (f32::from(over) - f32::from(under)) * coverage;
        (mixed.round() as u8).min(under)
    };
    let Rgba([r, g, b, a]) = *pixel;
    let Rgba([ink_r, ink_g, ink_b, _]) = INK;
    *pixel = Rgba([blend(r, ink_r), blend(g, ink_g), blend(b, ink_b), a]);
}
