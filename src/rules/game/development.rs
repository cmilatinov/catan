//! The seeded development deck, the timing every card play shares, knights and the
//! Largest Army award. Road building, year of plenty and monopoly live in `progress`.

use serde::{Deserialize, Serialize};

use super::super::board::Resource;
use super::{Action, Event, GameState, Phase, PlayerId, Rejection, ResourceCounts, Rng};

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

/// Whose picture a knight card shows. The knights all do the same, but each keeps its picture
/// from the deck to the table, so everyone sees the knight that was played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Knight {
    Officer,
    Cowboy,
    Soldier,
}

impl Knight {
    pub const ALL: [Self; 3] = [Self::Officer, Self::Cowboy, Self::Soldier];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DevelopmentCard {
    Knight(Knight),
    VictoryPoint,
    RoadBuilding,
    YearOfPlenty,
    Monopoly,
}

/// The phase a card played before or after rolling, or a 7, returns to once it resolves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum ResumePhase {
    Roll,
    #[default]
    Main,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldDevelopmentCard {
    pub card: DevelopmentCard,
    pub bought_on_turn: u64,
}

const COMPOSITION: [(DevelopmentCard, usize); 7] = [
    (DevelopmentCard::Knight(Knight::Officer), 5),
    (DevelopmentCard::Knight(Knight::Cowboy), 5),
    (DevelopmentCard::Knight(Knight::Soldier), 4),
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

    /// The kinds of card the active player may play now, by the same check `apply` runs.
    /// Year of plenty is listed when some pick of [`GameState::year_of_plenty_count`]
    /// cards from the bank is legal; victory points are never played.
    pub fn playable_development_cards(&self) -> Vec<DevelopmentCard> {
        let player = self.active;
        let knights = Knight::ALL.map(|knight| {
            let play = Action::play_knight(player, knight);
            (DevelopmentCard::Knight(knight), play)
        });
        let progress = [
            (
                DevelopmentCard::RoadBuilding,
                Action::play_road_building(player),
            ),
            (
                DevelopmentCard::YearOfPlenty,
                Action::play_year_of_plenty(
                    player,
                    self.first_bank_cards(self.year_of_plenty_count()),
                ),
            ),
            (
                DevelopmentCard::Monopoly,
                Action::play_monopoly(player, Resource::Brick),
            ),
        ];
        knights
            .into_iter()
            .chain(progress)
            .filter(|(_, action)| self.check(action).is_ok())
            .map(|(card, _)| card)
            .collect()
    }

    /// Whether the active player has rolled this turn. A card played before rolling
    /// interrupts the roll, so its robber move or free roads come before the dice.
    pub fn rolled_this_turn(&self) -> bool {
        match self.phase {
            Phase::Main | Phase::TradeResponse { .. } => true,
            Phase::Robber(_) | Phase::RoadBuilding { .. } => self.resume_phase == ResumePhase::Main,
            Phase::SetupForward(_)
            | Phase::SetupReverse(_)
            | Phase::Roll
            | Phase::GameOver { .. } => false,
        }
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

    /// A card other than a victory point is played before or after rolling, once per
    /// turn, and not on the turn it was bought.
    pub(super) fn check_play_card(
        &self,
        player: PlayerId,
        card: DevelopmentCard,
    ) -> Result<(), Rejection> {
        if !matches!(self.phase, Phase::Roll | Phase::Main) {
            return Err(Rejection::WrongPhase { phase: self.phase });
        }
        self.check_play_development(player, card)
    }

    /// Enters `phase`, remembering whether the player had rolled yet.
    pub(super) fn interrupt(&mut self, phase: Phase) {
        self.resume_phase = match self.phase {
            Phase::Roll => ResumePhase::Roll,
            _ => ResumePhase::Main,
        };
        self.phase = phase;
    }

    /// Returns to the phase [`GameState::interrupt`] left.
    pub(super) fn resume(&mut self) {
        self.phase = match std::mem::take(&mut self.resume_phase) {
            ResumePhase::Roll => Phase::Roll,
            ResumePhase::Main => Phase::Main,
        };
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

    pub(super) fn spend_development_card(&mut self, player: PlayerId, card: DevelopmentCard) {
        let index = self
            .playable_card_index(player, card)
            .expect("checked development card");
        self.players[player.index()].development_cards.remove(index);
        self.played_development_card = true;
    }

    pub(super) fn play_knight(&mut self, player: PlayerId, knight: Knight) -> Vec<Event> {
        self.spend_development_card(player, DevelopmentCard::Knight(knight));
        self.players[player.index()].knights_played += 1;
        self.start_knight_robber();
        let mut events = vec![Event::KnightPlayed { player, knight }];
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
