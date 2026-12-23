//! The development card someone just played, large over the table under a caption that says
//! who played what. It lies under the dialogs and takes no pointer events, so clicks go
//! through to what is under it.

use calyx_engine::ui::{PointerEvents, UiArena, UiLength, UiNodeHandle, UiPoint, UiRect, UiSize};

use crate::rules::{DevelopmentCard, GameState, PlayerId};

use super::super::hand::{CardFace, CardPose, DrawnCard};
use super::super::local_seat::LocalSeat;
use super::super::played_card::{rest_rect, Play, Reveal};
use super::super::style::{BACKGROUND, BORDER, TITLE};
use super::hand_view::{self, faded};
use super::scoreboard::landing_card;
use super::{color_swatch, corners, hud_scale, player_label, scaled, Screen};

/// The caption's sizes, in HUD units.
const CAPTION_HEIGHT: f32 = 40.0;
const CAPTION_GAP: f32 = 12.0;
const CAPTION_PADDING: f32 = 14.0;
const SWATCH_SIZE: f32 = 12.0;
const SWATCH_GAP: f32 = 10.0;

/// The tilt a card leaves its player's scoreboard row with, in radians clockwise.
const ROW_TILT: f32 = -0.5;

/// The card of `reveal` and its caption, as the player at `seat` sees them.
pub(super) fn layer(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    seat: LocalSeat,
    reveal: &Reveal,
) -> UiNodeHandle {
    let card = hand_view::hand(ui, viewport, &[drawn(viewport, state, reveal)]);
    let caption = caption(ui, viewport, state, seat, reveal);
    ui.stack()
        .width(ui, UiLength::Px(viewport.width()))
        .height(ui, UiLength::Px(viewport.height()))
        .pointer_events(ui, PointerEvents::None)
        .children(ui, [card, caption])
}

fn drawn(viewport: UiRect, state: &GameState, reveal: &Reveal) -> DrawnCard {
    let from = reveal.from.unwrap_or(CardPose {
        rect: landing_card(viewport, state, reveal.play.player),
        rotation: ROW_TILT,
    });
    DrawnCard {
        face: CardFace::Development(reveal.play.card),
        pose: reveal.pose(viewport, from),
        scale: 1.0,
        selected: false,
        dimmed: false,
        opacity: reveal.opacity(),
    }
}

fn caption(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    seat: LocalSeat,
    reveal: &Reveal,
) -> UiNodeHandle {
    let mut screen = Screen::new(ui, viewport, (0.0, 0.0), hud_scale(viewport));
    let opacity = reveal.caption_opacity();
    let text = line(state, seat, reveal.play);
    let width = screen.text_width(&text, TITLE);
    let rect = corners(caption_rect(viewport, width));
    screen.panel(rect, faded(BACKGROUND, opacity));
    screen.outline(rect, faded(BORDER, opacity));
    let [left, top, _, height] = rect;
    let swatch_top = top + (height - SWATCH_SIZE) * 0.5;
    let swatch = [left + CAPTION_PADDING, swatch_top, SWATCH_SIZE, SWATCH_SIZE];
    let color = color_swatch(state.player(reveal.play.player).color);
    screen.panel(swatch, faded(color, opacity));
    let text_left = left + CAPTION_PADDING + SWATCH_SIZE + SWATCH_GAP;
    let style = TITLE.colored(faded(TITLE.color, opacity));
    screen.text([text_left, top, width, height], text, style);
    screen.root
}

/// The box around a caption `text` wide, in HUD units: centred over the resting card.
fn caption_rect(viewport: UiRect, text: f32) -> UiRect {
    let card = scaled(rest_rect(viewport), 1.0 / hud_scale(viewport));
    let width = text + 2.0 * CAPTION_PADDING + SWATCH_SIZE + SWATCH_GAP;
    let left = (card.min.x + card.max.x - width) * 0.5;
    let top = card.min.y - CAPTION_GAP - CAPTION_HEIGHT;
    UiRect::from_min_size(UiPoint::new(left, top), UiSize::new(width, CAPTION_HEIGHT))
}

/// Who played what. On a player's own screen they are "You".
fn line(state: &GameState, seat: LocalSeat, play: Play) -> String {
    let name = if is_own(seat, play.player) {
        "You"
    } else {
        player_label(state, play.player)
    };
    format!("{name} played {}", card_name(play.card))
}

fn is_own(seat: LocalSeat, player: PlayerId) -> bool {
    seat.owner() == Some(player)
}

fn card_name(card: DevelopmentCard) -> &'static str {
    match card {
        DevelopmentCard::Knight(_) => "Knight",
        DevelopmentCard::VictoryPoint => "Victory point",
        DevelopmentCard::RoadBuilding => "Road building",
        DevelopmentCard::YearOfPlenty => "Year of plenty",
        DevelopmentCard::Monopoly => "Monopoly",
    }
}

#[cfg(test)]
mod tests;
