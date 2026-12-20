//! Writes an SVG preview of a generated board, for checking board generation by eye.
//!
//! `cargo run --example board_preview -- <seed> [out.svg]`

use std::fmt::Write as _;

use catan::rules::board::is_red_number;
use catan::rules::{Board, HexGrid, PlanePoint, PortKind, Resource, Seed, Terrain};

const SIZE: f32 = 1200.0;
const SCALE: f32 = 105.0;

fn main() {
    let mut args = std::env::args().skip(1);
    let seed: u64 = args
        .next()
        .map(|s| s.parse().expect("the seed is a u64"))
        .unwrap_or(0);
    let out = args.next().unwrap_or_else(|| format!("board-{seed}.svg"));

    let grid = HexGrid::standard();
    let board = Board::from_seed(Seed(seed));
    std::fs::write(&out, render(&grid, &board, seed)).expect("write the svg");
    println!("{out}");
}

/// Table plane to SVG: `+z` points up the image.
fn svg(point: PlanePoint) -> (f32, f32) {
    (SIZE / 2.0 + point.x * SCALE, SIZE / 2.0 - point.z * SCALE)
}

fn terrain_colour(terrain: Terrain) -> &'static str {
    match terrain {
        Terrain::Forest => "#2f7d32",
        Terrain::Wheat => "#e8c547",
        Terrain::Sheep => "#9ccc65",
        Terrain::Brick => "#c0562f",
        Terrain::Stone => "#8d8f94",
        Terrain::Desert => "#e6d3a3",
    }
}

fn resource_name(resource: Resource) -> &'static str {
    match resource {
        Resource::Wood => "wood",
        Resource::Wheat => "wheat",
        Resource::Sheep => "sheep",
        Resource::Brick => "brick",
        Resource::Stone => "stone",
    }
}

fn pips(token: u8) -> u8 {
    6 - (7 - token as i32).unsigned_abs() as u8
}

fn render(grid: &HexGrid, board: &Board, seed: u64) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{SIZE}" height="{SIZE}" viewBox="0 0 {SIZE} {SIZE}" font-family="Segoe UI, Arial, sans-serif">"#
    );
    let _ = writeln!(s, r##"<rect width="100%" height="100%" fill="#3b7fb8"/>"##);
    let _ = writeln!(
        s,
        r##"<text x="30" y="55" font-size="34" fill="#fff" font-weight="600">Seed {seed}</text>"##
    );

    // Ports first, so the tiles cover their inner ends.
    for port in &board.ports {
        let edge = grid.edge_position(port.edge, 1.0);
        let tile = grid.tile_position(grid.edge_tiles(port.edge)[0], 1.0);
        let out = PlanePoint::new(
            edge.x + (edge.x - tile.x) * 0.75,
            edge.z + (edge.z - tile.z) * 0.75,
        );
        let [a, b] = grid
            .edge_corners(port.edge)
            .map(|c| svg(grid.corner_position(c, 1.0)));
        let (ox, oy) = svg(out);
        let (colour, label) = match port.kind {
            PortKind::Generic => ("#ffffff", "3:1 any".to_string()),
            PortKind::Special(resource) => {
                let terrain = Terrain::ALL
                    .into_iter()
                    .find(|t| t.resource() == Some(resource))
                    .unwrap();
                (
                    terrain_colour(terrain),
                    format!("2:1 {}", resource_name(resource)),
                )
            }
        };
        let _ = writeln!(
            s,
            r##"<polygon points="{},{} {},{} {ox},{oy}" fill="#6d4c2f" opacity="0.8"/>"##,
            a.0, a.1, b.0, b.1
        );
        let _ = writeln!(
            s,
            r##"<circle cx="{ox}" cy="{oy}" r="34" fill="{colour}" stroke="#222" stroke-width="3"/>"##
        );
        let _ = writeln!(
            s,
            r##"<text x="{ox}" y="{}" font-size="17" text-anchor="middle" font-weight="700" fill="#111">{}</text>"##,
            oy - 2.0,
            &label[..3]
        );
        let _ = writeln!(
            s,
            r##"<text x="{ox}" y="{}" font-size="13" text-anchor="middle" fill="#111">{}</text>"##,
            oy + 15.0,
            &label[4..]
        );
    }

    for tile in grid.tiles() {
        let data = board.tile(tile);
        let points: Vec<String> = grid
            .tile_corners(tile)
            .iter()
            .map(|&c| {
                let (x, y) = svg(grid.corner_position(c, 1.0));
                format!("{x:.1},{y:.1}")
            })
            .collect();
        let _ = writeln!(
            s,
            r##"<polygon points="{}" fill="{}" stroke="#f4ecd8" stroke-width="5"/>"##,
            points.join(" "),
            terrain_colour(data.terrain)
        );
        let (cx, cy) = svg(grid.tile_position(tile, 1.0));
        if let Some(token) = data.token {
            let colour = if is_red_number(token) {
                "#c62828"
            } else {
                "#222"
            };
            let _ = writeln!(
                s,
                r##"<circle cx="{cx}" cy="{cy}" r="32" fill="#f7efd9" stroke="#5d4a2a" stroke-width="2"/>"##
            );
            let _ = writeln!(
                s,
                r##"<text x="{cx}" y="{}" font-size="30" text-anchor="middle" font-weight="700" fill="{colour}">{token}</text>"##,
                cy + 8.0
            );
            let dots = pips(token);
            for i in 0..dots {
                let dx = (i as f32 - (dots as f32 - 1.0) / 2.0) * 7.0;
                let _ = writeln!(
                    s,
                    r##"<circle cx="{}" cy="{}" r="2.5" fill="{colour}"/>"##,
                    cx + dx,
                    cy + 20.0
                );
            }
        }
        if tile == board.robber {
            let _ = writeln!(
                s,
                r##"<g transform="translate({cx},{cy})"><ellipse cx="0" cy="22" rx="20" ry="8" fill="#222"/><rect x="-14" y="-12" width="28" height="34" rx="12" fill="#333"/><circle cx="0" cy="-22" r="13" fill="#333"/></g>"##
            );
            let _ = writeln!(
                s,
                r##"<text x="{cx}" y="{}" font-size="18" text-anchor="middle" fill="#222" font-weight="600">robber</text>"##,
                cy + 55.0
            );
        }
    }

    let _ = writeln!(s, "</svg>");
    s
}
