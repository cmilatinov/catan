//! The game state and the actions that change it.
//!
//! [`GameState::apply`] is the single entry point. It checks an [`Action`] against the
//! rules, then either changes the state and returns what happened as [`Event`]s, or returns
//! a [`Rejection`] naming the broken rule and leaves the state as it was. The queries
//! [`GameState::legal_corners`] and [`GameState::legal_edges`] tell a UI where the active
//! player may place a piece.
//!
//! The state holds the seeded generator the board was drawn from, so a seed and an action
//! list replay a whole game.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::board::{Board, Resource};
use super::hex::{CornerId, EdgeId, HexGrid, TileId};
use super::rng::{Rng, Seed};

/// The fewest players a game takes.
pub const MIN_PLAYERS: usize = 3;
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

/// The five player colours, named after the colour art.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PlayerColour {
    Red,
    Blue,
    Green,
    Orange,
    Purple,
}

impl PlayerColour {
    pub const ALL: [PlayerColour; 5] = [
        PlayerColour::Red,
        PlayerColour::Blue,
        PlayerColour::Green,
        PlayerColour::Orange,
        PlayerColour::Purple,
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

/// One player's colour, hand and unplaced pieces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub colour: PlayerColour,
    pub hand: ResourceCounts,
    pub pieces: Pieces,
}

/// What stands on a corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingKind {
    Settlement,
    City,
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

/// Where the game is. Later rules add the robber, main and game-over phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// The first round of setup, in turn order.
    SetupForward(SetupStep),
    /// The second round of setup, in reverse turn order. Its settlements pay out.
    SetupReverse(SetupStep),
    /// The active player rolls the dice.
    Roll,
}

impl Phase {
    /// The setup step, or `None` once setup is over.
    pub fn setup_step(self) -> Option<SetupStep> {
        match self {
            Phase::SetupForward(step) | Phase::SetupReverse(step) => Some(step),
            Phase::Roll => None,
        }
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
    /// Place a road during setup.
    PlaceRoad { edge: EdgeId },
}

impl Action {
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
}

/// Something that happened as the result of an action, for the UI to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    SettlementPlaced {
        player: PlayerId,
        corner: CornerId,
    },
    RoadPlaced {
        player: PlayerId,
        edge: EdgeId,
    },
    /// The bank paid `player` one `resource` for the tile `tile`.
    ResourceGranted {
        player: PlayerId,
        resource: Resource,
        tile: TileId,
    },
    /// `player` is now the active player, in `phase`.
    TurnStarted {
        player: PlayerId,
        phase: Phase,
    },
}

/// Why an action was refused. The state is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rejection {
    /// The action names a player who is not in the game.
    UnknownPlayer,
    /// It is `active`'s turn, not the acting player's.
    NotYourTurn { active: PlayerId },
    /// The action is not allowed in the current phase.
    WrongPhase { phase: Phase },
    /// The corner is not on the board.
    UnknownCorner,
    /// The edge is not on the board.
    UnknownEdge,
    /// A building already stands on the corner.
    CornerOccupied,
    /// The distance rule: a building stands on a neighbouring corner.
    TooCloseToBuilding { neighbour: CornerId },
    /// A road already lies on the edge.
    EdgeOccupied,
    /// A setup road must touch the settlement placed just before it.
    RoadNotAttached { settlement: CornerId },
    /// The player has no settlements left.
    NoSettlementsLeft,
    /// The player has no roads left.
    NoRoadsLeft,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
        }
    }
}

impl std::error::Error for Rejection {}

/// Why a new game could not be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewGameError {
    /// A game takes 3 or 4 players.
    PlayerCount(usize),
    /// Two players picked the same colour.
    DuplicateColour(PlayerColour),
}

impl fmt::Display for NewGameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NewGameError::PlayerCount(count) => write!(
                f,
                "a game takes {MIN_PLAYERS} to {MAX_PLAYERS} players, not {count}"
            ),
            NewGameError::DuplicateColour(colour) => write!(f, "two players picked {colour:?}"),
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
}

impl GameState {
    /// A new game for one player per colour, in seat order, on a board drawn from `seed`.
    /// The first player starts setup.
    pub fn new(colours: &[PlayerColour], seed: Seed) -> Result<Self, NewGameError> {
        check_colours(colours)?;

        let grid = HexGrid::standard();
        let mut rng = Rng::new(seed);
        let board = Board::generate(&grid, &mut rng);
        let players = colours
            .iter()
            .map(|&colour| Player {
                colour,
                hand: ResourceCounts::default(),
                pieces: Pieces::full(),
            })
            .collect();

        Ok(Self {
            grid,
            seed,
            rng,
            board,
            players,
            bank: ResourceCounts::uniform(BANK_PER_RESOURCE),
            buildings: BTreeMap::new(),
            roads: BTreeMap::new(),
            phase: Phase::SetupForward(SetupStep::Settlement),
            active: PlayerId(0),
        })
    }

    pub fn grid(&self) -> &HexGrid {
        &self.grid
    }

    pub fn seed(&self) -> Seed {
        self.seed
    }

    /// The generator later random draws (dice, steals) come from.
    pub fn rng(&self) -> &Rng {
        &self.rng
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

    /// The corners where the active player may place a settlement now.
    pub fn legal_corners(&self) -> Vec<CornerId> {
        self.grid
            .corners()
            .filter(|&corner| self.check_settlement(self.active, corner).is_ok())
            .collect()
    }

    /// The edges where the active player may place a road now.
    pub fn legal_edges(&self) -> Vec<EdgeId> {
        self.grid
            .edges()
            .filter(|&edge| self.check_road(self.active, edge).is_ok())
            .collect()
    }

    /// Applies `action`. On success the state changes and the events say how; on rejection
    /// the state is unchanged, because every rule is checked before anything changes.
    pub fn apply(&mut self, action: &Action) -> Result<Vec<Event>, Rejection> {
        match action.kind {
            ActionKind::PlaceSettlement { corner } => {
                self.check_settlement(action.player, corner)?;
                Ok(self.place_settlement(action.player, corner))
            }
            ActionKind::PlaceRoad { edge } => {
                self.check_road(action.player, edge)?;
                Ok(self.place_road(action.player, edge))
            }
        }
    }

    fn check_turn(&self, player: PlayerId) -> Result<(), Rejection> {
        if player.index() >= self.players.len() {
            return Err(Rejection::UnknownPlayer);
        }
        if player != self.active {
            return Err(Rejection::NotYourTurn {
                active: self.active,
            });
        }
        Ok(())
    }

    fn check_settlement(&self, player: PlayerId, corner: CornerId) -> Result<(), Rejection> {
        self.check_turn(player)?;
        if self.phase.setup_step() != Some(SetupStep::Settlement) {
            return Err(Rejection::WrongPhase { phase: self.phase });
        }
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
        if self.player(player).pieces.settlements == 0 {
            return Err(Rejection::NoSettlementsLeft);
        }
        Ok(())
    }

    fn check_road(&self, player: PlayerId, edge: EdgeId) -> Result<(), Rejection> {
        self.check_turn(player)?;
        let Some(SetupStep::Road { settlement }) = self.phase.setup_step() else {
            return Err(Rejection::WrongPhase { phase: self.phase });
        };
        if edge.index() >= self.grid.edge_count() {
            return Err(Rejection::UnknownEdge);
        }
        if self.roads.contains_key(&edge) {
            return Err(Rejection::EdgeOccupied);
        }
        if !self.grid.edge_corners(edge).contains(&settlement) {
            return Err(Rejection::RoadNotAttached { settlement });
        }
        if self.player(player).pieces.roads == 0 {
            return Err(Rejection::NoRoadsLeft);
        }
        Ok(())
    }

    /// Places a checked setup settlement; the player places a road touching it next.
    fn place_settlement(&mut self, player: PlayerId, corner: CornerId) -> Vec<Event> {
        let building = Building {
            owner: player,
            kind: BuildingKind::Settlement,
        };
        self.buildings.insert(corner, building);
        self.players[player.index()].pieces.settlements -= 1;
        let mut events = vec![Event::SettlementPlaced { player, corner }];

        let road_step = SetupStep::Road { settlement: corner };
        match self.phase {
            Phase::SetupForward(_) => {
                self.phase = Phase::SetupForward(road_step);
            }
            Phase::SetupReverse(_) => {
                events.extend(self.pay_second_settlement(player, corner));
                self.phase = Phase::SetupReverse(road_step);
            }
            Phase::Roll => unreachable!("settlements are only placed during setup"),
        }
        events
    }

    /// Places a checked setup road, which ends the player's setup turn.
    fn place_road(&mut self, player: PlayerId, edge: EdgeId) -> Vec<Event> {
        self.roads.insert(edge, player);
        self.players[player.index()].pieces.roads -= 1;
        self.pass_setup_turn();
        vec![
            Event::RoadPlaced { player, edge },
            Event::TurnStarted {
                player: self.active,
                phase: self.phase,
            },
        ]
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
            Phase::Roll => unreachable!("roads are only placed during setup here"),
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

/// A game takes 3 or 4 players, each with a different colour.
fn check_colours(colours: &[PlayerColour]) -> Result<(), NewGameError> {
    if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&colours.len()) {
        return Err(NewGameError::PlayerCount(colours.len()));
    }
    for (seat, colour) in colours.iter().enumerate() {
        if colours[..seat].contains(colour) {
            return Err(NewGameError::DuplicateColour(*colour));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
