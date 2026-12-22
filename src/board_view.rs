//! Board presentation for a scene whose controller is placed at tabletop height.

use calyx_engine::assets::material::{Material, MaterialTexture, ShaderVariableValue};
use calyx_engine::assets::mesh::Mesh;
use calyx_engine::assets::texture::Texture;
use calyx_engine::assets::{AssetHandle, AssetRef};
use calyx_engine::component::{
    component, ComponentEventContext, ComponentHud, ComponentID, ComponentMesh,
    ComponentReadContext, ComponentTransform, ComponentUpdate, HookTarget,
};
use calyx_engine::input::Input;
use calyx_engine::math::Transform;
use calyx_engine::registries::Registries;
use calyx_engine::resource::Resources;
use calyx_engine::runtime::HostCommand;
use calyx_engine::scene::{GameObject, Scene};
use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};
use nalgebra_glm::Vec3;

use crate::orbit_camera::ComponentOrbitCamera;
use crate::rules::{
    Action, GameState, Phase, PlanePoint, PortKind, Resource, Seat, Seed, Terrain, TileId,
};

mod animation;
mod bank_trade;
mod card_drag;
mod development;
mod dice_view;
mod front;
#[cfg(test)]
mod front_flow_tests;
mod hand;
mod pieces;
mod player_trade;
mod randomness;
mod robber;
mod screens;
mod style;
#[cfg(test)]
mod test_games;
mod trade_hand;
use animation::Flights;
use bank_trade::BankDialog;
use card_drag::CardDrag;
use development::DevelopmentDialog;
use dice_view::DiceView;
use front::{FrontCommand, FrontScreen};
use hand::{CardFace, CardId};
use pieces::{pick_pointer, BoardPieces, Placement, PLACE_ACTION};
use player_trade::TradeDialog;
use robber::RobberFlow;
use screens::{Dialogs, TurnCommand, NEW_GAME};

const TILE_RADIUS: f32 = 1.25;
// The original tile model extends 0.06951 units below its top face.
const TILE_TOP: f32 = TILE_RADIUS * 0.06951;
const TOKEN_SCALE: f32 = TILE_RADIUS * 0.29;
const TOKEN_Y: f32 = TILE_TOP + TOKEN_SCALE * 0.088366;

#[component(uuid = "aeb54437-9032-4ff8-98b0-d4a674058b31", hooks(Update, Hud))]
#[derive(Default)]
#[reflect_attr(name = "Board Controller")]
#[serde(default)]
pub struct BoardController {
    #[serde(skip)]
    #[reflect_skip]
    front: FrontScreen,
    /// The board on the table behind the front screens.
    #[serde(skip)]
    #[reflect_skip]
    backdrop: Option<Backdrop>,
    #[serde(skip)]
    #[reflect_skip]
    session: Option<BoardSession>,
}

/// A shuffled board without pieces, which the next game is then played on.
struct Backdrop {
    seed: Seed,
    /// The board's objects, unless they could not be created.
    root: Option<GameObject>,
}

struct BoardSession {
    state: GameState,
    pieces: BoardPieces,
    trade: TradeDialog,
    bank: BankDialog,
    development: DevelopmentDialog,
    robber: RobberFlow,
    dice: DiceView,
    root: GameObject,
    /// The piece the active player picked to build, while they place it.
    build: Option<Placement>,
    /// The card of the active player's hand under the pointer.
    hovered: Option<CardId>,
    /// The produced cards on their way to their receivers.
    flights: Flights,
    /// The development card being dragged out of the hand or falling back into it.
    drag: CardDrag,
}

impl BoardSession {
    /// Carries out a HUD command or a click on the board. While the dice tumble nothing
    /// takes input, and the roll applies once they rest. While the cards dialog is open,
    /// the robber is out or a trade is open, only that dialog takes input. The flying
    /// cards and dropping pieces never hold input up: they show what already happened.
    fn update(&mut self, view: &mut BoardView<'_>, board: GameObject, input: &Input, seconds: f32) {
        self.flights.advance(seconds);
        self.pieces.animate(view.scene, seconds);
        self.drag.advance(seconds);
        self.hovered = self.hover(input);
        if let Some(dice) = self.dice.advance(view.scene, seconds) {
            self.apply(&Action::roll(self.state.active_player(), dice));
            self.refresh_hints(view);
        }
        if self.dice.tumbling() {
            return;
        }
        if self.update_development(view, input) {
            return;
        }
        self.trade.update(&mut self.state, input);
        self.bank.update(&mut self.state, input);
        let robbing = self.robber.update(view, &mut self.state, board, input);
        if robbing || self.trading() {
            if self.build.take().is_some() {
                self.refresh_hints(view);
            }
            return;
        }
        if self.update_drag(view, input) {
            return;
        }
        if let Some(command) = TurnCommand::clicked(input) {
            self.run(view, command);
        } else if input.action(PLACE_ACTION).just_pressed()
            && !screens::pointer_on_hud(input, &self.state)
        {
            if let Some(point) = pick_pointer(view.scene, board, input) {
                self.place_at(view, point);
            }
        }
    }

    /// Passes input to the cards dialog and returns whether it took it: the dialog is open,
    /// or a card it played changed the phase. The board highlights follow the new phase,
    /// such as the free roads of road building.
    fn update_development(&mut self, view: &mut BoardView<'_>, input: &Input) -> bool {
        let phase = self.state.phase();
        self.development.update(&mut self.state, input);
        let changed = self.state.phase() != phase;
        let building = self.development.is_open() && self.build.is_some();
        if changed || building {
            self.build = None;
            self.refresh_hints(view);
        }
        changed || self.development.is_open()
    }

    /// Passes the pointer to a drag of a development card out of the hand and returns
    /// whether it took it: a press on a development card picks it up, and the card follows
    /// the pointer until it is let go.
    fn update_drag(&mut self, view: &mut BoardView<'_>, input: &Input) -> bool {
        let Some(pointer) = screens::HudPointer::of(input) else {
            return self.drag.holding();
        };
        let button = input.action(PLACE_ACTION);
        if button.just_pressed() {
            return self.grab(&pointer);
        }
        if !self.drag.holding() {
            return false;
        }
        self.drag.follow(pointer.at);
        if !button.pressed() {
            if let Some(card) = self.drag.release(pointer.viewport.height()) {
                self.play_dragged(view, card);
            }
        }
        true
    }

    /// Picks up the development card under `pointer`, if any.
    fn grab(&mut self, pointer: &screens::HudPointer) -> bool {
        let layout = screens::hand_layout(&self.state, pointer.viewport, self.hovered);
        match layout.card_at(pointer.at) {
            Some(card) if matches!(card.face, CardFace::Development(_)) => {
                self.drag.grab(card, pointer.at);
                true
            }
            _ => false,
        }
    }

    /// Plays `card`, let go above the hand, or lets it fall back when the rules refuse it.
    fn play_dragged(&mut self, view: &mut BoardView<'_>, card: CardId) {
        let CardFace::Development(kind) = card.face else {
            self.drag.refused();
            return;
        };
        if !development::can_play(&self.state, card)
            || !self.development.play(&mut self.state, kind)
        {
            self.drag.refused();
            return;
        }
        self.drag.played();
        self.build = None;
        self.refresh_hints(view);
    }

    /// The card of the active player's hand under the pointer, given the card hovered
    /// last frame so a raised card keeps the hover.
    fn hover(&self, input: &Input) -> Option<CardId> {
        if let Some(card) = self.drag.card() {
            return Some(card);
        }
        let pointer = screens::HudPointer::of(input)?;
        screens::hand_layout(&self.state, pointer.viewport, self.hovered).card_at(pointer.at)
    }

    fn play_screen(&self, ui: &mut UiArena, viewport: UiRect, scene: &Scene) -> UiNodeHandle {
        let dialogs = Dialogs {
            development: &self.development,
            trade: &self.trade,
            bank: &self.bank,
            robber: self.robber.dialog(),
        };
        let turn = screens::TurnView {
            build: self.build,
            tumbling: self.dice.tumbling(),
            hovered: self.hovered,
            arriving: self.flights.arriving(self.state.active_player()),
            drag: self.drag,
        };
        let origin = |tile| self.tile_on_screen(scene, viewport, tile);
        let flights = screens::FlightView {
            flights: &self.flights,
            origin: &origin,
        };
        screens::play(ui, viewport, &self.state, turn, dialogs, flights)
    }

    /// Where the centre of `tile` is drawn in `viewport`, while the camera sees it.
    fn tile_on_screen(&self, scene: &Scene, viewport: UiRect, tile: TileId) -> Option<UiPoint> {
        let (object, camera) = scene.main_camera()?;
        let centre = self.state.grid().tile_position(tile, TILE_RADIUS);
        let local = Vec3::new(centre.x, TOKEN_Y, centre.z);
        let world = scene.world_transform(self.root).transform_position(&local);
        let camera = camera.camera(viewport.width() / viewport.height().max(1.0));
        animation::screen_point(
            &camera,
            &scene.world_transform(object),
            world,
            viewport.size(),
        )
    }

    /// Whether a trade dialog is open or an offer waits for its answer.
    fn trading(&self) -> bool {
        self.trade != TradeDialog::Closed
            || self.bank != BankDialog::Closed
            || matches!(self.state.phase(), Phase::TradeResponse { .. })
    }

    fn run(&mut self, view: &mut BoardView<'_>, command: TurnCommand) {
        let player = self.state.active_player();
        match command {
            TurnCommand::Roll => {
                self.build = None;
                self.dice.throw(view, self.state.throw_seed());
            }
            TurnCommand::EndTurn => self.apply(&Action::end_turn(player)),
            TurnCommand::BuyDevelopmentCard => {
                self.apply(&Action::buy_development_card(player));
            }
            TurnCommand::Build(placement) => self.toggle_build(placement),
        }
        self.refresh_hints(view);
    }

    fn apply(&mut self, action: &Action) {
        self.build = None;
        match self.state.apply(action) {
            Ok(events) => self.flights.start(&events),
            Err(rejection) => eprintln!("Catan refused {action:?}: {rejection:?}"),
        }
    }

    fn toggle_build(&mut self, placement: Placement) {
        self.build = if self.build == Some(placement) || !placement.can_build(&self.state) {
            None
        } else {
            Some(placement)
        };
    }

    fn place_at(&mut self, view: &mut BoardView<'_>, point: PlanePoint) {
        let Some(placement) = Placement::current(&self.state, self.build) else {
            return;
        };
        let placed = self
            .pieces
            .place_at(view, &mut self.state, placement, point);
        if let Some(events) = placed {
            // A second setup settlement pays out the tiles around it.
            self.flights.start(&events);
            self.build = None;
            self.refresh_hints(view);
        }
    }

    fn refresh_hints(&mut self, view: &mut BoardView<'_>) {
        let placement = Placement::current(&self.state, self.build);
        self.pieces.refresh_hints(view, &self.state, placement);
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
            None => controller.front.hud(ui, viewport),
            Some(session) => match session.state.phase() {
                Phase::GameOver { winner } => screens::win(ui, viewport, &session.state, winner),
                _ => session.play_screen(ui, viewport, ctx.scene),
            },
        })
    }
}

/// An empty object to hold a board and its pieces.
fn create_root(ctx: &mut ComponentEventContext<'_>) -> GameObject {
    ctx.scene.create(
        Some(ComponentID {
            name: "Generated board".into(),
            ..Default::default()
        }),
        Some(ctx.game_object),
    )
}

/// Lets the main camera drift around the table, or brings it back to where it was.
fn drift_camera(scene: &mut Scene, drifting: bool) {
    let Some((object, _)) = scene.main_camera() else {
        return;
    };
    scene.write_component::<ComponentOrbitCamera, _>(object, |rig| rig.drifting = drifting);
}

impl BoardController {
    /// Runs the front screens over a shuffled board, until a game starts.
    fn update_front(
        this: &HookTarget<Self>,
        ctx: &mut ComponentEventContext<'_>,
        resources: &mut Resources,
        input: &Input,
    ) {
        Self::ensure_backdrop(this, ctx);
        let command = this
            .write(ctx.scene, |controller| controller.front.update(input))
            .flatten();
        match command {
            Some(FrontCommand::StartLocal) => Self::start_local(this, ctx),
            Some(FrontCommand::Quit) => resources.host_commands.push(HostCommand::Quit),
            None => {}
        }
    }

    /// Lays out a new shuffled board unless one already lies behind the front screens.
    fn ensure_backdrop(this: &HookTarget<Self>, ctx: &mut ComponentEventContext<'_>) {
        let missing = this.read(ctx.scene, |controller| controller.backdrop.is_none());
        if missing != Some(true) {
            return;
        }
        let seed = randomness::game_seed();
        let players = this.read(ctx.scene, |controller| controller.front.setup().players());
        let root = Self::spawn_board(ctx, &players.unwrap_or_default(), seed)
            .inspect_err(|error| eprintln!("Catan menu board could not be created: {error}"))
            .ok();
        this.write(ctx.scene, |controller| {
            controller.backdrop = Some(Backdrop { seed, root });
        });
    }

    fn spawn_board(
        ctx: &mut ComponentEventContext<'_>,
        players: &[Seat],
        seed: Seed,
    ) -> ViewResult<GameObject> {
        let state = GameState::with_seats(players, seed)?;
        let root = create_root(ctx);
        let mut view = BoardView {
            scene: ctx.scene,
            registries: ctx.registries,
            root,
        };
        if let Err(error) = view.spawn(&state) {
            view.scene.delete(root);
            return Err(error);
        }
        Ok(root)
    }

    /// Starts a local game on the board behind the menu.
    fn start_local(this: &HookTarget<Self>, ctx: &mut ComponentEventContext<'_>) {
        let Some((players, seed)) = this.read(ctx.scene, |controller| {
            let seed = controller.backdrop.as_ref().map(|backdrop| backdrop.seed);
            (controller.front.setup().players(), seed)
        }) else {
            return;
        };
        let seed = seed.unwrap_or_else(randomness::game_seed);
        match Self::spawn_session(ctx, &players, seed) {
            Ok(session) => {
                let backdrop = this
                    .write(ctx.scene, |controller| {
                        controller.session = Some(session);
                        controller.backdrop.take()
                    })
                    .flatten();
                if let Some(root) = backdrop.and_then(|backdrop| backdrop.root) {
                    ctx.scene.delete(root);
                }
            }
            Err(error) => {
                this.write(ctx.scene, |controller| controller.front.start_failed());
                eprintln!("Catan board could not be created: {error}");
            }
        }
    }

    fn spawn_session(
        ctx: &mut ComponentEventContext<'_>,
        players: &[Seat],
        seed: Seed,
    ) -> ViewResult<BoardSession> {
        let state = GameState::with_seats(players, seed)?;
        let root = create_root(ctx);
        let mut view = BoardView {
            scene: ctx.scene,
            registries: ctx.registries,
            root,
        };
        let spawned = view.spawn(&state).and_then(|()| {
            Ok(SpawnedPieces {
                pieces: BoardPieces::new(&mut view, &state)?,
                robber: RobberFlow::new(&mut view, &state)?,
                dice: DiceView::new(&mut view)?,
            })
        });
        let SpawnedPieces {
            pieces,
            robber,
            dice,
        } = match spawned {
            Ok(spawned) => spawned,
            Err(error) => {
                view.scene.delete(root);
                return Err(error);
            }
        };
        Ok(BoardSession {
            state,
            pieces,
            trade: TradeDialog::default(),
            bank: BankDialog::default(),
            development: DevelopmentDialog::default(),
            robber,
            dice,
            root,
            build: None,
            hovered: None,
            flights: Flights::default(),
            drag: CardDrag::default(),
        })
    }
}

/// The session's models besides the board itself.
struct SpawnedPieces {
    pieces: BoardPieces,
    robber: RobberFlow,
    dice: DiceView,
}

impl ComponentUpdate for BoardController {
    fn update(
        this: HookTarget<Self>,
        mut ctx: ComponentEventContext,
        resources: &mut Resources,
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
        drift_camera(ctx.scene, play_phase.is_none());
        if play_phase.is_none() {
            Self::update_front(&this, &mut ctx, resources, input);
            return;
        }
        if matches!(play_phase, Some(Phase::GameOver { .. })) {
            if input.hud_clicked(NEW_GAME) {
                let session = this
                    .write(ctx.scene, |controller| {
                        controller.front.open_setup();
                        controller.session.take()
                    })
                    .flatten();
                if let Some(session) = session {
                    ctx.scene.delete(session.root);
                }
            }
            return;
        }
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
        let seconds = resources.time.delta_time;
        session.update(&mut view, ctx.game_object, input, seconds);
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
            let material = self.material(texture, Some(texture), [1.0; 4], Finish::Matte)?;
            self.place(
                tile_model.clone(),
                format!("{:?} tile {}", data.terrain, tile.index() + 1),
                model_transform(center, TILE_TOP, TILE_RADIUS * 0.996),
                material,
            );

            if let Some(number) = data.token {
                let texture = format!("token_{number:02}");
                let material = self.material(&texture, Some(&texture), [1.0; 4], Finish::Matte)?;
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
            let material = self.material(
                &format!("port_{kind}"),
                Some(&texture),
                color,
                Finish::Matte,
            )?;
            let mut transform = model_transform(center, TILE_RADIUS * 0.0185, TILE_RADIUS * 0.62);
            transform.scale.z *= 0.60;
            self.place(
                port_model.clone(),
                format!("{ratio}:1 {kind} port"),
                transform,
                material,
            );
        }

        Ok(())
    }

    fn place(
        &mut self,
        mesh: AssetRef<Mesh>,
        name: String,
        transform: Transform,
        material: AssetRef<Material>,
    ) -> GameObject {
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
        object
    }

    fn material(
        &self,
        name: &str,
        texture: Option<&str>,
        tint: [f32; 4],
        finish: Finish,
    ) -> ViewResult<AssetRef<Material>> {
        let assets = self.registries.assets();
        let key = format!("catan/board_materials/{name}");
        if let Ok(material) = assets.load::<Material>(&key) {
            return Ok(Some(material).into());
        }
        let shader = assets.load("shaders/mesh/pbr")?;
        let mut material = Material::from_shader(self.registries, shader);
        material.set_variable("base_color_factor", ShaderVariableValue::Color(tint));
        material.set_variable("roughness", ShaderVariableValue::Float(finish.roughness()));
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

/// How a board material reflects the lamp: printed card and tile surfaces stay matte,
/// while the lacquered pieces and the robber show a slight sheen.
#[derive(Clone, Copy, Debug)]
enum Finish {
    Matte,
    Sheen,
}

impl Finish {
    fn roughness(self) -> f32 {
        match self {
            Finish::Matte => 0.82,
            Finish::Sheen => 0.5,
        }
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
