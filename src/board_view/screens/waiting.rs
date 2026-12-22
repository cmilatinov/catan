//! What a player in an online game sees while others choose: their own hand, and a note
//! that names who the game waits for.

use calyx_engine::ui::{UiArena, UiNodeHandle, UiRect};

use crate::rules::{Dice, GameState, Phase, PlayerId, RobberStep, SetupStep};

use super::super::style::{radius, LABEL};
use super::turn::{self, TurnView};
use super::{colour_swatch, hand_view, Screen};

const WIDTH: f32 = 440.0;
const HEIGHT: f32 = 56.0;
const MARGIN: f32 = 14.0;

/// The note in the bottom right corner and the hand of the player at the screen.
pub(super) fn panel(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    turn: TurnView,
) -> UiNodeHandle {
    let scale = (viewport.width() / (3.0 * WIDTH)).min(1.0);
    let origin = (
        viewport.width() - (WIDTH + MARGIN) * scale,
        viewport.height() - (HEIGHT + MARGIN) * scale,
    );
    let mut screen = Screen::new(ui, viewport, origin, scale);
    screen.frame(WIDTH, HEIGHT);
    let colour = state.player(state.active_player()).colour;
    screen.panel(
        [16.0, 21.0, 14.0, 14.0],
        colour_swatch(colour),
        radius::SWATCH,
    );
    let rect = [42.0, 17.0, WIDTH - 58.0, 26.0];
    screen.text(rect, note(state, turn.tumbling), LABEL);
    let root = screen.root;
    let hand = hand_view::hand(ui, viewport, &turn::landed_hand(state, viewport, turn));
    root.child(ui, hand)
}

/// Who the game waits for and what they do.
fn note(state: &GameState, tumbling: bool) -> String {
    let active = name(state, state.active_player());
    match state.phase() {
        Phase::SetupForward(step) | Phase::SetupReverse(step) => match step {
            SetupStep::Settlement => format!("Waiting for {active} to place a settlement"),
            SetupStep::Road { .. } => format!("Waiting for {active} to place a road"),
        },
        Phase::Roll if tumbling => format!("{active} rolls…"),
        Phase::Roll => format!("Waiting for {active} to roll"),
        Phase::Main => match turn::rolled_this_turn(state).map(Dice::total) {
            Some(total) => format!("{active} rolled {total} · their turn"),
            None => format!("Waiting for {active}"),
        },
        Phase::Robber(RobberStep::Discard) => {
            let left = names(state, &state.discarding_players());
            format!("Waiting for {left} to discard")
        }
        Phase::Robber(RobberStep::Move) => format!("Waiting for {active} to move the robber"),
        Phase::Robber(RobberStep::Steal { .. }) => format!("Waiting for {active} to steal"),
        Phase::TradeResponse { .. } => match state.trade_responders_left().as_slice() {
            [] => format!("Waiting for {active} to pick a trade partner"),
            left => format!("Waiting for {} to answer the trade", names(state, left)),
        },
        Phase::RoadBuilding { .. } => format!("Waiting for {active} to place free roads"),
        Phase::GameOver { .. } => String::new(),
    }
}

fn name(state: &GameState, player: PlayerId) -> &str {
    &state.player(player).name
}

fn names(state: &GameState, players: &[PlayerId]) -> String {
    let names: Vec<&str> = players.iter().map(|&player| name(state, player)).collect();
    names.join(", ")
}

#[cfg(test)]
mod tests;
