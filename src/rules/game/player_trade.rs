//! Offers and responses for trades between two players.

use serde::{Deserialize, Serialize};

use super::{
    Action, ActionKind, Event, GameState, Phase, PlayerId, Rejection, Resource, ResourceCounts,
};

/// A proposal from the active player. The terms are from the proposer's perspective.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeOffer {
    pub proposer: PlayerId,
    pub recipient: PlayerId,
    /// Cards the proposer will give to the recipient.
    pub give: ResourceCounts,
    /// Cards the proposer wants from the recipient.
    pub want: ResourceCounts,
}

impl GameState {
    /// The offer currently waiting for its recipient, if any.
    pub fn pending_trade(&self) -> Option<TradeOffer> {
        match self.phase {
            Phase::TradeResponse { offer } => Some(offer),
            _ => None,
        }
    }

    pub(super) fn check_trade_offer(&self, offer: TradeOffer) -> Result<(), Rejection> {
        if offer.proposer == offer.recipient {
            return Err(Rejection::TradeWithSelf);
        }
        if offer.give == ResourceCounts::default() || offer.want == ResourceCounts::default() {
            return Err(Rejection::EmptyTradeSide);
        }
        if Resource::ALL
            .into_iter()
            .any(|resource| offer.give.get(resource) != 0 && offer.want.get(resource) != 0)
        {
            return Err(Rejection::SameResourceTrade);
        }
        for (player, cost) in [(offer.proposer, offer.give), (offer.recipient, offer.want)] {
            let Some(partner) = self.players.get(player.index()) else {
                return Err(Rejection::UnknownTradePartner { player });
            };
            if !partner.hand.covers(&cost) {
                return Err(Rejection::TradeCannotAfford { player, cost });
            }
        }
        Ok(())
    }

    pub(super) fn check_trade_response(
        &self,
        action: &Action,
        offer: TradeOffer,
    ) -> Result<(), Rejection> {
        match action.kind {
            ActionKind::AcceptTrade | ActionKind::DeclineTrade => {
                if action.player != offer.recipient {
                    return Err(Rejection::OnlyTradeRecipientMayRespond {
                        recipient: offer.recipient,
                    });
                }
                if action.kind == ActionKind::AcceptTrade {
                    self.check_trade_offer(offer)?;
                }
                Ok(())
            }
            _ => Err(Rejection::WrongPhase { phase: self.phase }),
        }
    }

    pub(super) fn offer_trade(&mut self, offer: TradeOffer) -> Vec<Event> {
        self.phase = Phase::TradeResponse { offer };
        vec![Event::TradeOffered { offer }]
    }

    pub(super) fn resolve_trade(&mut self, accept: bool) -> Vec<Event> {
        let offer = self.pending_trade().expect("checked trade response");
        self.phase = Phase::Main;
        if !accept {
            return vec![Event::TradeDeclined { offer }];
        }
        let proposer = &mut self.players[offer.proposer.index()].hand;
        proposer.remove_counts(&offer.give);
        proposer.add_counts(&offer.want);
        let recipient = &mut self.players[offer.recipient.index()].hand;
        recipient.remove_counts(&offer.want);
        recipient.add_counts(&offer.give);
        vec![Event::TradeAccepted { offer }]
    }
}
