//! The game state and the actions that change it.
//!
//! [`GameState::apply`] is the single entry point. It checks an [`Action`] against the
//! rules, then either changes the state and returns what happened as [`Event`]s, or returns
//! a [`Rejection`] naming the broken rule and leaves the state as it was. The queries
//! [`GameState::legal_corners`], [`GameState::legal_edges`] and
//! [`GameState::legal_city_corners`] tell a UI where the active player may place a piece;
//! [`GameState::legal_robber_tiles`] and [`GameState::legal_steal_targets`] where the
//! robber may go and whom it may rob; [`GameState::trade_ratios`] what the bank takes
//! from a player for one card; and [`GameState::playable_development_cards`] which cards
//! the active player may play.
//!
//! Setup placement lives here; rolling, production, building, ending a turn and victory
//! live in the `turn` submodule, the robber's discards, move and steal in `robber`, bank
//! and port trades in `trade`, Longest Road in `longest_road`, trades between players
//! in `player_trade`, the deck, card timing and knights in `development`, and road
//! building, year of plenty and monopoly in `progress`. `roll_counts` counts the totals
//! rolled so far.
//!
//! The state holds the seeded generator the board was drawn from, so a seed and an action
//! list replay a whole game.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use super::board::{Board, MapChoice, Resource};
use super::hex::{CornerId, EdgeId, HexGrid, TileId};
use super::rng::{Rng, Seed, ThrowSeed};

/// The fewest players a game takes.
pub const MIN_PLAYERS: usize = 2;
/// The most players a game takes.
pub const MAX_PLAYERS: usize = 4;
/// Roads each player starts with.
pub const ROADS_PER_PLAYER: u32 = 15;
/// Settlements each player starts with.
pub const SETTLEMENTS_PER_PLAYER: u32 = 5;
/// Cities each player starts with.
pub const CITIES_PER_PLAYER: u32 = 4;
/// Cards of each resource the bank starts with.
pub const BANK_PER_RESOURCE: u32 = 19;
/// The victory points that win the game.
pub const POINTS_TO_WIN: u32 = 10;
/// A road costs a brick and a wood.
pub const ROAD_COST: ResourceCounts = ResourceCounts {
    brick: 1,
    wood: 1,
    sheep: 0,
    wheat: 0,
    stone: 0,
};
/// A settlement costs a brick, a wood, a sheep and a wheat.
pub const SETTLEMENT_COST: ResourceCounts = ResourceCounts {
    brick: 1,
    wood: 1,
    sheep: 1,
    wheat: 1,
    stone: 0,
};
/// A city costs two wheat and three stone.
pub const CITY_COST: ResourceCounts = ResourceCounts {
    brick: 0,
    wood: 0,
    sheep: 0,
    wheat: 2,
    stone: 3,
};

/// A player, by seat. Seat order is turn order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlayerId(pub u32);

impl PlayerId {
    /// The player in seat `index`.
    pub fn from_index(index: usize) -> Self {
        Self(u32::try_from(index).expect("player ids fit in u32"))
    }

    /// The seat of this player, an index into [`GameState::players`].
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// The five player colors, named after the color art.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PlayerColor {
    Red,
    Blue,
    Green,
    Orange,
    Purple,
}

impl PlayerColor {
    pub const ALL: [PlayerColor; 5] = [
        PlayerColor::Red,
        PlayerColor::Blue,
        PlayerColor::Green,
        PlayerColor::Orange,
        PlayerColor::Purple,
    ];
}

/// A number of cards of each resource: a player's hand or the bank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ResourceCounts {
    pub brick: u32,
    pub wood: u32,
    pub sheep: u32,
    pub wheat: u32,
    pub stone: u32,
}

impl ResourceCounts {
    /// `count` cards of every resource.
    pub fn uniform(count: u32) -> Self {
        Self {
            brick: count,
            wood: count,
            sheep: count,
            wheat: count,
            stone: count,
        }
    }

    pub fn get(&self, resource: Resource) -> u32 {
        match resource {
            Resource::Brick => self.brick,
            Resource::Wood => self.wood,
            Resource::Sheep => self.sheep,
            Resource::Wheat => self.wheat,
            Resource::Stone => self.stone,
        }
    }

    pub fn add(&mut self, resource: Resource, count: u32) {
        *self.count_mut(resource) += count;
    }

    /// # Panics
    /// If there are fewer than `count` cards of `resource`.
    pub fn remove(&mut self, resource: Resource, count: u32) {
        let held = self.count_mut(resource);
        assert!(
            *held >= count,
            "cannot remove more {resource:?} than there is"
        );
        *held -= count;
    }

    /// The number of cards of all resources together.
    pub fn total(&self) -> u32 {
        self.brick + self.wood + self.sheep + self.wheat + self.stone
    }

    /// Whether there are at least as many cards of every resource as `cost` asks for.
    pub fn covers(&self, cost: &ResourceCounts) -> bool {
        Resource::ALL
            .into_iter()
            .all(|resource| self.get(resource) >= cost.get(resource))
    }

    pub fn add_counts(&mut self, counts: &ResourceCounts) {
        for resource in Resource::ALL {
            self.add(resource, counts.get(resource));
        }
    }

    /// # Panics
    /// If these counts do not cover `counts`.
    pub fn remove_counts(&mut self, counts: &ResourceCounts) {
        for resource in Resource::ALL {
            self.remove(resource, counts.get(resource));
        }
    }

    fn count_mut(&mut self, resource: Resource) -> &mut u32 {
        match resource {
            Resource::Brick => &mut self.brick,
            Resource::Wood => &mut self.wood,
            Resource::Sheep => &mut self.sheep,
            Resource::Wheat => &mut self.wheat,
            Resource::Stone => &mut self.stone,
        }
    }
}

/// The pieces a player has not placed yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pieces {
    pub roads: u32,
    pub settlements: u32,
    pub cities: u32,
}

impl Pieces {
    /// A full set: 15 roads, 5 settlements and 4 cities.
    pub fn full() -> Self {
        Self {
            roads: ROADS_PER_PLAYER,
            settlements: SETTLEMENTS_PER_PLAYER,
            cities: CITIES_PER_PLAYER,
        }
    }
}

/// Who sits in one seat of a new game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub color: PlayerColor,
    pub name: String,
}

impl Seat {
    /// A seat named after its position, "Player 1" for the first seat, for a
    /// player who typed no name.
    pub fn numbered(player: PlayerId, color: PlayerColor) -> Self {
        Self {
            color,
            name: format!("Player {}", player.index() + 1),
        }
    }
}

/// One player's name, color, hand and unplaced pieces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    #[serde(default)]
    pub name: String,
    pub color: PlayerColor,
    pub hand: ResourceCounts,
    pub pieces: Pieces,
    #[serde(default)]
    development_cards: Vec<HeldDevelopmentCard>,
    #[serde(default)]
    knights_played: u32,
}

/// What stands on a corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingKind {
    Settlement,
    City,
}

impl BuildingKind {
    /// The victory points the building is worth.
    pub fn victory_points(self) -> u32 {
        match self {
            BuildingKind::Settlement => 1,
            BuildingKind::City => 2,
        }
    }

    /// The cards each adjacent producing tile pays the building.
    pub fn production(self) -> u32 {
        match self {
            BuildingKind::Settlement => 1,
            BuildingKind::City => 2,
        }
    }
}

/// A building on a corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Building {
    pub owner: PlayerId,
    pub kind: BuildingKind,
}

/// What the active player places next during setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SetupStep {
    Settlement,
    /// A road touching the settlement just placed on the corner `settlement`.
    Road {
        settlement: CornerId,
    },
}

/// Where the game is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// The first round of setup, in turn order.
    SetupForward(SetupStep),
    /// The second round of setup, in reverse turn order. Its settlements pay out.
    SetupReverse(SetupStep),
    /// The active player rolls the dice.
    Roll,
    /// The active player rolled a 7: discards, then the robber moves, then it steals.
    Robber(RobberStep),
    /// The active player has rolled and may build, then ends the turn.
    Main,
    /// The active player's offer is open to every other player, who each accept or
    /// decline in any order; the proposer then trades with one who accepted, or cancels.
    /// The answers so far are in [`GameState::trade_answers`].
    TradeResponse { offer: TradeOffer },
    /// The active player places `roads_left` free roads from a road building card, then
    /// returns to rolling or the main phase. It ends early when no road can be placed.
    RoadBuilding { roads_left: u32 },
    /// `winner` reached 10 victory points; every further action is rejected.
    GameOver { winner: PlayerId },
}

impl Phase {
    /// The setup step, or `None` outside setup.
    pub fn setup_step(self) -> Option<SetupStep> {
        match self {
            Phase::SetupForward(step) | Phase::SetupReverse(step) => Some(step),
            Phase::Roll
            | Phase::Robber(_)
            | Phase::Main
            | Phase::TradeResponse { .. }
            | Phase::RoadBuilding { .. }
            | Phase::GameOver { .. } => None,
        }
    }
}

/// Where the robber sequence after a 7 is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RobberStep {
    /// Every player who held more than 7 cards discards half of them, rounded down, in
    /// any order. Those still to discard are [`GameState::discarding_players`].
    Discard,
    /// The active player moves the robber to another tile.
    Move,
    /// The active player steals from a player with a building next to `tile`, where the
    /// robber now stands.
    Steal { tile: TileId },
}

/// The lowest face of a die.
pub const LOWEST_FACE: u32 = 1;
/// The highest face of a die.
pub const HIGHEST_FACE: u32 = 6;

/// The two dice of one roll, each 1 to 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dice {
    pub first: u32,
    pub second: u32,
}

impl Dice {
    /// Whether both dice show a face a die has.
    pub fn is_valid(self) -> bool {
        let face = LOWEST_FACE..=HIGHEST_FACE;
        face.contains(&self.first) && face.contains(&self.second)
    }

    pub fn total(self) -> u32 {
        self.first + self.second
    }
}

/// A move by one player. It names the player so a server can check who sent it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub player: PlayerId,
    pub kind: ActionKind,
}

/// What an [`Action`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionKind {
    /// Place a settlement during setup.
    PlaceSettlement { corner: CornerId },
    /// Place a free road: during setup, or while playing road building.
    PlaceRoad { edge: EdgeId },
    /// Roll the dice at the start of a turn. The dice are what the thrown dice show; the
    /// rules only check that each is a face from 1 to 6.
    Roll { dice: Dice },
    /// Pay for a road and build it on `edge`.
    BuildRoad { edge: EdgeId },
    /// Pay for a settlement and build it on `corner`.
    BuildSettlement { corner: CornerId },
    /// Pay for a city and upgrade the player's settlement on `corner` to it.
    BuildCity { corner: CornerId },
    /// End the turn; the next player rolls.
    EndTurn,
    /// Buy the next card from the development deck during the main phase.
    BuyDevelopmentCard,
    /// Play an eligible knight before rolling or during the main phase.
    PlayKnight { knight: Knight },
    /// Play road building: place up to two free roads next.
    PlayRoadBuilding,
    /// Play year of plenty: take `cards` from the bank, two or what the bank has left.
    PlayYearOfPlenty { cards: ResourceCounts },
    /// Play monopoly: every other player gives the player all their `resource`.
    PlayMonopoly { resource: Resource },
    /// Discard `cards` after a 7: half the player's hand, rounded down.
    Discard { cards: ResourceCounts },
    /// Move the robber to `tile` after a 7.
    MoveRobber { tile: TileId },
    /// Steal a random card from `victim`, who has a building next to the robber.
    Steal { victim: PlayerId },
    /// Give the bank `count` of `give` for one `receive`. `count` must be the player's
    /// trade ratio for `give`.
    TradeWithBank {
        give: Resource,
        count: u32,
        receive: Resource,
    },
    /// The active player offers every other player `give` for `want`.
    OfferTrade {
        give: ResourceCounts,
        want: ResourceCounts,
    },
    /// Another player accepts the open offer; the proposer may then trade with them.
    AcceptTrade,
    /// Another player declines the open offer.
    DeclineTrade,
    /// The proposer trades with `partner`, a player who accepted the open offer.
    ConfirmTrade { partner: PlayerId },
    /// The proposer withdraws the open offer.
    CancelTrade,
}

impl Action {
    pub fn buy_development_card(player: PlayerId) -> Self {
        Self {
            player,
            kind: ActionKind::BuyDevelopmentCard,
        }
    }

    pub fn play_knight(player: PlayerId, knight: Knight) -> Self {
        Self {
            player,
            kind: ActionKind::PlayKnight { knight },
        }
    }

    pub fn play_road_building(player: PlayerId) -> Self {
        Self {
            player,
            kind: ActionKind::PlayRoadBuilding,
        }
    }

    pub fn play_year_of_plenty(player: PlayerId, cards: ResourceCounts) -> Self {
        Self {
            player,
            kind: ActionKind::PlayYearOfPlenty { cards },
        }
    }

    pub fn play_monopoly(player: PlayerId, resource: Resource) -> Self {
        Self {
            player,
            kind: ActionKind::PlayMonopoly { resource },
        }
    }

    pub fn place_settlement(player: PlayerId, corner: CornerId) -> Self {
        Self {
            player,
            kind: ActionKind::PlaceSettlement { corner },
        }
    }

    pub fn place_road(player: PlayerId, edge: EdgeId) -> Self {
        Self {
            player,
            kind: ActionKind::PlaceRoad { edge },
        }
    }

    pub fn roll(player: PlayerId, dice: Dice) -> Self {
        Self {
            player,
            kind: ActionKind::Roll { dice },
        }
    }

    pub fn build_road(player: PlayerId, edge: EdgeId) -> Self {
        Self {
            player,
            kind: ActionKind::BuildRoad { edge },
        }
    }

    pub fn build_settlement(player: PlayerId, corner: CornerId) -> Self {
        Self {
            player,
            kind: ActionKind::BuildSettlement { corner },
        }
    }

    pub fn build_city(player: PlayerId, corner: CornerId) -> Self {
        Self {
            player,
            kind: ActionKind::BuildCity { corner },
        }
    }

    pub fn end_turn(player: PlayerId) -> Self {
        Self {
            player,
            kind: ActionKind::EndTurn,
        }
    }

    pub fn discard(player: PlayerId, cards: ResourceCounts) -> Self {
        Self {
            player,
            kind: ActionKind::Discard { cards },
        }
    }

    pub fn move_robber(player: PlayerId, tile: TileId) -> Self {
        Self {
            player,
            kind: ActionKind::MoveRobber { tile },
        }
    }

    pub fn steal(player: PlayerId, victim: PlayerId) -> Self {
        Self {
            player,
            kind: ActionKind::Steal { victim },
        }
    }

    pub fn trade_with_bank(
        player: PlayerId,
        give: Resource,
        count: u32,
        receive: Resource,
    ) -> Self {
        Self {
            player,
            kind: ActionKind::TradeWithBank {
                give,
                count,
                receive,
            },
        }
    }

    pub fn offer_trade(player: PlayerId, give: ResourceCounts, want: ResourceCounts) -> Self {
        Self {
            player,
            kind: ActionKind::OfferTrade { give, want },
        }
    }

    pub fn confirm_trade(player: PlayerId, partner: PlayerId) -> Self {
        Self {
            player,
            kind: ActionKind::ConfirmTrade { partner },
        }
    }

    pub fn cancel_trade(player: PlayerId) -> Self {
        Self {
            player,
            kind: ActionKind::CancelTrade,
        }
    }

    pub fn accept_trade(player: PlayerId) -> Self {
        Self {
            player,
            kind: ActionKind::AcceptTrade,
        }
    }

    pub fn decline_trade(player: PlayerId) -> Self {
        Self {
            player,
            kind: ActionKind::DeclineTrade,
        }
    }
}

/// Something that happened as the result of an action, for the UI to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    /// Keep the drawn card private to the buying player's hand.
    DevelopmentCardBought {
        player: PlayerId,
    },
    KnightPlayed {
        player: PlayerId,
        knight: Knight,
    },
    LargestArmyChanged {
        holder: PlayerId,
    },
    /// Free roads follow as [`Event::RoadPlaced`] while the phase is road building.
    RoadBuildingPlayed {
        player: PlayerId,
    },
    /// `player` took `cards` from the bank.
    YearOfPlentyPlayed {
        player: PlayerId,
        cards: ResourceCounts,
    },
    /// One [`Event::MonopolyCardsTaken`] follows for each player who held `resource`.
    MonopolyPlayed {
        player: PlayerId,
        resource: Resource,
    },
    /// `victim` gave `player` all `count` of their `resource`.
    MonopolyCardsTaken {
        player: PlayerId,
        victim: PlayerId,
        resource: Resource,
        count: u32,
    },
    SettlementPlaced {
        player: PlayerId,
        corner: CornerId,
    },
    RoadPlaced {
        player: PlayerId,
        edge: EdgeId,
    },
    /// The settlement on `corner` became a city.
    CityPlaced {
        player: PlayerId,
        corner: CornerId,
    },
    /// The bank paid `player` `count` of `resource` for the tile `tile`.
    ResourceGranted {
        player: PlayerId,
        resource: Resource,
        count: u32,
        tile: TileId,
    },
    /// `player` rolled `dice`.
    DiceRolled {
        player: PlayerId,
        dice: Dice,
    },
    /// The bank held fewer `resource` than the `owed` cards a roll produced, so nobody got
    /// any.
    BankShortage {
        resource: Resource,
        owed: u32,
    },
    /// `player` is now the active player, in `phase`.
    TurnStarted {
        player: PlayerId,
        phase: Phase,
    },
    /// Longest Road moved to `holder`, or back to nobody.
    LongestRoadChanged {
        holder: Option<PlayerId>,
    },
    /// `player` reached `points` victory points and won.
    GameWon {
        player: PlayerId,
        points: u32,
    },
    /// `player` discarded `cards` to the bank after a 7.
    CardsDiscarded {
        player: PlayerId,
        cards: ResourceCounts,
    },
    /// `player` moved the robber to `tile`.
    RobberMoved {
        player: PlayerId,
        tile: TileId,
    },
    /// `thief` took one `resource` from `victim`.
    CardStolen {
        thief: PlayerId,
        victim: PlayerId,
        resource: Resource,
    },
    /// Nobody else with cards has a building next to `tile`, so the robber steals nothing.
    NothingToSteal {
        tile: TileId,
    },
    /// `player` gave the bank `count` of `gave` for one `received`.
    BankTraded {
        player: PlayerId,
        gave: Resource,
        count: u32,
        received: Resource,
    },
    TradeOffered {
        offer: TradeOffer,
    },
    TradeAnswered {
        player: PlayerId,
        answer: TradeAnswer,
    },
    /// The proposer traded with `partner`, who accepted.
    TradeAccepted {
        offer: TradeOffer,
        partner: PlayerId,
    },
    /// The proposer withdrew the offer.
    TradeCancelled {
        offer: TradeOffer,
    },
}

/// Why an action was refused. The state is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rejection {
    DevelopmentDeckEmpty,
    DevelopmentCardNotInHand {
        card: DevelopmentCard,
    },
    DevelopmentCardBoughtThisTurn {
        card: DevelopmentCard,
    },
    DevelopmentCardAlreadyPlayed,
    /// Year of plenty takes exactly `required` cards: two, or what the bank has left.
    WrongYearOfPlentyCount {
        required: u32,
    },
    /// The action names a player who is not in the game.
    UnknownPlayer,
    /// `active` acts now, not the player who sent the action.
    NotYourTurn {
        active: PlayerId,
    },
    /// The action is not allowed in the current phase.
    WrongPhase {
        phase: Phase,
    },
    /// The corner is not on the board.
    UnknownCorner,
    /// The edge is not on the board.
    UnknownEdge,
    /// A building already stands on the corner.
    CornerOccupied,
    /// The distance rule: a building stands on a neighbouring corner.
    TooCloseToBuilding {
        neighbour: CornerId,
    },
    /// A road already lies on the edge.
    EdgeOccupied,
    /// A setup road must touch the settlement placed just before it.
    RoadNotAttached {
        settlement: CornerId,
    },
    /// The player has no settlements left.
    NoSettlementsLeft,
    /// The player has no roads left.
    NoRoadsLeft,
    /// The player has no cities left.
    NoCitiesLeft,
    /// The player's hand does not cover `cost`.
    CannotAfford {
        cost: ResourceCounts,
    },
    /// A built road must touch the player's road or building, and may not pass through
    /// another player's building to reach the player's road.
    RoadNotConnected,
    /// A built settlement must stand at the end of one of the player's roads.
    SettlementNotConnected,
    /// A city must replace one of the player's own settlements.
    NotYourSettlement,
    /// The game is over; `winner` won.
    GameOver {
        winner: PlayerId,
    },
    /// A discard after a 7 must be exactly `required` cards, half the hand rounded down.
    WrongDiscardCount {
        required: u32,
    },
    /// The player does not hold the cards they tried to discard.
    DiscardNotInHand,
    /// The player has no discard to make: they held 7 cards or fewer, or already
    /// discarded.
    NoDiscardOwed,
    /// The tile is not on the board.
    UnknownTile,
    /// The robber must move to a different tile from the one it stands on.
    RobberMustMove,
    /// A player may not steal from themselves.
    CannotStealFromYourself,
    /// The steal victim has no building next to the robber's tile.
    VictimNotOnRobberTile,
    /// The steal victim holds no cards.
    VictimHasNoCards,
    /// A trade must give and receive different resources.
    SameResourceTrade,
    /// The bank takes exactly `ratio` cards of the resource given from this player.
    WrongTradeRatio {
        ratio: u32,
    },
    /// The bank has no `resource` left to give.
    BankOut {
        resource: Resource,
    },
    /// One of the named trading players does not exist.
    UnknownTradePartner {
        player: PlayerId,
    },
    TradeWithSelf,
    EmptyTradeSide,
    /// The proposer does not answer their own offer.
    ProposerCannotAnswer,
    /// The player already answered the open offer.
    TradeAlreadyAnswered,
    /// Only `proposer` picks a partner for, or cancels, the open offer.
    OnlyProposerMayChoose {
        proposer: PlayerId,
    },
    /// The proposer may only trade with a player who accepted.
    PartnerHasNotAccepted {
        partner: PlayerId,
    },
    TradeCannotAfford {
        player: PlayerId,
        cost: ResourceCounts,
    },
    /// A die in the roll shows a value outside 1 to 6.
    InvalidDice {
        dice: Dice,
    },
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rejection::DevelopmentDeckEmpty => write!(f, "the development deck is empty"),
            Rejection::DevelopmentCardNotInHand { card } => write!(f, "no {card:?} in hand"),
            Rejection::DevelopmentCardBoughtThisTurn { card } => {
                write!(f, "{card:?} bought this turn cannot be played")
            }
            Rejection::DevelopmentCardAlreadyPlayed => {
                write!(f, "a development card was already played this turn")
            }
            Rejection::WrongYearOfPlentyCount { required } => {
                write!(f, "year of plenty takes exactly {required} cards")
            }
            Rejection::UnknownPlayer => write!(f, "no such player"),
            Rejection::NotYourTurn { active } => write!(f, "it is player {}'s turn", active.0),
            Rejection::WrongPhase { phase } => write!(f, "not allowed in phase {phase:?}"),
            Rejection::UnknownCorner => write!(f, "no such corner"),
            Rejection::UnknownEdge => write!(f, "no such edge"),
            Rejection::CornerOccupied => write!(f, "the corner already has a building"),
            Rejection::TooCloseToBuilding { neighbour } => write!(
                f,
                "distance rule: corner {} next to it has a building",
                neighbour.0
            ),
            Rejection::EdgeOccupied => write!(f, "the edge already has a road"),
            Rejection::RoadNotAttached { settlement } => write!(
                f,
                "the road must touch the settlement just placed on corner {}",
                settlement.0
            ),
            Rejection::NoSettlementsLeft => write!(f, "no settlements left"),
            Rejection::NoRoadsLeft => write!(f, "no roads left"),
            Rejection::NoCitiesLeft => write!(f, "no cities left"),
            Rejection::CannotAfford { cost } => write!(f, "the hand does not cover {cost:?}"),
            Rejection::RoadNotConnected => {
                write!(f, "the road must connect to the player's road or building")
            }
            Rejection::SettlementNotConnected => {
                write!(
                    f,
                    "the settlement must stand at the end of the player's road"
                )
            }
            Rejection::NotYourSettlement => {
                write!(f, "a city must replace one of the player's settlements")
            }
            Rejection::GameOver { winner } => write!(f, "player {} has won", winner.0),
            Rejection::WrongDiscardCount { required } => {
                write!(f, "the discard must be exactly {required} cards")
            }
            Rejection::DiscardNotInHand => write!(f, "the hand does not hold those cards"),
            Rejection::NoDiscardOwed => write!(f, "the player has no cards to discard"),
            Rejection::UnknownTile => write!(f, "no such tile"),
            Rejection::RobberMustMove => write!(f, "the robber must move to another tile"),
            Rejection::CannotStealFromYourself => write!(f, "a player cannot rob themselves"),
            Rejection::VictimNotOnRobberTile => {
                write!(f, "the victim has no building next to the robber")
            }
            Rejection::VictimHasNoCards => write!(f, "the victim has no cards"),
            Rejection::SameResourceTrade => {
                write!(f, "a trade must give and receive different resources")
            }
            Rejection::WrongTradeRatio { ratio } => {
                write!(f, "the bank takes {ratio} cards of that resource for one")
            }
            Rejection::BankOut { resource } => write!(f, "the bank has no {resource:?} left"),
            Rejection::UnknownTradePartner { player } => {
                write!(f, "no trading player {}", player.0)
            }
            Rejection::TradeWithSelf => write!(f, "a player must trade with another player"),
            Rejection::EmptyTradeSide => write!(f, "each side must offer at least one card"),
            Rejection::ProposerCannotAnswer => {
                write!(f, "the proposer does not answer their own offer")
            }
            Rejection::TradeAlreadyAnswered => write!(f, "the offer was already answered"),
            Rejection::OnlyProposerMayChoose { proposer } => {
                write!(f, "only player {} may choose the trade partner", proposer.0)
            }
            Rejection::PartnerHasNotAccepted { partner } => {
                write!(f, "player {} has not accepted the offer", partner.0)
            }
            Rejection::TradeCannotAfford { player, cost } => {
                write!(f, "player {}'s hand does not cover {cost:?}", player.0)
            }
            Rejection::InvalidDice { dice } => write!(
                f,
                "dice show {} and {}; each must be {LOWEST_FACE} to {HIGHEST_FACE}",
                dice.first, dice.second
            ),
        }
    }
}

impl std::error::Error for Rejection {}

/// Why a new game could not be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewGameError {
    /// A game takes 2 to 4 players.
    PlayerCount(usize),
    /// Two players picked the same color.
    DuplicateColor(PlayerColor),
}

impl fmt::Display for NewGameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NewGameError::PlayerCount(count) => write!(
                f,
                "a game takes {MIN_PLAYERS} to {MAX_PLAYERS} players, not {count}"
            ),
            NewGameError::DuplicateColor(color) => write!(f, "two players picked {color:?}"),
        }
    }
}

impl std::error::Error for NewGameError {}

/// The whole game: board, players, bank, pieces on the board, phase and the seeded
/// generator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    /// Not serialized: it follows from the board size and holds no game data.
    #[serde(skip, default = "HexGrid::standard")]
    grid: HexGrid,
    seed: Seed,
    rng: Rng,
    board: Board,
    /// In seat order, indexed by [`PlayerId::index`].
    players: Vec<Player>,
    bank: ResourceCounts,
    buildings: BTreeMap<CornerId, Building>,
    /// The owner of the road on each edge that has one.
    roads: BTreeMap<EdgeId, PlayerId>,
    phase: Phase,
    active: PlayerId,
    /// The most recent roll, if anyone has rolled yet.
    last_roll: Option<Dice>,
    #[serde(default)]
    roll_counts: RollCounts,
    /// The player holding Longest Road, if anyone does.
    longest_road_holder: Option<PlayerId>,
    #[serde(default)]
    development_deck: Option<Vec<DevelopmentCard>>,
    #[serde(default)]
    turn_number: u64,
    #[serde(default)]
    played_development_card: bool,
    #[serde(default)]
    largest_army_holder: Option<PlayerId>,
    /// The phase to return to after a card or a 7 interrupted the turn.
    #[serde(default, alias = "robber_resume")]
    resume_phase: ResumePhase,
    /// The answers to the open offer, while [`Phase::TradeResponse`] lasts.
    #[serde(default)]
    trade_answers: TradeAnswers,
    /// The players still to discard, while [`RobberStep::Discard`] lasts.
    #[serde(default)]
    discarding: BTreeSet<PlayerId>,
}

impl GameState {
    /// A new game for one player per color, in seat order, on a board drawn from `seed`.
    /// Each player is named after their seat, as [`Seat::numbered`] says. The first player
    /// starts setup.
    pub fn new(colors: &[PlayerColor], seed: Seed) -> Result<Self, NewGameError> {
        let seats: Vec<Seat> = colors
            .iter()
            .enumerate()
            .map(|(index, &color)| Seat::numbered(PlayerId::from_index(index), color))
            .collect();
        Self::with_seats(&seats, seed)
    }

    /// A new game for one player per seat, in seat order, on a random board drawn from `seed`.
    /// The first player starts setup.
    pub fn with_seats(seats: &[Seat], seed: Seed) -> Result<Self, NewGameError> {
        Self::on_map(seats, MapChoice::random(seed))
    }

    /// A new game for one player per seat, in seat order, on the map of `choice`. The rest of
    /// the game's randomness follows from its seed too. The first player starts setup.
    pub fn on_map(seats: &[Seat], choice: MapChoice) -> Result<Self, NewGameError> {
        let colors: Vec<PlayerColor> = seats.iter().map(|seat| seat.color).collect();
        check_colors(&colors)?;

        let grid = HexGrid::standard();
        let mut rng = Rng::new(choice.seed);
        let board = Board::in_style(choice.style, &grid, &mut rng);
        let development_deck = development::shuffled_deck(&mut rng);
        let players = seats
            .iter()
            .map(|seat| Player {
                name: seat.name.clone(),
                color: seat.color,
                hand: ResourceCounts::default(),
                pieces: Pieces::full(),
                development_cards: Vec::new(),
                knights_played: 0,
            })
            .collect();

        Ok(Self {
            grid,
            seed: choice.seed,
            rng,
            board,
            players,
            bank: ResourceCounts::uniform(BANK_PER_RESOURCE),
            buildings: BTreeMap::new(),
            roads: BTreeMap::new(),
            phase: Phase::SetupForward(SetupStep::Settlement),
            active: PlayerId(0),
            last_roll: None,
            roll_counts: RollCounts::default(),
            longest_road_holder: None,
            development_deck: Some(development_deck),
            turn_number: 0,
            played_development_card: false,
            largest_army_holder: None,
            resume_phase: ResumePhase::default(),
            trade_answers: TradeAnswers::new(),
            discarding: BTreeSet::new(),
        })
    }

    pub fn grid(&self) -> &HexGrid {
        &self.grid
    }

    pub fn seed(&self) -> Seed {
        self.seed
    }

    /// The generator later random draws (throw seeds, steals) come from.
    pub fn rng(&self) -> &Rng {
        &self.rng
    }

    /// What the next throw of the dice starts from. It stays the same until a roll is
    /// applied, which draws it from the generator, so every machine replaying the game
    /// throws the next dice from the same conditions.
    pub fn throw_seed(&self) -> ThrowSeed {
        self.rng.clone().throw_seed()
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    /// The players in seat order, which is turn order.
    pub fn players(&self) -> &[Player] {
        &self.players
    }

    pub fn player(&self, player: PlayerId) -> &Player {
        &self.players[player.index()]
    }

    pub fn bank(&self) -> &ResourceCounts {
        &self.bank
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The player whose turn it is.
    pub fn active_player(&self) -> PlayerId {
        self.active
    }

    pub fn building(&self, corner: CornerId) -> Option<Building> {
        self.buildings.get(&corner).copied()
    }

    /// The owner of the road on `edge`, if there is one.
    pub fn road(&self, edge: EdgeId) -> Option<PlayerId> {
        self.roads.get(&edge).copied()
    }

    /// The most recent roll, if anyone has rolled yet.
    pub fn last_roll(&self) -> Option<Dice> {
        self.last_roll
    }

    /// How often each total was rolled so far.
    pub fn roll_counts(&self) -> &RollCounts {
        &self.roll_counts
    }

    /// The victory points `player` holds: one per settlement, two per city and two for
    /// Longest Road.
    /// Public points from buildings and awards. Hidden cards are excluded.
    pub fn victory_points(&self, player: PlayerId) -> u32 {
        let buildings: u32 = self
            .buildings
            .values()
            .filter(|building| building.owner == player)
            .map(|building| building.kind.victory_points())
            .sum();
        buildings + self.longest_road_points(player) + self.largest_army_points(player)
    }

    /// The corners where the active player may place a settlement now: during setup, or
    /// in the main phase where the player can also pay for one.
    pub fn legal_corners(&self) -> Vec<CornerId> {
        self.grid
            .corners()
            .filter(|&corner| self.check(&self.settlement_action(corner)).is_ok())
            .collect()
    }

    /// The edges where the active player may place a road now: during setup, while
    /// placing free roads from road building, or in the main phase where the player can
    /// also pay for one.
    pub fn legal_edges(&self) -> Vec<EdgeId> {
        self.grid
            .edges()
            .filter(|&edge| self.check(&self.road_action(edge)).is_ok())
            .collect()
    }

    /// The corners where the active player may build a city now.
    pub fn legal_city_corners(&self) -> Vec<CornerId> {
        self.grid
            .corners()
            .filter(|&corner| self.check(&Action::build_city(self.active, corner)).is_ok())
            .collect()
    }

    /// The tiles the active player may move the robber to now.
    pub fn legal_robber_tiles(&self) -> Vec<TileId> {
        self.grid
            .tiles()
            .filter(|&tile| self.check(&Action::move_robber(self.active, tile)).is_ok())
            .collect()
    }

    /// The players the active player may steal from now.
    pub fn legal_steal_targets(&self) -> Vec<PlayerId> {
        (0..self.players.len())
            .map(PlayerId::from_index)
            .filter(|&victim| self.check(&Action::steal(self.active, victim)).is_ok())
            .collect()
    }

    /// Applies `action`. On success the state changes and the events say how; on rejection
    /// the state is unchanged, because every rule is checked before anything changes.
    /// Victory is checked for the player whose turn the action was taken on.
    pub fn apply(&mut self, action: &Action) -> Result<Vec<Event>, Rejection> {
        self.check(action)?;
        let active = self.active;
        let mut events = self.perform(action);
        events.extend(self.end_game_if_won(active));
        Ok(events)
    }

    /// Checks `action` against every rule without changing anything: [`GameState::apply`]
    /// accepts it exactly when this returns `Ok`.
    pub fn check(&self, action: &Action) -> Result<(), Rejection> {
        self.check_game_not_over()?;
        if action.player.index() >= self.players.len() {
            return Err(Rejection::UnknownPlayer);
        }
        match self.phase {
            Phase::TradeResponse { offer } => return self.check_trade_response(action, offer),
            Phase::Robber(RobberStep::Discard) => return self.check_discard_step(action),
            _ => {}
        }
        self.check_turn(action.player)?;
        let player = action.player;
        match action.kind {
            ActionKind::PlaceSettlement { corner } => self.check_setup_settlement(player, corner),
            ActionKind::PlaceRoad { edge } => match self.phase {
                Phase::RoadBuilding { .. } => self.check_free_road(player, edge),
                _ => self.check_setup_road(player, edge),
            },
            ActionKind::Roll { dice } => self.check_roll(dice),
            ActionKind::BuildRoad { edge } => self.check_build_road(player, edge),
            ActionKind::BuildSettlement { corner } => self.check_build_settlement(player, corner),
            ActionKind::BuildCity { corner } => self.check_build_city(player, corner),
            ActionKind::EndTurn => self.check_phase(Phase::Main),
            ActionKind::BuyDevelopmentCard => self.check_buy_development(player),
            ActionKind::PlayKnight { knight } => {
                self.check_play_card(player, DevelopmentCard::Knight(knight))
            }
            ActionKind::PlayRoadBuilding => {
                self.check_play_card(player, DevelopmentCard::RoadBuilding)
            }
            ActionKind::PlayYearOfPlenty { cards } => self.check_year_of_plenty(player, &cards),
            ActionKind::PlayMonopoly { .. } => {
                self.check_play_card(player, DevelopmentCard::Monopoly)
            }
            ActionKind::MoveRobber { tile } => self.check_move_robber(tile),
            ActionKind::Steal { victim } => self.check_steal(player, victim),
            ActionKind::TradeWithBank {
                give,
                count,
                receive,
            } => self.check_bank_trade(player, give, count, receive),
            ActionKind::OfferTrade { give, want } => {
                self.check_phase(Phase::Main)?;
                self.check_trade_offer(TradeOffer {
                    proposer: player,
                    give,
                    want,
                })
            }
            ActionKind::Discard { .. }
            | ActionKind::AcceptTrade
            | ActionKind::DeclineTrade
            | ActionKind::ConfirmTrade { .. }
            | ActionKind::CancelTrade => Err(Rejection::WrongPhase { phase: self.phase }),
        }
    }

    /// Carries out a checked action.
    fn perform(&mut self, action: &Action) -> Vec<Event> {
        let player = action.player;
        match action.kind {
            ActionKind::PlaceSettlement { corner } => self.place_setup_settlement(player, corner),
            ActionKind::PlaceRoad { edge } => match self.phase {
                Phase::RoadBuilding { .. } => self.place_free_road(player, edge),
                _ => self.place_setup_road(player, edge),
            },
            ActionKind::Roll { dice } => self.roll(player, dice),
            ActionKind::BuildRoad { edge } => self.build_road(player, edge),
            ActionKind::BuildSettlement { corner } => self.build_settlement(player, corner),
            ActionKind::BuildCity { corner } => self.build_city(player, corner),
            ActionKind::EndTurn => self.end_turn(),
            ActionKind::BuyDevelopmentCard => self.buy_development(player),
            ActionKind::PlayKnight { knight } => self.play_knight(player, knight),
            ActionKind::PlayRoadBuilding => self.play_road_building(player),
            ActionKind::PlayYearOfPlenty { cards } => self.play_year_of_plenty(player, &cards),
            ActionKind::PlayMonopoly { resource } => self.play_monopoly(player, resource),
            ActionKind::Discard { cards } => self.discard(player, &cards),
            ActionKind::MoveRobber { tile } => self.move_robber(player, tile),
            ActionKind::Steal { victim } => self.steal(player, victim),
            ActionKind::TradeWithBank {
                give,
                count,
                receive,
            } => self.bank_trade(player, give, count, receive),
            ActionKind::OfferTrade { give, want } => self.offer_trade(TradeOffer {
                proposer: player,
                give,
                want,
            }),
            ActionKind::AcceptTrade => self.answer_trade(player, TradeAnswer::Accept),
            ActionKind::DeclineTrade => self.answer_trade(player, TradeAnswer::Decline),
            ActionKind::ConfirmTrade { partner } => self.confirm_trade(partner),
            ActionKind::CancelTrade => self.cancel_trade(),
        }
    }

    /// The settlement action that fits the phase: building in the main phase, placing
    /// otherwise.
    fn settlement_action(&self, corner: CornerId) -> Action {
        if self.phase == Phase::Main {
            Action::build_settlement(self.active, corner)
        } else {
            Action::place_settlement(self.active, corner)
        }
    }

    /// The road action that fits the phase: building in the main phase, placing otherwise,
    /// which covers setup and road building.
    fn road_action(&self, edge: EdgeId) -> Action {
        if self.phase == Phase::Main {
            Action::build_road(self.active, edge)
        } else {
            Action::place_road(self.active, edge)
        }
    }

    fn check_game_not_over(&self) -> Result<(), Rejection> {
        match self.phase {
            Phase::GameOver { winner } => Err(Rejection::GameOver { winner }),
            _ => Ok(()),
        }
    }

    fn check_phase(&self, phase: Phase) -> Result<(), Rejection> {
        if self.phase != phase {
            return Err(Rejection::WrongPhase { phase: self.phase });
        }
        Ok(())
    }

    fn check_turn(&self, player: PlayerId) -> Result<(), Rejection> {
        if player != self.active {
            return Err(Rejection::NotYourTurn {
                active: self.active,
            });
        }
        Ok(())
    }

    fn check_setup_settlement(&self, player: PlayerId, corner: CornerId) -> Result<(), Rejection> {
        if self.phase.setup_step() != Some(SetupStep::Settlement) {
            return Err(Rejection::WrongPhase { phase: self.phase });
        }
        self.check_settlement_site(corner)?;
        self.check_settlement_left(player)
    }

    fn check_setup_road(&self, player: PlayerId, edge: EdgeId) -> Result<(), Rejection> {
        let Some(SetupStep::Road { settlement }) = self.phase.setup_step() else {
            return Err(Rejection::WrongPhase { phase: self.phase });
        };
        self.check_free_edge(edge)?;
        if !self.grid.edge_corners(edge).contains(&settlement) {
            return Err(Rejection::RoadNotAttached { settlement });
        }
        self.check_road_left(player)
    }

    /// A settlement may go on a corner of the board with no building on it or next to it.
    fn check_settlement_site(&self, corner: CornerId) -> Result<(), Rejection> {
        if corner.index() >= self.grid.corner_count() {
            return Err(Rejection::UnknownCorner);
        }
        if self.buildings.contains_key(&corner) {
            return Err(Rejection::CornerOccupied);
        }
        for neighbour in self.neighbouring_corners(corner) {
            if self.buildings.contains_key(&neighbour) {
                return Err(Rejection::TooCloseToBuilding { neighbour });
            }
        }
        Ok(())
    }

    /// A road may go on an edge of the board with no road on it.
    fn check_free_edge(&self, edge: EdgeId) -> Result<(), Rejection> {
        if edge.index() >= self.grid.edge_count() {
            return Err(Rejection::UnknownEdge);
        }
        if self.roads.contains_key(&edge) {
            return Err(Rejection::EdgeOccupied);
        }
        Ok(())
    }

    fn check_settlement_left(&self, player: PlayerId) -> Result<(), Rejection> {
        if self.player(player).pieces.settlements == 0 {
            return Err(Rejection::NoSettlementsLeft);
        }
        Ok(())
    }

    fn check_road_left(&self, player: PlayerId) -> Result<(), Rejection> {
        if self.player(player).pieces.roads == 0 {
            return Err(Rejection::NoRoadsLeft);
        }
        Ok(())
    }

    /// Places a checked setup settlement; the player places a road touching it next.
    fn place_setup_settlement(&mut self, player: PlayerId, corner: CornerId) -> Vec<Event> {
        let mut events = self.place_settlement(player, corner);
        let road_step = SetupStep::Road { settlement: corner };
        match self.phase {
            Phase::SetupForward(_) => {
                self.phase = Phase::SetupForward(road_step);
            }
            Phase::SetupReverse(_) => {
                events.extend(self.pay_second_settlement(player, corner));
                self.phase = Phase::SetupReverse(road_step);
            }
            _ => unreachable!("setup settlements are only placed during setup"),
        }
        events
    }

    /// Places a checked setup road, which ends the player's setup turn.
    fn place_setup_road(&mut self, player: PlayerId, edge: EdgeId) -> Vec<Event> {
        let mut events = self.place_road(player, edge);
        self.pass_setup_turn();
        events.push(Event::TurnStarted {
            player: self.active,
            phase: self.phase,
        });
        events
    }

    /// Puts one of `player`'s settlements on `corner`, which may break another player's
    /// road and move Longest Road.
    fn place_settlement(&mut self, player: PlayerId, corner: CornerId) -> Vec<Event> {
        let building = Building {
            owner: player,
            kind: BuildingKind::Settlement,
        };
        self.buildings.insert(corner, building);
        self.players[player.index()].pieces.settlements -= 1;
        let mut events = vec![Event::SettlementPlaced { player, corner }];
        events.extend(self.update_longest_road());
        events
    }

    /// Puts one of `player`'s roads on `edge`, which may move Longest Road.
    fn place_road(&mut self, player: PlayerId, edge: EdgeId) -> Vec<Event> {
        self.roads.insert(edge, player);
        self.players[player.index()].pieces.roads -= 1;
        let mut events = vec![Event::RoadPlaced { player, edge }];
        events.extend(self.update_longest_road());
        events
    }

    /// Pays one resource from each producing tile around a second setup settlement.
    /// The desert produces nothing.
    fn pay_second_settlement(&mut self, player: PlayerId, corner: CornerId) -> Vec<Event> {
        let mut events = Vec::new();
        for &tile in self.grid.corner_tiles(corner) {
            let Some(resource) = self.board.tile(tile).terrain.resource() else {
                continue;
            };
            // Setup pays at most 12 cards of a resource, so the bank of 19 always has it.
            self.bank.remove(resource, 1);
            self.players[player.index()].hand.add(resource, 1);
            events.push(Event::ResourceGranted {
                player,
                resource,
                count: 1,
                tile,
            });
        }
        events
    }

    /// Moves setup on after a road, in snake order: forward through the seats, then back
    /// from the last seat to the first, who then rolls.
    fn pass_setup_turn(&mut self) {
        let first = PlayerId(0);
        let last = PlayerId::from_index(self.players.len() - 1);
        match self.phase {
            Phase::SetupForward(_) => {
                if self.active == last {
                    // The last player places again, starting the reverse round.
                    self.phase = Phase::SetupReverse(SetupStep::Settlement);
                } else {
                    self.active = PlayerId(self.active.0 + 1);
                    self.phase = Phase::SetupForward(SetupStep::Settlement);
                }
            }
            Phase::SetupReverse(_) => {
                if self.active == first {
                    self.phase = Phase::Roll;
                } else {
                    self.active = PlayerId(self.active.0 - 1);
                    self.phase = Phase::SetupReverse(SetupStep::Settlement);
                }
            }
            _ => unreachable!("setup turns only pass during setup"),
        }
    }

    /// The corners one edge away from `corner`.
    fn neighbouring_corners(&self, corner: CornerId) -> Vec<CornerId> {
        let mut neighbours = Vec::new();
        for &edge in self.grid.corner_edges(corner) {
            let [a, b] = self.grid.edge_corners(edge);
            neighbours.push(if a == corner { b } else { a });
        }
        neighbours
    }
}

/// A game takes 2 to 4 players, each with a different color.
fn check_colors(colors: &[PlayerColor]) -> Result<(), NewGameError> {
    if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&colors.len()) {
        return Err(NewGameError::PlayerCount(colors.len()));
    }
    for (seat, color) in colors.iter().enumerate() {
        if colors[..seat].contains(color) {
            return Err(NewGameError::DuplicateColor(*color));
        }
    }
    Ok(())
}

mod development;
mod longest_road;
mod player_trade;
mod progress;
mod robber;
mod roll_counts;
mod trade;
mod turn;

use development::ResumePhase;
pub use development::{
    DevelopmentCard, HeldDevelopmentCard, Knight, DEVELOPMENT_COST, LARGEST_ARMY_MIN_KNIGHTS,
    LARGEST_ARMY_POINTS,
};
pub use longest_road::{LONGEST_ROAD_MIN_LENGTH, LONGEST_ROAD_POINTS};
pub use player_trade::{TradeAnswer, TradeAnswers, TradeOffer};
pub use progress::{ROAD_BUILDING_ROADS, YEAR_OF_PLENTY_CARDS};
pub use roll_counts::{RollCount, RollCounts};
pub use trade::{TradeRatios, BANK_RATIO};

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
