//! Writes an SVG preview of a generated board, for checking board generation by eye.
//!
//! `cargo run --example board_preview -- <seed> [out.svg] [players] [turns] [robbers]`
//!
//! With a player count (3 or 4), it also replays a setup of random legal placements, drawn
//! from the seed, and draws the settlements, roads and hands in player colours. With a turn
//! count, it then plays up to that many turns of random legal actions (a roll, then
//! cities, settlements and roads while the player can pay, then the end of the turn) and
//! draws the last roll, every hand and the victory points, and the winner if there is one.
//!
//! On a 7 the robber runs with random legal choices: each player over 7 cards discards
//! random cards, then the robber moves to a random legal tile and robs a random legal
//! target. The preview rings the robber's tile and notes the last robber's discards, move
//! and steal. With a robber count it stops right after that many robber moves and steals,
//! before the player builds.

use std::fmt::Write as _;

use catan::rules::board::is_red_number;
use catan::rules::{
    Action, Board, BuildingKind, Event, GameState, HexGrid, Phase, PlanePoint, PlayerColour,
    PlayerId, PortKind, Resource, ResourceCounts, Rng, RobberStep, Seed, SetupStep, Terrain,
};

const SIZE: f32 = 1200.0;
const SCALE: f32 = 105.0;

fn main() {
    let mut args = std::env::args().skip(1);
    let seed: u64 = args
        .next()
        .map(|s| s.parse().expect("the seed is a u64"))
        .unwrap_or(0);
    let out = args.next().unwrap_or_else(|| format!("board-{seed}.svg"));
    let players: Option<usize> = args
        .next()
        .map(|s| s.parse().expect("the player count is 3 or 4"));
    let turns: u32 = args
        .next()
        .map(|s| s.parse().expect("the turn count is a u32"))
        .unwrap_or(0);
    let robbers: Option<u32> = args
        .next()
        .map(|s| s.parse().expect("the robber count is a u32"));

    let grid = HexGrid::standard();
    let svg = match players {
        None => render(&grid, &Board::from_seed(Seed(seed)), seed, None),
        Some(count) => {
            let mut state = play_setup(&PlayerColour::ALL[..count], seed);
            let mut picks = Rng::new(Seed(seed.wrapping_add(2)));
            let summary = play_turns(&mut state, turns, robbers, &mut picks);
            render(&grid, state.board(), seed, Some((&state, &summary)))
        }
    };
    std::fs::write(&out, svg).expect("write the svg");
    println!("{out}");
}

/// What the preview played, for the caption.
#[derive(Default)]
struct Summary {
    turns: u32,
    /// The robber sequences played.
    robbers: u32,
    /// The events of the last robber sequence, from discards to the steal.
    last_robber: Vec<Event>,
}

/// Plays a whole setup of random legal placements, the picks drawn from `seed`.
fn play_setup(colours: &[PlayerColour], seed: u64) -> GameState {
    let mut state = GameState::new(colours, Seed(seed)).expect("a valid new game");
    let mut picks = Rng::new(Seed(seed.wrapping_add(1)));
    while state.phase() != Phase::Roll {
        let player = state.active_player();
        let action = if state.phase().setup_step() == Some(SetupStep::Settlement) {
            Action::place_settlement(player, pick(&state.legal_corners(), &mut picks))
        } else {
            Action::place_road(player, pick(&state.legal_edges(), &mut picks))
        };
        state.apply(&action).expect("a legal placement is accepted");
    }
    state
}

/// Plays up to `turns` turns of random legal actions, or until someone wins, or until
/// `robbers` robber sequences have finished.
fn play_turns(state: &mut GameState, turns: u32, robbers: Option<u32>, picks: &mut Rng) -> Summary {
    let mut summary = Summary::default();
    while summary.turns < turns && !matches!(state.phase(), Phase::GameOver { .. }) {
        summary.turns += 1;
        let player = state.active_player();
        state
            .apply(&Action::roll(player))
            .expect("the roll is legal");
        if matches!(state.phase(), Phase::Robber(_)) {
            summary.last_robber = play_robber(state, picks);
            summary.robbers += 1;
            if robbers == Some(summary.robbers) {
                break;
            }
        }
        while state.phase() == Phase::Main {
            let action = main_action(state, picks);
            state.apply(&action).expect("a legal action is accepted");
        }
    }
    summary
}

/// Plays the robber after a 7 with random legal choices. Returns its events.
fn play_robber(state: &mut GameState, picks: &mut Rng) -> Vec<Event> {
    let mut events = Vec::new();
    while let Phase::Robber(step) = state.phase() {
        let active = state.active_player();
        let action = match step {
            RobberStep::Discard { player } => {
                Action::discard(player, random_discard(state, player, picks))
            }
            RobberStep::Move => {
                Action::move_robber(active, pick(&state.legal_robber_tiles(), picks))
            }
            RobberStep::Steal { .. } => {
                Action::steal(active, pick(&state.legal_steal_targets(), picks))
            }
        };
        events.extend(
            state
                .apply(&action)
                .expect("a legal robber action is accepted"),
        );
    }
    events
}

/// The cards `player` owes, drawn one at a time at random from their hand.
fn random_discard(state: &GameState, player: PlayerId, picks: &mut Rng) -> ResourceCounts {
    let mut hand = state.player(player).hand;
    let mut chosen = ResourceCounts::default();
    for _ in 0..state.cards_to_discard(player) {
        let held: Vec<Resource> = Resource::ALL
            .into_iter()
            .filter(|&resource| hand.get(resource) > 0)
            .collect();
        let resource = pick(&held, picks);
        hand.remove(resource, 1);
        chosen.add(resource, 1);
    }
    chosen
}

/// A random legal main-phase action: a city if one can be built, else a settlement, else
/// (half the time) a road, else the end of the turn.
fn main_action(state: &GameState, picks: &mut Rng) -> Action {
    let player = state.active_player();
    let cities = state.legal_city_corners();
    let corners = state.legal_corners();
    let edges = state.legal_edges();
    if !cities.is_empty() {
        Action::build_city(player, pick(&cities, picks))
    } else if !corners.is_empty() {
        Action::build_settlement(player, pick(&corners, picks))
    } else if !edges.is_empty() && picks.below(2) == 0 {
        Action::build_road(player, pick(&edges, picks))
    } else {
        Action::end_turn(player)
    }
}

/// A random item of `items`.
fn pick<T: Copy>(items: &[T], picks: &mut Rng) -> T {
    let count = u32::try_from(items.len()).expect("few enough items");
    items[picks.below(count) as usize]
}

fn player_colour(colour: PlayerColour) -> &'static str {
    match colour {
        PlayerColour::Red => "#d32f2f",
        PlayerColour::Blue => "#1e63d6",
        PlayerColour::Green => "#1b8a3a",
        PlayerColour::Orange => "#f57c00",
        PlayerColour::Purple => "#7b3fb5",
    }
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

fn pips(token: u32) -> u32 {
    6 - (7 - token as i32).unsigned_abs()
}

fn render(
    grid: &HexGrid,
    board: &Board,
    seed: u64,
    game: Option<(&GameState, &Summary)>,
) -> String {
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
                r##"<circle cx="{cx}" cy="{cy}" r="78" fill="none" stroke="#111" stroke-width="6" stroke-dasharray="14 8"/>"##
            );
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

    if let Some((state, summary)) = game {
        render_roads(&mut s, grid, state);
        render_buildings(&mut s, grid, state);
        render_status(&mut s, state, summary);
        render_robber_note(&mut s, state, summary);
        render_players(&mut s, state);
    }

    let _ = writeln!(s, "</svg>");
    s
}

fn render_roads(s: &mut String, grid: &HexGrid, state: &GameState) {
    for edge in grid.edges() {
        let Some(owner) = state.road(edge) else {
            continue;
        };
        let colour = player_colour(state.player(owner).colour);
        let [a, b] = grid
            .edge_corners(edge)
            .map(|c| svg(grid.corner_position(c, 1.0)));
        // Shorten the road so the building at its end stays visible.
        let (ax, ay) = (a.0 + (b.0 - a.0) * 0.18, a.1 + (b.1 - a.1) * 0.18);
        let (bx, by) = (b.0 + (a.0 - b.0) * 0.18, b.1 + (a.1 - b.1) * 0.18);
        let _ = writeln!(
            s,
            r##"<line x1="{ax}" y1="{ay}" x2="{bx}" y2="{by}" stroke="#111" stroke-width="16" stroke-linecap="round"/>"##
        );
        let _ = writeln!(
            s,
            r##"<line x1="{ax}" y1="{ay}" x2="{bx}" y2="{by}" stroke="{colour}" stroke-width="10" stroke-linecap="round"/>"##
        );
    }
}

/// Settlements as small houses, cities as a larger house with a tower.
fn render_buildings(s: &mut String, grid: &HexGrid, state: &GameState) {
    for corner in grid.corners() {
        let Some(building) = state.building(corner) else {
            continue;
        };
        let colour = player_colour(state.player(building.owner).colour);
        let (x, y) = svg(grid.corner_position(corner, 1.0));
        let points = match building.kind {
            BuildingKind::Settlement => "-14,14 14,14 14,-4 0,-18 -14,-4",
            BuildingKind::City => "-22,16 22,16 22,-6 6,-6 6,-14 -6,-26 -22,-14",
        };
        let _ = writeln!(
            s,
            r##"<polygon transform="translate({x},{y})" points="{points}" fill="{colour}" stroke="#111" stroke-width="3" stroke-linejoin="round"/>"##
        );
    }
}

/// The phase, the turns played and the last roll, under the seed.
fn render_status(s: &mut String, state: &GameState, summary: &Summary) {
    let status = match state.phase() {
        Phase::GameOver { winner } => format!(
            "Player {} ({:?}) wins with {} points",
            winner.0 + 1,
            state.player(winner).colour,
            state.victory_points(winner)
        ),
        _ if summary.turns == 0 => "Setup done, player 1 to roll".to_string(),
        _ => format!("Player {} to play", state.active_player().0 + 1),
    };
    let _ = writeln!(
        s,
        r##"<text x="30" y="95" font-size="24" fill="#fff" font-weight="600">{status}</text>"##
    );
    if let Some(dice) = state.last_roll() {
        let _ = writeln!(
            s,
            r##"<text x="30" y="130" font-size="22" fill="#fff">Turn {}, last roll {} + {} = {}</text>"##,
            summary.turns,
            dice.first,
            dice.second,
            dice.total()
        );
    }
}

/// The last robber's discards, move and steal, in a panel at the top right.
fn render_robber_note(s: &mut String, state: &GameState, summary: &Summary) {
    if summary.last_robber.is_empty() {
        return;
    }
    let name = |player: PlayerId| format!("{:?}", state.player(player).colour);
    let mut lines = vec![format!(
        "Last robber (number {} this game)",
        summary.robbers
    )];
    for event in &summary.last_robber {
        match *event {
            Event::CardsDiscarded { player, cards } => {
                lines.push(format!("{} discarded {}", name(player), card_list(&cards)));
            }
            Event::RobberMoved { player, tile } => {
                let data = state.board().tile(tile);
                let token = data.token.map_or(String::new(), |t| format!(" {t}"));
                lines.push(format!(
                    "{} moved the robber to {:?}{token}",
                    name(player),
                    data.terrain
                ));
            }
            Event::CardStolen {
                thief,
                victim,
                resource,
            } => lines.push(format!(
                "{} stole a {} from {}",
                name(thief),
                resource_name(resource),
                name(victim)
            )),
            Event::NothingToSteal { .. } => lines.push("Nobody to rob, so no steal".to_string()),
            _ => {}
        }
    }
    let height = 14.0 + lines.len() as f32 * 21.0;
    let top = 10.0;
    let _ = writeln!(
        s,
        r##"<rect x="770" y="{top}" width="420" height="{height}" rx="8" fill="#000" opacity="0.45"/>"##
    );
    for (row, line) in lines.iter().enumerate() {
        let y = top + 26.0 + row as f32 * 21.0;
        let weight = if row == 0 { "600" } else { "400" };
        let _ = writeln!(
            s,
            r##"<text x="784" y="{y}" font-size="16" fill="#fff" font-weight="{weight}">{line}</text>"##
        );
    }
}

/// Cards as "2 wheat, 1 stone", or "no cards".
fn card_list(cards: &ResourceCounts) -> String {
    let listed: Vec<String> = Resource::ALL
        .into_iter()
        .filter(|&r| cards.get(r) > 0)
        .map(|r| format!("{} {}", cards.get(r), resource_name(r)))
        .collect();
    if listed.is_empty() {
        "no cards".to_string()
    } else {
        listed.join(", ")
    }
}

/// Each player's victory points and hand, at the bottom left.
fn render_players(s: &mut String, state: &GameState) {
    let count = state.players().len();
    for (seat, player) in state.players().iter().enumerate() {
        let id = PlayerId::from_index(seat);
        let y = SIZE - 30.0 - (count - 1 - seat) as f32 * 36.0;
        let hand = card_list(&player.hand);
        let _ = writeln!(
            s,
            r##"<rect x="30" y="{}" width="24" height="24" fill="{}" stroke="#111" stroke-width="2"/>"##,
            y - 20.0,
            player_colour(player.colour)
        );
        let _ = writeln!(
            s,
            r##"<text x="64" y="{y}" font-size="22" fill="#fff">Player {} ({:?}), {} VP: {hand}</text>"##,
            seat + 1,
            player.colour,
            state.victory_points(id)
        );
    }
}
