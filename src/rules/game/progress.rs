//! The progress cards: road building places free roads, year of plenty takes cards from
//! the bank and monopoly takes one resource from every other player. Each is played
//! before or after rolling under the timing rules in `development`.

use super::super::board::Resource;
use super::super::hex::EdgeId;
use super::{DevelopmentCard, Event, GameState, Phase, PlayerId, Rejection, ResourceCounts};

/// The free roads road building places, when the player has the pieces and room.
pub const ROAD_BUILDING_ROADS: u32 = 2;
/// The cards year of plenty takes, when the bank holds that many.
pub const YEAR_OF_PLENTY_CARDS: u32 = 2;

impl GameState {
    /// The cards year of plenty takes now: two, or fewer when the bank holds fewer.
    pub fn year_of_plenty_count(&self) -> u32 {
        YEAR_OF_PLENTY_CARDS.min(self.bank.total())
    }

    pub(super) fn check_year_of_plenty(
        &self,
        player: PlayerId,
        cards: &ResourceCounts,
    ) -> Result<(), Rejection> {
        self.check_play_card(player, DevelopmentCard::YearOfPlenty)?;
        let required = self.year_of_plenty_count();
        if cards.total() != required {
            return Err(Rejection::WrongYearOfPlentyCount { required });
        }
        match Resource::ALL
            .into_iter()
            .find(|&resource| cards.get(resource) > self.bank.get(resource))
        {
            Some(resource) => Err(Rejection::BankOut { resource }),
            None => Ok(()),
        }
    }

    /// A free road follows the rules of a built road, without the cost.
    pub(super) fn check_free_road(&self, player: PlayerId, edge: EdgeId) -> Result<(), Rejection> {
        let Phase::RoadBuilding { .. } = self.phase else {
            return Err(Rejection::WrongPhase { phase: self.phase });
        };
        self.check_road_site(player, edge)
    }

    /// Spends the card and starts placing up to two free roads, fewer when the player has
    /// fewer pieces.
    pub(super) fn play_road_building(&mut self, player: PlayerId) -> Vec<Event> {
        self.spend_development_card(player, DevelopmentCard::RoadBuilding);
        let roads_left = ROAD_BUILDING_ROADS.min(self.player(player).pieces.roads);
        self.interrupt(Phase::RoadBuilding { roads_left });
        self.finish_road_building_if_done(player);
        vec![Event::RoadBuildingPlayed { player }]
    }

    pub(super) fn place_free_road(&mut self, player: PlayerId, edge: EdgeId) -> Vec<Event> {
        let Phase::RoadBuilding { roads_left } = self.phase else {
            unreachable!("free roads are only placed during road building");
        };
        let events = self.place_road(player, edge);
        self.phase = Phase::RoadBuilding {
            roads_left: roads_left - 1,
        };
        self.finish_road_building_if_done(player);
        events
    }

    /// Returns to the interrupted phase once no free road is left or none can be placed.
    fn finish_road_building_if_done(&mut self, player: PlayerId) {
        let Phase::RoadBuilding { roads_left } = self.phase else {
            return;
        };
        let placeable = self
            .grid
            .edges()
            .any(|edge| self.check_road_site(player, edge).is_ok());
        if roads_left == 0 || !placeable {
            self.resume();
        }
    }

    pub(super) fn play_year_of_plenty(
        &mut self,
        player: PlayerId,
        cards: &ResourceCounts,
    ) -> Vec<Event> {
        self.spend_development_card(player, DevelopmentCard::YearOfPlenty);
        self.bank.remove_counts(cards);
        self.players[player.index()].hand.add_counts(cards);
        vec![Event::YearOfPlentyPlayed {
            player,
            cards: *cards,
        }]
    }

    /// Moves every `resource` card other players hold to `player`.
    pub(super) fn play_monopoly(&mut self, player: PlayerId, resource: Resource) -> Vec<Event> {
        self.spend_development_card(player, DevelopmentCard::Monopoly);
        let mut events = vec![Event::MonopolyPlayed { player, resource }];
        for seat in 0..self.players.len() {
            let victim = PlayerId::from_index(seat);
            let count = self.player(victim).hand.get(resource);
            if victim == player || count == 0 {
                continue;
            }
            self.players[seat].hand.remove(resource, count);
            self.players[player.index()].hand.add(resource, count);
            events.push(Event::MonopolyCardsTaken {
                player,
                victim,
                resource,
                count,
            });
        }
        events
    }

    /// The first `count` cards of the bank in [`Resource::ALL`] order, or all it holds.
    pub(super) fn first_bank_cards(&self, count: u32) -> ResourceCounts {
        let mut cards = ResourceCounts::default();
        let mut left = count;
        for resource in Resource::ALL {
            let take = left.min(self.bank.get(resource));
            cards.add(resource, take);
            left -= take;
        }
        cards
    }
}
