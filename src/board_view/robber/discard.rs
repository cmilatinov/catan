//! The discard on a 7, made like a digital card game: the discarding player's cards fan
//! along the bottom of the screen, a click raises a card as picked and a second click puts
//! it back, and the action button in the bottom right discards them once they are as many
//! as the rules ask for.

use crate::rules::{Action, GameState, PlayerId};

use super::super::hand::Selection;
use super::super::hand_motion::PickedHand;
use super::super::screens::OwedDiscard;
use super::RobberClick;

/// One player's discard and the cards they picked for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct DiscardHand {
    pub(super) player: PlayerId,
    selection: Selection,
}

impl DiscardHand {
    /// A discard by `player` with nothing picked yet.
    pub(super) fn new(state: &GameState, player: PlayerId) -> Self {
        Self {
            player,
            selection: Selection::of(state.cards_to_discard(player)),
        }
    }

    /// The hand with its picked cards, for the screen.
    pub(super) fn shown(&self) -> PickedHand {
        PickedHand {
            player: self.player,
            selection: self.selection.clone(),
        }
    }

    /// The discard of the picked cards, once they are as many as the rules ask for.
    fn action(&self) -> Option<Action> {
        let action = Action::discard(self.player, self.selection.resources());
        self.selection.is_complete().then_some(action)
    }

    /// What the screen asks of the player: the cards they owe and picked, and the button
    /// that discards them once the pick is complete and the rules accept it.
    pub(super) fn owed(&self, state: &GameState) -> OwedDiscard {
        let legal = |action| state.check(&action).is_ok();
        let ready = self.action().is_some_and(legal);
        OwedDiscard {
            owed: state.cards_to_discard(self.player),
            picked: self.selection.count(),
            confirm: ready.then(|| RobberClick::Confirm.id()),
        }
    }

    /// Carries out `click`: a card picks it or puts it back, and a confirm returns the discard
    /// once the pick is complete.
    pub(super) fn clicked(&mut self, click: RobberClick) -> Option<Action> {
        match click {
            RobberClick::Card(card) => self.selection.toggle(card),
            RobberClick::Confirm => return self.action(),
            _ => {}
        }
        None
    }
}
