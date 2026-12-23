use super::*;
use crate::board_view::local_seat::LocalSeat;
use crate::board_view::test_table::Table;
use crate::orbit_camera::ComponentOrbitCamera;
use crate::rules::ResourceCounts;
use crate::rules::{Action, CornerId, Dice, HexGrid, Phase, PlanePoint, PlayerId};
use egui::Pos2;
use shapes::meshes;

const SHAPES: [MarkShape; 4] = [
    MarkShape::Corner,
    MarkShape::Upgrade,
    MarkShape::Edge,
    MarkShape::Tile,
];

fn tile(id: u32) -> Option<Choice> {
    Some(Choice::Tile(TileId(id)))
}

#[test]
fn a_mark_brightens_over_the_fade_time_and_dims_once_left() {
    let mut fades = Fades::default();
    fades.advance(tile(1), FADE_SECONDS * 0.5);
    assert_eq!(fades.pointed.strength, 0.5);
    fades.advance(tile(1), FADE_SECONDS);
    assert_eq!(fades.pointed.strength, 1.0);

    fades.advance(None, FADE_SECONDS * 0.25);
    assert_eq!(fades.pointed.choice, None);
    assert_eq!(fades.left.choice, tile(1));
    assert_eq!(fades.left.strength, 0.75);
    fades.advance(None, FADE_SECONDS);
    assert_eq!(fades, Fades::default());
}

#[test]
fn moving_on_brightens_the_next_mark_while_the_last_one_dims() {
    let mut fades = Fades::default();
    fades.advance(tile(1), FADE_SECONDS);
    fades.advance(tile(2), FADE_SECONDS * 0.25);
    assert_eq!(
        (fades.pointed.choice, fades.pointed.strength),
        (tile(2), 0.25)
    );
    assert_eq!((fades.left.choice, fades.left.strength), (tile(1), 0.75));
    assert!(fades.cover(Choice::Tile(TileId(1))) && fades.cover(Choice::Tile(TileId(2))));
}

#[test]
fn a_mark_pointed_at_again_goes_on_from_where_it_dimmed_to() {
    let mut fades = Fades::default();
    fades.advance(tile(1), FADE_SECONDS);
    fades.advance(None, FADE_SECONDS * 0.5);
    fades.advance(tile(1), FADE_SECONDS * 0.25);
    assert_eq!(
        (fades.pointed.choice, fades.pointed.strength),
        (tile(1), 0.75)
    );
    assert_eq!(fades.left.choice, None);
}

#[test]
fn crossing_a_gap_between_marks_lets_the_last_one_dim() {
    let mut fades = Fades::default();
    fades.advance(tile(1), FADE_SECONDS);
    fades.advance(None, FADE_SECONDS * 0.25);
    fades.advance(tile(2), FADE_SECONDS * 0.25);
    assert_eq!((fades.left.choice, fades.left.strength), (tile(1), 0.5));
}

/// The engine culls back faces, and the camera is always above the board. Its space is
/// left-handed, so the edges of a face pointing up have a cross product pointing down.
#[test]
fn every_shape_faces_up() {
    for shape in SHAPES {
        let Layers { fill, edge } = meshes(shape);
        for mesh in [fill, edge] {
            assert!(!mesh.indices.is_empty());
            for triangle in mesh.indices.chunks(3) {
                let corner = |at: usize| mesh.vertices[triangle[at] as usize];
                let normal = (corner(1) - corner(0)).cross(&(corner(2) - corner(0)));
                assert!(normal.y < 0.0, "{shape:?} has a triangle facing down");
            }
        }
    }
}

/// The engine blends the farthest origin first, by its depth along the view.
#[test]
fn every_ghost_is_drawn_over_every_mark_from_any_angle() {
    let camera = ComponentOrbitCamera::default();
    let board_width = 2.0 * 5.0 * crate::board_view::TILE_RADIUS;
    for pitch in [camera.min_pitch, camera.max_pitch] {
        let (down, along) = pitch.to_radians().sin_cos();
        let mark_behind_ghost = MARK_DEPTH * down - board_width * along;
        assert!(
            mark_behind_ghost > 0.0,
            "a mark covers a ghost at {pitch} degrees"
        );
    }
}

#[test]
fn a_tile_mark_lies_inside_its_tile() {
    let grid = HexGrid::new(2);
    let tile = grid.nearest_tile(PlanePoint::new(0.0, 0.0), 1.0);
    let centre = grid.tile_position(tile, crate::board_view::TILE_RADIUS);
    for corner in meshes(MarkShape::Tile).edge.vertices {
        let at = PlanePoint::new(centre.x + corner.x * 1.05, centre.z + corner.z * 1.05);
        assert_eq!(grid.nearest_tile(at, crate::board_view::TILE_RADIUS), tile);
    }
}

/// A local game that waits for the first player's settlement.
fn new_game() -> Table {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-start");
    table.step_until_the_game();
    table.step_until_the_camera_rests();
    table
}

fn marked(table: &Table) -> Vec<Choice> {
    table.read(|board| {
        let shown = &board.session.as_ref().unwrap().highlights.shown;
        let marks = shown.iter().flat_map(|shown| &shown.marks);
        marks.map(|shown| shown.mark.choice).collect()
    })
}

fn pointed(table: &Table) -> Option<Choice> {
    table.read(|board| {
        let shown = &board.session.as_ref().unwrap().highlights.shown;
        shown.as_ref()?.fades.pointed.choice
    })
}

fn apply(table: &mut Table, action: Action) {
    table.write(|board| {
        let session = board.session.as_mut().unwrap();
        session.arrived.push_back(action.into());
    });
    table.step();
}

#[test]
fn the_choice_under_the_pointer_is_the_one_a_click_takes() {
    let mut table = new_game();
    let game = table.game().unwrap();
    let corner = game.legal_corners()[20];
    let choice = Choice::Spot(Spot::Corner(corner));
    assert_eq!(marked(&table).len(), game.legal_corners().len());

    let at = table.on_screen(
        game.grid()
            .corner_position(corner, crate::board_view::TILE_RADIUS),
    );
    table.point_at(at);
    assert_eq!(pointed(&table), Some(choice));

    table.press_at(at);
    assert!(table.game().unwrap().building(corner).is_some());
    assert!(!marked(&table).contains(&choice));
}

#[test]
fn a_click_on_a_turned_board_takes_the_corner_under_it() {
    let mut table = new_game();
    table.turn_board(30.0);
    let game = table.game().unwrap();
    let corner = game.legal_corners()[20];
    let place = game
        .grid()
        .corner_position(corner, crate::board_view::TILE_RADIUS);
    table.press_at(table.on_screen(place));
    assert!(table.game().unwrap().building(corner).is_some());
}

#[test]
fn a_fixed_seat_sees_marks_only_on_its_own_turn() {
    let mut table = new_game();
    let first = table.game().unwrap().active_player();
    let next = PlayerId::from_index(first.index() + 1);
    table.write(|board| board.session.as_mut().unwrap().seat = LocalSeat::Fixed(next));

    let game = table.game().unwrap();
    apply(
        &mut table,
        Action::place_settlement(first, game.legal_corners()[0]),
    );
    assert_eq!(marked(&table), [], "the first player places a road");

    let game = table.game().unwrap();
    apply(&mut table, Action::place_road(first, game.legal_edges()[0]));
    let game = table.game().unwrap();
    assert_eq!(game.active_player(), next);
    assert_eq!(marked(&table).len(), game.legal_corners().len());
}

/// A local game whose first player rolled and holds the cards for one city.
fn ready_for_a_city() -> Table {
    let mut table = new_game();
    loop {
        let game = table.game().unwrap();
        let player = game.active_player();
        let corners = game.legal_corners();
        let action = match (game.phase(), corners.first()) {
            (Phase::Main, _) => break,
            (Phase::Roll, _) => Action::roll(
                player,
                Dice {
                    first: 1,
                    second: 2,
                },
            ),
            (_, Some(&corner)) => Action::place_settlement(player, corner),
            (_, None) => Action::place_road(player, game.legal_edges()[0]),
        };
        apply(&mut table, action);
    }
    table.write(|board| {
        let state = &mut board.session.as_mut().unwrap().state;
        let cards = ResourceCounts {
            stone: 3,
            wheat: 2,
            ..Default::default()
        };
        state.deal_resources(state.active_player(), &cards);
    });
    table
}

fn settlement_shows(table: &Table, corner: CornerId) -> bool {
    let name = format!("Settlement {}", corner.index() + 1);
    table
        .visible(&name)
        .expect("the settlement is on the board")
}

#[test]
fn a_settlement_makes_way_for_the_ghost_of_its_city() {
    let mut table = ready_for_a_city();
    table.click("catan-build-city");
    let game = table.game().unwrap();
    let corner = game.legal_city_corners()[0];
    let radius = crate::board_view::TILE_RADIUS;
    let at = table.on_screen(game.grid().corner_position(corner, radius));
    assert!(settlement_shows(&table, corner));

    table.point_at(at);
    assert_eq!(pointed(&table), Some(Choice::Spot(Spot::Corner(corner))));
    assert!(!settlement_shows(&table, corner));

    table.point_at(Pos2::new(640.0, 5.0));
    assert!(settlement_shows(&table, corner));
}
