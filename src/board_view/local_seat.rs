//! Who plays at this machine's screen.

use crate::rules::{GameState, Phase, PlayerId, RobberStep};

/// Whose hand and choices this screen shows, and for whom it takes input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum LocalSeat {
    /// Everyone shares the screen: it shows the active player, and the dialogs hand it to
    /// whoever must choose next.
    #[default]
    HotSeat,
    /// One player's own screen in an online game. It always shows their hand and is never
    /// handed over.
    Fixed(PlayerId),
}

impl LocalSeat {
    /// The player whose hand the screen shows outside a dialog.
    pub(super) fn player(self, state: &GameState) -> PlayerId {
        match self {
            Self::HotSeat => state.active_player(),
            Self::Fixed(player) => player,
        }
    }

    /// The player whose own screen this is. A shared screen is nobody's own.
    pub(super) fn owner(self) -> Option<PlayerId> {
        match self {
            Self::HotSeat => None,
            Self::Fixed(player) => Some(player),
        }
    }

    /// Whether the screen takes the active player's choices.
    pub(super) fn acts(self, state: &GameState) -> bool {
        self.player(state) == state.active_player()
    }

    /// Whether the player at the screen can only watch until someone on another machine
    /// has chosen, unless a dialog asks them for something.
    pub(super) fn waits(self, state: &GameState) -> bool {
        let everyone_chooses = matches!(
            state.phase(),
            Phase::TradeResponse { .. } | Phase::Robber(RobberStep::Discard)
        );
        self != Self::HotSeat && (everyone_chooses || !self.acts(state))
    }
}
