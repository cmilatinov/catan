//! The seeded development deck, knight timing and the Largest Army award.

use serde::{Deserialize, Serialize};

use super::{Event, GameState, Phase, PlayerId, Rejection, ResourceCounts, Rng};

/// Development cards cost one sheep, one wheat and one stone.
pub const DEVELOPMENT_COST: ResourceCounts = ResourceCounts {
    brick: 0,
    wood: 0,
    sheep: 1,
    wheat: 1,
    stone: 1,
};
pub const LARGEST_ARMY_MIN_KNIGHTS: u32 = 3;
pub const LARGEST_ARMY_POINTS: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DevelopmentCard {
    Knight,
    VictoryPoint,
    RoadBuilding,
    YearOfPlenty,
    Monopoly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldDevelopmentCard {
    pub card: DevelopmentCard,
    pub bought_on_turn: u64,
}

const COMPOSITION: [(DevelopmentCard, usize); 5] = [
    (DevelopmentCard::Knight, 14),
    (DevelopmentCard::VictoryPoint, 5),
    (DevelopmentCard::RoadBuilding, 2),
    (DevelopmentCard::YearOfPlenty, 2),
    (DevelopmentCard::Monopoly, 2),
];

pub(super) fn shuffled_deck(rng: &mut Rng) -> Vec<DevelopmentCard> {
    let mut deck: Vec<_> = COMPOSITION
        .into_iter()
        .flat_map(|(card, count)| std::iter::repeat_n(card, count))
        .collect();
    rng.shuffle(&mut deck);
    deck
}

impl GameState {
    /// Number of cards still available. The order is private.
    pub fn development_cards_remaining(&self) -> usize {
        self.development_deck.as_ref().map_or_else(
            || COMPOSITION.iter().map(|&(_, count)| count).sum(),
            Vec::len,
        )
    }

    /// The player's private development hand.
    pub fn development_cards(&self, player: PlayerId) -> &[HeldDevelopmentCard] {
        &self.player(player).development_cards
    }

    pub fn turn_number(&self) -> u64 {
        self.turn_number
    }

    pub fn knights_played(&self, player: PlayerId) -> u32 {
        self.player(player).knights_played
    }

    pub fn largest_army_holder(&self) -> Option<PlayerId> {
        self.largest_army_holder
    }

    /// Points used by the win check, including hidden victory point cards.
    pub fn total_victory_points(&self, player: PlayerId) -> u32 {
        let hidden = self
            .development_cards(player)
            .iter()
            .filter(|card| card.card == DevelopmentCard::VictoryPoint)
            .count() as u32;
        self.victory_points(player) + hidden
    }

    pub(super) fn largest_army_points(&self, player: PlayerId) -> u32 {
        if self.largest_army_holder == Some(player) {
            LARGEST_ARMY_POINTS
        } else {
            0
        }
    }

    pub(super) fn check_buy_development(&self, player: PlayerId) -> Result<(), Rejection> {
        self.check_phase(Phase::Main)?;
        if self.development_cards_remaining() == 0 {
            return Err(Rejection::DevelopmentDeckEmpty);
        }
        self.check_cost(player, &DEVELOPMENT_COST)
    }

    pub(super) fn buy_development(&mut self, player: PlayerId) -> Vec<Event> {
        // Older saved games did not serialize a deck. Create it on their first purchase.
        let deck = self
            .development_deck
            .get_or_insert_with(|| shuffled_deck(&mut self.rng));
        let card = deck.pop().expect("checked development deck");
        self.pay(player, &DEVELOPMENT_COST);
        self.players[player.index()]
            .development_cards
            .push(HeldDevelopmentCard {
                card,
                bought_on_turn: self.turn_number,
            });
        vec![Event::DevelopmentCardBought { player }]
    }

    pub(super) fn check_play_knight(&self, player: PlayerId) -> Result<(), Rejection> {
        if !matches!(self.phase, Phase::Roll | Phase::Main) {
            return Err(Rejection::WrongPhase { phase: self.phase });
        }
        self.check_play_development(player, DevelopmentCard::Knight)
    }

    fn check_play_development(
        &self,
        player: PlayerId,
        card: DevelopmentCard,
    ) -> Result<(), Rejection> {
        if self.played_development_card {
            return Err(Rejection::DevelopmentCardAlreadyPlayed);
        }
        if self.playable_card_index(player, card).is_some() {
            return Ok(());
        }
        if self
            .development_cards(player)
            .iter()
            .any(|held| held.card == card)
        {
            return Err(Rejection::DevelopmentCardBoughtThisTurn { card });
        }
        Err(Rejection::DevelopmentCardNotInHand { card })
    }

    fn playable_card_index(&self, player: PlayerId, card: DevelopmentCard) -> Option<usize> {
        self.development_cards(player)
            .iter()
            .position(|held| held.card == card && held.bought_on_turn < self.turn_number)
    }

    fn spend_development_card(&mut self, player: PlayerId, card: DevelopmentCard) {
        let index = self
            .playable_card_index(player, card)
            .expect("checked development card");
        self.players[player.index()].development_cards.remove(index);
        self.played_development_card = true;
    }

    pub(super) fn play_knight(&mut self, player: PlayerId) -> Vec<Event> {
        self.spend_development_card(player, DevelopmentCard::Knight);
        self.players[player.index()].knights_played += 1;
        self.start_knight_robber();
        let mut events = vec![Event::KnightPlayed { player }];
        let played = self.knights_played(player);
        let previous = self.largest_army_holder;
        if played >= LARGEST_ARMY_MIN_KNIGHTS
            && previous.is_none_or(|holder| played > self.knights_played(holder))
        {
            self.largest_army_holder = Some(player);
            events.push(Event::LargestArmyChanged { holder: player });
        }
        events
    }
}
