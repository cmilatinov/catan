//! Writes the table and the lamp over it: `assets/models/table.glb`, a wooden table with
//! a raised rim round a green felt inset, and `assets/models/lamp.glb`, a pendant lamp.
//!
//! `cargo run --example table_model`
//!
//! The table's top is at height 0, where the board and the dice tray sit, and its
//! materials read the Poly Haven textures in `assets/textures`; the lamp's origin is the
//! bulb, where the scene puts its spot light. Every box has rounded edges, and every face
//! is textured by planar projection with real UVs, so the wood grain runs along each
//! board. The engine writes each file's `.meta` the first time it loads the assets.

mod geometry;
mod glb;

use std::path::Path;

use geometry::{Lathe, Mesh, OutlinePoint, Point, RoundedBox};
use glb::{Colour, Material, Model, Part, TextureFiles};

/// The world size one repeat of the wood texture covers.
const WOOD_REPEAT: f32 = 40.0;
/// The world size one repeat of the felt texture covers.
const FELT_REPEAT: f32 = 8.0;

/// The table top's half size, outside the rim.
const TOP_HALF_LENGTH: f32 = 12.5;
const TOP_HALF_DEPTH: f32 = 10.5;
const TOP_THICKNESS: f32 = 0.65;
/// The rim's width and how far it stands above the felt.
const RIM_WIDTH: f32 = 1.3;
const RIM_HEIGHT: f32 = 0.4;
/// How far the legs reach below the top, down to the floor.
const LEG_LENGTH: f32 = 20.0;
const LEG_HALF_WIDTH: f32 = 0.6;
const APRON_DEPTH: f32 = 1.6;

fn main() {
    let models = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("models");
    for (name, model) in [("table.glb", table()), ("lamp.glb", lamp())] {
        let path = models.join(name);
        std::fs::write(&path, model.to_glb()).unwrap_or_else(|err| panic!("write {path:?}: {err}"));
    }
}

fn table() -> Model {
    Model {
        parts: vec![
            Part {
                name: "table_wood",
                mesh: table_wood(),
                material: 0,
            },
            Part {
                name: "table_felt",
                mesh: table_felt(),
                material: 1,
            },
        ],
        materials: vec![wood(), felt()],
    }
}

fn wood() -> Material {
    Material {
        name: "table_wood",
        base_colour: Colour::WHITE,
        metallic: 0.0,
        roughness: 1.0,
        emissive: Colour::grey(0.0),
        textures: Some(TextureFiles {
            base_colour: "../textures/dark_wood_diff_2k.jpg",
            normal: "../textures/dark_wood_nor_gl_2k.jpg",
            roughness: "../textures/dark_wood_rough_2k.jpg",
            normal_scale: 1.0,
        }),
    }
}

/// The felt texture is a light lime cloth; the factor darkens it to a deep baize green.
fn felt() -> Material {
    Material {
        name: "table_felt",
        base_colour: Colour {
            red: 0.06,
            green: 0.2,
            blue: 0.4,
        },
        metallic: 0.0,
        roughness: 1.0,
        emissive: Colour::grey(0.0),
        textures: Some(TextureFiles {
            base_colour: "../textures/stretch_poplin_diff_2k.jpg",
            normal: "../textures/stretch_poplin_nor_gl_2k.jpg",
            roughness: "../textures/stretch_poplin_rough_2k.jpg",
            normal_scale: 0.6,
        }),
    }
}

fn wooden(centre: Point, half_size: Point, radius: f32) -> RoundedBox {
    RoundedBox {
        centre,
        half_size,
        radius,
        texture_size: WOOD_REPEAT,
    }
}

fn table_wood() -> Mesh {
    let mut mesh = Mesh::default();
    let boxes = [top()]
        .into_iter()
        .chain(rim())
        .chain(aprons())
        .chain(legs());
    for part in boxes {
        part.add_to(&mut mesh);
    }
    mesh
}

/// The slab under the felt, whose top is just below the felt's.
fn top() -> RoundedBox {
    let half_thickness = TOP_THICKNESS * 0.5;
    wooden(
        Point::new(0.0, -0.05 - half_thickness, 0.0),
        Point::new(TOP_HALF_LENGTH, half_thickness, TOP_HALF_DEPTH),
        0.18,
    )
}

/// The four rails round the felt: the long ones run the table's length, the short ones fit
/// between them.
fn rim() -> Vec<RoundedBox> {
    let half_width = RIM_WIDTH * 0.5;
    let bottom = -0.1;
    let half_height = (RIM_HEIGHT - bottom) * 0.5;
    let y = bottom + half_height;
    let long_z = TOP_HALF_DEPTH - half_width;
    let short_x = TOP_HALF_LENGTH - half_width;
    let short_half_depth = TOP_HALF_DEPTH - RIM_WIDTH;
    let rail = |centre, half_size| wooden(centre, half_size, 0.16);
    vec![
        rail(
            Point::new(0.0, y, long_z),
            Point::new(TOP_HALF_LENGTH, half_height, half_width),
        ),
        rail(
            Point::new(0.0, y, -long_z),
            Point::new(TOP_HALF_LENGTH, half_height, half_width),
        ),
        rail(
            Point::new(short_x, y, 0.0),
            Point::new(half_width, half_height, short_half_depth),
        ),
        rail(
            Point::new(-short_x, y, 0.0),
            Point::new(half_width, half_height, short_half_depth),
        ),
    ]
}

/// The boards under the top that join the legs, set in from its edge.
fn aprons() -> Vec<RoundedBox> {
    let inset = 1.2;
    let half_thickness = 0.25;
    let half_height = APRON_DEPTH * 0.5;
    let y = -TOP_THICKNESS - half_height;
    let x = TOP_HALF_LENGTH - inset;
    let z = TOP_HALF_DEPTH - inset;
    let board = |centre, half_size| wooden(centre, half_size, 0.08);
    vec![
        board(
            Point::new(0.0, y, z),
            Point::new(x, half_height, half_thickness),
        ),
        board(
            Point::new(0.0, y, -z),
            Point::new(x, half_height, half_thickness),
        ),
        board(
            Point::new(x, y, 0.0),
            Point::new(half_thickness, half_height, z),
        ),
        board(
            Point::new(-x, y, 0.0),
            Point::new(half_thickness, half_height, z),
        ),
    ]
}

fn legs() -> Vec<RoundedBox> {
    let inset = 1.2;
    let half_length = LEG_LENGTH * 0.5;
    let y = -TOP_THICKNESS - half_length;
    let x = TOP_HALF_LENGTH - inset;
    let z = TOP_HALF_DEPTH - inset;
    let half_size = Point::new(LEG_HALF_WIDTH, half_length, LEG_HALF_WIDTH);
    [
        Point::new(x, y, z),
        Point::new(-x, y, z),
        Point::new(x, y, -z),
        Point::new(-x, y, -z),
    ]
    .into_iter()
    .map(|centre| wooden(centre, half_size, 0.12))
    .collect()
}

/// The felt: a thin sheet whose top is at height 0, its edges tucked under the rim.
fn table_felt() -> Mesh {
    let mut mesh = Mesh::default();
    let tuck = 0.1;
    RoundedBox {
        centre: Point::new(0.0, -0.06, 0.0),
        half_size: Point::new(
            TOP_HALF_LENGTH - RIM_WIDTH + tuck,
            0.06,
            TOP_HALF_DEPTH - RIM_WIDTH + tuck,
        ),
        radius: 0.03,
        texture_size: FELT_REPEAT,
    }
    .add_to(&mut mesh);
    mesh
}

/// How many segments the lamp's round parts take.
const LAMP_SEGMENTS: u32 = 48;

fn lamp() -> Model {
    Model {
        parts: vec![
            Part {
                name: "lamp_shade",
                mesh: lathed(&[shade_outside(), shade_rim()]),
                material: 0,
            },
            Part {
                name: "lamp_shade_inside",
                mesh: lathed(&[shade_inside()]),
                material: 1,
            },
            Part {
                name: "lamp_fittings",
                mesh: lathed(&fittings()),
                material: 2,
            },
            Part {
                name: "lamp_bulb",
                mesh: lathed(&[bulb()]),
                material: 3,
            },
        ],
        materials: lamp_materials(),
    }
}

fn lamp_materials() -> Vec<Material> {
    let plain = |name, base_colour, metallic, roughness, emissive| Material {
        name,
        base_colour,
        metallic,
        roughness,
        emissive,
        textures: None,
    };
    let enamel = Colour {
        red: 0.02,
        green: 0.07,
        blue: 0.04,
    };
    let cream = Colour {
        red: 0.85,
        green: 0.78,
        blue: 0.62,
    };
    let brass = Colour {
        red: 0.75,
        green: 0.55,
        blue: 0.28,
    };
    let warm = Colour {
        red: 1.0,
        green: 0.8,
        blue: 0.55,
    };
    // The bulb shows faintly through the enamel, as through a cased-glass shade.
    let enamel_glow = Colour {
        red: 0.09,
        green: 0.16,
        blue: 0.07,
    };
    vec![
        plain("lamp_enamel", enamel, 0.0, 0.3, enamel_glow),
        plain("lamp_shade_inside", cream, 0.0, 0.6, warm),
        plain("lamp_brass", brass, 1.0, 0.35, Colour::grey(0.0)),
        plain("lamp_bulb", Colour::WHITE, 0.0, 0.2, warm),
    ]
}

fn lathed(outlines: &[Vec<OutlinePoint>]) -> Mesh {
    let mut mesh = Mesh::default();
    for outline in outlines {
        Lathe {
            outline,
            centre: Point::new(0.0, 0.0, 0.0),
            segments: LAMP_SEGMENTS,
        }
        .add_to(&mut mesh);
    }
    mesh
}

/// A point of an outline: its distance from the axis and its height.
const fn at(radius: f32, height: f32) -> OutlinePoint {
    OutlinePoint { radius, height }
}

/// The shade's outer surface, a dome flaring to its rim, climbing from the rim.
fn shade_outside() -> Vec<OutlinePoint> {
    vec![
        at(2.4, -0.6),
        at(2.25, -0.2),
        at(1.95, 0.35),
        at(1.5, 0.85),
        at(0.95, 1.25),
        at(0.5, 1.45),
    ]
}

/// The shade's inner surface, a little inside the outer, descending to the rim.
fn shade_inside() -> Vec<OutlinePoint> {
    vec![
        at(0.45, 1.39),
        at(0.9, 1.19),
        at(1.44, 0.8),
        at(1.89, 0.31),
        at(2.19, -0.22),
        at(2.34, -0.6),
    ]
}

/// The flat ring under the rim, between the inner and outer surfaces.
fn shade_rim() -> Vec<OutlinePoint> {
    vec![at(2.34, -0.6), at(2.4, -0.6)]
}

/// The brass cap on the shade, the socket down to the bulb, and the cord up to the
/// ceiling.
fn fittings() -> [Vec<OutlinePoint>; 4] {
    [
        vec![at(0.0, 1.38), at(0.55, 1.38)],
        vec![at(0.55, 1.38), at(0.55, 1.7), at(0.3, 1.95), at(0.3, 2.1)],
        vec![at(0.2, 0.3), at(0.2, 1.4)],
        vec![at(0.05, 2.1), at(0.05, 40.0)],
    ]
}

/// A sphere round the origin, from its bottom pole up.
fn bulb() -> Vec<OutlinePoint> {
    let radius = 0.42;
    let steps = 16;
    (0..=steps)
        .map(|step| {
            let angle = std::f32::consts::PI * step as f32 / steps as f32;
            OutlinePoint {
                radius: radius * angle.sin(),
                height: -radius * angle.cos(),
            }
        })
        .collect()
}
