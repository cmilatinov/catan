//! Trades between players: the active player offers to everyone, every other player
//! answers in any order, and the proposer picks one player who accepted, or cancels.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    Action, ActionKind, Event, GameState, Phase, PlayerId, Rejection, Resource, ResourceCounts,
};

/// A proposal from the active player to every other player. The terms are from the
/// proposer's perspective.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeOffer {
    pub proposer: PlayerId,
    /// Cards the proposer will give to the player they trade with.
    pub give: ResourceCounts,
    /// Cards the proposer wants from the player they trade with.
    pub want: ResourceCounts,
}

/// A player's answer to an open offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TradeAnswer {
    Accept,
    Decline,
}

/// The answers given so far to the open offer, by the player who gave each.
pub type TradeAnswers = BTreeMap<PlayerId, TradeAnswer>;

impl GameState {
    /// The offer currently open to the other players, if any.
    pub fn pending_trade(&self) -> Option<TradeOffer> {
        match self.phase {
            Phase::TradeResponse { offer } => Some(offer),
            _ => None,
        }
    }

    /// The answers given so far to the open offer; empty when no offer is open.
    pub fn trade_answers(&self) -> &TradeAnswers {
        &self.trade_answers
    }

    /// The players who have not answered the open offer yet, in turn order from the
    /// proposer; empty when no offer is open.
    pub fn trade_responders_left(&self) -> Vec<PlayerId> {
        let Some(offer) = self.pending_trade() else {
            return Vec::new();
        };
        self.seats_after(offer.proposer)
            .filter(|player| !self.trade_answers.contains_key(player))
            .collect()
    }

    /// The players who accepted the open offer, in turn order from the proposer.
    pub fn trade_acceptors(&self) -> Vec<PlayerId> {
        let Some(offer) = self.pending_trade() else {
            return Vec::new();
        };
        self.seats_after(offer.proposer)
            .filter(|player| self.trade_answers.get(player) == Some(&TradeAnswer::Accept))
            .collect()
    }

    /// Whether the active player may offer this trade to everyone now, or the rule it
    /// breaks: the check [`GameState::apply`] makes on the offer.
    pub fn check_offer(&self, give: ResourceCounts, want: ResourceCounts) -> Result<(), Rejection> {
        self.check(&Action::offer_trade(self.active, give, want))
    }

    /// Whether `player` may accept the open offer now, or the rule it breaks.
    pub fn check_accept(&self, player: PlayerId) -> Result<(), Rejection> {
        self.check(&Action::accept_trade(player))
    }

    /// Whether the proposer may trade with `partner` now, or the rule it breaks.
    pub fn check_confirm(&self, partner: PlayerId) -> Result<(), Rejection> {
        let proposer = self
            .pending_trade()
            .map_or(self.active, |offer| offer.proposer);
        self.check(&Action::confirm_trade(proposer, partner))
    }

    /// The terms of an offer: both sides hold cards, of different resources, and the
    /// proposer holds what they give.
    pub(super) fn check_trade_offer(&self, offer: TradeOffer) -> Result<(), Rejection> {
        if offer.give == ResourceCounts::default() || offer.want == ResourceCounts::default() {
            return Err(Rejection::EmptyTradeSide);
        }
        if Resource::ALL
            .into_iter()
            .any(|resource| offer.give.get(resource) != 0 && offer.want.get(resource) != 0)
        {
            return Err(Rejection::SameResourceTrade);
        }
        self.check_trade_hand(offer.proposer, offer.give)
    }

    /// Every action while an offer is open: an answer from another player, or the
    /// proposer's pick or cancel.
    pub(super) fn check_trade_response(
        &self,
        action: &Action,
        offer: TradeOffer,
    ) -> Result<(), Rejection> {
        match action.kind {
            ActionKind::AcceptTrade => {
                self.check_trade_answerer(action.player, offer)?;
                self.check_trade_hand(action.player, offer.want)
            }
            ActionKind::DeclineTrade => self.check_trade_answerer(action.player, offer),
            ActionKind::ConfirmTrade { partner } => {
                self.check_trade_proposer(action.player, offer)?;
                self.check_trade_partner(partner, offer)
            }
            ActionKind::CancelTrade => self.check_trade_proposer(action.player, offer),
            _ => Err(Rejection::WrongPhase { phase: self.phase }),
        }
    }

    fn check_trade_answerer(&self, player: PlayerId, offer: TradeOffer) -> Result<(), Rejection> {
        if player == offer.proposer {
            return Err(Rejection::ProposerCannotAnswer);
        }
        if self.trade_answers.contains_key(&player) {
            return Err(Rejection::TradeAlreadyAnswered);
        }
        Ok(())
    }

    fn check_trade_proposer(&self, player: PlayerId, offer: TradeOffer) -> Result<(), Rejection> {
        if player != offer.proposer {
            return Err(Rejection::OnlyProposerMayChoose {
                proposer: offer.proposer,
            });
        }
        Ok(())
    }

    /// The partner accepted, and both hands still hold their side of the trade.
    fn check_trade_partner(&self, partner: PlayerId, offer: TradeOffer) -> Result<(), Rejection> {
        if partner == offer.proposer {
            return Err(Rejection::TradeWithSelf);
        }
        if partner.index() >= self.players.len() {
            return Err(Rejection::UnknownTradePartner { player: partner });
        }
        if self.trade_answers.get(&partner) != Some(&TradeAnswer::Accept) {
            return Err(Rejection::PartnerHasNotAccepted { partner });
        }
        self.check_trade_hand(offer.proposer, offer.give)?;
        self.check_trade_hand(partner, offer.want)
    }

    fn check_trade_hand(&self, player: PlayerId, cost: ResourceCounts) -> Result<(), Rejection> {
        if !self.player(player).hand.covers(&cost) {
            return Err(Rejection::TradeCannotAfford { player, cost });
        }
        Ok(())
    }

    pub(super) fn offer_trade(&mut self, offer: TradeOffer) -> Vec<Event> {
        self.phase = Phase::TradeResponse { offer };
        self.trade_answers.clear();
        vec![Event::TradeOffered { offer }]
    }

    pub(super) fn answer_trade(&mut self, player: PlayerId, answer: TradeAnswer) -> Vec<Event> {
        self.trade_answers.insert(player, answer);
        vec![Event::TradeAnswered { player, answer }]
    }

    /// Swaps the checked offer's cards between the proposer and `partner`.
    pub(super) fn confirm_trade(&mut self, partner: PlayerId) -> Vec<Event> {
        let offer = self.close_trade();
        let proposer = &mut self.players[offer.proposer.index()].hand;
        proposer.remove_counts(&offer.give);
        proposer.add_counts(&offer.want);
        let partner_hand = &mut self.players[partner.index()].hand;
        partner_hand.remove_counts(&offer.want);
        partner_hand.add_counts(&offer.give);
        vec![Event::TradeAccepted { offer, partner }]
    }

    pub(super) fn cancel_trade(&mut self) -> Vec<Event> {
        let offer = self.close_trade();
        vec![Event::TradeCancelled { offer }]
    }

    /// Ends the open offer and returns it, back to the main phase.
    fn close_trade(&mut self) -> TradeOffer {
        let offer = self.pending_trade().expect("checked trade action");
        self.phase = Phase::Main;
        self.trade_answers.clear();
        offer
    }

    /// The other players in turn order after `player`.
    pub(super) fn seats_after(&self, player: PlayerId) -> impl Iterator<Item = PlayerId> {
        let count = self.players.len();
        (1..count).map(move |offset| PlayerId::from_index((player.index() + offset) % count))
    }
}
