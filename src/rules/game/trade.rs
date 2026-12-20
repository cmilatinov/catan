//! Trading with the bank: four of one resource for one of another, three with a building on
//! a 3:1 port, two of a resource whose 2:1 port the player holds.

use serde::{Deserialize, Serialize};

use super::super::board::{PortKind, Resource};
use super::super::hex::EdgeId;
use super::{Event, GameState, Phase, PlayerId, Rejection, ResourceCounts};

/// The cards the bank takes for one when the player holds no port.
pub const BANK_RATIO: u32 = 4;

/// The cards a player gives the bank for one card, per resource given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeRatios {
    pub brick: u32,
    pub wood: u32,
    pub sheep: u32,
    pub wheat: u32,
    pub stone: u32,
}

impl TradeRatios {
    pub fn get(&self, resource: Resource) -> u32 {
        match resource {
            Resource::Brick => self.brick,
            Resource::Wood => self.wood,
            Resource::Sheep => self.sheep,
            Resource::Wheat => self.wheat,
            Resource::Stone => self.stone,
        }
    }
}

impl GameState {
    /// The best ratio `player` trades each resource at with the bank.
    pub fn trade_ratios(&self, player: PlayerId) -> TradeRatios {
        TradeRatios {
            brick: self.trade_ratio(player, Resource::Brick),
            wood: self.trade_ratio(player, Resource::Wood),
            sheep: self.trade_ratio(player, Resource::Sheep),
            wheat: self.trade_ratio(player, Resource::Wheat),
            stone: self.trade_ratio(player, Resource::Stone),
        }
    }

    /// The fewest cards of `resource` the bank takes from `player` for one: the best of 4
    /// and every port the player has a building on that trades `resource`.
    fn trade_ratio(&self, player: PlayerId, resource: Resource) -> u32 {
        self.board
            .ports
            .iter()
            .filter(|port| port_trades(port.kind, resource))
            .filter(|port| self.has_building_on(player, port.edge))
            .map(|port| port.kind.ratio())
            .fold(BANK_RATIO, u32::min)
    }

    /// Whether `player` has a settlement or city on either corner of `edge`.
    fn has_building_on(&self, player: PlayerId, edge: EdgeId) -> bool {
        self.grid
            .edge_corners(edge)
            .into_iter()
            .any(|corner| self.building(corner).is_some_and(|b| b.owner == player))
    }

    pub(super) fn check_bank_trade(
        &self,
        player: PlayerId,
        give: Resource,
        count: u32,
        receive: Resource,
    ) -> Result<(), Rejection> {
        self.check_phase(Phase::Main)?;
        if give == receive {
            return Err(Rejection::SameResourceTrade);
        }
        let ratio = self.trade_ratio(player, give);
        if count != ratio {
            return Err(Rejection::WrongTradeRatio { ratio });
        }
        self.check_cost(player, &single(give, count))?;
        if self.bank.get(receive) == 0 {
            return Err(Rejection::BankOut { resource: receive });
        }
        Ok(())
    }

    /// Moves `count` of `give` from the player to the bank and one `receive` back.
    pub(super) fn bank_trade(
        &mut self,
        player: PlayerId,
        give: Resource,
        count: u32,
        receive: Resource,
    ) -> Vec<Event> {
        self.pay(player, &single(give, count));
        self.bank.remove(receive, 1);
        self.players[player.index()].hand.add(receive, 1);
        vec![Event::BankTraded {
            player,
            gave: give,
            count,
            received: receive,
        }]
    }
}

/// Whether a port of `kind` takes `resource`.
fn port_trades(kind: PortKind, resource: Resource) -> bool {
    match kind {
        PortKind::Generic => true,
        PortKind::Special(taken) => taken == resource,
    }
}

/// `count` cards of `resource` and nothing else.
fn single(resource: Resource, count: u32) -> ResourceCounts {
    let mut counts = ResourceCounts::default();
    counts.add(resource, count);
    counts
}
