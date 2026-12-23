//! The scoreboard in the top left: one row per player with their color, name, card count
//! and points, the active player's row highlighted, and a small mark for each award on its
//! holder's row. A player's own screen accents their name and counts the victory point cards
//! only they know of. The rest of a player's counts show while the pointer is on their row; see
//! [`super::tooltip`].

use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect, UiSize};

use crate::rules::{GameState, PlayerId};

use super::super::animation::Flights;
use super::super::hand;
use super::super::style::{
    TextStyle, BACKGROUND, BORDER, LABEL, MUTED, MUTED_FOREGROUND, NOTE, PRIMARY,
};
use super::awards::Award;
use super::turn::TurnView;
use super::{color_swatch, corners, hud_scale, scaled, Align, Screen, MARGIN};

/// The board's width, which grows with the longest name, and the height of one row, in HUD units.
const MIN_WIDTH: f32 = 234.0;
const MAX_WIDTH: f32 = 330.0;
/// How many characters of a name fit the narrowest board, and about how wide one more is.
const NAME_CHARS: usize = 13;
const CHAR_WIDTH: f32 = 8.5;
const ROW_HEIGHT: f32 = 36.0;
const PADDING: f32 = 12.0;
const SWATCH_SIZE: f32 = 12.0;
const NAME_X: f32 = 34.0;
/// The fanned cards in front of the card count.
const CARDS_SIZE: f32 = 24.0;
const CARDS_GAP: f32 = 5.0;
const COUNT_WIDTH: f32 = 20.0;
const POINTS_WIDTH: f32 = 20.0;
const AWARD_SIZE: f32 = 16.0;
const GAP: f32 = 6.0;
/// How far a line of text moves up to center its capitals and digits, as a share of the font
/// size. In the HUD's font, Barlow, they sit 0.05 below the middle of the line. The renderer
/// snaps lines to whole pixels, and at the usual window sizes 0.03 lands closest.
const CAPITAL_LIFT: f32 = 0.03;
/// The height of a card landing on a row.
const LANDING_HEIGHT: f32 = 34.0;

/// How wide the scoreboard of `state` is. A name that is too long even for the widest goes
/// over two lines.
fn width(state: &GameState) -> f32 {
    let names = state.players().iter();
    let longest = names.map(|player| player.name.chars().count()).max();
    let more = longest.unwrap_or_default().saturating_sub(NAME_CHARS);
    (MIN_WIDTH + CHAR_WIDTH * more as f32).min(MAX_WIDTH)
}

/// Where the parts at the right of a row start, for a board `width` wide.
#[derive(Clone, Copy, Debug)]
struct Columns {
    cards: f32,
    count: f32,
    points: f32,
}

impl Columns {
    fn of(state: &GameState) -> Self {
        let points = width(state) - PADDING - POINTS_WIDTH;
        let count = points - COUNT_WIDTH;
        Self {
            cards: count - CARDS_GAP - CARDS_SIZE,
            count,
            points,
        }
    }
}

/// Where the scoreboard sits in `viewport`.
pub(in super::super) fn scoreboard_rect(viewport: UiRect, state: &GameState) -> UiRect {
    let height = ROW_HEIGHT * state.players().len() as f32;
    let rect = UiRect::from_min_size(
        UiPoint::new(MARGIN, MARGIN),
        UiSize::new(width(state), height),
    );
    scaled(rect, hud_scale(viewport))
}

/// The row of `player`, relative to the scoreboard, in HUD units.
fn row_rect(state: &GameState, player: PlayerId) -> UiRect {
    let top = ROW_HEIGHT * player.index() as f32;
    UiRect::from_min_size(
        UiPoint::new(0.0, top),
        UiSize::new(width(state), ROW_HEIGHT),
    )
}

/// `rect` of a row, given relative to the scoreboard in HUD units, in `viewport`.
fn on_screen(viewport: UiRect, rect: UiRect) -> UiRect {
    let moved = UiRect {
        min: UiPoint::new(rect.min.x + MARGIN, rect.min.y + MARGIN),
        max: UiPoint::new(rect.max.x + MARGIN, rect.max.y + MARGIN),
    };
    scaled(moved, hud_scale(viewport))
}

/// The player whose row is under `point`, and where that row is in `viewport`.
pub(super) fn row_at(viewport: UiRect, state: &GameState, point: UiPoint) -> Option<PlayerId> {
    (0..state.players().len())
        .map(PlayerId::from_index)
        .find(|&player| player_row(viewport, state, player).contains(point))
}

/// Where the row of `player` is in `viewport`.
pub(super) fn player_row(viewport: UiRect, state: &GameState, player: PlayerId) -> UiRect {
    on_screen(viewport, row_rect(state, player))
}

/// Where a card flying to `player` lands: a small card on their card count.
pub(super) fn landing_card(viewport: UiRect, state: &GameState, player: PlayerId) -> UiRect {
    let row = row_rect(state, player);
    let size = UiSize::new(LANDING_HEIGHT * hand::CARD_ASPECT, LANDING_HEIGHT);
    let min = UiPoint::new(
        Columns::of(state).cards + (CARDS_SIZE - size.width) * 0.5,
        (row.min.y + row.max.y - size.height) * 0.5,
    );
    on_screen(viewport, UiRect::from_min_size(min, size))
}

pub(super) fn scoreboard(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    turn: TurnView<'_>,
    flights: &Flights,
) -> UiNodeHandle {
    let scale = hud_scale(viewport);
    let mut screen = Screen::new(ui, viewport, (MARGIN * scale, MARGIN * scale), scale);
    let height = ROW_HEIGHT * state.players().len() as f32;
    let board = [0.0, 0.0, width(state), height];
    screen.panel(board, BACKGROUND);
    for seat in 0..state.players().len() {
        row(
            &mut screen,
            state,
            PlayerId::from_index(seat),
            turn,
            flights,
        );
    }
    screen.outline(board, BORDER);
    screen.root
}

/// The box of a line of text in `style` that puts the middle of its capitals and digits on
/// the middle of the row from `top`, where the badge, the card and the awards are.
fn line_box(left: f32, top: f32, width: f32, style: TextStyle) -> [f32; 4] {
    [left, top - CAPITAL_LIFT * style.size, width, ROW_HEIGHT]
}

fn row(
    screen: &mut Screen<'_>,
    state: &GameState,
    id: PlayerId,
    turn: TurnView<'_>,
    flights: &Flights,
) {
    let (row, columns) = (row_rect(state, id), Columns::of(state));
    let (top, player) = (row.min.y, state.player(id));
    if id == state.active_player() {
        screen.panel(corners(row), MUTED);
    }
    let swatch_top = top + (ROW_HEIGHT - SWATCH_SIZE) * 0.5;
    let swatch = [PADDING, swatch_top, SWATCH_SIZE, SWATCH_SIZE];
    screen.panel(swatch, color_swatch(player.color));
    let marks = marks(screen, state, id, top);
    let name = line_box(NAME_X, top, marks - GAP - NAME_X, LABEL);
    let name_style = if turn.seat.owner() == Some(id) {
        LABEL.colored(PRIMARY)
    } else {
        LABEL
    };
    screen.text(name, player.name.clone(), name_style);
    let cards = UiRect::from_min_size(
        UiPoint::new(columns.cards, top + (ROW_HEIGHT - CARDS_SIZE) * 0.5),
        UiSize::new(CARDS_SIZE, CARDS_SIZE),
    );
    screen.image(cards, "icons/cards", MUTED_FOREGROUND);
    // A card still flying to the player counts once it lands.
    let landed = player.hand.total() - flights.arriving(id).total();
    let count = line_box(columns.count, top, COUNT_WIDTH, NOTE);
    screen.text(count, landed.to_string(), NOTE);
    let points = line_box(columns.points, top, POINTS_WIDTH, LABEL);
    let total = points_shown(state, id, turn).to_string();
    screen.aligned_text(points, total, LABEL, Align::Right);
}

/// The points on the row of `player`. They count their victory point cards only where
/// nobody else learns of them.
fn points_shown(state: &GameState, player: PlayerId, turn: TurnView<'_>) -> u32 {
    if turn.points_shown_to() == Some(player) {
        state.total_victory_points(player)
    } else {
        state.victory_points(player)
    }
}

/// Draws the marks of the awards `player` holds, right to left from the card count, and
/// returns the left edge of the last.
fn marks(screen: &mut Screen<'_>, state: &GameState, player: PlayerId, top: f32) -> f32 {
    let mut left = Columns::of(state).cards;
    for award in Award::held_by(state, player) {
        left -= AWARD_SIZE + GAP;
        let at = UiPoint::new(left, top + (ROW_HEIGHT - AWARD_SIZE) * 0.5);
        let rect = UiRect::from_min_size(at, UiSize::new(AWARD_SIZE, AWARD_SIZE));
        screen.image(rect, award.icon(), PRIMARY);
    }
    left
}

#[cfg(test)]
mod tests;
