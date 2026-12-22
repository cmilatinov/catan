//! Pick points on the tabletop, highlight where the rules allow a piece, and show the
//! pieces the rules placed.

use std::collections::BTreeMap;

use calyx_engine::assets::material::Material;
use calyx_engine::assets::mesh::Mesh;
use calyx_engine::assets::AssetRef;
use calyx_engine::component::{ComponentID, ComponentTransform};
use calyx_engine::input::Input;
use calyx_engine::math::Transform;
use calyx_engine::render::Ray;
use calyx_engine::scene::{GameObject, Scene};
use nalgebra::UnitQuaternion;
use nalgebra_glm::vec2;

use crate::rules::{
    Action, Building, BuildingKind, CornerId, EdgeId, Event, GameState, HexGrid, Phase, PlanePoint,
    PlayerColour, PlayerId, SetupStep,
};

use super::animation::PieceDrop;
use super::{
    model_transform, BoardView, Finish, Maps, ViewResult, PIECE_SCALE, TILE_RADIUS, TILE_TOP,
};

pub(super) const PLACE_ACTION: &str = "place_piece";
const PICK_RADIUS: f32 = TILE_RADIUS * 0.25;
/// The maps every wooden piece shares: they carry the paint's tone, and the material tints it.
pub(super) const PIECE_MAPS: Maps<'static> = Maps {
    base_colour: Some("textures/pieces_base"),
    normal: Some("textures/pieces_normal"),
    roughness: Some("textures/pieces_roughness"),
};

/// The piece the active player is placing: in setup the rules decide it, in the main
/// phase the player picks it with a build button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Placement {
    Road,
    Settlement,
    City,
}

impl Placement {
    /// What the active player places now, given the piece picked to build, if any: the
    /// rules' choice in setup and while placing free roads, the player's in the main phase.
    pub(super) fn current(state: &GameState, build: Option<Placement>) -> Option<Self> {
        match state.phase() {
            Phase::SetupForward(step) | Phase::SetupReverse(step) => Some(match step {
                SetupStep::Settlement => Placement::Settlement,
                SetupStep::Road { .. } => Placement::Road,
            }),
            Phase::Main => build,
            Phase::RoadBuilding { .. } => Some(Placement::Road),
            Phase::Roll
            | Phase::Robber(_)
            | Phase::TradeResponse { .. }
            | Phase::GameOver { .. } => None,
        }
    }

    /// Where the rules let the active player place this piece now. Outside setup this
    /// is empty unless the player can also pay for the piece and has one left.
    pub(super) fn legal_spots(self, state: &GameState) -> Vec<Spot> {
        match self {
            Placement::Road => state.legal_edges().into_iter().map(Spot::Edge).collect(),
            Placement::Settlement => state
                .legal_corners()
                .into_iter()
                .map(Spot::Corner)
                .collect(),
            Placement::City => state
                .legal_city_corners()
                .into_iter()
                .map(Spot::Corner)
                .collect(),
        }
    }

    /// Whether the active player may build this piece now.
    pub(super) fn can_build(self, state: &GameState) -> bool {
        state.phase() == Phase::Main && !self.legal_spots(state).is_empty()
    }

    /// The spot under `point`, if `point` is close enough to one.
    fn pick(self, grid: &HexGrid, point: PlanePoint) -> Option<Spot> {
        let spot = match self {
            Placement::Road => Spot::Edge(grid.nearest_edge(point, TILE_RADIUS)),
            Placement::Settlement | Placement::City => {
                Spot::Corner(grid.nearest_corner(point, TILE_RADIUS))
            }
        };
        (spot.position(grid).distance_squared(point) <= PICK_RADIUS.powi(2)).then_some(spot)
    }

    /// The highlight on `spot`: a peg on a free corner, a disc around a settlement that can
    /// become a city, a bar along an edge.
    fn hint_transform(self, spot: Spot, grid: &HexGrid) -> Transform {
        let mut transform = model_transform(spot.position(grid), TILE_TOP, TILE_RADIUS * 0.18);
        match (self, spot) {
            (_, Spot::Edge(edge)) => {
                transform.rotation = edge_rotation(grid, edge);
                transform.scale.x = TILE_RADIUS * 0.50;
                transform.scale.y = TILE_RADIUS * 0.045;
                transform.scale.z = TILE_RADIUS * 0.15;
            }
            (Placement::City, Spot::Corner(_)) => {
                transform.scale.x = TILE_RADIUS * 0.42;
                transform.scale.y = TILE_RADIUS * 0.03;
                transform.scale.z = TILE_RADIUS * 0.42;
            }
            (Placement::Road | Placement::Settlement, Spot::Corner(_)) => {}
        }
        transform.position.y += transform.scale.y * 0.50 + 0.014;
        transform
    }

    /// The action placing this piece on the spot under `point`, when the rules allow it.
    pub(super) fn action_at(self, state: &GameState, point: PlanePoint) -> Option<Action> {
        let spot = self.pick(state.grid(), point)?;
        self.action(state, spot)
            .filter(|action| state.check(action).is_ok())
    }

    /// The action placing this piece on `spot`: a build in the main phase, a free
    /// placement in setup or from a road building card.
    fn action(self, state: &GameState, spot: Spot) -> Option<Action> {
        let player = state.active_player();
        let free = state.phase() != Phase::Main;
        Some(match (self, spot) {
            (Placement::Road, Spot::Edge(edge)) if free => Action::place_road(player, edge),
            (Placement::Road, Spot::Edge(edge)) => Action::build_road(player, edge),
            (Placement::Settlement, Spot::Corner(corner)) if free => {
                Action::place_settlement(player, corner)
            }
            (Placement::Settlement, Spot::Corner(corner)) => {
                Action::build_settlement(player, corner)
            }
            (Placement::City, Spot::Corner(corner)) => Action::build_city(player, corner),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spot {
    Corner(CornerId),
    Edge(EdgeId),
}

impl Spot {
    fn index(self) -> usize {
        match self {
            Self::Corner(corner) => corner.index(),
            Self::Edge(edge) => edge.index(),
        }
    }

    fn position(self, grid: &HexGrid) -> PlanePoint {
        match self {
            Self::Corner(corner) => grid.corner_position(corner, TILE_RADIUS),
            Self::Edge(edge) => grid.edge_position(edge, TILE_RADIUS),
        }
    }

    fn piece_transform(self, grid: &HexGrid) -> Transform {
        let mut transform = model_transform(self.position(grid), TILE_TOP, PIECE_SCALE);
        if let Self::Edge(edge) = self {
            transform.rotation = edge_rotation(grid, edge);
        }
        transform
    }
}

fn edge_rotation(grid: &HexGrid, edge: EdgeId) -> UnitQuaternion<f32> {
    let [a, b] = grid
        .edge_corners(edge)
        .map(|id| grid.corner_position(id, TILE_RADIUS));
    UnitQuaternion::from_euler_angles(0.0, (a.z - b.z).atan2(b.x - a.x), 0.0)
}

pub(super) fn pick_pointer(scene: &Scene, board: GameObject, input: &Input) -> Option<PlanePoint> {
    let rect = input.surface_rect()?;
    let cursor = input.pointer_pos()?;
    if !rect.contains(cursor) || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    let (object, camera) = scene.main_camera()?;
    let ray = camera.camera(rect.aspect_ratio()).screen_ray(
        &scene.world_transform(object),
        vec2(cursor.x - rect.min.x, cursor.y - rect.min.y),
        vec2(rect.width(), rect.height()),
    )?;
    plane_hit(ray, scene.world_transform(board))
}

fn plane_hit(ray: Ray, board: Transform) -> Option<PlanePoint> {
    let origin = board.inverse_transform_position(&ray.origin);
    let direction = board.inverse_transform_direction(&ray.direction);
    if direction.y >= -f32::EPSILON {
        return None;
    }
    let distance = (TILE_TOP - origin.y) / direction.y;
    if !distance.is_finite() || distance < 0.0 {
        return None;
    }
    let point = origin + direction * distance;
    Some(PlanePoint::new(point.x, point.z))
}

struct PlayerMaterials {
    piece: AssetRef<Material>,
    hint: AssetRef<Material>,
}

impl PlayerMaterials {
    fn new(view: &BoardView<'_>, colour: PlayerColour) -> ViewResult<Self> {
        let tints = PlayerTints::of(colour);
        Ok(Self {
            piece: view.material(
                &format!("piece_{colour:?}"),
                PIECE_MAPS,
                tints.piece,
                Finish::Mapped,
            )?,
            hint: view.material(
                &format!("setup_hint_{colour:?}"),
                Maps::default(),
                tints.hint,
                Finish::Matte,
            )?,
        })
    }
}

/// The pieces on the board and the highlights of where the next one may go.
pub(super) struct BoardPieces {
    settlement: AssetRef<Mesh>,
    city: AssetRef<Mesh>,
    road: AssetRef<Mesh>,
    corner_hint: AssetRef<Mesh>,
    edge_hint: AssetRef<Mesh>,
    materials: Vec<PlayerMaterials>,
    /// The settlement or city object on each corner that has one.
    buildings: BTreeMap<CornerId, GameObject>,
    hints: Option<GameObject>,
    /// The pieces still dropping into place.
    drops: Vec<Dropping>,
}

/// A piece to place: its model, name, material and where it comes to rest.
struct Piece {
    mesh: AssetRef<Mesh>,
    name: String,
    rest: Transform,
    material: AssetRef<Material>,
}

/// A placed piece on its way down to its spot.
struct Dropping {
    object: GameObject,
    drop: PieceDrop,
}

impl BoardPieces {
    /// The pieces `state` already has on the board, at rest on their spots.
    pub(super) fn new(view: &mut BoardView<'_>, state: &GameState) -> ViewResult<Self> {
        let assets = view.registries.assets();
        let mut pieces = Self {
            settlement: Some(assets.load("models/settlement")?).into(),
            city: Some(assets.load("models/city")?).into(),
            road: Some(assets.load("models/road")?).into(),
            corner_hint: Some(assets.cylinder()?).into(),
            edge_hint: Some(assets.cube()?).into(),
            materials: state
                .players()
                .iter()
                .map(|player| PlayerMaterials::new(view, player.colour))
                .collect::<ViewResult<_>>()?,
            buildings: BTreeMap::new(),
            hints: None,
            drops: Vec::new(),
        };
        pieces.show_placed(view, state);
        Ok(pieces)
    }

    fn show_placed(&mut self, view: &mut BoardView<'_>, state: &GameState) {
        let grid = state.grid();
        for corner in grid.corners() {
            if let Some(building) = state.building(corner) {
                self.show_building(view, grid, corner, building);
            }
        }
        for edge in grid.edges() {
            if let Some(player) = state.road(edge) {
                self.show_road(view, grid, player, edge);
            }
        }
        self.animate(view.scene, f32::INFINITY);
    }

    /// Adds the pieces `events` placed to the board, each dropping into place; a city
    /// replaces its settlement.
    pub(super) fn show(&mut self, view: &mut BoardView<'_>, grid: &HexGrid, events: &[Event]) {
        for event in events {
            match *event {
                Event::SettlementPlaced { player, corner } => {
                    let kind = BuildingKind::Settlement;
                    let building = Building {
                        owner: player,
                        kind,
                    };
                    self.show_building(view, grid, corner, building);
                }
                Event::CityPlaced { player, corner } => {
                    let kind = BuildingKind::City;
                    let building = Building {
                        owner: player,
                        kind,
                    };
                    self.show_building(view, grid, corner, building);
                }
                Event::RoadPlaced { player, edge } => self.show_road(view, grid, player, edge),
                _ => {}
            }
        }
    }

    fn show_road(
        &mut self,
        view: &mut BoardView<'_>,
        grid: &HexGrid,
        player: PlayerId,
        edge: EdgeId,
    ) {
        let piece = Piece {
            mesh: self.road.clone(),
            name: format!("Road {}", edge.index() + 1),
            rest: Spot::Edge(edge).piece_transform(grid),
            material: self.materials[player.index()].piece.clone(),
        };
        self.drop_in(view, piece);
    }

    fn show_building(
        &mut self,
        view: &mut BoardView<'_>,
        grid: &HexGrid,
        corner: CornerId,
        building: Building,
    ) {
        if let Some(previous) = self.buildings.remove(&corner) {
            self.drops.retain(|dropping| dropping.object != previous);
            view.scene.delete(previous);
        }
        let (mesh, kind) = match building.kind {
            BuildingKind::City => (&self.city, "City"),
            BuildingKind::Settlement => (&self.settlement, "Settlement"),
        };
        let piece = Piece {
            mesh: mesh.clone(),
            name: format!("{kind} {}", corner.index() + 1),
            rest: Spot::Corner(corner).piece_transform(grid),
            material: self.materials[building.owner.index()].piece.clone(),
        };
        let object = self.drop_in(view, piece);
        self.buildings.insert(corner, object);
    }

    /// Places `piece` above its spot, to drop onto it over the next frames.
    fn drop_in(&mut self, view: &mut BoardView<'_>, piece: Piece) -> GameObject {
        let drop = PieceDrop::new(piece.rest);
        let object = view.place(piece.mesh, piece.name, drop.pose(), piece.material);
        self.drops.push(Dropping { object, drop });
        object
    }

    /// Moves the dropping pieces `seconds` on; a piece that came to rest stops moving.
    pub(super) fn animate(&mut self, scene: &mut Scene, seconds: f32) {
        for dropping in &mut self.drops {
            dropping.drop.tween.advance(seconds);
            let pose = dropping.drop.pose();
            scene.write_component::<ComponentTransform, _>(dropping.object, |component| {
                component.transform = pose;
            });
        }
        self.drops
            .retain(|dropping| !dropping.drop.tween.finished());
    }

    /// Highlights the legal spots for `placement`, or nothing without one.
    pub(super) fn refresh_hints(
        &mut self,
        view: &mut BoardView<'_>,
        state: &GameState,
        placement: Option<Placement>,
    ) {
        if let Some(previous) = self.hints.take() {
            view.scene.delete(previous);
        }
        let Some(placement) = placement else {
            return;
        };
        let (mesh, name) = match placement {
            Placement::Road => (&self.edge_hint, "Legal edge"),
            Placement::Settlement | Placement::City => (&self.corner_hint, "Legal corner"),
        };
        let root = view.scene.create(
            Some(ComponentID {
                name: "Placement choices".into(),
                ..Default::default()
            }),
            Some(view.root),
        );
        let mut hints = BoardView {
            scene: view.scene,
            registries: view.registries,
            root,
        };
        let material = &self.materials[state.active_player().index()].hint;
        for spot in placement.legal_spots(state) {
            hints.place(
                mesh.clone(),
                format!("{name} {}", spot.index() + 1),
                placement.hint_transform(spot, state.grid()),
                material.clone(),
            );
        }
        self.hints = Some(root);
    }
}

/// A player's colour, linear, as their pieces and the highlights of their choices show it.
struct PlayerTints {
    piece: [f32; 4],
    hint: [f32; 4],
}

impl PlayerTints {
    fn of(colour: PlayerColour) -> Self {
        match colour {
            PlayerColour::Red => Self {
                piece: [0.95, 0.018, 0.022, 1.0],
                hint: [1.0, 0.11, 0.12, 1.0],
            },
            PlayerColour::Blue => Self {
                piece: [0.014, 0.21, 0.95, 1.0],
                hint: [0.16, 0.46, 1.0, 1.0],
            },
            PlayerColour::Green => Self {
                piece: [0.03, 0.50, 0.05, 1.0],
                hint: [0.26, 0.93, 0.13, 1.0],
            },
            PlayerColour::Orange => Self {
                piece: [1.0, 0.32, 0.014, 1.0],
                hint: [1.0, 0.43, 0.04, 1.0],
            },
            PlayerColour::Purple => Self {
                piece: [0.34, 0.045, 0.82, 1.0],
                hint: [0.72, 0.25, 1.0, 1.0],
            },
        }
    }
}

#[cfg(test)]
mod tests;
