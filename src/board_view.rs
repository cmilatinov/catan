//! Board presentation for a scene whose controller is placed at tabletop height.

use calyx_engine::assets::material::{Material, MaterialTexture, ShaderVariableValue};
use calyx_engine::assets::mesh::Mesh;
use calyx_engine::assets::texture::Texture;
use calyx_engine::assets::{AssetHandle, AssetRef};
use calyx_engine::component::{
    Component, ComponentEventContext, ComponentHud, ComponentID, ComponentMesh,
    ComponentReadContext, ComponentStart, ComponentTransform, ComponentUpdate, HookTarget,
    ReflectComponent, ReflectComponentHud, ReflectComponentStart, ReflectComponentUpdate,
};
use calyx_engine::input::Input;
use calyx_engine::math::Transform;
use calyx_engine::reflect::{Reflect, ReflectDefault};
use calyx_engine::registries::Registries;
use calyx_engine::resource::Resources;
use calyx_engine::scene::{GameObject, Scene};
use calyx_engine::ui::{PointerEvents, UiArena, UiNodeHandle, UiRect};
use calyx_engine::utils::{ReflectTypeUuidDynamic, TypeUuid};
use serde::{Deserialize, Serialize};

use crate::rules::{GameState, Phase, PlanePoint, PortKind, Resource, Terrain};

mod player_trade;
mod screens;
mod setup;
use player_trade::TradeDialog;
use screens::{Lobby, NEW_GAME};
use setup::{pick_pointer, SetupPieces, PLACE_ACTION};

const TILE_RADIUS: f32 = 1.25;
// The original tile model extends 0.06951 units below its top face.
const TILE_TOP: f32 = TILE_RADIUS * 0.06951;
const TOKEN_SCALE: f32 = TILE_RADIUS * 0.29;
const TOKEN_Y: f32 = TILE_TOP + TOKEN_SCALE * 0.088366;

#[derive(Default, TypeUuid, Serialize, Deserialize, Component, Reflect)]
#[uuid = "aeb54437-9032-4ff8-98b0-d4a674058b31"]
#[reflect(
    Default,
    TypeUuidDynamic,
    Component,
    ComponentStart,
    ComponentUpdate,
    ComponentHud
)]
#[reflect_attr(name = "Board Controller")]
#[serde(default)]
pub struct BoardController {
    /// Optional initial seed shown in the new-game screen.
    #[reflect_skip]
    seed: Option<u64>,
    #[serde(skip)]
    #[reflect_skip]
    lobby: Lobby,
    #[serde(skip)]
    #[reflect_skip]
    session: Option<BoardSession>,
}

impl Component for BoardController {}

struct BoardSession {
    state: GameState,
    setup: SetupPieces,
    trade: TradeDialog,
    root: GameObject,
}

impl ComponentStart for BoardController {
    fn start(this: HookTarget<Self>, ctx: ComponentEventContext) {
        this.write(ctx.scene, |controller| {
            controller.lobby = Lobby::new(controller.seed)
        });
    }
}

impl ComponentHud for BoardController {
    fn build_hud(
        this: HookTarget<Self>,
        ctx: ComponentReadContext,
        ui: &mut UiArena,
        viewport: UiRect,
    ) -> Option<UiNodeHandle> {
        this.read(ctx.scene, |controller| match &controller.session {
            None => screens::start(ui, viewport, &controller.lobby),
            Some(session) => match session.state.phase() {
                Phase::GameOver { winner } => screens::win(ui, viewport, &session.state, winner),
                _ => {
                    let scoreboard = screens::scoreboard(ui, viewport, &session.state);
                    match session.trade.hud(ui, viewport, &session.state) {
                        Some(dialog) => ui
                            .stack()
                            .pointer_events(ui, PointerEvents::None)
                            .child(ui, scoreboard)
                            .child(ui, dialog),
                        None => scoreboard,
                    }
                }
            },
        })
    }
}

impl BoardController {
    fn spawn_session(
        ctx: &mut ComponentEventContext<'_>,
        lobby: &Lobby,
    ) -> ViewResult<BoardSession> {
        let state = GameState::new(lobby.colours(), lobby.game_seed())?;
        let root = ctx.scene.create(
            Some(ComponentID {
                name: "Generated board".into(),
                ..Default::default()
            }),
            Some(ctx.game_object),
        );
        let mut view = BoardView {
            scene: ctx.scene,
            registries: ctx.registries,
            root,
        };
        let setup = match view
            .spawn(&state)
            .and_then(|()| SetupPieces::new(&mut view, &state))
        {
            Ok(setup) => setup,
            Err(error) => {
                view.scene.delete(root);
                return Err(error);
            }
        };
        Ok(BoardSession {
            state,
            setup,
            trade: TradeDialog::default(),
            root,
        })
    }
}

impl ComponentUpdate for BoardController {
    fn update(
        this: HookTarget<Self>,
        mut ctx: ComponentEventContext,
        _resources: &mut Resources,
        input: &Input,
    ) {
        let Some(play_phase) = this.read(ctx.scene, |controller| {
            controller
                .session
                .as_ref()
                .map(|session| session.state.phase())
        }) else {
            return;
        };
        if play_phase.is_none() {
            let Some(lobby) = this.write(ctx.scene, |controller| {
                controller.lobby.update(input);
                controller.lobby
            }) else {
                return;
            };
            if input.hud_clicked(NEW_GAME) {
                match Self::spawn_session(&mut ctx, &lobby) {
                    Ok(session) => {
                        this.write(ctx.scene, |controller| controller.session = Some(session));
                    }
                    Err(error) => {
                        this.write(ctx.scene, |controller| controller.lobby.start_failed = true);
                        eprintln!("Catan board could not be created: {error}");
                    }
                }
            }
            return;
        }
        if matches!(play_phase, Some(Phase::GameOver { .. })) {
            if input.hud_clicked(NEW_GAME) {
                let session = this
                    .write(ctx.scene, |controller| {
                        controller.lobby.start_failed = false;
                        controller.session.take()
                    })
                    .flatten();
                if let Some(session) = session {
                    ctx.scene.delete(session.root);
                }
            }
            return;
        }
        if matches!(play_phase, Some(Phase::Main | Phase::TradeResponse { .. })) {
            this.write(ctx.scene, |controller| {
                if let Some(session) = controller.session.as_mut() {
                    session.trade.update(&mut session.state, input);
                }
            });
            return;
        }
        if play_phase.and_then(Phase::setup_step).is_none()
            || !input.action(PLACE_ACTION).just_pressed()
        {
            return;
        }
        let Some(point) = pick_pointer(ctx.scene, ctx.game_object, input) else {
            return;
        };
        let Some(mut session) = this
            .write(ctx.scene, |controller| controller.session.take())
            .flatten()
        else {
            return;
        };
        let mut view = BoardView {
            scene: ctx.scene,
            registries: ctx.registries,
            root: session.root,
        };
        session.setup.place_at(&mut view, &mut session.state, point);
        this.write(view.scene, |controller| controller.session = Some(session));
    }
}

type ViewResult<T> = Result<T, Box<dyn std::error::Error>>;

struct BoardView<'a> {
    scene: &'a mut Scene,
    registries: &'a Registries,
    root: GameObject,
}

impl BoardView<'_> {
    fn spawn(&mut self, state: &GameState) -> ViewResult<()> {
        let assets = self.registries.assets();
        let tile_model: AssetRef<Mesh> = Some(assets.load("models/tile")?).into();
        let token_model: AssetRef<Mesh> = Some(assets.load("models/token")?).into();
        let port_model: AssetRef<Mesh> = Some(assets.load("models/port")?).into();
        let robber_model: AssetRef<Mesh> = Some(assets.load("models/robber")?).into();
        let grid = state.grid();
        let board = state.board();

        for tile in grid.tiles() {
            let data = board.tile(tile);
            let texture = match data.terrain {
                Terrain::Forest => "tile_forest",
                Terrain::Wheat => "tile_wheat",
                Terrain::Sheep => "tile_sheep",
                Terrain::Brick => "tile_brick",
                Terrain::Stone => "tile_stone",
                Terrain::Desert => "tile_desert",
            };
            let center = grid.tile_position(tile, TILE_RADIUS);
            let material = self.material(texture, Some(texture), [1.0; 4])?;
            self.place(
                tile_model.clone(),
                format!("{:?} tile {}", data.terrain, tile.index() + 1),
                model_transform(center, TILE_TOP, TILE_RADIUS * 0.996),
                material,
            );

            if let Some(number) = data.token {
                let texture = format!("token_{number:02}");
                let material = self.material(&texture, Some(&texture), [1.0; 4])?;
                self.place(
                    token_model.clone(),
                    format!("Number token {number}"),
                    model_transform(center, TOKEN_Y, TOKEN_SCALE),
                    material,
                );
            }
        }

        for port in &board.ports {
            let edge = grid.edge_position(port.edge, TILE_RADIUS);
            let coast = grid.tile_position(grid.edge_tiles(port.edge)[0], TILE_RADIUS);
            let center = PlanePoint::new(
                edge.x + 0.38 * (edge.x - coast.x),
                edge.z + 0.38 * (edge.z - coast.z),
            );
            let (kind, color) = port_style(port.kind);
            let ratio = port.kind.ratio();
            let texture = format!("port_{ratio}_to_1");
            let material = self.material(&format!("port_{kind}"), Some(&texture), color)?;
            let mut transform = model_transform(center, TILE_RADIUS * 0.0185, TILE_RADIUS * 0.62);
            transform.scale.z *= 0.60;
            self.place(
                port_model.clone(),
                format!("{ratio}:1 {kind} port"),
                transform,
                material,
            );
        }

        let desert = grid.tile_position(board.robber, TILE_RADIUS);
        let material = self.material("robber", None, [0.038, 0.052, 0.076, 1.0])?;
        self.place(
            robber_model,
            "Robber".into(),
            model_transform(desert, TILE_TOP, TILE_RADIUS * 0.009),
            material,
        );
        Ok(())
    }

    fn place(
        &mut self,
        mesh: AssetRef<Mesh>,
        name: String,
        transform: Transform,
        material: AssetRef<Material>,
    ) {
        let object = self.scene.create(
            Some(ComponentID {
                name,
                ..Default::default()
            }),
            Some(self.root),
        );
        self.scene
            .write_component::<ComponentTransform, _>(object, |component| {
                component.transform = transform;
            });
        self.scene.add_component(
            object,
            ComponentMesh {
                mesh,
                material,
                ..Default::default()
            },
        );
    }

    fn material(
        &self,
        name: &str,
        texture: Option<&str>,
        tint: [f32; 4],
    ) -> ViewResult<AssetRef<Material>> {
        let assets = self.registries.assets();
        let key = format!("catan/board_materials/{name}");
        if let Ok(material) = assets.load::<Material>(&key) {
            return Ok(Some(material).into());
        }
        let shader = assets.load("shaders/mesh/pbr")?;
        let mut material = Material::from_shader(self.registries, shader);
        material.set_variable("base_color_factor", ShaderVariableValue::Color(tint));
        material.set_variable("roughness", ShaderVariableValue::Float(0.82));
        material.set_variable("metallic", ShaderVariableValue::Float(0.0));
        if let Some(texture) = texture {
            let texture: AssetHandle<Texture> = assets.load(texture)?;
            material.set_variable(
                "base_color_texture",
                ShaderVariableValue::Texture2D(MaterialTexture::Asset(Some(texture).into())),
            );
        }
        Ok(Some(assets.create(key, material)?).into())
    }
}

fn model_transform(at: PlanePoint, y: f32, scale: f32) -> Transform {
    let mut transform = Transform::from_xyz(at.x, y, at.z);
    transform.scale.fill(scale);
    transform
}

fn port_style(kind: PortKind) -> (&'static str, [f32; 4]) {
    match kind {
        PortKind::Generic => ("any", [0.91, 0.89, 0.77, 1.0]),
        PortKind::Special(Resource::Wood) => ("wood", [0.32, 0.62, 0.30, 1.0]),
        PortKind::Special(Resource::Wheat) => ("wheat", [0.93, 0.68, 0.22, 1.0]),
        PortKind::Special(Resource::Sheep) => ("sheep", [0.65, 0.82, 0.35, 1.0]),
        PortKind::Special(Resource::Brick) => ("brick", [0.77, 0.35, 0.23, 1.0]),
        PortKind::Special(Resource::Stone) => ("stone", [0.49, 0.65, 0.79, 1.0]),
    }
}
