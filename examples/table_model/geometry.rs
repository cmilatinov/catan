//! Points, triangle meshes, and the two shapes the table and the lamp are built from:
//! boxes with rounded edges and lathed outlines.

use std::f32::consts::{FRAC_PI_4, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub const fn scaled(self, by: f32) -> Self {
        Self::new(self.x * by, self.y * by, self.z * by)
    }

    pub fn plus(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    pub fn minus(self, other: Self) -> Self {
        self.plus(other.scaled(-1.0))
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn normalized(self) -> Self {
        self.scaled(1.0 / self.dot(self).sqrt())
    }

    /// Each coordinate clamped into `-limit..=limit` of the matching coordinate of `limit`.
    fn clamped(self, limit: Self) -> Self {
        Self::new(
            self.x.clamp(-limit.x, limit.x),
            self.y.clamp(-limit.y, limit.y),
            self.z.clamp(-limit.z, limit.z),
        )
    }

    /// Each coordinate's absolute value.
    fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs())
    }
}

pub const X: Point = Point::new(1.0, 0.0, 0.0);
pub const Y: Point = Point::new(0.0, 1.0, 0.0);
pub const Z: Point = Point::new(0.0, 0.0, 1.0);

/// A texture coordinate.
#[derive(Clone, Copy, Debug)]
pub struct Uv {
    pub u: f32,
    pub v: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: Point,
    pub normal: Point,
    pub uv: Uv,
}

/// One triangle, its corners indexes into the mesh's vertices, counter-clockwise seen from
/// the front.
#[derive(Clone, Copy, Debug)]
pub struct Triangle {
    pub first: u32,
    pub second: u32,
    pub third: u32,
}

#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub triangles: Vec<Triangle>,
}

impl Mesh {
    fn next_index(&self) -> u32 {
        u32::try_from(self.vertices.len()).expect("a mesh holds fewer than 2^32 vertices")
    }

    /// Adds a grid of `columns` vertices per row, row by row, joined into quads whose
    /// front faces the side where rows run left to right and columns bottom to top.
    fn add_grid(&mut self, vertices: Vec<Vertex>, columns: u32) {
        let first = self.next_index();
        let rows = u32::try_from(vertices.len()).expect("small grid") / columns;
        self.vertices.extend(vertices);
        for row in 0..rows - 1 {
            for column in 0..columns - 1 {
                let corner = |r: u32, c: u32| first + r * columns + c;
                self.add_quad(
                    corner(row, column),
                    corner(row, column + 1),
                    corner(row + 1, column + 1),
                    corner(row + 1, column),
                );
            }
        }
    }

    fn add_quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.triangles.push(Triangle {
            first: a,
            second: b,
            third: c,
        });
        self.triangles.push(Triangle {
            first: a,
            second: c,
            third: d,
        });
    }
}

/// A box with every edge rounded, textured by planar projection along each face with the
/// texture's U along the face's longer side, so wood grain runs along each board.
pub struct RoundedBox {
    pub centre: Point,
    pub half_size: Point,
    pub radius: f32,
    /// The world size one repeat of the texture covers.
    pub texture_size: f32,
}

/// How many grid steps each rounded edge takes.
const ROUNDING_STEPS: u32 = 4;

/// A face of a box: its outward axis and the two axes across it, with
/// `across x up == outward` so its grid faces out.
struct BoxFace {
    outward: Point,
    across: Point,
    up: Point,
}

const BOX_FACES: [BoxFace; 6] = [
    BoxFace {
        outward: Y,
        across: Z,
        up: X,
    },
    BoxFace {
        outward: Y.scaled(-1.0),
        across: X,
        up: Z,
    },
    BoxFace {
        outward: X,
        across: Y,
        up: Z,
    },
    BoxFace {
        outward: X.scaled(-1.0),
        across: Z,
        up: Y,
    },
    BoxFace {
        outward: Z,
        across: X,
        up: Y,
    },
    BoxFace {
        outward: Z.scaled(-1.0),
        across: Y,
        up: X,
    },
];

impl RoundedBox {
    pub fn add_to(&self, mesh: &mut Mesh) {
        for face in &BOX_FACES {
            let across = self.samples(face.across);
            let up = self.samples(face.up);
            let columns = u32::try_from(across.len()).expect("small grid");
            let vertices = up
                .iter()
                .flat_map(|&v| across.iter().map(move |&a| (a, v)))
                .map(|(a, v)| self.vertex(face, a, v))
                .collect();
            mesh.add_grid(vertices, columns);
        }
    }

    /// The grid coordinates along `axis` from one side of the box to the other: the
    /// rounding steps evenly spaced in angle at each end, one flat span between.
    fn samples(&self, axis: Point) -> Vec<f32> {
        let half = axis.dot(self.half_size).abs();
        let flat = half - self.radius;
        let edge: Vec<f32> = (0..=ROUNDING_STEPS)
            .map(|step| {
                let angle = FRAC_PI_4 * step as f32 / ROUNDING_STEPS as f32;
                flat + self.radius * angle.tan()
            })
            .collect();
        edge.iter()
            .rev()
            .map(|offset| -offset)
            .chain(edge.iter().copied())
            .collect()
    }

    /// The vertex at `across`, `up` on `face`: the point on the sharp box pulled onto the
    /// rounded one by clamping it into the inner box and pushing it out by the radius.
    fn vertex(&self, face: &BoxFace, across: f32, up: f32) -> Vertex {
        let depth = face.outward.dot(self.half_size).abs();
        let on_box = face
            .outward
            .scaled(depth)
            .plus(face.across.scaled(across))
            .plus(face.up.scaled(up));
        let inner_half = self
            .half_size
            .minus(Point::new(1.0, 1.0, 1.0).scaled(self.radius));
        let inner = on_box.clamped(inner_half);
        let normal = on_box.minus(inner).normalized();
        let position = self.centre.plus(inner).plus(normal.scaled(self.radius));
        let uv = self.planar_uv(face, self.centre.plus(on_box));
        Vertex {
            position,
            normal,
            uv,
        }
    }

    /// The face's projection of `point`, with U along the longer of its two axes.
    fn planar_uv(&self, face: &BoxFace, point: Point) -> Uv {
        let extent = |axis: Point| axis.dot(self.half_size.abs());
        let (along, beside) = if extent(face.across) >= extent(face.up) {
            (face.across, face.up)
        } else {
            (face.up, face.across)
        };
        Uv {
            u: along.dot(point) / self.texture_size,
            v: beside.dot(point) / self.texture_size,
        }
    }
}

/// A point of a lathed outline: its distance from the Y axis and its height.
#[derive(Clone, Copy, Debug)]
pub struct OutlinePoint {
    pub radius: f32,
    pub height: f32,
}

/// The surface an outline sweeps round the Y axis. The front faces the side to the right
/// of the outline's direction as seen with Y up and the radius growing to the right, so an
/// outline climbing the axis faces out and one descending faces in.
pub struct Lathe<'a> {
    pub outline: &'a [OutlinePoint],
    pub centre: Point,
    pub segments: u32,
}

impl Lathe<'_> {
    pub fn add_to(&self, mesh: &mut Mesh) {
        let columns = self.segments + 1;
        let rows = self.outline.len();
        let vertices = (0..rows)
            .flat_map(|row| (0..columns).map(move |column| (row, column)))
            .map(|(row, column)| self.vertex(row, column))
            .collect();
        mesh.add_grid(vertices, columns);
    }

    fn vertex(&self, row: usize, column: u32) -> Vertex {
        let point = self.outline[row];
        let turn = column as f32 / self.segments as f32;
        let (sin, cos) = (turn * TAU).sin_cos();
        let (out, up) = self.outline_normal(row);
        Vertex {
            position: self.centre.plus(Point::new(
                point.radius * cos,
                point.height,
                -point.radius * sin,
            )),
            normal: Point::new(out * cos, up, -out * sin),
            uv: Uv {
                u: turn,
                v: row as f32 / (self.outline.len() - 1) as f32,
            },
        }
    }

    /// The outline's normal at `row` from its neighbours, as its outward and upward parts.
    fn outline_normal(&self, row: usize) -> (f32, f32) {
        let before = self.outline[row.saturating_sub(1)];
        let after = self.outline[(row + 1).min(self.outline.len() - 1)];
        let rise = after.height - before.height;
        let spread = after.radius - before.radius;
        let length = (rise * rise + spread * spread).sqrt();
        (rise / length, -spread / length)
    }
}
