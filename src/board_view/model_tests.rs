//! The models Blender writes hold what the board relies on: their size, where they stand,
//! and how much they cost to draw.

use std::path::Path;

const MAX_TRIANGLES: usize = 3000;
const TOLERANCE: f32 = 1e-4;

/// The least and greatest coordinate of a model along one axis.
#[derive(Debug, Clone, Copy)]
struct Span {
    low: f32,
    high: f32,
}

struct Model {
    x: Span,
    y: Span,
    z: Span,
    triangles: usize,
}

impl Model {
    fn load(name: &str) -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/models")
            .join(format!("{name}.obj"));
        let text = std::fs::read_to_string(path).expect("the model is in the repository");
        let span = |axis: usize| {
            text.lines()
                .filter(|line| line.starts_with("v "))
                .map(|line| line.split(' ').nth(axis).unwrap().parse::<f32>().unwrap())
                .fold(
                    Span {
                        low: f32::MAX,
                        high: f32::MIN,
                    },
                    |span, value| Span {
                        low: span.low.min(value),
                        high: span.high.max(value),
                    },
                )
        };
        Self {
            x: span(1),
            y: span(2),
            z: span(3),
            triangles: text.lines().filter(|line| line.starts_with("f ")).count(),
        }
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < TOLERANCE
}

#[test]
fn no_piece_costs_more_than_the_triangle_budget() {
    // The robber is left out: its shape is far finer, and a game draws only one.
    for name in ["settlement", "city", "road", "die", "tile", "token", "sea"] {
        let triangles = Model::load(name).triangles;
        assert!(triangles <= MAX_TRIANGLES, "{name}: {triangles} triangles");
    }
}

#[test]
fn the_pieces_stand_on_the_board_over_their_spot() {
    for name in ["settlement", "city", "road", "robber"] {
        let model = Model::load(name);
        assert!(close(model.y.low, 0.0), "{name} stands at {:?}", model.y);
        for span in [model.x, model.z] {
            let centre = (span.low + span.high) * 0.5;
            assert!(centre.abs() < 0.03, "{name} is off its spot: {span:?}");
        }
    }
}

#[test]
fn a_road_leaves_room_for_the_buildings_at_its_ends() {
    let road = Model::load("road");
    assert!(close(road.x.high - road.x.low, 0.83));
}

#[test]
fn the_die_fills_the_cube_the_physics_throws() {
    let die = Model::load("die");
    for span in [die.x, die.y, die.z] {
        assert!(close(span.low, -1.0) && close(span.high, 1.0), "{span:?}");
    }
}

#[test]
fn the_board_shapes_meet_the_heights_they_are_placed_at() {
    let tile = Model::load("tile");
    assert!(close(tile.y.high, 0.0) && close(tile.y.low, -0.06951));
    let token = Model::load("token");
    assert!(close(token.y.high, 0.088366) && close(token.y.low, -0.088366));
    let sea = Model::load("sea");
    assert!(close(sea.y.high, 0.0) && close(sea.y.low, -0.05));
}

/// The sea reaches out to the third ring of tiles, less a little at the edge.
#[test]
fn the_sea_surrounds_the_land() {
    let sea = Model::load("sea");
    for (span, reach) in [(sea.x, 7.0 * 0.75_f32.sqrt()), (sea.z, 5.5)] {
        assert!((-span.low - span.high).abs() < TOLERANCE, "{span:?}");
        assert!((reach - 0.1..reach).contains(&span.high), "{span:?}");
    }
}

/// In an OBJ file a picture coordinate `v` of 0 is the bottom of the picture.
#[test]
fn the_tile_and_the_sea_show_their_pictures_the_right_way_up() {
    assert_right_way_up(include_str!("../../assets/models/tile.obj"));
    assert_right_way_up(include_str!("../../assets/models/sea.obj"));
}

fn assert_right_way_up(model: &str) {
    let values = |keyword: &str| -> Vec<Vec<f32>> {
        let lines = model.lines().filter_map(|line| line.strip_prefix(keyword));
        lines
            .map(|line| {
                line.split_whitespace()
                    .map(|n| n.parse().unwrap())
                    .collect()
            })
            .collect()
    };
    let (places, picture) = (values("v "), values("vt "));
    let corners = model
        .lines()
        .filter_map(|line| line.strip_prefix("f "))
        .flat_map(|face| face.split(' '));
    for corner in corners {
        let indices: Vec<usize> = corner.split('/').map(|n| n.parse().unwrap()).collect();
        let (place, spot) = (&places[indices[0] - 1], &picture[indices[1] - 1]);
        // The players sit towards -Z, so that side shows the picture's bottom.
        assert!(place[2].abs() < 0.1 || (place[2] > 0.0) == (spot[1] > 0.5));
        assert!(place[0].abs() < 0.1 || (place[0] > 0.0) == (spot[0] > 0.5));
    }
}
