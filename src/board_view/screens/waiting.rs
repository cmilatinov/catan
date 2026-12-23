//! What the prompt line says to a player in an online game while others choose: who the
//! game waits for.

use crate::rules::{Dice, GameState, Phase, PlayerId, RobberStep, SetupStep};

use super::player_label;
use super::turn;

/// Who the game waits for and what they do.
pub(super) fn note(state: &GameState, tumbling: bool) -> String {
    let active = player_label(state, state.active_player());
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
            format!("{left} must discard")
        }
        Phase::Robber(RobberStep::Move) => format!("Waiting for {active} to move the robber"),
        Phase::Robber(RobberStep::Steal { .. }) => format!("Waiting for {active} to steal"),
        Phase::TradeResponse { .. } => match state.trade_responders_left().as_slice() {
            [] => format!("Waiting for {active} to pick a partner"),
            left => format!("{} must answer", names(state, left)),
        },
        Phase::RoadBuilding { .. } => format!("Waiting for {active} to place free roads"),
        Phase::GameOver { .. } => String::new(),
    }
}

/// The most characters a list of names has room for in the prompt.
const NAMES_MAX_CHARS: usize = 26;

/// The names of `players`, or how many they are when the list is too long for the prompt.
fn names(state: &GameState, players: &[PlayerId]) -> String {
    let names: Vec<_> = players
        .iter()
        .map(|&player| player_label(state, player))
        .collect();
    let list = names.join(", ");
    if list.chars().count() <= NAMES_MAX_CHARS {
        list
    } else {
        format!("{} players", players.len())
    }
}

#[cfg(test)]
mod tests;
