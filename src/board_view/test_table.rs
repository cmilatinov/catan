//! The whole table in a headless scene, driven by clicks and typed text for the tests of
//! the screens before a game.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use calyx_engine::component::{
    ComponentCamera, ComponentEventContext, ComponentID, ComponentTransform,
};
use calyx_engine::input::{GamepadButton, GamepadState};
use calyx_engine::net::Network;
use calyx_engine::registries::Registries;
use calyx_engine::runtime::HostCommand;
use calyx_engine::scene::GameObject;
use calyx_engine::steam::{JoinRequest, LobbyId, Steam};
use calyx_engine::test_support::{
    test_registries, test_registries_with_assets, HeadlessSceneRunner, SceneBuilder, TestAssets,
};
use calyx_engine::ui::{
    PaintCommand, Theme, UiContext, UiFrame, UiInput, UiPoint, UiRect, UiRuntime, UiSize,
};
use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Vec2};
use nalgebra::UnitQuaternion;
use nalgebra_glm::Vec3;

use super::animation::screen_point;
use super::online_game::OnlineGame;
use super::{BoardController, TILE_TOP};
use crate::online_session::{Launch, OnlineSession, Opening};
use crate::orbit_camera::ComponentOrbitCamera;
use crate::rules::{GameState, PlanePoint};

/// The horizontal field of view of the camera in the table scene, in radians.
const TABLE_FOV: f32 = 0.9;

/// A table with a board controller and a camera, played by clicking its HUD.
pub(super) struct Table {
    registries: Registries,
    runner: HeadlessSceneRunner,
    board: GameObject,
    camera: GameObject,
}

impl Table {
    /// A table whose scene has no assets, so no game starts on it.
    pub(super) fn new() -> Self {
        Self::over(test_registries())
    }

    /// A table with the game's models and textures.
    pub(super) fn with_models() -> Self {
        Self::over(test_registries_with_assets(vec![
            engine_assets().engine_root().to_owned(),
            game_assets().to_owned(),
        ]))
    }

    fn over(registries: Registries) -> Self {
        let mut builder = SceneBuilder::new(registries.clone());
        let board = builder.spawn("Board");
        builder.add_component(board, BoardController::default());
        let camera = builder.spawn("Camera");
        builder.add_component(
            camera,
            ComponentCamera {
                fov: TABLE_FOV,
                ..ComponentCamera::default()
            },
        );
        builder.add_component(camera, ComponentOrbitCamera::default());
        let mut runner = HeadlessSceneRunner::from_scene(builder.finish());
        runner.step();
        Self {
            registries,
            runner,
            board,
            camera,
        }
    }

    /// One frame, with the network moved on first as the player does.
    pub(super) fn step(&mut self) -> Vec<HostCommand> {
        let resources = self.runner.resources_mut();
        let mut network = std::mem::take(&mut resources.network);
        network.update(&mut resources.time);
        network.update_scene(self.runner.scene_mut(), &self.registries);
        self.runner.resources_mut().network = network;
        self.runner.step()
    }

    /// Opens an online game as the environment variables do.
    pub(super) fn open_online(&mut self, launch: &Launch) {
        let mut network = Network::default();
        self.write(|board| board.open_online(launch, &mut network, &mut Steam::default()));
        self.runner.resources_mut().network = network;
    }

    /// Shows the game what Steam does while it runs for the player called `name`.
    pub(super) fn start_steam(&mut self, name: &str) {
        self.write(|board| board.front.steam_name = Some(name.to_owned()));
        self.step();
    }

    /// Accepts the invite of the Steam friend called `friend_name` to `lobby`, or uses Join Game
    /// on them.
    pub(super) fn accept_invite(&mut self, friend_name: &str, lobby: LobbyId) {
        let request = JoinRequest {
            lobby,
            friend_name: friend_name.to_owned(),
        };
        let mut network = std::mem::take(&mut self.runner.resources_mut().network);
        let mut board = self.write(std::mem::take);
        let mut ctx = ComponentEventContext {
            registries: &self.registries,
            scene: self.runner.scene_mut(),
            game_object: self.board,
        };
        board.take_request(&mut ctx, request, &mut network, &mut Steam::default());
        self.write(|held| *held = board);
        self.runner.resources_mut().network = network;
        self.step();
    }

    /// Goes on with `session`, opened as `opening` over `network`.
    pub(super) fn play_over(&mut self, session: OnlineSession, opening: Opening, network: Network) {
        self.write(|board| board.online = OnlineGame::over(session, opening));
        self.runner.resources_mut().network = network;
    }

    /// Drops the connection for `network`.
    pub(super) fn replace_network(&mut self, network: Network) {
        self.runner.resources_mut().network = network;
    }

    pub(super) fn network(&self) -> &Network {
        &self.runner.resources().network
    }

    pub(super) fn read<R>(&self, read: impl FnOnce(&BoardController) -> R) -> R {
        let scene = self.runner.scene();
        scene
            .read_component(self.board, read)
            .expect("the board controller")
    }

    pub(super) fn write<R>(&mut self, write: impl FnOnce(&mut BoardController) -> R) -> R {
        let scene = self.runner.scene_mut();
        scene
            .write_component(self.board, write)
            .expect("the board controller")
    }

    /// The game on the table, once one started.
    pub(super) fn game(&self) -> Option<GameState> {
        self.read(|board| board.session.as_ref().map(|session| session.state.clone()))
    }

    /// Whether the object called `name` shows, if there is one.
    pub(super) fn visible(&self, name: &str) -> Option<bool> {
        let scene = self.runner.scene();
        let mut objects = scene.objects();
        objects.find_map(|object| {
            let id = |id: &ComponentID| (id.name == name).then_some(id.visible);
            scene.read_component(object, id)?
        })
    }

    /// Steps until the game that was started is on the table.
    pub(super) fn step_until_the_game(&mut self) {
        let start = Instant::now();
        while self.game().is_none() {
            assert!(start.elapsed() < Duration::from_secs(60), "no game started");
            self.step();
            std::thread::sleep(Duration::from_millis(1));
        }
        self.step_until_the_board_rests();
    }

    /// Steps until the board has moved from beside the menu to its place, so a point on the screen
    /// stays over the same point of the board.
    fn step_until_the_board_rests(&mut self) {
        let start = Instant::now();
        while !self.camera_rests() {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "the board never rests"
            );
            self.step();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Steps until the camera, which glides into place as a game starts, stands still, so a
    /// point from [`Self::on_screen`] stays under the pointer.
    pub(super) fn step_until_the_camera_rests(&mut self) {
        let place = |table: &Self| table.runner.scene().world_transform(table.camera);
        for _ in 0..600 {
            let before = place(self);
            self.step();
            if place(self).matrix() == before.matrix() {
                return;
            }
        }
        panic!("the camera still moves after 600 frames");
    }

    /// The HUD on the runner's screen.
    fn hud(&self) -> Option<UiFrame> {
        self.hud_from(UiPoint::ZERO)
    }

    /// The HUD on a screen of the runner's size whose top left is `corner`.
    fn hud_from(&self, corner: UiPoint) -> Option<UiFrame> {
        let viewport = UiRect::from_min_size(corner, UiSize::new(1280.0, 720.0));
        let ui = UiContext::default();
        let root = self.runner.scene().build_hud(&ui, viewport)?;
        let input = UiInput::default();
        Some(UiRuntime::default().frame(&root, viewport, input, &Theme::default()))
    }

    /// Every line of text the HUD shows.
    pub(super) fn texts(&self) -> Vec<String> {
        let commands = self.hud().map(|frame| frame.paint_commands);
        let text = |command| match command {
            PaintCommand::Label(label) => Some(label.text),
            _ => None,
        };
        commands.into_iter().flatten().filter_map(text).collect()
    }

    /// Where the runner's screen shows the element `id`.
    pub(super) fn centre_of(&self, id: &str) -> Option<Pos2> {
        self.centre_from(UiPoint::ZERO, id)
    }

    /// Where a screen of the runner's size whose top left is `corner` shows the element `id`.
    pub(super) fn centre_from(&self, corner: UiPoint, id: &str) -> Option<Pos2> {
        let frame = self.hud_from(corner)?;
        let rect = frame.layout.find(&id.into())?.rect;
        Some(Pos2::new(
            (rect.min.x + rect.max.x) * 0.5,
            (rect.min.y + rect.max.y) * 0.5,
        ))
    }

    /// Turns the board about the vertical axis, as the table scene does.
    pub(super) fn turn_board(&mut self, degrees: f32) {
        let scene = self.runner.scene_mut();
        scene.write_component::<ComponentTransform, _>(self.board, |component| {
            component.transform.rotation =
                UnitQuaternion::from_euler_angles(0.0, degrees.to_radians(), 0.0);
        });
        self.step();
    }

    /// Where the runner's screen shows `point` of the board's top.
    pub(super) fn on_screen(&self, point: PlanePoint) -> Pos2 {
        let scene = self.runner.scene();
        let (object, camera) = scene.main_camera().expect("the table's camera");
        let size = UiSize::new(1280.0, 720.0);
        let world = scene
            .world_transform(self.board)
            .transform_position(&Vec3::new(point.x, TILE_TOP, point.z));
        let at = screen_point(
            &camera.camera(size.width / size.height),
            &scene.world_transform(object),
            world,
            size,
        )
        .expect("a point before the camera");
        Pos2::new(at.x, at.y)
    }

    /// Clicks the element `id` and returns what the game asked of its host.
    pub(super) fn click(&mut self, id: &str) -> Vec<HostCommand> {
        let at = self
            .centre_of(id)
            .unwrap_or_else(|| panic!("{id} is on screen"));
        self.press_at(at)
    }

    /// Moves the pointer to `at` for a frame.
    pub(super) fn point_at(&mut self, at: Pos2) {
        self.runner.move_pointer(at);
        self.step();
    }

    /// Presses the left button at `from`, drags to `to` in a few frames and keeps the button
    /// down.
    pub(super) fn drag(&mut self, from: Pos2, to: Pos2) {
        self.runner.move_pointer(from);
        self.runner
            .press_pointer_button(from, PointerButton::Primary);
        self.step();
        for along in [0.3, 0.6, 1.0] {
            self.point_at(from + (to - from) * along);
        }
    }

    /// Moves the view as a drag by `drag` does. The runner's screen reports no drags.
    pub(super) fn pan_view(&mut self, drag: Vec2) {
        let drag = drag / 1280.0;
        let pan = |rig: &mut ComponentOrbitCamera| rig.pan(drag.x, drag.y);
        let scene = self.runner.scene_mut();
        scene.write_component(self.camera, pan);
        self.step();
    }

    /// Lets go of the left button at `at`.
    pub(super) fn let_go_at(&mut self, at: Pos2) {
        self.runner
            .release_pointer_button(at, PointerButton::Primary);
        self.step();
        self.step();
    }

    /// Clicks at `at` and returns what the game asked of its host.
    pub(super) fn press_at(&mut self, at: Pos2) -> Vec<HostCommand> {
        self.runner.move_pointer(at);
        self.runner.press_pointer_button(at, PointerButton::Primary);
        self.step();
        self.runner
            .release_pointer_button(at, PointerButton::Primary);
        self.step();
        self.step()
    }

    pub(super) fn type_text(&mut self, text: &str) {
        self.runner.enqueue_event(Event::Text(text.to_owned()));
        self.step();
        self.step();
    }

    /// Presses and lets go of `key`, as a keyboard does.
    pub(super) fn press_key(&mut self, key: Key) {
        self.runner.press_key(key);
        self.step();
        self.runner.release_key(key);
        self.step();
        self.step();
    }

    /// The controller, which stays as it is set.
    pub(super) fn gamepad(&mut self) -> &mut GamepadState {
        self.runner.gamepad_mut()
    }

    /// Presses and lets go of the controller's `button`, and returns what the game asked of its
    /// host.
    pub(super) fn press_button(&mut self, button: GamepadButton) -> Vec<HostCommand> {
        self.gamepad().set_button(button, true);
        let mut commands = self.step();
        self.gamepad().set_button(button, false);
        commands.extend(self.step());
        commands.extend(self.step());
        commands
    }

    /// The button the controller selected. It has the HUD's focus, or the selection would be
    /// gone.
    pub(super) fn selected(&self) -> Option<String> {
        self.read(|board| board.selection.selected().map(str::to_owned))
    }

    /// Turns the wheel by `points` with the pointer at `at`, positive away from the player.
    pub(super) fn scroll_at(&mut self, at: Pos2, points: f32) {
        self.runner.move_pointer(at);
        self.step();
        self.step();
        self.runner.enqueue_event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: Vec2::new(0.0, points),
            modifiers: Modifiers::NONE,
        });
        for _ in 0..20 {
            self.step();
        }
    }

    fn camera_rests(&self) -> bool {
        let scene = self.runner.scene();
        scene
            .read_component(self.camera, ComponentOrbitCamera::rests)
            .expect("the orbit camera")
    }

    /// How far the camera is from what it looks at.
    pub(super) fn camera_distance(&self) -> f32 {
        let scene = self.runner.scene();
        scene
            .read_component(self.camera, |rig: &ComponentOrbitCamera| rig.distance)
            .expect("the orbit camera")
    }

    /// What the chat holds, from the oldest entry on.
    pub(super) fn chat(&self) -> Vec<String> {
        self.read(|board| board.session.as_ref().map(|session| session.chat.texts()))
            .unwrap_or_default()
    }

    pub(super) fn chat_is_open(&self) -> bool {
        self.read(|board| {
            board
                .session
                .as_ref()
                .is_some_and(|session| session.chat.is_open())
        })
    }

    pub(super) fn names(&self) -> Vec<String> {
        let read = |board: &BoardController| {
            let players = board.front.setup().players();
            players.into_iter().map(|seat| seat.name).collect()
        };
        self.read(read)
    }

    pub(super) fn camera_drifts(&self) -> bool {
        self.runner
            .scene()
            .read_component(self.camera, |rig: &ComponentOrbitCamera| rig.drifting)
            .expect("the orbit camera")
    }
}

/// A copy of the engine's assets for this test run, as loading assets rewrites their meta
/// files.
fn engine_assets() -> &'static TestAssets {
    static ASSETS: OnceLock<TestAssets> = OnceLock::new();
    ASSETS.get_or_init(TestAssets::engine)
}

/// A copy of the game's models and of the images the board is made of.
fn game_assets() -> &'static Path {
    static ASSETS: OnceLock<PathBuf> = OnceLock::new();
    ASSETS.get_or_init(|| {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-assets");
        copy_files(&source, &target);
        for folder in ["models", "textures"] {
            copy_files(&source.join(folder), &target.join(folder));
        }
        for folder in ["tokens", "ports"] {
            copy_names(&source.join(folder), &target.join(folder));
        }
        target
    })
}

/// Copies the files directly in `source`.
fn copy_files(source: &Path, target: &Path) {
    fs::create_dir_all(target).expect("the copy's folder");
    for entry in fs::read_dir(source).expect("the game's assets") {
        let path = entry.expect("an asset").path();
        if path.is_file() {
            let name = path.file_name().expect("a file has a name");
            fs::copy(&path, target.join(name)).expect("the asset's copy");
        }
    }
}

/// A small picture that stands in for the token and port art, which is slow to read in a debug
/// build.
const STAND_IN: &str = "assets/ports/any_roughness.jpg";

/// Writes the stand-in picture under the name of every picture in `source`.
fn copy_names(source: &Path, target: &Path) {
    copy_files(source, target);
    let stand_in = Path::new(env!("CARGO_MANIFEST_DIR")).join(STAND_IN);
    for entry in fs::read_dir(target).expect("the copied art") {
        let path = entry.expect("a picture").path();
        if path.extension().is_some_and(|extension| extension == "jpg") {
            fs::copy(&stand_in, path).expect("the stand-in's copy");
        }
    }
}
