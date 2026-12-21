//! Writes the die model and its two pip textures: `assets/models/die.obj`, a cube with
//! rounded edges two units across, and `assets/die_ivory.png` and `assets/die_red.png`,
//! a strip of the six faces in a row.
//!
//! `cargo run --example die_model`
//!
//! Each face is a grid whose outer rows bend round the edges: a point on the cube is pulled
//! onto a rounded cube by clamping it into an inner box and pushing it back out by the
//! rounding radius, which also gives its smooth normal. Face `n` of the model maps to cell
//! `n` of the strip, and opposite faces add up to 7, as `catan::dice` reads them. The
//! engine writes each file's `.meta` the first time it loads the assets.

use std::fmt::Write as _;
use std::path::Path;

use image::{Rgba, RgbaImage};

/// How far the rounding reaches in from each edge, as a share of the half edge.
const ROUNDING: f32 = 0.16;
/// How many grid steps each rounded edge of a face takes.
const ROUNDING_STEPS: u32 = 4;
/// The edge of one face's cell in the texture strip, in pixels.
const CELL: u32 = 256;
/// A pip's radius, as a share of a cell.
const PIP_RADIUS: f32 = 0.085;

/// A colour scheme for one die.
struct Finish {
    name: &'static str,
    body: Rgba<u8>,
    pip: Rgba<u8>,
}

const FINISHES: [Finish; 2] = [
    Finish {
        name: "die_ivory",
        body: Rgba([238, 230, 212, 255]),
        pip: Rgba([34, 30, 28, 255]),
    },
    Finish {
        name: "die_red",
        body: Rgba([168, 32, 36, 255]),
        pip: Rgba([244, 236, 218, 255]),
    },
];

/// A face of the cube: its value, outward normal and the two in-plane axes its texture
/// cell runs along.
struct Face {
    value: u32,
    normal: Point,
    across: Point,
    up: Point,
}

#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
    z: f32,
}

impl Point {
    const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    fn scaled(self, by: f32) -> Self {
        Self::new(self.x * by, self.y * by, self.z * by)
    }

    fn plus(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    fn minus(self, other: Self) -> Self {
        self.plus(other.scaled(-1.0))
    }

    fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    fn normalized(self) -> Self {
        self.scaled(1.0 / self.dot(self).sqrt())
    }

    fn clamped(self, limit: f32) -> Self {
        Self::new(
            self.x.clamp(-limit, limit),
            self.y.clamp(-limit, limit),
            self.z.clamp(-limit, limit),
        )
    }
}

const X: Point = Point::new(1.0, 0.0, 0.0);
const Y: Point = Point::new(0.0, 1.0, 0.0);
const Z: Point = Point::new(0.0, 0.0, 1.0);
const NEG_X: Point = Point::new(-1.0, 0.0, 0.0);
const NEG_Y: Point = Point::new(0.0, -1.0, 0.0);
const NEG_Z: Point = Point::new(0.0, 0.0, -1.0);

const FACES: [Face; 6] = [
    Face {
        value: 1,
        normal: Y,
        across: X,
        up: NEG_Z,
    },
    Face {
        value: 6,
        normal: NEG_Y,
        across: X,
        up: Z,
    },
    Face {
        value: 2,
        normal: X,
        across: NEG_Z,
        up: Y,
    },
    Face {
        value: 5,
        normal: NEG_X,
        across: Z,
        up: Y,
    },
    Face {
        value: 3,
        normal: Z,
        across: X,
        up: Y,
    },
    Face {
        value: 4,
        normal: NEG_Z,
        across: NEG_X,
        up: Y,
    },
];

/// A pip's centre in its face's cell, from the cell's top left, as shares of the cell.
struct Pip {
    across: f32,
    down: f32,
}

const LOW: f32 = 0.27;
const MID: f32 = 0.5;
const HIGH: f32 = 0.73;

fn pips(value: u32) -> Vec<Pip> {
    let at = |across, down| Pip { across, down };
    match value {
        1 => vec![at(MID, MID)],
        2 => vec![at(LOW, LOW), at(HIGH, HIGH)],
        3 => vec![at(LOW, LOW), at(MID, MID), at(HIGH, HIGH)],
        4 => vec![at(LOW, LOW), at(HIGH, LOW), at(LOW, HIGH), at(HIGH, HIGH)],
        5 => vec![
            at(LOW, LOW),
            at(HIGH, LOW),
            at(MID, MID),
            at(LOW, HIGH),
            at(HIGH, HIGH),
        ],
        6 => vec![
            at(LOW, LOW),
            at(HIGH, LOW),
            at(LOW, MID),
            at(HIGH, MID),
            at(LOW, HIGH),
            at(HIGH, HIGH),
        ],
        _ => panic!("a die has no face {value}"),
    }
}

fn main() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let model = assets.join("models").join("die.obj");
    std::fs::write(&model, obj()).unwrap_or_else(|err| panic!("write {model:?}: {err}"));
    for finish in &FINISHES {
        let path = assets.join(format!("{}.png", finish.name));
        strip(finish)
            .save(&path)
            .unwrap_or_else(|err| panic!("write {path:?}: {err}"));
    }
}

/// The in-plane grid coordinates of a face, from -1 to 1: rounding steps evenly spaced in
/// angle at each end, one flat span between.
fn grid() -> Vec<f32> {
    let flat = 1.0 - ROUNDING;
    let edge: Vec<f32> = (0..=ROUNDING_STEPS)
        .map(|step| {
            let angle = std::f32::consts::FRAC_PI_4 * step as f32 / ROUNDING_STEPS as f32;
            flat + ROUNDING * angle.tan()
        })
        .collect();
    edge.iter()
        .rev()
        .map(|offset| -offset)
        .chain(edge.iter().copied())
        .collect()
}

fn obj() -> String {
    let mut obj = String::from("# Catan die, written by examples/die_model.rs\no Die\n");
    let grid = grid();
    let side = grid.len() as u32;
    let mut first_vertex = 1;
    for face in &FACES {
        write_face_vertices(&mut obj, face, &grid);
        write_face_quads(&mut obj, face, first_vertex, side);
        first_vertex += side * side;
    }
    obj
}

fn write_face_vertices(obj: &mut String, face: &Face, grid: &[f32]) {
    let flat = 1.0 - ROUNDING;
    for &down in grid {
        for &across in grid {
            let on_cube = face
                .normal
                .plus(face.across.scaled(across))
                .plus(face.up.scaled(-down));
            let inner = on_cube.clamped(flat);
            let normal = on_cube.minus(inner).normalized();
            let position = inner.plus(normal.scaled(ROUNDING));
            let u = (face.value - 1) as f32 / 6.0 + (across + 1.0) / 12.0;
            let v = 1.0 - (down + 1.0) / 2.0;
            let _ = writeln!(
                obj,
                "v {:.6} {:.6} {:.6}",
                position.x, position.y, position.z
            );
            let _ = writeln!(obj, "vt {u:.6} {v:.6}");
            let _ = writeln!(obj, "vn {:.6} {:.6} {:.6}", normal.x, normal.y, normal.z);
        }
    }
}

/// The face's grid as triangles, wound counter-clockwise seen from outside.
fn write_face_quads(obj: &mut String, face: &Face, first: u32, side: u32) {
    let outward = face.across.cross(face.up.scaled(-1.0)).dot(face.normal) < 0.0;
    for row in 0..side - 1 {
        for column in 0..side - 1 {
            let corner = |r: u32, c: u32| first + r * side + c;
            let quad = [
                corner(row, column),
                corner(row + 1, column),
                corner(row + 1, column + 1),
                corner(row, column + 1),
            ];
            let order: Vec<u32> = if outward {
                quad.to_vec()
            } else {
                quad.iter().rev().copied().collect()
            };
            for triangle in [
                [order[0], order[1], order[2]],
                [order[0], order[2], order[3]],
            ] {
                let [a, b, c] = triangle;
                let _ = writeln!(obj, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}");
            }
        }
    }
}

/// The six faces in a row, each cell its face's pips on the body colour.
fn strip(finish: &Finish) -> RgbaImage {
    let mut image = RgbaImage::from_pixel(CELL * 6, CELL, finish.body);
    for value in 1..=6 {
        for pip in pips(value) {
            draw_pip(&mut image, finish, value, &pip);
        }
    }
    image
}

/// A pip with a soft edge and a slightly darker centre, so it reads as a dimple.
fn draw_pip(image: &mut RgbaImage, finish: &Finish, value: u32, pip: &Pip) {
    let size = CELL as f32;
    let centre_x = (value - 1) as f32 * size + pip.across * size;
    let centre_y = pip.down * size;
    let radius = PIP_RADIUS * size;
    let reach = radius.ceil() as i64 + 2;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let x = centre_x as i64 + dx;
            let y = centre_y as i64 + dy;
            let distance =
                ((x as f32 + 0.5 - centre_x).powi(2) + (y as f32 + 0.5 - centre_y).powi(2)).sqrt();
            let coverage = (radius - distance + 0.5).clamp(0.0, 1.0);
            if coverage > 0.0 {
                let depth = 1.0 - 0.18 * (1.0 - distance / radius).max(0.0);
                let pixel = image.get_pixel_mut(x as u32, y as u32);
                *pixel = blend(*pixel, finish.pip, coverage, depth);
            }
        }
    }
}

fn blend(under: Rgba<u8>, over: Rgba<u8>, coverage: f32, depth: f32) -> Rgba<u8> {
    let mix = |below: u8, above: u8| {
        let above = f32::from(above) * depth;
        (f32::from(below) * (1.0 - coverage) + above * coverage).round() as u8
    };
    Rgba([
        mix(under[0], over[0]),
        mix(under[1], over[1]),
        mix(under[2], over[2]),
        255,
    ])
}
