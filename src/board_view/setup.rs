//! Pick points on the tabletop and display setup choices returned by the rules.

use calyx_engine::assets::material::Material;
use calyx_engine::assets::mesh::Mesh;
use calyx_engine::assets::AssetRef;
use calyx_engine::component::ComponentID;
use calyx_engine::input::Input;
use calyx_engine::math::Transform;
use calyx_engine::render::Ray;
use calyx_engine::scene::{GameObject, Scene};
use nalgebra::UnitQuaternion;
use nalgebra_glm::vec2;

use crate::rules::{
    Action, ActionKind, CornerId, EdgeId, GameState, HexGrid, Phase, PlanePoint, PlayerColour,
    PlayerId, SetupStep,
};

use super::{model_transform, BoardView, ViewResult, TILE_RADIUS, TILE_TOP};

pub(super) const PLACE_ACTION: &str = "place_setup_piece";
const PICK_RADIUS: f32 = TILE_RADIUS * 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Corner(CornerId),
    Edge(EdgeId),
}

impl Spot {
    fn action(self, player: PlayerId) -> Action {
        let kind = match self {
            Self::Corner(corner) => ActionKind::PlaceSettlement { corner },
            Self::Edge(edge) => ActionKind::PlaceRoad { edge },
        };
        Action { player, kind }
    }

    fn position(self, grid: &HexGrid) -> PlanePoint {
        match self {
            Self::Corner(corner) => grid.corner_position(corner, TILE_RADIUS),
            Self::Edge(edge) => grid.edge_position(edge, TILE_RADIUS),
        }
    }

    fn transform(self, grid: &HexGrid, marker: bool) -> Transform {
        let mut transform = model_transform(self.position(grid), TILE_TOP, 1.0);
        match self {
            Self::Corner(_) if marker => transform.scale.fill(TILE_RADIUS * 0.18),
            Self::Corner(_) => transform.scale.fill(TILE_RADIUS * 0.078),
            Self::Edge(edge) => {
                let [a, b] = grid
                    .edge_corners(edge)
                    .map(|id| grid.corner_position(id, TILE_RADIUS));
                let yaw = (a.z - b.z).atan2(b.x - a.x);
                transform.rotation = UnitQuaternion::from_euler_angles(0.0, yaw, 0.0);
                if marker {
                    transform.scale.x = TILE_RADIUS * 0.50;
                    transform.scale.y = TILE_RADIUS * 0.045;
                    transform.scale.z = TILE_RADIUS * 0.15;
                } else {
                    // The source road runs along X and is 1.2 metres long.
                    transform.scale.fill(TILE_RADIUS * 0.83 / 1.2);
                }
            }
        }
        if marker {
            transform.position.y += transform.scale.y * 0.50 + 0.014;
        }
        transform
    }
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

fn setup_step(state: &GameState) -> Option<SetupStep> {
    match state.phase() {
        Phase::SetupForward(step) | Phase::SetupReverse(step) => Some(step),
        _ => None,
    }
}

fn pick_spot(state: &GameState, point: PlanePoint) -> Option<Spot> {
    let grid = state.grid();
    let spot = match setup_step(state)? {
        SetupStep::Settlement => Spot::Corner(grid.nearest_corner(point, TILE_RADIUS)),
        SetupStep::Road { .. } => Spot::Edge(grid.nearest_edge(point, TILE_RADIUS)),
    };
    (spot.position(grid).distance_squared(point) <= PICK_RADIUS.powi(2)).then_some(spot)
}

struct PlayerMaterials {
    piece: AssetRef<Material>,
    hint: AssetRef<Material>,
}

pub(super) struct SetupPieces {
    settlement: AssetRef<Mesh>,
    road: AssetRef<Mesh>,
    corner_hint: AssetRef<Mesh>,
    edge_hint: AssetRef<Mesh>,
    materials: Vec<PlayerMaterials>,
    hints: Option<GameObject>,
}

impl SetupPieces {
    pub(super) fn new(view: &mut BoardView<'_>, state: &GameState) -> ViewResult<Self> {
        let assets = view.registries.assets();
        let mut setup = Self {
            settlement: Some(assets.load("models/settlement")?).into(),
            road: Some(assets.load("models/road")?).into(),
            corner_hint: Some(assets.cylinder()?).into(),
            edge_hint: Some(assets.cube()?).into(),
            materials: state
                .players()
                .iter()
                .map(|player| {
                    let (texture, tint) = colour_style(player.colour);
                    Ok(PlayerMaterials {
                        piece: view.material(texture, Some(texture), [1.0; 4])?,
                        hint: view.material(&format!("setup_hint_{texture}"), None, tint)?,
                    })
                })
                .collect::<ViewResult<_>>()?,
            hints: None,
        };
        setup.refresh_hints(view, state);
        Ok(setup)
    }

    pub(super) fn place_at(
        &mut self,
        view: &mut BoardView<'_>,
        state: &mut GameState,
        point: PlanePoint,
    ) {
        let Some(spot) = pick_spot(state, point) else {
            return;
        };
        let player = state.active_player();
        if state.apply(&spot.action(player)).is_err() {
            return;
        }
        let (mesh, name) = match spot {
            Spot::Corner(corner) => (
                &self.settlement,
                format!("Settlement {}", corner.index() + 1),
            ),
            Spot::Edge(edge) => (&self.road, format!("Road {}", edge.index() + 1)),
        };
        view.place(
            mesh.clone(),
            name,
            spot.transform(state.grid(), false),
            self.materials[player.index()].piece.clone(),
        );
        self.refresh_hints(view, state);
    }

    fn refresh_hints(&mut self, view: &mut BoardView<'_>, state: &GameState) {
        if let Some(previous) = self.hints.take() {
            view.scene.delete(previous);
        }
        let Some(step) = setup_step(state) else {
            return;
        };
        let (mesh, name, spots) = match step {
            SetupStep::Settlement => (
                &self.corner_hint,
                "Legal corner",
                state
                    .legal_corners()
                    .into_iter()
                    .map(Spot::Corner)
                    .collect::<Vec<_>>(),
            ),
            SetupStep::Road { .. } => (
                &self.edge_hint,
                "Legal edge",
                state
                    .legal_edges()
                    .into_iter()
                    .map(Spot::Edge)
                    .collect::<Vec<_>>(),
            ),
        };
        let root = view.scene.create(
            Some(ComponentID {
                name: "Setup choices".into(),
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
        for spot in spots {
            let index = match spot {
                Spot::Corner(id) => id.index(),
                Spot::Edge(id) => id.index(),
            };
            hints.place(
                mesh.clone(),
                format!("{name} {}", index + 1),
                spot.transform(state.grid(), true),
                material.clone(),
            );
        }
        self.hints = Some(root);
    }
}

fn colour_style(colour: PlayerColour) -> (&'static str, [f32; 4]) {
    match colour {
        PlayerColour::Red => ("color_red", [1.0, 0.11, 0.12, 1.0]),
        PlayerColour::Blue => ("color_blue", [0.16, 0.46, 1.0, 1.0]),
        PlayerColour::Green => ("color_green", [0.26, 0.93, 0.13, 1.0]),
        PlayerColour::Orange => ("color_orange", [1.0, 0.43, 0.04, 1.0]),
        PlayerColour::Purple => ("color_purple", [0.72, 0.25, 1.0, 1.0]),
    }
}
