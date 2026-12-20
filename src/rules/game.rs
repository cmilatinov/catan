//! The game state and the actions that change it.
//!
//! [`GameState::apply`] is the single entry point: it checks an [`Action`] against the
//! rules and either changes the state and returns what happened as [`Event`]s, or returns
//! a [`Rejection`] naming the broken rule and leaves the state as it was. Queries such as
//! [`GameState::legal_corners`] tell a UI where the active player may place a piece.
//!
//! The state holds the seeded generator the board was drawn from, so a seed and an action
//! list replay a whole game.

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
pub const ROADS_PER_PLAYER: u8 = 15;
/// Settlements each player starts with.
pub const SETTLEMENTS_PER_PLAYER: u8 = 5;
/// Cities each player starts with.
pub const CITIES_PER_PLAYER: u8 = 4;
/// Cards of each resource the bank starts with.
pub const BANK_PER_RESOURCE: u8 = 19;

/// A player, by seat: the index into [`GameState::players`], which is also turn order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlayerId(pub u8);

impl PlayerId {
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

/// A count of each resource: a player's hand or the bank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ResourceCounts([u8; 5]);

impl ResourceCounts {
    /// `count` of every resource.
    pub fn uniform(count: u8) -> Self {
        Self([count; 5])
    }

    pub fn get(&self, resource: Resource) -> u8 {
        self.0[resource_index(resource)]
    }

    pub fn add(&mut self, resource: Resource, count: u8) {
        self.0[resource_index(resource)] += count;
    }

    /// # Panics
    /// If there are fewer than `count` of `resource`.
    pub fn remove(&mut self, resource: Resource, count: u8) {
        let slot = &mut self.0[resource_index(resource)];
        *slot = slot
            .checked_sub(count)
            .expect("cannot remove more cards than there are");
    }

    /// The number of cards of every resource together.
    pub fn total(&self) -> u32 {
        self.0.iter().map(|&n| u32::from(n)).sum()
    }
}

fn resource_index(resource: Resource) -> usize {
    match resource {
        Resource::Wood => 0,
        Resource::Wheat => 1,
        Resource::Sheep => 2,
        Resource::Brick => 3,
        Resource::Stone => 4,
    }
}

/// The pieces a player has not placed yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pieces {
    pub roads: u8,
    pub settlements: u8,
    pub cities: u8,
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
    /// A road touching the settlement just placed on `settlement`.
    Road {
        settlement: CornerId,
    },
}

/// Where the game is. Later rules add the robber, main and game-over phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// The first round of setup, in turn order.
    SetupForward(SetupStep),
    /// The second round of setup, in reverse turn order; its settlements pay out.
    SetupReverse(SetupStep),
    /// The active player rolls the dice.
    Roll,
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
    /// The bank paid `player` one `resource` from the tile `tile`.
    ResourceGranted {
        player: PlayerId,
        resource: Resource,
        tile: TileId,
    },
    /// `player` is now active, in `phase`.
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
            NewGameError::PlayerCount(n) => write!(
                f,
                "a game takes {MIN_PLAYERS} to {MAX_PLAYERS} players, not {n}"
            ),
            NewGameError::DuplicateColour(c) => write!(f, "two players picked {c:?}"),
        }
    }
}

impl std::error::Error for NewGameError {}

/// The whole game: board, players, bank, phase and the seeded generator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    /// Rebuilt on deserialization: it follows from the board radius and holds no state.
    #[serde(skip, default = "HexGrid::standard")]
    grid: HexGrid,
    seed: Seed,
    rng: Rng,
    board: Board,
    players: Vec<Player>,
    bank: ResourceCounts,
    /// Indexed by [`CornerId`].
    buildings: Vec<Option<Building>>,
    /// Indexed by [`EdgeId`]: the owner of the road on each edge.
    roads: Vec<Option<PlayerId>>,
    phase: Phase,
    active: PlayerId,
}

impl GameState {
    /// A new game for one player per colour, in seat order, on a board drawn from `seed`.
    /// The first player starts setup.
    pub fn new(colours: &[PlayerColour], seed: Seed) -> Result<Self, NewGameError> {
        if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&colours.len()) {
            return Err(NewGameError::PlayerCount(colours.len()));
        }
        for (i, colour) in colours.iter().enumerate() {
            if colours[..i].contains(colour) {
                return Err(NewGameError::DuplicateColour(*colour));
            }
        }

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
            buildings: vec![None; grid.corner_count()],
            roads: vec![None; grid.edge_count()],
            grid,
            seed,
            rng,
            board,
            players,
            bank: ResourceCounts::uniform(BANK_PER_RESOURCE),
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

    /// The generator every later random draw (dice, steals) comes from.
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
        self.buildings[corner.index()]
    }

    pub fn road(&self, edge: EdgeId) -> Option<PlayerId> {
        self.roads[edge.index()]
    }

    /// The corners where the active player may place a settlement now.
    pub fn legal_corners(&self) -> Vec<CornerId> {
        self.grid
            .corners()
            .filter(|&corner| {
                self.check(&Action::place_settlement(self.active, corner))
                    .is_ok()
            })
            .collect()
    }

    /// The edges where the active player may place a road now.
    pub fn legal_edges(&self) -> Vec<EdgeId> {
        self.grid
            .edges()
            .filter(|&edge| self.check(&Action::place_road(self.active, edge)).is_ok())
            .collect()
    }

    /// Applies `action`: on success the state changes and the events say how; on rejection
    /// the state is unchanged.
    pub fn apply(&mut self, action: &Action) -> Result<Vec<Event>, Rejection> {
        self.check(action)?;
        let player = action.player;
        let mut events = Vec::new();
        match action.kind {
            ActionKind::PlaceSettlement { corner } => {
                self.buildings[corner.index()] = Some(Building {
                    owner: player,
                    kind: BuildingKind::Settlement,
                });
                self.players[player.index()].pieces.settlements -= 1;
                events.push(Event::SettlementPlaced { player, corner });
                let road = SetupStep::Road { settlement: corner };
                self.phase = match self.phase {
                    Phase::SetupForward(_) => Phase::SetupForward(road),
                    Phase::SetupReverse(_) => {
                        self.grant_setup_resources(player, corner, &mut events);
                        Phase::SetupReverse(road)
                    }
                    Phase::Roll => unreachable!("checked: settlements are placed in setup"),
                };
            }
            ActionKind::PlaceRoad { edge } => {
                self.roads[edge.index()] = Some(player);
                self.players[player.index()].pieces.roads -= 1;
                events.push(Event::RoadPlaced { player, edge });
                self.end_setup_turn(&mut events);
            }
        }
        Ok(events)
    }

    /// Checks `action` against the rules without changing anything.
    fn check(&self, action: &Action) -> Result<(), Rejection> {
        let player = action.player;
        if player.index() >= self.players.len() {
            return Err(Rejection::UnknownPlayer);
        }
        if player != self.active {
            return Err(Rejection::NotYourTurn {
                active: self.active,
            });
        }
        match action.kind {
            ActionKind::PlaceSettlement { corner } => {
                let (Phase::SetupForward(SetupStep::Settlement)
                | Phase::SetupReverse(SetupStep::Settlement)) = self.phase
                else {
                    return Err(Rejection::WrongPhase { phase: self.phase });
                };
                if corner.index() >= self.grid.corner_count() {
                    return Err(Rejection::UnknownCorner);
                }
                if self.buildings[corner.index()].is_some() {
                    return Err(Rejection::CornerOccupied);
                }
                if let Some(neighbour) = self
                    .corner_neighbours(corner)
                    .find(|n| self.buildings[n.index()].is_some())
                {
                    return Err(Rejection::TooCloseToBuilding { neighbour });
                }
                if self.players[player.index()].pieces.settlements == 0 {
                    return Err(Rejection::NoSettlementsLeft);
                }
            }
            ActionKind::PlaceRoad { edge } => {
                let (Phase::SetupForward(SetupStep::Road { settlement })
                | Phase::SetupReverse(SetupStep::Road { settlement })) = self.phase
                else {
                    return Err(Rejection::WrongPhase { phase: self.phase });
                };
                if edge.index() >= self.grid.edge_count() {
                    return Err(Rejection::UnknownEdge);
                }
                if self.roads[edge.index()].is_some() {
                    return Err(Rejection::EdgeOccupied);
                }
                if !self.grid.edge_corners(edge).contains(&settlement) {
                    return Err(Rejection::RoadNotAttached { settlement });
                }
                if self.players[player.index()].pieces.roads == 0 {
                    return Err(Rejection::NoRoadsLeft);
                }
            }
        }
        Ok(())
    }

    /// The corners one edge away from `corner`.
    fn corner_neighbours(&self, corner: CornerId) -> impl Iterator<Item = CornerId> + '_ {
        self.grid.corner_edges(corner).iter().map(move |&edge| {
            let [a, b] = self.grid.edge_corners(edge);
            if a == corner {
                b
            } else {
                a
            }
        })
    }

    /// Pays one resource from each producing tile around a second setup settlement.
    fn grant_setup_resources(
        &mut self,
        player: PlayerId,
        corner: CornerId,
        events: &mut Vec<Event>,
    ) {
        for &tile in self.grid.corner_tiles(corner) {
            let Some(resource) = self.board.tile(tile).terrain.resource() else {
                continue;
            };
            // Setup pays at most 12 of a resource, so the bank of 19 always has it.
            self.bank.remove(resource, 1);
            self.players[player.index()].hand.add(resource, 1);
            events.push(Event::ResourceGranted {
                player,
                resource,
                tile,
            });
        }
    }

    /// Passes setup on in snake order after a road: forward through the seats, then back
    /// from the last seat to the first, who then rolls.
    fn end_setup_turn(&mut self, events: &mut Vec<Event>) {
        let last = PlayerId(self.players.len() as u8 - 1);
        let settlement = SetupStep::Settlement;
        (self.active, self.phase) = match self.phase {
            Phase::SetupForward(_) if self.active == last => {
                (self.active, Phase::SetupReverse(settlement))
            }
            Phase::SetupForward(_) => {
                (PlayerId(self.active.0 + 1), Phase::SetupForward(settlement))
            }
            Phase::SetupReverse(_) if self.active == PlayerId(0) => (self.active, Phase::Roll),
            Phase::SetupReverse(_) => {
                (PlayerId(self.active.0 - 1), Phase::SetupReverse(settlement))
            }
            Phase::Roll => unreachable!("checked: roads are placed in setup"),
        };
        events.push(Event::TurnStarted {
            player: self.active,
            phase: self.phase,
        });
    }
}

#[cfg(test)]
mod tests;
