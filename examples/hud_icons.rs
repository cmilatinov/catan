//! Writes the HUD icons under `assets/icons`: a square icon per resource cut from its card
//! art, and flat white line icons for the action buttons and the awards, which the HUD
//! tints.
//!
//! `cargo run --release --example hud_icons`
//!
//! Each icon is drawn at four times its size and box-filtered down, which smooths its
//! edges. The engine writes each icon's `.meta` the first time it loads the assets.

use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};

/// The edge of a finished icon, in pixels: twice the largest size the HUD draws one at.
const ICON_SIZE: u32 = 48;
/// How many pixels a side of an icon pixel is drawn with before the box filter.
const SUPERSAMPLE: u32 = 4;
const CANVAS: u32 = ICON_SIZE * SUPERSAMPLE;

/// A square on a card's art: its centre and half its side in the art's pixels.
struct Crop {
    centre_x: f32,
    centre_y: f32,
    half: f32,
}

/// A resource icon: the card art it is cut from and the square it shows.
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
            half: 175.0,
        },
    },
    ResourceIcon {
        name: "wood",
        card: "card_forest.png",
        crop: Crop {
            centre_x: 520.0,
            centre_y: 420.0,
            half: 300.0,
        },
    },
    ResourceIcon {
        name: "sheep",
        card: "card_sheep.png",
        crop: Crop {
            centre_x: 535.0,
            centre_y: 590.0,
            half: 240.0,
        },
    },
    ResourceIcon {
        name: "stone",
        card: "card_stone.png",
        crop: Crop {
            centre_x: 640.0,
            centre_y: 190.0,
            half: 145.0,
        },
    },
    ResourceIcon {
        name: "wheat",
        card: "card_wheat.png",
        crop: Crop {
            centre_x: 355.0,
            centre_y: 440.0,
            half: 175.0,
        },
    },
];

/// The side of the square line icons are drawn in.
const LINE_GRID: f32 = 24.0;

/// A point on the line icons' grid, with y down.
#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
}

/// Joined lines through `points`, `width` grid units wide.
struct Stroke {
    width: f32,
    points: &'static [Point],
}

/// A white icon made of lines.
struct LineIcon {
    name: &'static str,
    strokes: &'static [Stroke],
}

const LINE_ICONS: [LineIcon; 7] = [
    LineIcon {
        name: "action_road",
        strokes: &[Stroke {
            width: 4.0,
            points: &[Point { x: 4.0, y: 19.0 }, Point { x: 20.0, y: 5.0 }],
        }],
    },
    LineIcon {
        name: "action_settlement",
        strokes: &[Stroke {
            width: 2.0,
            points: &[
                Point { x: 4.0, y: 11.0 },
                Point { x: 12.0, y: 4.0 },
                Point { x: 20.0, y: 11.0 },
                Point { x: 20.0, y: 20.0 },
                Point { x: 4.0, y: 20.0 },
                Point { x: 4.0, y: 11.0 },
            ],
        }],
    },
    LineIcon {
        name: "action_city",
        strokes: &[Stroke {
            width: 2.0,
            points: &[
                Point { x: 3.0, y: 20.0 },
                Point { x: 3.0, y: 12.0 },
                Point { x: 11.0, y: 12.0 },
                Point { x: 11.0, y: 8.0 },
                Point { x: 16.0, y: 3.0 },
                Point { x: 21.0, y: 8.0 },
                Point { x: 21.0, y: 20.0 },
                Point { x: 3.0, y: 20.0 },
            ],
        }],
    },
    LineIcon {
        name: "action_development_card",
        strokes: &[
            Stroke {
                width: 2.0,
                points: &[
                    Point { x: 6.0, y: 3.0 },
                    Point { x: 18.0, y: 3.0 },
                    Point { x: 18.0, y: 21.0 },
                    Point { x: 6.0, y: 21.0 },
                    Point { x: 6.0, y: 3.0 },
                ],
            },
            Stroke {
                width: 2.0,
                points: &[
                    Point { x: 12.0, y: 9.0 },
                    Point { x: 15.0, y: 12.0 },
                    Point { x: 12.0, y: 15.0 },
                    Point { x: 9.0, y: 12.0 },
                    Point { x: 12.0, y: 9.0 },
                ],
            },
        ],
    },
    LineIcon {
        name: "action_trade",
        strokes: &[
            Stroke {
                width: 2.0,
                points: &[Point { x: 4.0, y: 8.0 }, Point { x: 19.0, y: 8.0 }],
            },
            Stroke {
                width: 2.0,
                points: &[
                    Point { x: 15.0, y: 4.0 },
                    Point { x: 19.0, y: 8.0 },
                    Point { x: 15.0, y: 12.0 },
                ],
            },
            Stroke {
                width: 2.0,
                points: &[Point { x: 20.0, y: 16.0 }, Point { x: 5.0, y: 16.0 }],
            },
            Stroke {
                width: 2.0,
                points: &[
                    Point { x: 9.0, y: 12.0 },
                    Point { x: 5.0, y: 16.0 },
                    Point { x: 9.0, y: 20.0 },
                ],
            },
        ],
    },
    LineIcon {
        name: "award_longest_road",
        strokes: &[Stroke {
            width: 4.5,
            points: &[
                Point { x: 3.0, y: 20.0 },
                Point { x: 9.0, y: 11.0 },
                Point { x: 15.0, y: 14.0 },
                Point { x: 21.0, y: 4.0 },
            ],
        }],
    },
    LineIcon {
        name: "award_largest_army",
        strokes: &[
            Stroke {
                width: 3.0,
                points: &[
                    Point { x: 4.0, y: 4.0 },
                    Point { x: 12.0, y: 2.5 },
                    Point { x: 20.0, y: 4.0 },
                    Point { x: 20.0, y: 12.0 },
                    Point { x: 12.0, y: 21.5 },
                    Point { x: 4.0, y: 12.0 },
                    Point { x: 4.0, y: 4.0 },
                ],
            },
            Stroke {
                width: 3.0,
                points: &[Point { x: 12.0, y: 6.0 }, Point { x: 12.0, y: 17.0 }],
            },
            Stroke {
                width: 3.0,
                points: &[Point { x: 7.0, y: 10.0 }, Point { x: 17.0, y: 10.0 }],
            },
        ],
    },
];

fn main() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let icons = assets.join("icons");
    std::fs::create_dir_all(&icons).expect("create assets/icons");
    for resource in &RESOURCES {
        let card = load(&assets.join(resource.card));
        let icon = downsample(&cut_square(&card, &resource.crop));
        save(&icon, &icons, &format!("resource_{}", resource.name));
    }
    for icon in &LINE_ICONS {
        save(&downsample(&draw_lines(icon.strokes)), &icons, icon.name);
    }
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

/// The square `crop` of `card` filling the canvas.
fn cut_square(card: &RgbaImage, crop: &Crop) -> RgbaImage {
    let half = CANVAS as f32 * 0.5;
    let scale = crop.half / half;
    RgbaImage::from_fn(CANVAS, CANVAS, |x, y| {
        sample(
            card,
            crop.centre_x + (x as f32 + 0.5 - half) * scale,
            crop.centre_y + (y as f32 + 0.5 - half) * scale,
        )
    })
}

fn sample(image: &RgbaImage, x: f32, y: f32) -> Rgba<u8> {
    let x = (x.max(0.0) as u32).min(image.width() - 1);
    let y = (y.max(0.0) as u32).min(image.height() - 1);
    *image.get_pixel(x, y)
}

/// `strokes` in white on a transparent canvas.
fn draw_lines(strokes: &[Stroke]) -> RgbaImage {
    let scale = LINE_GRID / CANVAS as f32;
    RgbaImage::from_fn(CANVAS, CANVAS, |x, y| {
        let point = Point {
            x: (x as f32 + 0.5) * scale,
            y: (y as f32 + 0.5) * scale,
        };
        let drawn = strokes.iter().any(|stroke| stroke.covers(point));
        Rgba([255, 255, 255, if drawn { 255 } else { 0 }])
    })
}

impl Stroke {
    fn covers(&self, point: Point) -> bool {
        self.points
            .windows(2)
            .any(|ends| distance_to_line(point, ends[0], ends[1]) <= self.width * 0.5)
    }
}

/// How far `point` is from the line between `start` and `end`.
fn distance_to_line(point: Point, start: Point, end: Point) -> f32 {
    let (along_x, along_y) = (end.x - start.x, end.y - start.y);
    let (from_x, from_y) = (point.x - start.x, point.y - start.y);
    let length_squared = along_x * along_x + along_y * along_y;
    let share = ((from_x * along_x + from_y * along_y) / length_squared).clamp(0.0, 1.0);
    (from_x - along_x * share).hypot(from_y - along_y * share)
}
