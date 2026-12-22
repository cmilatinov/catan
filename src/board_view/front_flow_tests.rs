//! The front screens driven by clicks and typed text in a headless scene. The scene has no
//! assets, so no game starts here.

use std::time::Duration;

use calyx_engine::component::ComponentCamera;
use calyx_engine::runtime::HostCommand;
use calyx_engine::scene::GameObject;
use calyx_engine::test_support::{
    test_game_context, test_registries, HeadlessSceneRunner, SceneBuilder,
};
use calyx_engine::ui::{Theme, UiArena, UiInput, UiPoint, UiRect, UiRuntime, UiSize};
use egui::{Event, PointerButton, Pos2};

use super::online_game::OnlineGame;
use super::screens::LEAVE_ONLINE;
use super::BoardController;
use crate::online_session::{Ending, OnlineSession};
use crate::orbit_camera::ComponentOrbitCamera;

struct Table {
    runner: HeadlessSceneRunner,
    board: GameObject,
    camera: GameObject,
}

impl Table {
    fn new() -> Self {
        let mut builder = SceneBuilder::new(test_registries());
        let board = builder.spawn("Board");
        builder.add_component(board, BoardController::default());
        let camera = builder.spawn("Camera");
        builder.add_component(camera, ComponentCamera::default());
        builder.add_component(camera, ComponentOrbitCamera::default());
        let mut runner = HeadlessSceneRunner::from_scene(builder.finish());
        runner.step();
        Self {
            runner,
            board,
            camera,
        }
    }

    /// Where the runner's screen shows the element `id`.
    fn centre_of(&self, id: &str) -> Option<Pos2> {
        let viewport = UiRect::from_min_size(UiPoint::new(0.0, 0.0), UiSize::new(1280.0, 720.0));
        let mut ui = UiArena::default();
        let root = self.runner.scene().build_hud(&mut ui, viewport)?;
        let input = UiInput::default();
        let frame = UiRuntime::default().frame(&ui, root, viewport, input, &Theme::default());
        let rect = frame.layout.find(&id.into())?.rect;
        Some(Pos2::new(
            (rect.min.x + rect.max.x) * 0.5,
            (rect.min.y + rect.max.y) * 0.5,
        ))
    }

    /// Clicks the element `id` and returns what the game asked of its host.
    fn click(&mut self, id: &str) -> Vec<HostCommand> {
        let at = self
            .centre_of(id)
            .unwrap_or_else(|| panic!("{id} is on screen"));
        self.runner.move_pointer(at);
        self.runner.press_pointer_button(at, PointerButton::Primary);
        self.runner.step();
        self.runner
            .release_pointer_button(at, PointerButton::Primary);
        self.runner.step();
        self.runner.step()
    }

    fn type_text(&mut self, text: &str) {
        self.runner.enqueue_event(Event::Text(text.to_owned()));
        self.runner.step();
        self.runner.step();
    }

    fn names(&self) -> Vec<String> {
        let read = |board: &BoardController| {
            let players = board.front.setup().players();
            players.into_iter().map(|seat| seat.name).collect()
        };
        self.runner
            .scene()
            .read_component(self.board, read)
            .expect("the board controller")
    }

    fn camera_drifts(&self) -> bool {
        self.runner
            .scene()
            .read_component(self.camera, |rig: &ComponentOrbitCamera| rig.drifting)
            .expect("the orbit camera")
    }
}

#[test]
fn names_typed_in_the_setup_reach_the_players() {
    let mut table = Table::new();
    table.click("menu-local-game");
    table.click("setup-name-0");
    table.type_text("Alice");
    table.click("setup-name-1");
    table.type_text("Bob the unreasonably long");
    table.click("setup-4-players");
    assert_eq!(
        table.names(),
        ["Alice", "Bob the unre", "Player 3", "Player 4"]
    );
}

#[test]
fn back_returns_to_the_menu_and_quit_closes_the_player() {
    let mut table = Table::new();
    assert!(table.click("menu-local-game").is_empty());
    assert!(table.centre_of("menu-quit").is_none());
    assert!(table.click("setup-back").is_empty());
    assert_eq!(table.click("menu-quit"), [HostCommand::Quit]);
}

/// A client's session whose host quit after the client joined its lobby.
fn left_by_its_host() -> OnlineSession {
    let (mut hosting, mut joined) = (test_game_context(), test_game_context());
    let address = "127.0.0.1:0".parse().unwrap();
    let network = &mut hosting.resources.network;
    let mut host = OnlineSession::host(network, address, "Ann".to_owned()).unwrap();
    let address = network.host_addr().unwrap();
    let network = &mut joined.resources.network;
    let mut client = OnlineSession::join(network, address, "Bob".to_owned()).unwrap();
    let frame = Duration::from_millis(1);
    while client.lobby().is_none() {
        assert_eq!(client.ending(), None);
        hosting.update();
        host.update(&mut hosting.resources.network, frame);
        joined.update();
        client.update(&mut joined.resources.network, frame);
        std::thread::sleep(frame);
    }
    host.leave(&mut hosting.resources.network);
    while client.ending().is_none() {
        joined.update();
        client.update(&mut joined.resources.network, frame);
        std::thread::sleep(frame);
    }
    client
}

#[test]
fn a_client_whose_host_left_reads_it_and_returns_to_the_menu() {
    let session = left_by_its_host();
    assert_eq!(session.ending(), Some(Ending::HostLeft));
    let mut table = Table::new();
    table.click("menu-local-game");
    table
        .runner
        .scene_mut()
        .write_component(table.board, |board: &mut BoardController| {
            board.online = OnlineGame::over(session);
        });
    table.runner.step();
    assert!(table.centre_of("menu-local-game").is_none());
    table.click(LEAVE_ONLINE);
    assert!(table.centre_of("menu-local-game").is_some());
}

#[test]
fn the_camera_drifts_behind_the_menu() {
    assert!(Table::new().camera_drifts());
}
