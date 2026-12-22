//! The rules of a turn after setup: rolling, production, building, ending the turn and
//! victory.

use super::super::board::Resource;
use super::super::hex::{CornerId, EdgeId, TileId};
use super::{
    BuildingKind, Dice, Event, GameState, Phase, PlayerId, Rejection, ResourceCounts, CITY_COST,
    POINTS_TO_WIN, ROAD_COST, SETTLEMENT_COST,
};

/// The roll that sends the game to the robber instead of producing.
const ROBBER_ROLL: u32 = 7;

/// What one producing tile owes one building's owner.
struct Grant {
    player: PlayerId,
    resource: Resource,
    count: u32,
    tile: TileId,
}

impl GameState {
    /// A roll is allowed at the start of a turn, with each die showing a face.
    pub(super) fn check_roll(&self, dice: Dice) -> Result<(), Rejection> {
        self.check_phase(Phase::Roll)?;
        if !dice.is_valid() {
            return Err(Rejection::InvalidDice { dice });
        }
        Ok(())
    }

    /// Takes the thrown `dice`. A 7 hands over to the robber; any other total produces,
    /// then the player builds. The throw seed is drawn so the next throw starts from new
    /// conditions.
    pub(super) fn roll(&mut self, player: PlayerId, dice: Dice) -> Vec<Event> {
        self.rng.throw_seed();
        self.last_roll = Some(dice);
        self.roll_counts.add(dice);
        let mut events = vec![Event::DiceRolled { player, dice }];
        if dice.total() == ROBBER_ROLL {
            self.start_robber();
        } else {
            events.extend(self.produce(dice.total()));
            self.phase = Phase::Main;
        }
        events
    }

    /// Pays every building next to a tile showing `number`, unless the robber is on the
    /// tile. When the bank cannot pay everyone owed a resource, a lone owed player takes
    /// what the bank has left of it; with two or more players owed, nobody gets it.
    fn produce(&mut self, number: u32) -> Vec<Event> {
        let grants = self.grants_for(number);
        let mut events = Vec::new();
        for resource in Resource::ALL {
            let owed: Vec<&Grant> = grants
                .iter()
                .filter(|grant| grant.resource == resource)
                .collect();
            events.extend(self.pay_resource(resource, &owed));
        }
        events
    }

    /// Pays the grants of one resource, under the bank-shortage rule.
    fn pay_resource(&mut self, resource: Resource, owed: &[&Grant]) -> Vec<Event> {
        let total: u32 = owed.iter().map(|grant| grant.count).sum();
        let mut events = Vec::new();
        if total > self.bank.get(resource) {
            events.push(Event::BankShortage {
                resource,
                owed: total,
            });
            if !owed.iter().all(|grant| grant.player == owed[0].player) {
                return events;
            }
        }
        for grant in owed {
            let count = grant.count.min(self.bank.get(resource));
            if count > 0 {
                events.push(self.pay_grant(grant, count));
            }
        }
        events
    }

    /// What each building next to a producing tile showing `number` is owed.
    fn grants_for(&self, number: u32) -> Vec<Grant> {
        let mut grants = Vec::new();
        for tile in self.grid.tiles() {
            let data = self.board.tile(tile);
            if data.token != Some(number) || tile == self.board.robber {
                continue;
            }
            let Some(resource) = data.terrain.resource() else {
                continue;
            };
            for corner in self.grid.tile_corners(tile) {
                if let Some(building) = self.building(corner) {
                    grants.push(Grant {
                        player: building.owner,
                        resource,
                        count: building.kind.production(),
                        tile,
                    });
                }
            }
        }
        grants
    }

    /// Moves `count` cards of the grant's resource from the bank to its player.
    fn pay_grant(&mut self, grant: &Grant, count: u32) -> Event {
        self.bank.remove(grant.resource, count);
        self.players[grant.player.index()]
            .hand
            .add(grant.resource, count);
        Event::ResourceGranted {
            player: grant.player,
            resource: grant.resource,
            count,
            tile: grant.tile,
        }
    }

    pub(super) fn check_build_road(&self, player: PlayerId, edge: EdgeId) -> Result<(), Rejection> {
        self.check_phase(Phase::Main)?;
        self.check_road_site(player, edge)?;
        self.check_cost(player, &ROAD_COST)
    }

    /// A road after setup goes on a free edge connected to the player's network, from
    /// the player's remaining pieces.
    pub(super) fn check_road_site(&self, player: PlayerId, edge: EdgeId) -> Result<(), Rejection> {
        self.check_free_edge(edge)?;
        if !self.road_connects(player, edge) {
            return Err(Rejection::RoadNotConnected);
        }
        self.check_road_left(player)
    }

    pub(super) fn check_build_settlement(
        &self,
        player: PlayerId,
        corner: CornerId,
    ) -> Result<(), Rejection> {
        self.check_phase(Phase::Main)?;
        self.check_settlement_site(corner)?;
        if !self.has_road_at(player, corner) {
            return Err(Rejection::SettlementNotConnected);
        }
        self.check_settlement_left(player)?;
        self.check_cost(player, &SETTLEMENT_COST)
    }

    pub(super) fn check_build_city(
        &self,
        player: PlayerId,
        corner: CornerId,
    ) -> Result<(), Rejection> {
        self.check_phase(Phase::Main)?;
        if corner.index() >= self.grid.corner_count() {
            return Err(Rejection::UnknownCorner);
        }
        let own_settlement = self.building(corner).is_some_and(|building| {
            building.owner == player && building.kind == BuildingKind::Settlement
        });
        if !own_settlement {
            return Err(Rejection::NotYourSettlement);
        }
        if self.player(player).pieces.cities == 0 {
            return Err(Rejection::NoCitiesLeft);
        }
        self.check_cost(player, &CITY_COST)
    }

    pub(super) fn check_cost(
        &self,
        player: PlayerId,
        cost: &ResourceCounts,
    ) -> Result<(), Rejection> {
        if !self.player(player).hand.covers(cost) {
            return Err(Rejection::CannotAfford { cost: *cost });
        }
        Ok(())
    }

    /// A road connects when either end holds the player's building, or is free of other
    /// players' buildings and touches another of the player's roads.
    fn road_connects(&self, player: PlayerId, edge: EdgeId) -> bool {
        self.grid
            .edge_corners(edge)
            .into_iter()
            .any(|corner| match self.building(corner) {
                Some(building) => building.owner == player,
                None => self.has_road_at(player, corner),
            })
    }

    /// Whether one of `player`'s roads ends on `corner`.
    fn has_road_at(&self, player: PlayerId, corner: CornerId) -> bool {
        self.grid
            .corner_edges(corner)
            .iter()
            .any(|&edge| self.road(edge) == Some(player))
    }

    pub(super) fn build_road(&mut self, player: PlayerId, edge: EdgeId) -> Vec<Event> {
        self.pay(player, &ROAD_COST);
        self.place_road(player, edge)
    }

    pub(super) fn build_settlement(&mut self, player: PlayerId, corner: CornerId) -> Vec<Event> {
        self.pay(player, &SETTLEMENT_COST);
        self.place_settlement(player, corner)
    }

    /// Upgrades a checked settlement to a city; the settlement piece goes back to the
    /// player.
    pub(super) fn build_city(&mut self, player: PlayerId, corner: CornerId) -> Vec<Event> {
        self.pay(player, &CITY_COST);
        if let Some(building) = self.buildings.get_mut(&corner) {
            building.kind = BuildingKind::City;
        }
        let pieces = &mut self.players[player.index()].pieces;
        pieces.cities -= 1;
        pieces.settlements += 1;
        vec![Event::CityPlaced { player, corner }]
    }

    /// Moves `cost` from the player's hand to the bank.
    pub(super) fn pay(&mut self, player: PlayerId, cost: &ResourceCounts) {
        self.players[player.index()].hand.remove_counts(cost);
        self.bank.add_counts(cost);
    }

    /// Passes the turn to the next seat, who rolls.
    pub(super) fn end_turn(&mut self) -> Vec<Event> {
        let next = (self.active.index() + 1) % self.players.len();
        self.active = PlayerId::from_index(next);
        self.turn_number += 1;
        self.played_development_card = false;
        self.phase = Phase::Roll;
        vec![Event::TurnStarted {
            player: self.active,
            phase: self.phase,
        }]
    }

    /// Ends the game when `player`, whose turn the action was taken on, holds 10 or more points.
    pub(super) fn end_game_if_won(&mut self, player: PlayerId) -> Option<Event> {
        let points = self.total_victory_points(player);
        if points < POINTS_TO_WIN {
            return None;
        }
        self.phase = Phase::GameOver { winner: player };
        Some(Event::GameWon { player, points })
    }
}
