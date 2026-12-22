//! A move on its way to the board: every action goes from the local player to the game,
//! and comes back to be shown in the game's order.

use crate::online::Recording;
use crate::rules::{Action, Rejection};

/// An action with the dice tumble that decided it, for a roll.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Move {
    pub(super) action: Action,
    pub(super) recording: Option<Recording>,
}

impl From<Action> for Move {
    fn from(action: Action) -> Self {
        Self {
            action,
            recording: None,
        }
    }
}

/// Reports a refused action, whether this machine's rules or an online host's refused it.
pub(super) fn report_refusal(action: &Action, rejection: Rejection) {
    eprintln!("Catan refused {action:?}: {rejection:?}");
}
