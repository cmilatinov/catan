//! Shortcuts for tests outside the rules module, to reach states that would take many
//! seeded turns to play out.

use super::{DevelopmentCard, GameState, HeldDevelopmentCard, PlayerId, ResourceCounts};

impl GameState {
    /// Gives `player` a `card` as if they had bought it on turn `bought_on_turn`.
    pub(crate) fn deal_development_card(
        &mut self,
        player: PlayerId,
        card: DevelopmentCard,
        bought_on_turn: u64,
    ) {
        self.players[player.index()]
            .development_cards
            .push(HeldDevelopmentCard {
                card,
                bought_on_turn,
            });
    }

    /// Moves `cards` from the bank to `player`'s hand.
    pub(crate) fn deal_resources(&mut self, player: PlayerId, cards: &ResourceCounts) {
        self.bank.remove_counts(cards);
        self.players[player.index()].hand.add_counts(cards);
    }
}
