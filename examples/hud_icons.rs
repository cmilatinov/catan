//! Writes the HUD icons under `assets/icons`: a round icon per resource cut from its card
//! art, a road, settlement and city icon per player colour rendered from the models, and a
//! development card icon drawn on the card frame.
//!
//! `cargo run --release --example hud_icons`
//!
//! Each icon is drawn at four times its size and box-filtered down, which smooths its
//! edges. The pieces are rasterized here with an orthographic three-quarter view, a
//! depth buffer and one directional light, so no window or GPU is needed. The engine
//! writes each icon's `.meta` the first time it loads the assets.

use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};

/// The edge of a finished icon, in pixels.
const ICON_SIZE: u32 = 128;
/// How many pixels a side of an icon pixel is drawn with before the box filter.
const SUPERSAMPLE: u32 = 4;
const CANVAS: u32 = ICON_SIZE * SUPERSAMPLE;

const GOLD: Rgba<u8> = Rgba([232, 186, 92, 255]);
const OUTLINE: Rgba<u8> = Rgba([28, 22, 14, 255]);
const CARD_FRAME: Rgba<u8> = Rgba([240, 229, 196, 255]);
const CARD_FIELD: Rgba<u8> = Rgba([66, 48, 96, 255]);

/// A disc on a card's art: its centre and radius in the art's pixels.
struct Crop {
    centre_x: f32,
    centre_y: f32,
    radius: f32,
}

/// A resource icon: the card art it is cut from and the disc it shows.
struct ResourceIcon {
    name: &'static str,
    card: &'static str,
    crop: Crop,
}

const RESOURCES: [ResourceIcon; 5] = [
    ResourceIcon {
        name: "brick",
        card: "card_brick.png",
        crop: Crop {
            centre_x: 512.0,
            centre_y: 512.0,
            radius: 175.0,
        },
    },
    ResourceIcon {
        name: "wood",
        card: "card_forest.png",
        crop: Crop {
            centre_x: 520.0,
            centre_y: 420.0,
            radius: 300.0,
        },
    },
    ResourceIcon {
        name: "sheep",
        card: "card_sheep.png",
        crop: Crop {
            centre_x: 535.0,
            centre_y: 590.0,
            radius: 240.0,
        },
    },
    ResourceIcon {
        name: "stone",
        card: "card_stone.png",
        crop: Crop {
            centre_x: 640.0,
            centre_y: 190.0,
            radius: 145.0,
        },
    },
    ResourceIcon {
        name: "wheat",
        card: "card_wheat.png",
        crop: Crop {
            centre_x: 355.0,
            centre_y: 440.0,
            radius: 175.0,
        },
    },
];

/// A piece model and the icon name it is written under.
struct PieceIcon {
    name: &'static str,
    model: &'static str,
}

const PIECES: [PieceIcon; 3] = [
    PieceIcon {
        name: "road",
        model: "models/road.obj",
    },
    PieceIcon {
        name: "settlement",
        model: "models/settlement.obj",
    },
    PieceIcon {
        name: "city",
        model: "models/city.obj",
    },
];

const PLAYER_COLOURS: [&str; 5] = ["red", "blue", "green", "orange", "purple"];

fn main() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let icons = assets.join("icons");
    std::fs::create_dir_all(&icons).expect("create assets/icons");
    for resource in &RESOURCES {
        let card = load(&assets.join(resource.card));
        let icon = downsample(&cut_disc(&card, &resource.crop));
        save(&icon, &icons, &format!("resource_{}", resource.name));
    }
    for piece in &PIECES {
        let mesh = Mesh::load(&assets.join(piece.model));
        for colour in PLAYER_COLOURS {
            let swatch = load(&assets.join(format!("color_{colour}.png")));
            let base = *swatch.get_pixel(0, 0);
            let icon = downsample(&outline(&render(&mesh, base)));
            save(&icon, &icons, &format!("{}_{colour}", piece.name));
        }
    }
    let knight = load(&assets.join("card_knight.png"));
    save(
        &downsample(&development_card(&knight)),
        &icons,
        "development_card",
    );
}

fn load(path: &Path) -> RgbaImage {
    image::open(path)
        .unwrap_or_else(|err| panic!("open {}: {err}", path.display()))
        .to_rgba8()
}

fn save(icon: &RgbaImage, folder: &Path, name: &str) {
    let path: PathBuf = folder.join(format!("{name}.png"));
    icon.save(&path)
        .unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
    println!("wrote {}", path.display());
}

/// Shrinks a canvas by `SUPERSAMPLE`, averaging each block with premultiplied alpha so
/// transparent pixels do not darken the edges.
fn downsample(canvas: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(ICON_SIZE, ICON_SIZE, |x, y| {
        let mut sum = [0.0_f32; 4];
        for dy in 0..SUPERSAMPLE {
            for dx in 0..SUPERSAMPLE {
                let Rgba([r, g, b, a]) =
                    *canvas.get_pixel(x * SUPERSAMPLE + dx, y * SUPERSAMPLE + dy);
                let alpha = f32::from(a) / 255.0;
                sum[0] += f32::from(r) * alpha;
                sum[1] += f32::from(g) * alpha;
                sum[2] += f32::from(b) * alpha;
                sum[3] += alpha;
            }
        }
        unpremultiply(sum, (SUPERSAMPLE * SUPERSAMPLE) as f32)
    })
}

fn unpremultiply([r, g, b, alpha]: [f32; 4], samples: f32) -> Rgba<u8> {
    if alpha <= 0.0 {
        return Rgba([0, 0, 0, 0]);
    }
    let channel = |value: f32| (value / alpha).round().clamp(0.0, 255.0) as u8;
    let coverage = (alpha / samples * 255.0).round() as u8;
    Rgba([channel(r), channel(g), channel(b), coverage])
}

/// The disc `crop` of `card` filling the canvas, inside a gold ring.
fn cut_disc(card: &RgbaImage, crop: &Crop) -> RgbaImage {
    let half = CANVAS as f32 * 0.5;
    let ring = CANVAS as f32 * 0.045;
    RgbaImage::from_fn(CANVAS, CANVAS, |x, y| {
        let offset_x = x as f32 + 0.5 - half;
        let offset_y = y as f32 + 0.5 - half;
        let distance = offset_x.hypot(offset_y);
        if distance > half {
            Rgba([0, 0, 0, 0])
        } else if distance > half - ring {
            GOLD
        } else {
            let scale = crop.radius / (half - ring);
            sample(
                card,
                crop.centre_x + offset_x * scale,
                crop.centre_y + offset_y * scale,
            )
        }
    })
}

fn sample(image: &RgbaImage, x: f32, y: f32) -> Rgba<u8> {
    let x = (x.max(0.0) as u32).min(image.width() - 1);
    let y = (y.max(0.0) as u32).min(image.height() - 1);
    *image.get_pixel(x, y)
}

/// A development card: the knight card's cream frame around a plain field with a gold
/// hexagon, scaled to fit the canvas.
fn development_card(knight: &RgbaImage) -> RgbaImage {
    let scale = knight.height() as f32 / CANVAS as f32;
    let left = (CANVAS as f32 - knight.width() as f32 / scale) * 0.5;
    RgbaImage::from_fn(CANVAS, CANVAS, |x, y| {
        let card_x = (x as f32 - left) * scale;
        let card_y = y as f32 * scale;
        if card_x < 0.0 || card_x >= knight.width() as f32 {
            return Rgba([0, 0, 0, 0]);
        }
        let art = sample(knight, card_x, card_y);
        let point = CardPoint {
            x: card_x / knight.width() as f32,
            y: card_y / knight.height() as f32,
        };
        card_face(art, point)
    })
}

/// A point on a card, from 0 to 1 across and down.
struct CardPoint {
    x: f32,
    y: f32,
}

/// The knight card's illustration area, as fractions of the card image.
const FIELD_LEFT: f32 = 133.0 / 1024.0;
const FIELD_RIGHT: f32 = 893.0 / 1024.0;
const FIELD_TOP: f32 = 60.0 / 1024.0;
const FIELD_BOTTOM: f32 = 963.0 / 1024.0;

fn card_face(art: Rgba<u8>, point: CardPoint) -> Rgba<u8> {
    let in_field = (FIELD_LEFT..FIELD_RIGHT).contains(&point.x)
        && (FIELD_TOP..FIELD_BOTTOM).contains(&point.y);
    if art.0[3] == 0 {
        art
    } else if !in_field {
        CARD_FRAME
    } else if on_hexagon_ring(&point) {
        GOLD
    } else {
        CARD_FIELD
    }
}

/// Whether `point` lies on the gold hexagon outline in the middle of the card.
fn on_hexagon_ring(point: &CardPoint) -> bool {
    let distance = hexagon_distance(point.x - 0.5, point.y - 0.51);
    (0.17..0.22).contains(&distance)
}

/// The hexagonal norm of an offset, for a pointy-topped hexagon.
fn hexagon_distance(x: f32, y: f32) -> f32 {
    let (x, y) = (x.abs(), y.abs());
    (x * 3.0_f32.sqrt() * 0.5 + y * 0.5).max(y)
}

/// A triangle mesh read from an OBJ file.
struct Mesh {
    vertices: Vec<Vector>,
    triangles: Vec<Triangle>,
}

#[derive(Clone, Copy)]
struct Vector {
    x: f32,
    y: f32,
    z: f32,
}

/// Three vertex indexes into a mesh.
struct Triangle {
    a: usize,
    b: usize,
    c: usize,
}

impl Mesh {
    /// Reads the positions and faces of an OBJ file, fanning polygons into triangles.
    fn load(path: &Path) -> Self {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
        let mut mesh = Mesh {
            vertices: Vec::new(),
            triangles: Vec::new(),
        };
        for line in text.lines() {
            let mut words = line.split_whitespace();
            match words.next() {
                Some("v") => mesh.vertices.push(parse_vector(words)),
                Some("f") => mesh.add_face(words.map(face_index).collect()),
                _ => {}
            }
        }
        mesh
    }

    fn add_face(&mut self, corners: Vec<usize>) {
        for pair in corners[1..].windows(2) {
            self.triangles.push(Triangle {
                a: corners[0],
                b: pair[0],
                c: pair[1],
            });
        }
    }
}

fn parse_vector<'a>(mut words: impl Iterator<Item = &'a str>) -> Vector {
    let mut next = || {
        words
            .next()
            .and_then(|word| word.parse().ok())
            .expect("a vertex has three coordinates")
    };
    Vector {
        x: next(),
        y: next(),
        z: next(),
    }
}

/// The zero-based vertex index of an OBJ face corner such as `12/4/7`.
fn face_index(corner: &str) -> usize {
    let index: usize = corner
        .split('/')
        .next()
        .and_then(|index| index.parse().ok())
        .expect("a face corner starts with a vertex index");
    index - 1
}

impl Vector {
    fn sub(self, other: Vector) -> Vector {
        Vector {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    fn cross(self, other: Vector) -> Vector {
        Vector {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    fn dot(self, other: Vector) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    fn normalized(self) -> Vector {
        let length = self.dot(self).sqrt().max(f32::EPSILON);
        Vector {
            x: self.x / length,
            y: self.y / length,
            z: self.z / length,
        }
    }
}

/// The three-quarter view: turned about the vertical axis, then tilted towards the
/// viewer. View space has x right, y up and z towards the viewer.
const YAW_DEGREES: f32 = 35.0;
const PITCH_DEGREES: f32 = 28.0;
/// The light, in view space: from the upper left, in front.
const LIGHT: Vector = Vector {
    x: -0.45,
    y: 0.75,
    z: 0.55,
};
const AMBIENT: f32 = 0.42;
/// The share of the canvas the piece fills along its longer side.
const FILL: f32 = 0.84;

fn to_view(vertex: Vector) -> Vector {
    let (yaw_sin, yaw_cos) = YAW_DEGREES.to_radians().sin_cos();
    let (pitch_sin, pitch_cos) = PITCH_DEGREES.to_radians().sin_cos();
    let turned = Vector {
        x: vertex.x * yaw_cos + vertex.z * yaw_sin,
        y: vertex.y,
        z: -vertex.x * yaw_sin + vertex.z * yaw_cos,
    };
    Vector {
        x: turned.x,
        y: turned.y * pitch_cos - turned.z * pitch_sin,
        z: turned.y * pitch_sin + turned.z * pitch_cos,
    }
}

/// Maps view space onto the canvas so the piece is centred and fills `FILL` of it.
struct Projection {
    centre_x: f32,
    centre_y: f32,
    scale: f32,
}

impl Projection {
    fn fit(points: &[Vector]) -> Self {
        let (min_x, max_x) = bounds(points.iter().map(|point| point.x));
        let (min_y, max_y) = bounds(points.iter().map(|point| point.y));
        let extent = (max_x - min_x).max(max_y - min_y);
        Self {
            centre_x: (min_x + max_x) * 0.5,
            centre_y: (min_y + max_y) * 0.5,
            scale: CANVAS as f32 * FILL / extent,
        }
    }

    /// Canvas pixels, with y down, and the depth towards the viewer.
    fn apply(&self, point: Vector) -> Vector {
        let half = CANVAS as f32 * 0.5;
        Vector {
            x: half + (point.x - self.centre_x) * self.scale,
            y: half - (point.y - self.centre_y) * self.scale,
            z: point.z,
        }
    }
}

fn bounds(values: impl Iterator<Item = f32>) -> (f32, f32) {
    values.fold((f32::MAX, f32::MIN), |(low, high), value| {
        (low.min(value), high.max(value))
    })
}

/// The mesh in `base` colour, flat shaded, on a transparent canvas.
fn render(mesh: &Mesh, base: Rgba<u8>) -> RgbaImage {
    let view: Vec<Vector> = mesh.vertices.iter().copied().map(to_view).collect();
    let projection = Projection::fit(&view);
    let screen: Vec<Vector> = view.iter().map(|&point| projection.apply(point)).collect();
    let mut target = RenderTarget::new();
    for triangle in &mesh.triangles {
        let corners = [triangle.a, triangle.b, triangle.c];
        let normal = face_normal(corners.map(|index| view[index]));
        let colour = shade(base, normal);
        target.fill(corners.map(|index| screen[index]), colour);
    }
    target.image
}

fn face_normal([a, b, c]: [Vector; 3]) -> Vector {
    let normal = b.sub(a).cross(c.sub(a)).normalized();
    // Lit from both sides, so the models' winding does not matter.
    if normal.z < 0.0 {
        Vector {
            x: -normal.x,
            y: -normal.y,
            z: -normal.z,
        }
    } else {
        normal
    }
}

fn shade(base: Rgba<u8>, normal: Vector) -> Rgba<u8> {
    let diffuse = normal.dot(LIGHT.normalized()).max(0.0);
    let light = AMBIENT + (1.0 - AMBIENT) * diffuse;
    let channel = |value: u8| (f32::from(value) * light).round().clamp(0.0, 255.0) as u8;
    Rgba([
        channel(base.0[0]),
        channel(base.0[1]),
        channel(base.0[2]),
        255,
    ])
}

/// A canvas with a depth buffer.
struct RenderTarget {
    image: RgbaImage,
    depth: Vec<f32>,
}

impl RenderTarget {
    fn new() -> Self {
        Self {
            image: RgbaImage::new(CANVAS, CANVAS),
            depth: vec![f32::MIN; (CANVAS * CANVAS) as usize],
        }
    }

    /// Fills a canvas-space triangle where it is nearer than what is drawn.
    fn fill(&mut self, [a, b, c]: [Vector; 3], colour: Rgba<u8>) {
        let area = edge(a, b, c);
        if area.abs() < f32::EPSILON {
            return;
        }
        let (min_x, max_x) = bounds([a.x, b.x, c.x].into_iter());
        let (min_y, max_y) = bounds([a.y, b.y, c.y].into_iter());
        for y in pixel_span(min_y, max_y) {
            for x in pixel_span(min_x, max_x) {
                let point = Vector {
                    x: x as f32 + 0.5,
                    y: y as f32 + 0.5,
                    z: 0.0,
                };
                let weights = [edge(b, c, point), edge(c, a, point), edge(a, b, point)]
                    .map(|weight| weight / area);
                if weights.iter().all(|&weight| weight >= 0.0) {
                    let depth = weights[0] * a.z + weights[1] * b.z + weights[2] * c.z;
                    self.plot(x, y, depth, colour);
                }
            }
        }
    }

    fn plot(&mut self, x: u32, y: u32, depth: f32, colour: Rgba<u8>) {
        let index = (y * CANVAS + x) as usize;
        if depth > self.depth[index] {
            self.depth[index] = depth;
            self.image.put_pixel(x, y, colour);
        }
    }
}

/// Twice the signed area of the triangle `a`, `b`, `point`.
fn edge(a: Vector, b: Vector, point: Vector) -> f32 {
    (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x)
}

fn pixel_span(low: f32, high: f32) -> std::ops::Range<u32> {
    let start = low.floor().max(0.0) as u32;
    let end = (high.ceil().max(0.0) as u32).min(CANVAS);
    start..end
}

/// The width of the dark outline around a piece, in canvas pixels.
const OUTLINE_WIDTH: i64 = 6;

/// Draws a dark outline around the opaque pixels, so a piece reads on light and dark
/// backgrounds alike.
fn outline(piece: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(CANVAS, CANVAS, |x, y| {
        let pixel = *piece.get_pixel(x, y);
        if pixel.0[3] > 0 {
            pixel
        } else if near_opaque(piece, i64::from(x), i64::from(y)) {
            OUTLINE
        } else {
            pixel
        }
    })
}

fn near_opaque(piece: &RgbaImage, x: i64, y: i64) -> bool {
    let canvas = i64::from(CANVAS);
    (-OUTLINE_WIDTH..=OUTLINE_WIDTH).any(|dy| {
        (-OUTLINE_WIDTH..=OUTLINE_WIDTH).any(|dx| {
            let (nx, ny) = (x + dx, y + dy);
            dx * dx + dy * dy <= OUTLINE_WIDTH * OUTLINE_WIDTH
                && (0..canvas).contains(&nx)
                && (0..canvas).contains(&ny)
                && piece.get_pixel(nx as u32, ny as u32).0[3] > 0
        })
    })
}
