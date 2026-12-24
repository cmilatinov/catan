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
use calyx_engine::net::Network;
use calyx_engine::registries::Registries;
use calyx_engine::resource::Resources;
use calyx_engine::runtime::HostCommand;
use calyx_engine::scene::{GameObject, Scene};
use calyx_engine::steam::{JoinRequest, Steam};
use calyx_engine::ui::{stack, Element, ElementId, UiContext, UiPoint, UiRect};
use nalgebra_glm::Vec3;

use crate::online::{ActionRefusal, Recording};
use crate::online_session::{Launch, OnlineEvent};
use crate::orbit_camera::ComponentOrbitCamera;
use crate::rules::{
    Action, Event, GameState, MapChoice, MapStyle, Phase, PlanePoint, PlayerId, PortKind, Resource,
    Terrain, TileId,
};

mod animation;
mod bank_trade;
mod card_drag;
mod chat;
#[cfg(test)]
mod chat_flow_tests;
mod development;
mod dice_view;
mod friend_invite;
#[cfg(test)]
mod friend_invite_flow_tests;
mod front;
#[cfg(test)]
mod front_flow_tests;
mod game_menu;
#[cfg(test)]
mod game_menu_flow_tests;
mod gamepad;
#[cfg(test)]
mod gamepad_flow_tests;
mod hand;
#[cfg(test)]
mod hand_flow_tests;
mod hand_motion;
mod hand_order;
mod highlights;
mod local_seat;
#[cfg(test)]
mod model_tests;
mod moves;
#[cfg(test)]
mod online_flow_tests;
mod online_game;
mod pieces;
mod played_card;
mod player_trade;
mod randomness;
mod robber;
mod screens;
mod spring;
#[cfg(test)]
mod steam_flow_tests;
mod style;
#[cfg(test)]
mod test_games;
#[cfg(test)]
mod test_table;
mod trade_hand;
mod trade_tabs;
mod upcoming;
use std::collections::VecDeque;

use animation::Flights;
use bank_trade::BankDialog;
use card_drag::{CardDrag, Release};
use chat::Chat;
use development::{CardPlay, DevelopmentDialog};
use dice_view::DiceView;
use friend_invite::Answer;
use front::{FrontCommand, FrontScreen, LobbyCommand, LobbyView};
use game_menu::{GameMenu, MenuCommand};
use gamepad::{MenuInput, Selection};
use hand::{CardFace, CardId, HandLayout, HeldCard};
use hand_motion::{DialogHand, HandMotion, ShownHand};
use hand_order::{HandOrders, Handled};
use highlights::{Choice, Highlights};
use local_seat::LocalSeat;
use moves::{report_refusal, Move};
use online_game::{OnlineGame, Stop};
use pieces::{pick_pointer, BoardPieces, Placement, PLACE_ACTION};
use played_card::{Play, PlayedCards};
use player_trade::TradeDialog;
use robber::{pick_tile, RobberDialog, RobberFlow};
use screens::{
    Dialogs, HudPointer, HudSpot, TurnCommand, CLOSE_GAME, LEAVE_ONLINE, SORT_HAND, TOGGLE_ROLLS,
};
use upcoming::Upcoming;

const TILE_RADIUS: f32 = 1.25;
// The original tile model extends 0.06951 units below its top face.
const TILE_TOP: f32 = TILE_RADIUS * 0.06951;
/// The water lies a little below the land, so the two never share a plane.
const SEA_TOP: f32 = TILE_RADIUS * 0.05;
/// The pieces and the robber are modelled for a board whose tiles have a radius of 1.
const PIECE_SCALE: f32 = TILE_RADIUS;
const TOKEN_SCALE: f32 = TILE_RADIUS * 0.29;
const TOKEN_Y: f32 = TILE_TOP + TOKEN_SCALE * 0.088366;
// A port sign's width, and how far its center lies past the coast, in tile apothems.
const PORT_WIDTH: f32 = TILE_RADIUS * 0.64;
const PORT_OFFSET: f32 = 0.6;

#[component(uuid = "aeb54437-9032-4ff8-98b0-d4a674058b31", hooks(Update, Hud))]
#[derive(Default)]
#[reflect_attr(name = "Board Controller")]
#[serde(default)]
pub struct BoardController {
    #[serde(skip)]
    #[reflect_skip]
    front: FrontScreen,
    /// The map of the next game from this machine, once one was drawn.
    #[serde(skip)]
    #[reflect_skip]
    map: Option<MapChoice>,
    /// The board on the table while no game is on it.
    #[serde(skip)]
    #[reflect_skip]
    backdrop: Option<Backdrop>,
    #[serde(skip)]
    #[reflect_skip]
    session: Option<BoardSession>,
    /// The game that takes the table once it is loaded.
    #[serde(skip)]
    #[reflect_skip]
    upcoming: Option<Upcoming>,
    /// The online game this machine hosts or joined, instead of a hot-seat one.
    #[serde(skip)]
    #[reflect_skip]
    online: OnlineGame,
    /// The menu button a controller selected.
    #[serde(skip)]
    #[reflect_skip]
    selection: Selection,
    /// The menu over the game on the table.
    #[serde(skip)]
    #[reflect_skip]
    menu: GameMenu,
    /// The Steam friend's lobby the player is asked about: whether to leave this game for it.
    #[serde(skip)]
    #[reflect_skip]
    invite: Option<JoinRequest>,
}

/// The map of the next game without pieces, which the game is then played on.
struct Backdrop {
    map: MapChoice,
    /// The board's objects, unless they could not be created.
    root: Option<GameObject>,
}

struct BoardSession {
    /// The game as the board shows it: a roll waits here until its dice rest.
    state: GameState,
    /// Who plays at this machine.
    seat: LocalSeat,
    /// The moves the game made that the board has not shown yet, in the game's order.
    arrived: VecDeque<Move>,
    /// The local player's moves for the online host, which answers each one.
    requests: Vec<Move>,
    /// The tumble of the local player's own throw, which the board shows while the online
    /// host has yet to answer it.
    thrown: Option<Recording>,
    pieces: BoardPieces,
    trade: TradeDialog,
    bank: BankDialog,
    development: DevelopmentDialog,
    robber: RobberFlow,
    /// The marks on what the player at the screen may choose on the board.
    highlights: Highlights,
    dice: DiceView,
    root: GameObject,
    /// The piece the active player picked to build, while they place it.
    build: Option<Placement>,
    /// The card of the hand on the screen under the pointer.
    hovered: Option<CardId>,
    /// The part of the HUD under the pointer, whose tooltip shows.
    spot: Option<HudSpot>,
    /// Whether the chart of the rolls is open.
    chart: bool,
    /// What the players said and did.
    chat: Chat,
    /// The produced cards on their way to their receivers.
    flights: Flights,
    /// The development cards just played, shown over the table one after the other.
    played: PlayedCards,
    /// The card of the hand being pressed or dragged.
    drag: CardDrag,
    /// The order each player keeps their hand in on this screen.
    orders: HandOrders,
    /// The cards of the hand on the screen as they move.
    hand: HandMotion,
}

/// What the pointer does with the hand on the screen this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HandInput {
    /// Nothing, so the rest of the screen takes the input.
    Idle,
    /// It holds a card or just dropped one.
    Dragging,
    /// It clicked a card.
    Clicked(CardId),
}

impl BoardSession {
    /// Moves the animations `seconds` on, and shows the moves that arrived once the dice
    /// rest. The flying cards and dropping pieces never hold anything up: they show what
    /// already happened.
    fn advance(&mut self, view: &mut BoardView<'_>, seconds: f32) {
        self.flights.advance(seconds);
        self.played.advance(seconds);
        self.pieces.animate(view.scene, seconds);
        self.dice.advance(view.scene, seconds);
        self.show_arrived(view);
    }

    /// Whether a roll is on its way: its dice tumble, or the host has yet to answer the
    /// local player's own throw.
    fn throwing(&self) -> bool {
        self.dice.tumbling() || self.thrown.is_some()
    }

    /// Shows the local player's own throw as soon as it goes to the host, whose answer
    /// carries the same tumble. The roll itself counts only once the host answers.
    fn show_throw(&mut self, recording: Option<Recording>) {
        self.thrown = recording.filter(|recording| self.dice.play(recording));
    }

    /// Carries out a HUD command or a click on the board. The hand can always be arranged.
    /// While the dice tumble nothing else takes input. While the cards dialog is open, the
    /// robber is out or a trade is open, only that dialog takes input.
    fn take_input(&mut self, view: &mut BoardView<'_>, board: GameObject, input: &Input) {
        if input.hud_clicked(SORT_HAND) {
            self.sort_hand();
        }
        if input.hud_clicked(TOGGLE_ROLLS) {
            self.chart = !self.chart;
        }
        let hand = self.update_hand(view, input);
        self.spot = HudPointer::of(input).and_then(|pointer| HudSpot::at(&self.state, &pointer));
        if self.throwing() || hand == HandInput::Dragging {
            return;
        }
        if self.update_development(view, input) {
            return;
        }
        let card = match hand {
            HandInput::Clicked(card) => Some(card),
            HandInput::Idle | HandInput::Dragging => None,
        };
        let trade = self.trade.update(&self.state, self.seat, input, card);
        self.submit_all(view, trade);
        let bank = self.bank.update(&self.state, self.seat, input, card);
        self.submit_all(view, bank);
        // What the HUD covers of the board takes no clicks.
        let reachable = (!self.pointer_on_hud(input)).then_some(board);
        let robber = self
            .robber
            .update(view, &self.state, self.seat, reachable, input, card);
        self.submit_all(view, robber);
        if self.robber.holds_screen(&self.state, self.seat) || self.trading() {
            if self.build.take().is_some() {
                self.refresh_hints(view);
            }
            return;
        }
        if !self.seat.acts(&self.state) || card.is_some() {
            return;
        }
        if let Some(command) = TurnCommand::clicked(input) {
            self.run(view, command);
        } else if input.action(PLACE_ACTION).just_pressed() {
            let point = reachable.and_then(|board| pick_pointer(view.scene, board, input));
            if let Some(point) = point {
                self.place_at(view, point);
            }
        }
    }

    /// Takes the pointer off the table: a held card goes back to the hand and no tooltip shows.
    fn release_pointer(&mut self) {
        self.drag = CardDrag::default();
        self.hovered = None;
        self.spot = None;
    }

    /// Sends the local player's `next` move to the game. In hot-seat this machine's rules
    /// are the game, so the move arrives at once; online the host answers, and the move
    /// arrives here when it reaches every machine. A move the rules refuse goes nowhere.
    fn submit(&mut self, view: &mut BoardView<'_>, next: Move) {
        if let Err(rejection) = self.state.check(&next.action) {
            return report_refusal(&next.action, rejection);
        }
        match self.seat {
            LocalSeat::HotSeat => {
                self.arrived.push_back(next);
                self.show_arrived(view);
            }
            LocalSeat::Fixed(_) => self.requests.push(next),
        }
    }

    fn submit_all(&mut self, view: &mut BoardView<'_>, actions: impl IntoIterator<Item = Action>) {
        for action in actions {
            self.submit(view, action.into());
        }
    }

    /// Shows the arrived moves in order. A roll with a recording first plays its tumble,
    /// and it and every move after it wait until the dice rest.
    fn show_arrived(&mut self, view: &mut BoardView<'_>) {
        while !self.dice.tumbling() {
            let Some(next) = self.arrived.front_mut() else {
                return;
            };
            if let Some(tumble) = next.recording.take() {
                let shown = self.thrown.take().is_some_and(|thrown| thrown == tumble);
                if !shown && self.dice.play(&tumble) {
                    return;
                }
            }
            let action = next.action;
            self.arrived.pop_front();
            match self.state.apply(&action) {
                Ok(events) => self.show(view, &events),
                Err(rejection) => report_refusal(&action, rejection),
            }
        }
    }

    /// Shows what an applied action did: flying cards, dropping pieces, the dialogs' next
    /// steps and the highlights of the next choice.
    fn show(&mut self, view: &mut BoardView<'_>, events: &[Event]) {
        self.build = None;
        for entry in chat::describe(&self.state, self.seat, events) {
            self.chat.add(entry);
        }
        self.flights.start(events);
        self.reveal_plays(events);
        self.pieces.show(view, self.state.grid(), events);
        self.robber.applied(&self.state, self.seat, events);
        self.trade.follow(&self.state, self.seat);
        self.bank.applied(events);
        self.development.applied(events);
        self.refresh_hints(view);
    }

    /// Shows everyone the development card played in `events`, if one was. The card a player
    /// sees leave the hand on their screen is the one that shows, unless another shows now.
    fn reveal_plays(&mut self, events: &[Event]) {
        for play in events.iter().filter_map(Play::of) {
            let face = CardFace::Development(play.card);
            let from = if self.played.is_empty() {
                self.hand.take(play.player, face)
            } else {
                None
            };
            self.played.show(play, from);
        }
    }

    /// Passes input to the cards dialog and returns whether it took it: the dialog is open,
    /// or a card it played changed the phase. The board highlights follow the new phase,
    /// such as the free roads of road building.
    fn update_development(&mut self, view: &mut BoardView<'_>, input: &Input) -> bool {
        let phase = self.state.phase();
        let play = self.development.update(&self.state, input);
        self.submit_all(view, play);
        if self.development.is_open() && self.build.take().is_some() {
            self.refresh_hints(view);
        }
        self.state.phase() != phase || self.development.is_open()
    }

    /// Passes the pointer to the hand on the screen: the card under it lifts, a press picks
    /// it up, and it follows the pointer until it is let go.
    fn update_hand(&mut self, view: &mut BoardView<'_>, input: &Input) -> HandInput {
        let Some(pointer) = HudPointer::of(input) else {
            self.hovered = None;
            return self.hand_input();
        };
        let button = input.action(PLACE_ACTION);
        if button.just_pressed() {
            self.grab(&pointer);
        } else if self.drag.pressed().is_some() {
            self.drag.follow(pointer.at, pointer.viewport.height());
            if !button.pressed() {
                return self.let_go(view, pointer.viewport);
            }
        }
        self.hovered = self.hover(&pointer);
        self.hand_input()
    }

    fn hand_input(&self) -> HandInput {
        match self.drag.pressed() {
            Some(_) => HandInput::Dragging,
            None => HandInput::Idle,
        }
    }

    /// Presses on the card under `pointer`, if any.
    fn grab(&mut self, pointer: &HudPointer) {
        let Some(shown) = self.hand_on_screen(pointer.viewport) else {
            return;
        };
        let card = shown.layout.card_at(pointer.at);
        let mut cards = shown.layout.cards.iter();
        if let Some(placed) = cards.find(|placed| card == Some(placed.id)) {
            let centre = hand::centre(placed.rect);
            self.drag.grab(placed.id, centre.x, pointer.at);
        }
    }

    /// Lets go of the pressed card: a dragged one is played when it is held over the table,
    /// and otherwise lands in the place that is open for it.
    fn let_go(&mut self, view: &mut BoardView<'_>, viewport: UiRect) -> HandInput {
        let plays = self.plays_held(viewport);
        match self.drag.release() {
            Some(Release::Clicked(card)) => return HandInput::Clicked(card),
            Some(Release::Dropped(held)) if plays => self.play_dragged(view, held.id),
            Some(Release::Dropped(held)) => self.settle(held, viewport),
            None => {}
        }
        HandInput::Dragging
    }

    /// Puts `held` in the place it was let go over in the hand on the screen.
    fn settle(&mut self, held: HeldCard, viewport: UiRect) {
        let Some(player) = self.player_on_screen() else {
            return;
        };
        let cards = self.orders.cards(&self.state, player);
        if let Some(place) = hand::landing(&cards, screens::hand_area(viewport), held) {
            self.orders.arrange(player, held.id, place);
        }
    }

    /// Sorts the hand on the screen.
    fn sort_hand(&mut self) {
        if let Some(player) = self.player_on_screen() {
            self.orders.sort(player);
        }
    }

    /// Whether letting go of the held card now plays it.
    fn plays_held(&self, viewport: UiRect) -> bool {
        let free = !self.throwing()
            && !self.development.is_open()
            && !self.robber.holds_screen(&self.state, self.seat)
            && !self.trading();
        let playable = |held: HeldCard| development::can_play(&self.state, held.id);
        free && self.seat.acts(&self.state)
            && self.drag.raised(viewport.height())
            && self.drag.held().is_some_and(playable)
    }

    /// Plays `card`, let go above the hand, or leaves it to spring back when the rules refuse it.
    fn play_dragged(&mut self, view: &mut BoardView<'_>, card: CardId) {
        let play = match card.face {
            CardFace::Development(kind) if development::can_play(&self.state, card) => {
                self.development.start(&self.state, kind)
            }
            _ => CardPlay::Refused,
        };
        if play == CardPlay::Refused {
            return;
        }
        self.hand.play(card);
        self.build = None;
        self.refresh_hints(view);
        if let CardPlay::Act(action) = play {
            self.submit(view, action.into());
        }
    }

    /// The card of the hand on the screen under the pointer, given the card hovered last
    /// frame so a raised card keeps the hover. A pressed card stays hovered until it is
    /// dragged off.
    fn hover(&self, pointer: &HudPointer) -> Option<CardId> {
        if self.drag.held().is_some() {
            return None;
        }
        self.drag.pressed().or_else(|| {
            let shown = self.hand_on_screen(pointer.viewport)?;
            shown.layout.card_at(pointer.at)
        })
    }

    /// Moves the cards of the hand on the screen `seconds` on, after this frame's input and
    /// moves: the cards the player lost leave for the table and the rest spring towards
    /// where they belong now.
    fn move_hand(&mut self, viewport: UiRect, seconds: f32) {
        self.drag.sway(seconds, viewport.height());
        self.follow_hands();
        if self.hand.player() != self.player_on_screen() {
            self.drag = CardDrag::default();
        }
        match self.hand_on_screen(viewport) {
            Some(shown) => {
                let flying = self.flying_cards(shown.player);
                self.hand.show(shown, viewport, flying);
            }
            None => self.hand.cover(),
        }
        self.hand.advance(seconds);
    }

    /// Brings every player's order up to date with their hand, and the cards on the screen
    /// with it.
    fn follow_hands(&mut self) {
        let on_screen = self.hand.player();
        for index in 0..self.state.players().len() {
            let player = PlayerId::from_index(index);
            if on_screen != Some(player) {
                self.orders.follow(&self.state, player, &Handled::default());
                continue;
            }
            let held = self.drag.pressed();
            let mut offered = self.hand.offered();
            offered.retain(|&card| held != Some(card));
            let handled = Handled { offered, held };
            let kept = self.orders.follow(&self.state, player, &handled);
            self.hand.keep(&kept);
            self.drag.keep(&kept);
        }
    }

    /// The cards of `player`'s hand that are still flying to it from their tiles.
    fn flying_cards(&self, player: PlayerId) -> Vec<CardId> {
        let hand = self.state.player(player).hand;
        let arriving = self.flights.arriving(player);
        let mut cards = hand::cards_of(&self.state, player);
        cards.retain(|&card| animation::in_flight(card, &hand, &arriving));
        cards
    }

    /// The hand the screen shows and where its cards belong: the open dialog's, or the hand
    /// of the player at the screen.
    fn hand_on_screen(&self, viewport: UiRect) -> Option<ShownHand> {
        let player = self.player_on_screen()?;
        let layout = self.lay_out(player, viewport);
        let layout = match self.dialog_hand() {
            Some(DialogHand::Shown(picked)) => picked.mark(layout),
            _ => screens::play_hand(&self.state, self.seat, layout),
        };
        Some(ShownHand { player, layout })
    }

    /// Whose hand the screen shows.
    fn player_on_screen(&self) -> Option<PlayerId> {
        match self.dialog_hand() {
            Some(DialogHand::Shown(picked)) => Some(picked.player),
            Some(DialogHand::Covered) => None,
            None => Some(self.seat.player(&self.state)),
        }
    }

    /// What the open dialog does with the hand, if one is open that concerns it.
    fn dialog_hand(&self) -> Option<DialogHand> {
        let (state, seat) = (&self.state, self.seat);
        let robber = self.robber.dialog().hand(state, seat);
        robber
            .or_else(|| self.trade.hand(state, seat))
            .or_else(|| self.bank.hand(state))
    }

    /// `player`'s hand in their order: the held card with the pointer and the others apart
    /// where it lands, or else the hovered one raised.
    fn lay_out(&self, player: PlayerId, viewport: UiRect) -> HandLayout {
        let cards = self.orders.cards(&self.state, player);
        let area = screens::hand_area(viewport);
        match self.drag.held().filter(|held| cards.contains(&held.id)) {
            Some(held) => {
                let landing = hand::landing(&cards, area, held);
                let landing = landing.filter(|_| !self.plays_held(viewport));
                hand::layout_around(&cards, area, held, landing)
            }
            None => hand::layout(&cards, area, self.hovered),
        }
    }

    fn play_screen(&self, ui: &UiContext, viewport: UiRect, scene: &Scene) -> Element {
        let dialogs = Dialogs {
            development: &self.development,
            trade: &self.trade,
            bank: &self.bank,
            robber: self.robber.dialog(),
        };
        let turn = screens::TurnView {
            seat: self.seat,
            build: self.build,
            tumbling: self.throwing(),
            spot: self.spot,
            chart: self.chart,
            chat: &self.chat,
            hand: &self.hand,
        };
        let origin = |tile| self.tile_on_screen(scene, viewport, tile);
        let flights = screens::FlightView {
            flights: &self.flights,
            origin: &origin,
        };
        screens::play(
            ui,
            viewport,
            &self.state,
            turn,
            dialogs,
            flights,
            self.played.shown(),
        )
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
        if let TurnCommand::Build(placement) = command {
            self.toggle_build(placement);
            return self.refresh_hints(view);
        }
        self.build = None;
        self.refresh_hints(view);
        let next = match command {
            TurnCommand::Roll => self.throw_dice(view),
            TurnCommand::EndTurn => Action::end_turn(player).into(),
            TurnCommand::BuyDevelopmentCard => Action::buy_development_card(player).into(),
            TurnCommand::Build(_) => return,
        };
        self.submit(view, next);
    }

    /// Throws the dice in the physics: the roll they land on, with the tumble every machine
    /// plays back before the roll applies.
    fn throw_dice(&self, view: &BoardView<'_>) -> Move {
        let throw = self.dice.throw(view, self.state.throw_seed());
        Move {
            action: Action::roll(self.state.active_player(), throw.dice),
            recording: Some(Recording::from(&throw.recording)),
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
        let action = self
            .placement()
            .and_then(|placement| placement.action_at(&self.state, point));
        self.submit_all(view, action);
    }

    /// What the player at the screen places now, if anything.
    fn placement(&self) -> Option<Placement> {
        let acts = self.seat.acts(&self.state);
        Placement::current(&self.state, self.build).filter(|_| acts)
    }

    /// Highlights what the player at the screen may choose on the board.
    fn refresh_hints(&mut self, view: &mut BoardView<'_>) {
        let choices = match self.placement() {
            Some(placement) => Some(self.pieces.choices(&self.state, placement)),
            None => self.robber.choices(&self.state, self.seat),
        };
        self.highlights.show(view, choices);
        self.robber.sync_board(view, &self.state);
    }

    /// Whether the pointer is over a part of the HUD that covers the board.
    fn pointer_on_hud(&self, input: &Input) -> bool {
        screens::pointer_on_hud(input, &self.state, self.seat, self.chart, &self.chat)
    }

    /// The choice on the board a click would take now: none while the pointer is over the
    /// HUD or holds a card, a robber dialog is open, or the dice tumble.
    fn pointed_choice(&self, scene: &Scene, board: GameObject, input: &Input) -> Option<Choice> {
        let blocked = self.throwing()
            || self.drag.pressed().is_some()
            || *self.robber.dialog() != RobberDialog::Closed
            || self.pointer_on_hud(input);
        if blocked {
            return None;
        }
        let point = pick_pointer(scene, board, input)?;
        let grid = self.state.grid();
        match self.placement() {
            Some(placement) => placement.pick(grid, point).map(Choice::Spot),
            None => pick_tile(grid, point).map(Choice::Tile),
        }
    }
}

impl ComponentHud for BoardController {
    fn build_hud(
        this: HookTarget<Self>,
        ctx: ComponentReadContext,
        ui: &UiContext,
        viewport: UiRect,
    ) -> Option<Element> {
        // The engine moves the HUD to where the viewport starts, which is not the corner of the
        // window in the editor.
        let viewport = UiRect::from_min_size(UiPoint::ZERO, viewport.size());
        this.read(ctx.scene, |controller| {
            let screen = controller
                .menu_screen(ui, viewport)
                .unwrap_or_else(|| controller.game_screen(ui, viewport, ctx.scene));
            match controller.invite_question(ui, viewport) {
                Some(question) => stack().children([screen, question]),
                None => screen,
            }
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

/// How far right of the middle the board lies before a game, in view widths: clear of the panel
/// of the setup or the lobby, so its whole map shows.
const MENU_BOARD_ASIDE: f32 = 0.14;

/// Lets `write` change how the main camera moves.
fn steer_camera(scene: &mut Scene, write: impl FnOnce(&mut ComponentOrbitCamera)) {
    if let Some((object, _)) = scene.main_camera() {
        scene.write_component(object, write);
    }
}

impl BoardController {
    /// One frame: the online match, then the screen that takes input now.
    fn step(
        &mut self,
        ctx: &mut ComponentEventContext<'_>,
        resources: &mut Resources,
        input: &Input,
    ) {
        self.update_online(ctx, resources);
        let menu_input = MenuInput {
            input,
            pressed: self.update_selection(resources, input),
        };
        let paused = self.online_note().is_some();
        // The question takes all input, also the press that answers it.
        let asked = self.invite.is_some();
        if asked {
            match friend_invite::answer(&menu_input) {
                Some(Answer::Join) => return self.accept_invite(ctx, resources),
                Some(Answer::Stay) => self.invite = None,
                None => {}
            }
        } else if self.update_game_menu(ctx, resources, &menu_input) {
            return;
        }
        let covered = asked || self.menu.is_open();
        if self.session.is_none() {
            self.ensure_backdrop(ctx);
        }
        self.start_upcoming(ctx);
        let drifting = self.session.is_none();
        steer_camera(ctx.scene, |rig| {
            rig.drifting = drifting;
            rig.aside = if drifting { MENU_BOARD_ASIDE } else { 0.0 };
        });
        if !covered {
            self.update_chat(resources, input);
        } else if let Some(session) = &mut self.session {
            session.chat.close();
        }
        let seconds = resources.time.delta_time;
        match self.session.as_ref().map(|session| session.state.phase()) {
            None if paused || self.starting() => {}
            None if self.online.lobby().is_some() => self.update_lobby(resources, &menu_input),
            None => self.update_front(resources, &menu_input),
            Some(Phase::GameOver { .. }) => {
                if let Some(session) = &mut self.session {
                    session.played.advance(seconds);
                }
                if input.hud_clicked(CLOSE_GAME) {
                    self.close_game(ctx, &mut resources.network);
                }
            }
            Some(_) => {
                self.play(ctx, input, !paused && !covered, seconds);
            }
        }
        // Last, so the question is on the screen before a press can answer it.
        self.update_steam(ctx, resources);
    }

    /// The button on the note over a stopped game and the menu over a running one. Returns
    /// whether the player left.
    fn update_game_menu(
        &mut self,
        ctx: &mut ComponentEventContext<'_>,
        resources: &mut Resources,
        input: &MenuInput<'_>,
    ) -> bool {
        if self.online_note().is_some() && input.clicked(LEAVE_ONLINE) {
            self.close_game(ctx, &mut resources.network);
            return true;
        }
        let menu_was_open = self.menu.is_open();
        if let Some(command) = self.menu.update(input, self.in_play()) {
            // The others hear of it here, before the program closes.
            self.close_game(ctx, &mut resources.network);
            if command == MenuCommand::Quit {
                resources.host_commands.push(HostCommand::Quit);
            }
            return true;
        }
        if self.menu.is_open() && !menu_was_open {
            self.selection
                .opened_on(game_menu::RESUME, input.input, &mut resources.input);
        }
        false
    }

    /// The menu that fills the screen, if one does: the end of an online game, the lobby or a
    /// front page.
    fn menu_screen(&self, ui: &UiContext, viewport: UiRect) -> Option<Element> {
        let ended = self.online_note();
        if let Some(note) = ended.filter(|note| note.stop != Stop::Paused) {
            return Some(screens::online_note(ui, viewport, &note));
        }
        if self.session.is_some() || self.starting() {
            return None;
        }
        Some(match self.online.lobby() {
            Some(lobby) => lobby.hud(ui, viewport),
            None => {
                let style = self.map.map(|map| map.style).unwrap_or_default();
                self.front.hud(ui, viewport, style)
            }
        })
    }

    /// The game on the table or on its way there, under what stops it and its menu.
    fn game_screen(&self, ui: &UiContext, viewport: UiRect, scene: &Scene) -> Element {
        let screen = match &self.session {
            None => Upcoming::hud(ui, viewport),
            Some(session) => match session.state.phase() {
                Phase::GameOver { winner } => {
                    let played = session.played.shown();
                    let (state, chat) = (&session.state, &session.chat);
                    screens::win(ui, viewport, state, session.seat, winner, played, chat)
                }
                _ => session.play_screen(ui, viewport, scene),
            },
        };
        let screen = match self.online_note() {
            Some(note) => screens::paused(ui, viewport, screen, &note),
            None => screen,
        };
        match self.open_game_menu(ui, viewport) {
            Some(menu) => stack().children([screen, menu]),
            None => screen,
        }
    }

    /// The question whether to leave for a Steam friend's game, while it is open.
    fn invite_question(&self, ui: &UiContext, viewport: UiRect) -> Option<Element> {
        let friend = &self.invite.as_ref()?.friend_name;
        let costs = match self.leaving_costs() {
            Some(costs) => format!("If you leave, {costs}."),
            None => "There is nothing left to leave here.".to_owned(),
        };
        Some(friend_invite::hud(ui, viewport, friend, &costs))
    }

    /// The menu over the game on the table, while it is open.
    fn open_game_menu(&self, ui: &UiContext, viewport: UiRect) -> Option<Element> {
        let session = self.session.as_ref()?;
        let open = self.menu.is_open() && self.in_play();
        open.then(|| game_menu::hud(ui, viewport, session.seat, self.online.is_host()))
    }

    /// Moves the controller's selection, and returns the menu button it pressed.
    fn update_selection(&mut self, resources: &mut Resources, input: &Input) -> Option<ElementId> {
        let mut selection = std::mem::take(&mut self.selection);
        let seconds = resources.time.delta_time;
        let menu = |ui: &UiContext, viewport: UiRect| {
            self.invite_question(ui, viewport)
                .or_else(|| self.menu_screen(ui, viewport))
                .or_else(|| self.open_game_menu(ui, viewport))
        };
        let pressed = selection.update(input, &mut resources.input, seconds, menu);
        self.selection = selection;
        pressed
    }

    /// The chat of the game on the table, also while it is paused or won.
    fn update_chat(&mut self, resources: &mut Resources, input: &Input) {
        if let Some(session) = &mut self.session {
            let (state, chat) = (&session.state, &mut session.chat);
            let message = chat.update(input, &mut resources.input);
            match (message, session.seat) {
                (Some(message), LocalSeat::HotSeat) => {
                    chat.say(state, state.active_player(), &message);
                }
                (Some(message), LocalSeat::Fixed(_)) => self.online.say(message),
                (None, _) => {}
            }
        }
    }

    /// The menu, the local game's setup and the online forms.
    fn update_front(&mut self, resources: &mut Resources, input: &MenuInput<'_>) {
        match self.front.update(input) {
            Some(FrontCommand::StartLocal) => self.start_local(),
            Some(FrontCommand::Map { command }) => {
                self.map = Some(command.change(self.next_map()));
            }
            Some(FrontCommand::OpenOnline { launch }) => {
                self.open_online(&launch, &mut resources.network, &mut resources.steam);
            }
            Some(FrontCommand::Quit) => resources.host_commands.push(HostCommand::Quit),
            None => {}
        }
    }

    /// The online lobby.
    fn update_lobby(&mut self, resources: &mut Resources, input: &MenuInput<'_>) {
        let clicked = self.online.lobby().and_then(|lobby| lobby.update(input));
        match clicked {
            Some(LobbyCommand::ChooseColor { color }) => self.online.choose_color(color),
            Some(LobbyCommand::Map { command }) => {
                if let Some(map) = self.online.lobby_map() {
                    self.online.choose_map(command.change(map));
                }
            }
            Some(LobbyCommand::Invite) => self.online.invite_friends(&resources.steam),
            Some(LobbyCommand::Start) => self.online.start(),
            Some(LobbyCommand::Leave) => {
                self.online.leave(&mut resources.network);
            }
            None => {}
        }
    }

    /// Takes the player's name and a join request from Steam.
    fn update_steam(&mut self, ctx: &mut ComponentEventContext<'_>, resources: &mut Resources) {
        let steam = &mut resources.steam;
        if self.front.steam_name.is_none() {
            self.front.steam_name = steam.player_name();
        }
        if let Some(request) = steam.take_join_request() {
            self.take_request(ctx, request, &mut resources.network, steam);
        }
    }

    /// Joins the friend's lobby of `request`, or first asks a player who would leave a lobby or
    /// a game for it. The newest request counts, and one for the lobby this machine is in asks
    /// for nothing.
    fn take_request(
        &mut self,
        ctx: &mut ComponentEventContext<'_>,
        request: JoinRequest,
        network: &mut Network,
        steam: &mut Steam,
    ) {
        if self.online.in_steam_lobby(request.lobby) {
            self.invite = None;
        } else if self.invite.is_some() || self.leaving_costs().is_some() {
            self.invite = Some(request);
        } else {
            self.join_friend(ctx, request, network, steam);
        }
    }

    /// Leaves for the friend's game the player was asked about.
    fn accept_invite(&mut self, ctx: &mut ComponentEventContext<'_>, resources: &mut Resources) {
        if let Some(request) = self.invite.take() {
            self.join_friend(ctx, request, &mut resources.network, &mut resources.steam);
        }
    }

    /// Leaves whatever is open at this machine and joins the friend's lobby of `request`.
    fn join_friend(
        &mut self,
        ctx: &mut ComponentEventContext<'_>,
        request: JoinRequest,
        network: &mut Network,
        steam: &mut Steam,
    ) {
        self.close_game(ctx, network);
        let launch = self.front.friend_launch(request);
        self.open_online(&launch, network, steam);
    }

    /// What happens if the player leaves now, or `None` with nothing to lose: before a lobby
    /// answered, and once a game is over.
    fn leaving_costs(&self) -> Option<&'static str> {
        if self.online_over() {
            return None;
        }
        let hosts = self.online.is_host();
        if let Some(LobbyView::Open { .. }) = self.online.lobby() {
            return Some(if hosts {
                "the lobby closes for everyone"
            } else {
                "your place in the lobby is free for others"
            });
        }
        let seat = if self.starting() {
            // In the frame of the start, only the match has the seat yet.
            let upcoming = self.upcoming.as_ref().map(|upcoming| upcoming.seat);
            upcoming.or_else(|| self.online.seat())
        } else {
            let session = self.session.as_ref().filter(|_| self.in_play());
            session.map(|session| session.seat)
        };
        seat.map(|seat| game_menu::leaving_costs(seat, hosts))
    }

    /// Opens or joins a lobby, or returns to where it was asked for with what went wrong.
    fn open_online(&mut self, launch: &Launch, network: &mut Network, steam: &mut Steam) {
        self.front.opening_online(launch);
        let map = self.next_map();
        if let Err(error) = self.online.open(launch, network, steam, map) {
            eprintln!("Catan online game failed: {error}");
            self.front.online_failed(&launch.opening, error.to_string());
        }
    }

    /// Whether a game is on its way to the table, from the moment its players started it.
    fn starting(&self) -> bool {
        self.session.is_none() && (self.upcoming.is_some() || self.online.match_started())
    }

    /// The map of the next game from this machine, drawn on the first call.
    fn next_map(&mut self) -> MapChoice {
        *self.map.get_or_insert_with(|| MapChoice {
            seed: randomness::game_seed(),
            style: MapStyle::default(),
        })
    }

    /// Starts a local game on the board behind the setup.
    fn start_local(&mut self) {
        let map = self.next_map();
        match GameState::on_map(&self.front.setup().players(), map) {
            Ok(state) => self.upcoming = Some(Upcoming::new(state, LocalSeat::HotSeat)),
            Err(error) => {
                self.front.start_failed();
                eprintln!("Catan game could not be created: {error}");
            }
        }
    }

    /// Puts the upcoming game on the table once it is ready.
    fn start_upcoming(&mut self, ctx: &mut ComponentEventContext<'_>) {
        let assets = ctx.registries.assets();
        let Some(upcoming) = self.upcoming.take_if(|upcoming| upcoming.ready(assets)) else {
            return;
        };
        let seat = upcoming.seat;
        match Self::spawn_session(ctx, upcoming.state, seat) {
            Ok(mut session) => {
                session.arrived = upcoming.arrived;
                session.chat = upcoming.chat;
                self.begin(ctx, session);
            }
            Err(error) => self.board_failed(seat, error.as_ref()),
        }
    }

    /// Says on the screen the game started from that its board could not be made.
    fn board_failed(&mut self, seat: LocalSeat, error: &dyn std::error::Error) {
        let problem = format!("The board could not be created: {error}");
        match seat {
            LocalSeat::HotSeat => {
                self.front.start_failed();
                eprintln!("{problem}");
            }
            LocalSeat::Fixed(_) => self.online.fail(problem),
        }
    }

    /// Puts `session` on the table in place of the backdrop.
    fn begin(&mut self, ctx: &mut ComponentEventContext<'_>, session: BoardSession) {
        self.session = Some(session);
        self.map = None;
        if let Some(root) = self.backdrop.take().and_then(|backdrop| backdrop.root) {
            ctx.scene.delete(root);
        }
    }

    /// Lays out the map of the lobby or of the next local game, unless it already lies on the
    /// table. A game on its way keeps the map its players saw.
    fn ensure_backdrop(&mut self, ctx: &mut ComponentEventContext<'_>) {
        let map = self.online.lobby_map().unwrap_or_else(|| self.next_map());
        let lies = |backdrop: &Backdrop| backdrop.map == map || self.starting();
        if self.backdrop.as_ref().is_some_and(lies) {
            return;
        }
        if let Some(root) = self.backdrop.take().and_then(|backdrop| backdrop.root) {
            ctx.scene.delete(root);
        }
        let root = GameState::on_map(&self.front.setup().players(), map)
            .map_err(Into::into)
            .and_then(|state| Self::spawn_board(ctx, &state))
            .inspect_err(|error| eprintln!("Catan menu board could not be created: {error}"))
            .ok();
        self.backdrop = Some(Backdrop { map, root });
        upcoming::load(ctx.registries.assets());
    }

    /// The board of `state` without its pieces.
    fn spawn_board(
        ctx: &mut ComponentEventContext<'_>,
        state: &GameState,
    ) -> ViewResult<GameObject> {
        let root = create_root(ctx);
        let mut view = BoardView {
            scene: ctx.scene,
            registries: ctx.registries,
            root,
        };
        if let Err(error) = view.spawn(state) {
            view.scene.delete(root);
            return Err(error);
        }
        Ok(root)
    }

    /// Plays the session's animations on, and takes `input` if `takes_input`: not while the
    /// game is paused or under its menu.
    fn play(
        &mut self,
        ctx: &mut ComponentEventContext<'_>,
        input: &Input,
        takes_input: bool,
        seconds: f32,
    ) {
        let Some(session) = &mut self.session else {
            return;
        };
        let mut view = BoardView {
            scene: ctx.scene,
            registries: ctx.registries,
            root: session.root,
        };
        session.advance(&mut view, seconds);
        if takes_input {
            session.take_input(&mut view, ctx.game_object, input);
        } else {
            session.release_pointer();
        }
        if let Some(viewport) = HudPointer::viewport(input) {
            session.move_hand(viewport, seconds);
        }
        let choice = takes_input
            .then(|| session.pointed_choice(view.scene, ctx.game_object, input))
            .flatten();
        session.highlights.point_at(view.scene, choice, seconds);
        let ghost = session.highlights.pointed();
        session.pieces.make_way(view.scene, ghost);
        for next in std::mem::take(&mut session.requests) {
            let recording = next.recording.clone();
            if self.online.request(next) {
                session.show_throw(recording);
            }
        }
    }

    /// Opens the game the environment asks for on the first frame, and takes what the
    /// online match did since the last one.
    fn update_online(&mut self, ctx: &mut ComponentEventContext<'_>, resources: &mut Resources) {
        let elapsed = resources.time.static_duration();
        let network = &mut resources.network;
        if let Some(launch) = self.online.environment_launch() {
            self.open_online(&launch, network, &mut resources.steam);
        }
        for event in self.online.update(network, elapsed) {
            match event {
                OnlineEvent::Began { game, seat } => {
                    self.delete_session(ctx);
                    self.upcoming = Some(Upcoming::new(*game, LocalSeat::Fixed(seat)));
                }
                OnlineEvent::Applied { action, recording } => {
                    let next = Move { action, recording };
                    if let Some(upcoming) = &mut self.upcoming {
                        upcoming.arrived.push_back(next);
                    } else if let Some(session) = &mut self.session {
                        session.arrived.push_back(next);
                    }
                }
                OnlineEvent::Said { player, text } => {
                    if let Some(upcoming) = &mut self.upcoming {
                        upcoming.chat.say(&upcoming.state, player, &text);
                    } else if let Some(session) = &mut self.session {
                        session.chat.say(&session.state, player, &text);
                    }
                }
                OnlineEvent::Refused { action, refusal } => {
                    if let Some(session) = &mut self.session {
                        session.thrown = None;
                    }
                    match refusal {
                        ActionRefusal::Rules(rejection) => report_refusal(&action, rejection),
                        refusal => eprintln!("Catan's host refused {action:?}: {refusal:?}"),
                    }
                }
                OnlineEvent::ColorTaken { .. } => {}
            }
        }
        if let Some(failure) = self.online.take_failed_opening(network) {
            self.front.online_failed(&failure.opening, failure.problem);
        }
    }

    /// What keeps the online game from going on, unless the game has a winner to show.
    fn online_note(&self) -> Option<online_game::OnlineNote> {
        let game = self.session.as_ref().map(|session| &session.state);
        match game.map(GameState::phase) {
            Some(Phase::GameOver { .. }) => None,
            _ => self.online.note(game),
        }
    }

    /// Whether a game is on the table that has no winner yet and may go on.
    fn in_play(&self) -> bool {
        self.session.as_ref().is_some_and(|session| {
            !matches!(session.state.phase(), Phase::GameOver { .. }) && !self.online_over()
        })
    }

    /// Whether the online game ended without a winner.
    fn online_over(&self) -> bool {
        self.online_note()
            .is_some_and(|note| note.stop == Stop::Over)
    }

    /// Ends the game on this machine and returns to the screen it started from: the
    /// setup for a local game, the menu for an online one.
    fn close_game(&mut self, ctx: &mut ComponentEventContext<'_>, network: &mut Network) {
        if self.online.leave(network) {
            self.front.open_menu();
        }
        self.menu.close();
        self.front.clear_failure();
        self.upcoming = None;
        self.delete_session(ctx);
    }

    fn delete_session(&mut self, ctx: &mut ComponentEventContext<'_>) {
        if let Some(session) = self.session.take() {
            ctx.scene.delete(session.root);
        }
    }

    /// The board and pieces of `state`, played at `seat`.
    fn spawn_session(
        ctx: &mut ComponentEventContext<'_>,
        state: GameState,
        seat: LocalSeat,
    ) -> ViewResult<BoardSession> {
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
                highlights: Highlights::new(&view)?,
                dice: DiceView::new(&mut view)?,
            })
        });
        let SpawnedPieces {
            pieces,
            robber,
            highlights,
            dice,
        } = match spawned {
            Ok(spawned) => spawned,
            Err(error) => {
                view.scene.delete(root);
                return Err(error);
            }
        };
        let mut session = BoardSession {
            state,
            seat,
            arrived: VecDeque::new(),
            requests: Vec::new(),
            thrown: None,
            pieces,
            trade: TradeDialog::default(),
            bank: BankDialog::default(),
            development: DevelopmentDialog::default(),
            robber,
            highlights,
            dice,
            root,
            build: None,
            hovered: None,
            spot: None,
            chart: false,
            chat: Chat::default(),
            flights: Flights::default(),
            played: PlayedCards::default(),
            drag: CardDrag::default(),
            orders: HandOrders::default(),
            hand: HandMotion::default(),
        };
        session.refresh_hints(&mut view);
        Ok(session)
    }
}

/// The session's models besides the board itself.
struct SpawnedPieces {
    pieces: BoardPieces,
    robber: RobberFlow,
    highlights: Highlights,
    dice: DiceView,
}

impl ComponentUpdate for BoardController {
    fn update(
        this: HookTarget<Self>,
        mut ctx: ComponentEventContext,
        resources: &mut Resources,
        input: &Input,
    ) {
        let taken = this.write(ctx.scene, std::mem::take);
        let Some(mut controller) = taken else {
            return;
        };
        controller.step(&mut ctx, resources, input);
        this.write(ctx.scene, |held| *held = controller);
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
        let sea_model: AssetRef<Mesh> = Some(assets.load("models/sea")?).into();
        let grid = state.grid();
        let board = state.board();

        let water = self.picture_material("board")?;
        self.place(
            sea_model,
            "Sea".into(),
            model_transform(PlanePoint::new(0.0, 0.0), SEA_TOP, TILE_RADIUS),
            water,
        );

        for tile in grid.tiles() {
            let data = board.tile(tile);
            let texture = tile_picture(data.terrain);
            let center = grid.tile_position(tile, TILE_RADIUS);
            let material = self.picture_material(texture)?;
            self.place(
                tile_model.clone(),
                format!("{:?} tile {}", data.terrain, tile.index() + 1),
                model_transform(center, TILE_TOP, TILE_RADIUS * 0.996),
                material,
            );

            if let Some(number) = data.token {
                let material = self.art_material(&format!("tokens/{number:02}"))?;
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
                edge.x + PORT_OFFSET * (edge.x - coast.x),
                edge.z + PORT_OFFSET * (edge.z - coast.z),
            );
            let kind = port_name(port.kind);
            let material = self.art_material(&format!("ports/{kind}"))?;
            self.place(
                port_model.clone(),
                format!("{}:1 {kind} port", port.kind.ratio()),
                model_transform(center, SEA_TOP, PORT_WIDTH),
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

    /// A matte material that shows one picture.
    fn picture_material(&self, picture: &str) -> ViewResult<AssetRef<Material>> {
        let maps = Maps {
            base_color: Some(picture),
            ..Default::default()
        };
        self.material(picture, maps, [1.0; 4])
    }

    /// The material of one of the pictures `tools/art/board` writes with its maps.
    fn art_material(&self, art: &str) -> ViewResult<AssetRef<Material>> {
        let maps = Maps {
            base_color: Some(&format!("{art}_color")),
            normal: Some(&format!("{art}_normal")),
            roughness: Some(&format!("{art}_roughness")),
        };
        self.material(art, maps, [1.0; 4])
    }

    fn material(
        &self,
        name: &str,
        maps: Maps<'_>,
        tint: [f32; 4],
    ) -> ViewResult<AssetRef<Material>> {
        let assets = self.registries.assets();
        let key = format!("catan/board_materials/{name}");
        if let Ok(material) = assets.load::<Material>(&key) {
            return Ok(Some(material).into());
        }
        let shader = assets.load("engine/shaders/mesh/pbr")?;
        let mut material = Material::from_shader(self.registries, shader);
        material.set_variable("base_color_factor", ShaderVariableValue::Color(tint));
        // The roughness map scales this, so the map alone decides how a surface shines. A surface
        // without one is fully matte.
        material.set_variable("roughness", ShaderVariableValue::Float(1.0));
        material.set_variable("metallic", ShaderVariableValue::Float(0.0));
        for (slot, texture) in maps.slots() {
            let texture: AssetHandle<Texture> = assets.load(texture)?;
            material.set_variable(
                slot,
                ShaderVariableValue::Texture2D(MaterialTexture::Asset(Some(texture).into())),
            );
        }
        Ok(Some(assets.create(key, material)?).into())
    }
}

/// The maps of a board material, by asset name. The shader uses its plain default for a map
/// that is not set.
#[derive(Clone, Copy, Debug, Default)]
struct Maps<'a> {
    base_color: Option<&'a str>,
    normal: Option<&'a str>,
    roughness: Option<&'a str>,
}

impl<'a> Maps<'a> {
    /// The set maps with the shader variable each one fills.
    fn slots(self) -> impl Iterator<Item = (&'static str, &'a str)> {
        [
            ("base_color_texture", self.base_color),
            ("normal_texture", self.normal),
            ("metallic_roughness_texture", self.roughness),
        ]
        .into_iter()
        .filter_map(|(slot, map)| Some((slot, map?)))
    }
}

fn model_transform(at: PlanePoint, y: f32, scale: f32) -> Transform {
    let mut transform = Transform::from_xyz(at.x, y, at.z);
    transform.scale.fill(scale);
    transform
}

fn tile_picture(terrain: Terrain) -> &'static str {
    match terrain {
        Terrain::Forest => "tile_forest",
        Terrain::Wheat => "tile_wheat",
        Terrain::Sheep => "tile_sheep",
        Terrain::Brick => "tile_brick",
        Terrain::Stone => "tile_stone",
        Terrain::Desert => "tile_desert",
    }
}

fn port_name(kind: PortKind) -> &'static str {
    match kind {
        PortKind::Generic => "any",
        PortKind::Special(Resource::Wood) => "wood",
        PortKind::Special(Resource::Wheat) => "wheat",
        PortKind::Special(Resource::Sheep) => "sheep",
        PortKind::Special(Resource::Brick) => "brick",
        PortKind::Special(Resource::Stone) => "stone",
    }
}
