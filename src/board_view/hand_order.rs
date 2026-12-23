//! The order each player keeps their hand in. A player drags a card to a new place, and the
//! order follows the hand as it changes: a kept card stays where it is among the others, a
//! gained one joins beside the last card of its kind, or at the right end of its group when it
//! is the first of its kind, and a spent one leaves. Development cards stay in front of the
//! resources.
//!
//! This is only how a hand looks on this screen. The rules never see it and it is never sent
//! to another machine. It is pure, so it is tested without rendering.

use std::collections::BTreeMap;

use crate::rules::{GameState, PlayerId};

use super::hand::{self, CardId};

/// The order of every player's hand, as each keeps their own on a shared screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HandOrders {
    orders: BTreeMap<PlayerId, HandOrder>,
}

impl HandOrders {
    /// `player`'s hand as `state` has it, in the player's order.
    pub(super) fn cards(&self, state: &GameState, player: PlayerId) -> Vec<CardId> {
        let mut order = self.orders.get(&player).cloned().unwrap_or_default();
        order.follow(&hand::cards_of(state, player), &Handled::default());
        order.cards
    }

    /// Brings `player`'s order up to date with `state` and returns the cards that stayed.
    pub(super) fn follow(
        &mut self,
        state: &GameState,
        player: PlayerId,
        handled: &Handled,
    ) -> KeptCards {
        let order = self.orders.entry(player).or_default();
        order.follow(&hand::cards_of(state, player), handled)
    }

    /// Moves `card` of `player`'s hand to `place`; see [`HandOrder::arrange`].
    pub(super) fn arrange(&mut self, player: PlayerId, card: CardId, place: usize) {
        self.orders.entry(player).or_default().arrange(card, place);
    }

    /// Puts the cards of `player`'s hand of one kind together, the kinds in a fixed order.
    pub(super) fn sort(&mut self, player: PlayerId) {
        self.orders.entry(player).or_default().sort();
    }
}

/// What the player does with the cards of their hand as it changes, which decides the copies
/// that leave: the rules only count them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Handled {
    /// The cards picked for a dialog or let go over the table, which leave first.
    pub(super) offered: Vec<CardId>,
    /// The card under the player's pointer, which leaves last.
    pub(super) held: Option<CardId>,
}

/// A card that stayed in the hand, with its id before and after the change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeptCard {
    was: CardId,
    now: CardId,
}

/// The cards that stayed in a hand through a change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct KeptCards {
    cards: Vec<KeptCard>,
}

impl KeptCards {
    /// The id now of the card that was `card`, or `None` if it left.
    pub(super) fn now(&self, card: CardId) -> Option<CardId> {
        let kept = self.cards.iter().find(|kept| kept.was == card);
        kept.map(|kept| kept.now)
    }
}

/// One hand's cards from left to right.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HandOrder {
    cards: Vec<CardId>,
}

impl HandOrder {
    /// Follows the hand to `hand`, the cards the player holds now, and returns the ones that
    /// stayed. Copies are numbered by age, so the copies left close the gaps in the numbers
    /// and the gained ones take the numbers after them.
    pub(super) fn follow(&mut self, hand: &[CardId], handled: &Handled) -> KeptCards {
        while let Some(index) = self.surplus(hand, handled) {
            self.cards.remove(index);
        }
        let kept: Vec<KeptCard> = self
            .cards
            .iter()
            .map(|&was| KeptCard {
                was,
                now: self.renumbered(was),
            })
            .collect();
        self.cards = kept.iter().map(|kept| kept.now).collect();
        for &card in hand {
            if !self.cards.contains(&card) {
                self.join(card);
            }
        }
        KeptCards { cards: kept }
    }

    /// The card to drop first, if there are more of its face than `hand` holds. Copies the
    /// player did not touch leave oldest first, as the rules spend development cards.
    fn surplus(&self, hand: &[CardId], handled: &Handled) -> Option<usize> {
        let count = |cards: &[CardId], card: CardId| {
            let same = cards.iter().filter(|other| other.face == card.face);
            same.count()
        };
        self.cards
            .iter()
            .enumerate()
            .filter(|(_, &card)| count(&self.cards, card) > count(hand, card))
            .min_by_key(|(_, card)| {
                let held = handled.held == Some(**card);
                (held, !handled.offered.contains(card), card.copy)
            })
            .map(|(index, _)| index)
    }

    /// `card` numbered by how many older copies of its face the hand holds.
    fn renumbered(&self, card: CardId) -> CardId {
        let older = self
            .cards
            .iter()
            .filter(|other| other.face == card.face && other.copy < card.copy);
        CardId {
            copy: older.count() as u32,
            ..card
        }
    }

    /// Adds the gained `card` beside the last card of its kind, or at the end of its group.
    fn join(&mut self, card: CardId) {
        let last = |same: &dyn Fn(&CardId) -> bool| self.cards.iter().rposition(same);
        let beside = last(&|other| other.face.is_kind_of(card.face));
        let place = match beside.or_else(|| last(&|other| other.groups_with(card))) {
            Some(neighbor) => neighbor + 1,
            None if card.is_resource() => self.cards.len(),
            None => 0,
        };
        self.cards.insert(place, card);
    }

    /// Moves `card` so it is at `place` in the hand, counted from the left, or as near as its
    /// group reaches.
    pub(super) fn arrange(&mut self, card: CardId, place: usize) {
        let Some(from) = self.cards.iter().position(|&other| other == card) else {
            return;
        };
        let group = |other: &CardId| other.groups_with(card);
        let first = self.cards.iter().position(group).unwrap_or(from);
        let last = self.cards.iter().rposition(group).unwrap_or(from);
        self.cards.remove(from);
        self.cards.insert(place.clamp(first, last), card);
    }

    fn sort(&mut self) {
        self.cards.sort_by_key(|card| card.face.rank());
    }
}

#[cfg(test)]
mod tests;
