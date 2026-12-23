//! Writes an SVG preview of a generated board, for checking board generation by eye.
//!
//! `cargo run --example board_preview -- <seed> [out.svg] [players] [turns] [robbers]`
//!
//! With a player count (3 or 4), it also replays a setup of random legal placements, drawn
//! from the seed, and draws the settlements, roads and hands in player colors. With a turn
//! count, it then plays up to that many turns of random legal actions (a roll, then
//! cities, settlements and roads while the player can pay, then up to three bank or port
//! trades of their largest stack for their smallest, then the end of the turn) and draws
//! the last roll, every hand, trade ratios, victory points and road lengths, the Longest
//! Road holder (its longest road glows gold), the last bank trades, and the winner if there
//! is one.
//!
//! On a 7 the robber runs with random legal choices: each player over 7 cards discards
//! random cards, then the robber moves to a random legal tile and robs a random legal
//! target. The preview rings the robber's tile and notes the last robber's discards, move
//! and steal. With a robber count it stops right after that many robber moves and steals,
//! before the player builds.
//!
//! Players also buy development cards when they can pay and no building is affordable,
//! and play a random playable card half the time one is playable, before or after the
//! roll: a knight runs the robber, road building places its free roads on random legal
//! edges, year of plenty takes random cards the bank holds and monopoly names a random
//! resource. The preview lists each player's development cards and knights, marks the
//! Largest Army holder and logs the last card plays.

use std::fmt::Write as _;

use catan::rules::board::is_red_number;
use catan::rules::game::DEVELOPMENT_COST;
use catan::rules::{
    Action, Board, BuildingKind, DevelopmentCard, Dice, Event, GameState, HexGrid, Phase,
    PlanePoint, PlayerColor, PlayerId, PortKind, Resource, ResourceCounts, Rng, RobberStep, Seed,
    SetupStep, Terrain, HIGHEST_FACE, LOWEST_FACE,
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
            let mut state = play_setup(&PlayerColor::ALL[..count], seed);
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
    /// Every bank trade, oldest first.
    trades: Vec<Trade>,
    /// Every development card played, oldest first.
    plays: Vec<CardPlay>,
}

/// Plays a whole setup of random legal placements, the picks drawn from `seed`.
fn play_setup(colors: &[PlayerColor], seed: u64) -> GameState {
    let mut state = GameState::new(colors, Seed(seed)).expect("a valid new game");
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
        if picks.below(2) == 0 {
            play_card(state, picks, &mut summary);
        }
        // A card played before the roll can only leave the roll phase by winning.
        if matches!(state.phase(), Phase::GameOver { .. }) {
            break;
        }
        state
            .apply(&Action::roll(player, random_dice(picks)))
            .expect("the roll is legal");
        if matches!(state.phase(), Phase::Robber(_)) {
            summary.last_robber = play_robber(state, picks);
            summary.robbers += 1;
            if robbers == Some(summary.robbers) {
                break;
            }
        }
        let mut trades = 0;
        while state.phase() == Phase::Main {
            if picks.below(4) == 0 && play_card(state, picks, &mut summary) {
                continue;
            }
            let action = main_action(state, picks, &mut trades);
            let events = state.apply(&action).expect("a legal action is accepted");
            summary.trades.extend(
                events
                    .iter()
                    .filter_map(|event| Trade::from_event(summary.turns, event)),
            );
        }
    }
    summary
}

/// Plays a random playable development card, if there is one, and everything it starts:
/// the robber for a knight, the free roads for road building. Returns whether it played.
fn play_card(state: &mut GameState, picks: &mut Rng, summary: &mut Summary) -> bool {
    let playable = state.playable_development_cards();
    if playable.is_empty() {
        return false;
    }
    let player = state.active_player();
    let action = match pick(&playable, picks) {
        DevelopmentCard::Knight(knight) => Action::play_knight(player, knight),
        DevelopmentCard::RoadBuilding => Action::play_road_building(player),
        DevelopmentCard::YearOfPlenty => Action::play_year_of_plenty(
            player,
            random_cards(state.bank(), state.year_of_plenty_count(), picks),
        ),
        DevelopmentCard::Monopoly => Action::play_monopoly(player, pick(&Resource::ALL, picks)),
        DevelopmentCard::VictoryPoint => unreachable!("victory points are never playable"),
    };
    let mut events = state.apply(&action).expect("a playable card is accepted");
    if matches!(state.phase(), Phase::Robber(_)) {
        summary.last_robber = play_robber(state, picks);
        summary.robbers += 1;
        events.extend(summary.last_robber.iter().copied());
    }
    while let Phase::RoadBuilding { .. } = state.phase() {
        let edge = pick(&state.legal_edges(), picks);
        let placed = state
            .apply(&Action::place_road(player, edge))
            .expect("a legal free road is accepted");
        events.extend(placed);
    }
    summary.plays.push(CardPlay {
        turn: summary.turns,
        player,
        events,
    });
    true
}

/// Plays the robber after a 7 with random legal choices. Returns its events.
fn play_robber(state: &mut GameState, picks: &mut Rng) -> Vec<Event> {
    let mut events = Vec::new();
    while let Phase::Robber(step) = state.phase() {
        let active = state.active_player();
        let action = match step {
            RobberStep::Discard => {
                let player = pick(&state.discarding_players(), picks);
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
    random_cards(
        &state.player(player).hand,
        state.cards_to_discard(player),
        picks,
    )
}

/// `count` cards drawn one at a time at random from `cards`.
fn random_cards(cards: &ResourceCounts, count: u32, picks: &mut Rng) -> ResourceCounts {
    let mut hand = *cards;
    let mut chosen = ResourceCounts::default();
    for _ in 0..count {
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

/// The most bank trades the preview makes in one turn, so it cannot trade forever.
const TRADES_PER_TURN: u32 = 3;

/// A random legal main-phase action: a city if one can be built, else a settlement, else
/// a development card if the player can pay and the deck has one, else (half the time) a
/// road, else a bank trade if one is legal, else the end of the turn.
fn main_action(state: &GameState, picks: &mut Rng, trades: &mut u32) -> Action {
    let player = state.active_player();
    let cities = state.legal_city_corners();
    let corners = state.legal_corners();
    let edges = state.legal_edges();
    let can_buy = state.development_cards_remaining() > 0
        && state.player(player).hand.covers(&DEVELOPMENT_COST);
    if !cities.is_empty() {
        Action::build_city(player, pick(&cities, picks))
    } else if !corners.is_empty() {
        Action::build_settlement(player, pick(&corners, picks))
    } else if can_buy {
        Action::buy_development_card(player)
    } else if !edges.is_empty() && picks.below(2) == 0 {
        Action::build_road(player, pick(&edges, picks))
    } else if let Some(trade) = trade_action(state).filter(|_| *trades < TRADES_PER_TURN) {
        *trades += 1;
        trade
    } else {
        Action::end_turn(player)
    }
}

/// A legal bank trade of the resource the player holds most of, counted in trades it pays
/// for, for the one they hold least of, or `None` when they can pay for no trade.
fn trade_action(state: &GameState) -> Option<Action> {
    let player = state.active_player();
    let hand = state.player(player).hand;
    let ratios = state.trade_ratios(player);
    let give = Resource::ALL
        .into_iter()
        .filter(|&r| hand.get(r) >= ratios.get(r))
        .max_by_key(|&r| hand.get(r) / ratios.get(r))?;
    let receive = Resource::ALL
        .into_iter()
        .filter(|&r| r != give && state.bank().get(r) > 0)
        .min_by_key(|&r| hand.get(r))?;
    Some(Action::trade_with_bank(
        player,
        give,
        ratios.get(give),
        receive,
    ))
}

/// One bank trade, for the log.
struct Trade {
    turn: u32,
    player: PlayerId,
    gave: Resource,
    count: u32,
    received: Resource,
}

impl Trade {
    fn from_event(turn: u32, event: &Event) -> Option<Self> {
        match *event {
            Event::BankTraded {
                player,
                gave,
                count,
                received,
            } => Some(Self {
                turn,
                player,
                gave,
                count,
                received,
            }),
            _ => None,
        }
    }
}

/// One development card play and what followed from it, for the log.
struct CardPlay {
    turn: u32,
    player: PlayerId,
    events: Vec<Event>,
}

impl CardPlay {
    /// The play in a few words, like "monopoly on wheat, took 5".
    fn describe(&self) -> String {
        let roads = self
            .events
            .iter()
            .filter(|e| matches!(e, Event::RoadPlaced { .. }))
            .count();
        let taken: u32 = self
            .events
            .iter()
            .map(|e| match e {
                Event::MonopolyCardsTaken { count, .. } => *count,
                _ => 0,
            })
            .sum();
        for event in &self.events {
            match event {
                Event::KnightPlayed { .. } => return "knight".to_string(),
                Event::RoadBuildingPlayed { .. } => {
                    return format!("road building, {roads} free roads");
                }
                Event::YearOfPlentyPlayed { cards, .. } => {
                    return format!("year of plenty, {}", card_list(cards));
                }
                Event::MonopolyPlayed { resource, .. } => {
                    return format!("monopoly on {}, took {taken}", resource_name(*resource));
                }
                _ => {}
            }
        }
        "unknown card".to_string()
    }
}

/// A random item of `items`.
fn pick<T: Copy>(items: &[T], picks: &mut Rng) -> T {
    let count = u32::try_from(items.len()).expect("few enough items");
    items[picks.below(count) as usize]
}

fn player_color(color: PlayerColor) -> &'static str {
    match color {
        PlayerColor::Red => "#d32f2f",
        PlayerColor::Blue => "#1e63d6",
        PlayerColor::Green => "#1b8a3a",
        PlayerColor::Orange => "#f57c00",
        PlayerColor::Purple => "#7b3fb5",
    }
}

/// Table plane to SVG: `+z` points up the image.
fn svg(point: PlanePoint) -> (f32, f32) {
    (SIZE / 2.0 + point.x * SCALE, SIZE / 2.0 - point.z * SCALE)
}

fn terrain_color(terrain: Terrain) -> &'static str {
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
        let (color, label) = match port.kind {
            PortKind::Generic => ("#ffffff", "3:1 any".to_string()),
            PortKind::Special(resource) => {
                let terrain = Terrain::ALL
                    .into_iter()
                    .find(|t| t.resource() == Some(resource))
                    .unwrap();
                (
                    terrain_color(terrain),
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
            r##"<circle cx="{ox}" cy="{oy}" r="34" fill="{color}" stroke="#222" stroke-width="3"/>"##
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
            terrain_color(data.terrain)
        );
        let (cx, cy) = svg(grid.tile_position(tile, 1.0));
        if let Some(token) = data.token {
            let color = if is_red_number(token) {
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
                r##"<text x="{cx}" y="{}" font-size="30" text-anchor="middle" font-weight="700" fill="{color}">{token}</text>"##,
                cy + 8.0
            );
            let dots = pips(token);
            for i in 0..dots {
                let dx = (i as f32 - (dots as f32 - 1.0) / 2.0) * 7.0;
                let _ = writeln!(
                    s,
                    r##"<circle cx="{}" cy="{}" r="2.5" fill="{color}"/>"##,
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
        render_trades(&mut s, state, &summary.trades);
        render_card_plays(&mut s, state, &summary.plays);
    }

    let _ = writeln!(s, "</svg>");
    s
}

fn render_roads(s: &mut String, grid: &HexGrid, state: &GameState) {
    render_longest_road(s, grid, state);
    for edge in grid.edges() {
        let Some(owner) = state.road(edge) else {
            continue;
        };
        let color = player_color(state.player(owner).color);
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
            r##"<line x1="{ax}" y1="{ay}" x2="{bx}" y2="{by}" stroke="{color}" stroke-width="10" stroke-linecap="round"/>"##
        );
    }
}

/// A gold glow under the Longest Road holder's longest road.
fn render_longest_road(s: &mut String, grid: &HexGrid, state: &GameState) {
    let Some(holder) = state.longest_road_holder() else {
        return;
    };
    for edge in state.longest_trail(holder) {
        let [(ax, ay), (bx, by)] = grid
            .edge_corners(edge)
            .map(|c| svg(grid.corner_position(c, 1.0)));
        let _ = writeln!(
            s,
            r##"<line x1="{ax}" y1="{ay}" x2="{bx}" y2="{by}" stroke="#ffd54f" stroke-width="30" stroke-linecap="round" opacity="0.9"/>"##
        );
    }
}

/// Settlements as small houses, cities as a larger house with a tower.
fn render_buildings(s: &mut String, grid: &HexGrid, state: &GameState) {
    for corner in grid.corners() {
        let Some(building) = state.building(corner) else {
            continue;
        };
        let color = player_color(state.player(building.owner).color);
        let (x, y) = svg(grid.corner_position(corner, 1.0));
        let points = match building.kind {
            BuildingKind::Settlement => "-14,14 14,14 14,-4 0,-18 -14,-4",
            BuildingKind::City => "-22,16 22,16 22,-6 6,-6 6,-14 -6,-26 -22,-14",
        };
        let _ = writeln!(
            s,
            r##"<polygon transform="translate({x},{y})" points="{points}" fill="{color}" stroke="#111" stroke-width="3" stroke-linejoin="round"/>"##
        );
    }
}

/// The phase, the turns played and the last roll, under the seed.
fn render_status(s: &mut String, state: &GameState, summary: &Summary) {
    let status = match state.phase() {
        Phase::GameOver { winner } => format!(
            "Player {} ({:?}) wins with {} points",
            winner.0 + 1,
            state.player(winner).color,
            state.total_victory_points(winner)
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

/// The last robber's discards, move and steal, in a panel under the trade log.
fn render_robber_note(s: &mut String, state: &GameState, summary: &Summary) {
    if summary.last_robber.is_empty() {
        return;
    }
    let name = |player: PlayerId| format!("{:?}", state.player(player).color);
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
    let top = TRADE_PANEL_TOP + trade_panel_height(summary.trades.len()) + 12.0;
    panel(s, SIZE - 390.0, top, 375.0, height);
    for (row, line) in lines.iter().enumerate() {
        let y = top + 26.0 + row as f32 * 21.0;
        let weight = if row == 0 { "600" } else { "400" };
        let _ = writeln!(
            s,
            r##"<text x="824" y="{y}" font-size="16" fill="#fff" font-weight="{weight}">{line}</text>"##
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

/// Each player's victory points and hand, at the bottom left, with the cards the bank takes
/// from them for one of each resource underneath.
fn render_players(s: &mut String, state: &GameState) {
    let count = state.players().len();
    let top = SIZE - 20.0 - count as f32 * 54.0;
    panel(s, 15.0, top, 720.0, SIZE - 10.0 - top);
    for (seat, player) in state.players().iter().enumerate() {
        let id = PlayerId::from_index(seat);
        let y = SIZE - 46.0 - (count - 1 - seat) as f32 * 54.0;
        let hand = card_list(&player.hand);
        let _ = writeln!(
            s,
            r##"<rect x="30" y="{}" width="24" height="24" fill="{}" stroke="#111" stroke-width="2"/>"##,
            y - 20.0,
            player_color(player.color)
        );
        let mut awards = String::new();
        if state.longest_road_holder() == Some(id) {
            awards.push_str(", Longest Road");
        }
        if state.largest_army_holder() == Some(id) {
            awards.push_str(", Largest Army");
        }
        let _ = writeln!(
            s,
            r##"<text x="64" y="{y}" font-size="20" fill="#fff">Player {} ({:?}), {} VP, road {}{awards}: {hand}</text>"##,
            seat + 1,
            player.color,
            state.total_victory_points(id),
            state.road_length(id)
        );
        let _ = writeln!(
            s,
            r##"<text x="64" y="{}" font-size="16" fill="#dfeaf5">Trades for 1: {}. Cards: {}, {} knights played</text>"##,
            y + 22.0,
            ratio_label(state, id),
            development_hand(state, id),
            state.knights_played(id)
        );
    }
}

/// The player's unplayed development cards, like "2 knight, 1 monopoly", or "none".
fn development_hand(state: &GameState, player: PlayerId) -> String {
    let names = [
        "knight",
        "victory point",
        "road building",
        "year of plenty",
        "monopoly",
    ];
    let held = state.development_cards(player);
    let listed: Vec<String> = names
        .into_iter()
        .filter_map(|name| {
            let count = held.iter().filter(|h| card_name(h.card) == name).count();
            (count > 0).then(|| format!("{count} {name}"))
        })
        .collect();
    if listed.is_empty() {
        "none".to_string()
    } else {
        listed.join(", ")
    }
}

/// What a development card is called. Every knight has the same name, whatever its picture.
fn card_name(card: DevelopmentCard) -> &'static str {
    match card {
        DevelopmentCard::Knight(_) => "knight",
        DevelopmentCard::VictoryPoint => "victory point",
        DevelopmentCard::RoadBuilding => "road building",
        DevelopmentCard::YearOfPlenty => "year of plenty",
        DevelopmentCard::Monopoly => "monopoly",
    }
}

/// The most card plays the log at the top left shows.
const CARD_LOG_LENGTH: usize = 6;

/// The last development card plays, newest last, under the status at the top left.
fn render_card_plays(s: &mut String, state: &GameState, plays: &[CardPlay]) {
    let top = 150.0;
    let shown = &plays[plays.len().saturating_sub(CARD_LOG_LENGTH)..];
    panel(s, 15.0, top, 330.0, 44.0 + shown.len().max(1) as f32 * 24.0);
    let _ = writeln!(
        s,
        r##"<text x="30" y="{}" font-size="19" fill="#fff" font-weight="600">Card plays ({} in all)</text>"##,
        top + 28.0,
        plays.len()
    );
    if shown.is_empty() {
        let _ = writeln!(
            s,
            r##"<text x="30" y="{}" font-size="16" fill="#fff">none yet</text>"##,
            top + 54.0
        );
    }
    for (row, play) in shown.iter().enumerate() {
        let y = top + 54.0 + row as f32 * 24.0;
        let color = player_color(state.player(play.player).color);
        let _ = writeln!(
            s,
            r##"<circle cx="37" cy="{}" r="7" fill="{color}" stroke="#111" stroke-width="2"/>"##,
            y - 5.0
        );
        let _ = writeln!(
            s,
            r##"<text x="52" y="{y}" font-size="16" fill="#fff">Turn {}: {}</text>"##,
            play.turn,
            play.describe()
        );
    }
}

/// The player's trade ratio for each resource, like "4 wood, 2 wheat, 3 sheep".
fn ratio_label(state: &GameState, player: PlayerId) -> String {
    let ratios = state.trade_ratios(player);
    Resource::ALL
        .into_iter()
        .map(|r| format!("{} {}", ratios.get(r), resource_name(r)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The most trades the log at the top right shows.
const TRADE_LOG_LENGTH: usize = 8;

/// Where the trade log's panel starts, from the top.
const TRADE_PANEL_TOP: f32 = 22.0;

/// The height of the trade log's panel for `count` trades.
fn trade_panel_height(count: usize) -> f32 {
    50.0 + count.clamp(1, TRADE_LOG_LENGTH) as f32 * 26.0
}

/// The last bank trades, newest last, at the top right.
fn render_trades(s: &mut String, state: &GameState, trades: &[Trade]) {
    let x = SIZE - 48.0;
    panel(
        s,
        SIZE - 390.0,
        TRADE_PANEL_TOP,
        375.0,
        trade_panel_height(trades.len()),
    );
    let _ = writeln!(
        s,
        r##"<text x="{x}" y="55" font-size="22" fill="#fff" font-weight="600" text-anchor="end">Last bank trades ({} in all)</text>"##,
        trades.len()
    );
    let shown = &trades[trades.len().saturating_sub(TRADE_LOG_LENGTH)..];
    if shown.is_empty() {
        let _ = writeln!(
            s,
            r##"<text x="{x}" y="85" font-size="18" fill="#fff" text-anchor="end">none yet</text>"##
        );
    }
    for (row, trade) in shown.iter().enumerate() {
        let color = player_color(state.player(trade.player).color);
        let y = 85.0 + row as f32 * 26.0;
        let _ = writeln!(
            s,
            r##"<text x="{x}" y="{y}" font-size="18" fill="#fff" text-anchor="end">Turn {}, player {}: {} {} for 1 {}</text>"##,
            trade.turn,
            trade.player.0 + 1,
            trade.count,
            resource_name(trade.gave),
            resource_name(trade.received)
        );
        let _ = writeln!(
            s,
            r##"<circle cx="{}" cy="{}" r="7" fill="{color}" stroke="#111" stroke-width="2"/>"##,
            x + 18.0,
            y - 6.0
        );
    }
}

/// A dark backing so text stays readable over the board.
fn panel(s: &mut String, x: f32, y: f32, width: f32, height: f32) {
    let _ = writeln!(
        s,
        r##"<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="10" fill="#10263a" opacity="0.8"/>"##
    );
}

/// Two dice drawn from `picks`, as a thrown pair would land.
fn random_dice(picks: &mut Rng) -> Dice {
    Dice {
        first: picks.below(HIGHEST_FACE) + LOWEST_FACE,
        second: picks.below(HIGHEST_FACE) + LOWEST_FACE,
    }
}
