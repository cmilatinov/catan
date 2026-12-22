//! The active player's turn panel, with the dice, the phase button that rolls or ends the
//! turn, the build bar and the trade and bank trade entries, and their hand fanned out
//! beside it, from which they drag development cards to play them.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::{Dice, GameState, Phase, Resource, ResourceCounts, RobberStep, SetupStep};

use super::super::animation;
use super::super::bank_trade::BANK_OPEN;
use super::super::card_drag::CardDrag;
use super::super::development;
use super::super::hand::{self, CardFace, CardId, HandLayout};
use super::super::local_seat::LocalSeat;
use super::super::pieces::Placement;
use super::super::player_trade::TRADE_OPEN;
use super::super::style::{radius, DARK, DIE_BLANK, DIE_FACE, LABEL, PHASE_TEXT_SIZE, STATUS};
use super::build_bar::{self, BarItem};
use super::{colour_name, colour_swatch, hand_view, Screen};

const ROLL: &str = "catan-roll";
const END_TURN: &str = "catan-end-turn";

const WIDTH: f32 = 560.0;
const HEIGHT: f32 = 316.0;
const MARGIN: f32 = 14.0;
const PADDING: f32 = 16.0;
const DIE_SIZE: f32 = 52.0;
const DICE_X: f32 = PADDING;
/// The row of the dice and the phase button.
const PHASE_ROW_Y: f32 = 72.0;
const PHASE_X: f32 = DICE_X + 2.0 * DIE_SIZE + 2.0 * DIE_GAP;
const DIE_GAP: f32 = 12.0;
const BAR_Y: f32 = PHASE_ROW_Y + DIE_SIZE + 14.0;
const ENTRY_Y: f32 = BAR_Y + build_bar::HEIGHT + 12.0;
const ENTRY_HEIGHT: f32 = 40.0;
const ENTRY_GAP: f32 = 8.0;

const _: () = assert!(
    PADDING + build_bar::WIDTH <= WIDTH - PADDING,
    "the build bar fits the panel"
);
const _: () = assert!(ENTRY_Y + ENTRY_HEIGHT < HEIGHT, "the entries fit the panel");

/// A turn-panel button the player clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum TurnCommand {
    Roll,
    Build(Placement),
    BuyDevelopmentCard,
    EndTurn,
}

impl TurnCommand {
    /// The command whose button was clicked in the last HUD frame, if any.
    pub(in super::super) fn clicked(input: &Input) -> Option<Self> {
        if input.hud_clicked(ROLL) {
            return Some(Self::Roll);
        }
        if input.hud_clicked(END_TURN) {
            return Some(Self::EndTurn);
        }
        BarItem::ALL
            .into_iter()
            .find(|item| input.hud_clicked(item.id()))
            .map(|item| match item {
                BarItem::Piece(placement) => Self::Build(placement),
                BarItem::DevelopmentCard => Self::BuyDevelopmentCard,
            })
    }
}

/// Where the panel sits in a viewport: bottom right, scaled down to fit in half its width.
struct PanelFrame {
    origin: (f32, f32),
    scale: f32,
}

impl PanelFrame {
    fn new(viewport_width: f32, viewport_height: f32) -> Self {
        let scale = 1.0_f32
            .min(viewport_width / (2.0 * (WIDTH + 2.0 * MARGIN)))
            .min(viewport_height / (3.0 * HEIGHT));
        Self {
            origin: (
                viewport_width - (WIDTH + MARGIN) * scale,
                viewport_height - (HEIGHT + MARGIN) * scale,
            ),
            scale,
        }
    }

    fn contains(&self, x: f32, y: f32) -> bool {
        let (left, top) = self.origin;
        (left..=left + WIDTH * self.scale).contains(&x)
            && (top..=top + HEIGHT * self.scale).contains(&y)
    }
}

/// The pointer in HUD coordinates, with the viewport it is in.
pub(in super::super) struct HudPointer {
    pub(in super::super) viewport: UiRect,
    pub(in super::super) at: UiPoint,
}

impl HudPointer {
    /// The pointer over the game's surface, while it is there.
    pub(in super::super) fn of(input: &Input) -> Option<Self> {
        let (surface, pointer) = (input.surface_rect()?, input.pointer_pos()?);
        Some(Self {
            viewport: UiRect {
                min: UiPoint::ZERO,
                max: UiPoint::new(surface.width(), surface.height()),
            },
            at: UiPoint::new(pointer.x - surface.min.x, pointer.y - surface.min.y),
        })
    }
}

/// Whether the pointer is over the turn panel, so a click there is not a board pick.
pub(in super::super) fn pointer_on_panel(input: &Input) -> bool {
    HudPointer::of(input).is_some_and(|pointer| {
        PanelFrame::new(pointer.viewport.width(), pointer.viewport.height())
            .contains(pointer.at.x, pointer.at.y)
    })
}

/// Whether the pointer is over a card of the hand on the screen at `seat`, at rest.
pub(in super::super) fn pointer_on_hand(input: &Input, state: &GameState, seat: LocalSeat) -> bool {
    HudPointer::of(input).is_some_and(|pointer| {
        hand_layout(state, seat, pointer.viewport, None).contains(pointer.at)
    })
}

/// The part of a viewport the hand may fill: left of the turn panel, full height.
fn hand_area(viewport: UiRect) -> UiRect {
    let frame = PanelFrame::new(viewport.width(), viewport.height());
    let right = frame.origin.0 - MARGIN * frame.scale;
    UiRect {
        min: UiPoint::ZERO,
        max: UiPoint::new(right.max(0.0), viewport.height()),
    }
}

/// The hand of the player at `seat` laid out in `viewport`, with `hovered` raised.
pub(in super::super) fn hand_layout(
    state: &GameState,
    seat: LocalSeat,
    viewport: UiRect,
    hovered: Option<CardId>,
) -> HandLayout {
    let player = seat.player(state);
    let cards = hand::hand_cards(&state.player(player).hand, state.development_cards(player));
    hand::layout(&cards, hand_area(viewport), hovered)
}

/// The hand on the screen as it is drawn: the dragged card or else the hovered one raised,
/// the dragged card moved with the pointer, and the development cards that cannot be played
/// this turn dimmed.
fn drawn_hand(state: &GameState, viewport: UiRect, turn: &TurnView) -> HandLayout {
    let TurnView {
        seat,
        hovered,
        drag,
        ..
    } = turn;
    let raised = drag.card().or(*hovered);
    let layout = hand_layout(state, *seat, viewport, raised).dimming(|card| match card.face {
        CardFace::Resource(_) => true,
        CardFace::Development(_) => seat.acts(state) && development::can_play(state, card),
    });
    match drag.card() {
        Some(card) => layout.dragging(card, drag.offset(card).unwrap_or_default()),
        None => layout,
    }
}

/// What the turn panel shows besides the game state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in super::super) struct TurnView {
    /// Who plays at the screen, whose hand it shows.
    pub(in super::super) seat: LocalSeat,
    /// The piece the active player picked to build, while they place it.
    pub(in super::super) build: Option<Placement>,
    /// Whether the dice are tumbling, so the roll is not in yet.
    pub(in super::super) tumbling: bool,
    /// The card of the hand under the pointer, drawn lifted and enlarged.
    pub(in super::super) hovered: Option<CardId>,
    /// The cards still flying to the hand, which it leaves out until they land.
    pub(in super::super) arriving: ResourceCounts,
    /// The card being dragged out of the hand or falling back into it.
    pub(in super::super) drag: CardDrag,
}

pub(super) fn panel(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    turn: TurnView,
) -> UiNodeHandle {
    let TurnView {
        build, tumbling, ..
    } = turn;
    let frame = PanelFrame::new(viewport.width(), viewport.height());
    let mut screen = Screen::new(ui, viewport, frame.origin, frame.scale);
    screen.frame(WIDTH, HEIGHT);
    header(&mut screen, state, turn);
    dice(&mut screen, rolled_this_turn(state));
    phase(&mut screen, state, tumbling);
    build_bar::bar(&mut screen, state, build, UiPoint::new(PADDING, BAR_Y));
    entries(&mut screen, state);
    let root = screen.root;
    let hand = hand_view::hand(ui, viewport, &landed_hand(state, viewport, turn));
    root.child(ui, hand)
}

/// The hand as the panel draws it, with the cards still flying to it left out until they
/// land.
pub(super) fn landed_hand(state: &GameState, viewport: UiRect, turn: TurnView) -> HandLayout {
    let mut layout = drawn_hand(state, viewport, &turn);
    let held = state.player(turn.seat.player(state)).hand;
    layout
        .cards
        .retain(|card| !animation::in_flight(card.id, &held, &turn.arriving));
    layout
}

fn header(screen: &mut Screen<'_>, state: &GameState, turn: TurnView) {
    let player = state.active_player();
    let colour = state.player(player).colour;
    screen.panel(
        [16.0, 18.0, 14.0, 14.0],
        colour_swatch(colour),
        radius::SWATCH,
    );
    screen.text(
        [38.0, 12.0, WIDTH - 54.0, 26.0],
        format!("Player {} · {}", player.index() + 1, colour_name(colour)),
        LABEL,
    );
    screen.text(
        [16.0, 40.0, WIDTH - 32.0, 24.0],
        status(state, turn),
        STATUS,
    );
}

/// What the active player does next, in a few words.
fn status(state: &GameState, turn: TurnView) -> String {
    let TurnView {
        build, tumbling, ..
    } = turn;
    let rolled = rolled_this_turn(state).map(Dice::total);
    match state.phase() {
        Phase::SetupForward(step) | Phase::SetupReverse(step) => match step {
            SetupStep::Settlement => "Place a settlement on a highlighted corner".into(),
            SetupStep::Road { .. } => "Place a road next to it".into(),
        },
        Phase::Roll if tumbling => "Rolling…".into(),
        Phase::Roll => "Roll the dice".into(),
        Phase::Main => {
            let prefix = rolled.map_or_else(String::new, |total| format!("Rolled {total} · "));
            match build {
                Some(placement) => format!(
                    "{prefix}Pick a highlighted spot for the {}",
                    placement_name(placement).to_lowercase()
                ),
                None => format!("{prefix}Build or end the turn"),
            }
        }
        Phase::Robber(step) => robber_status(state, step),
        Phase::TradeResponse { .. } => trade_status(state),
        Phase::RoadBuilding { roads_left: 1 } => "Place a free road".into(),
        Phase::RoadBuilding { roads_left } => format!("Place {roads_left} free roads"),
        Phase::GameOver { .. } => String::new(),
    }
}

/// The robber step in a few words. A knight starts at the move, so only a discard says a
/// 7 was rolled.
fn robber_status(state: &GameState, step: RobberStep) -> String {
    match step {
        RobberStep::Discard => {
            let players: Vec<String> = state
                .discarding_players()
                .into_iter()
                .map(|player| (player.index() + 1).to_string())
                .collect();
            format!("Rolled 7 · Players {} discard", players.join(", "))
        }
        RobberStep::Move => "Move the robber to a highlighted tile".into(),
        RobberStep::Steal { .. } => "Pick a player to steal from".into(),
    }
}

/// Who the open offer still waits on, or that the proposer picks.
fn trade_status(state: &GameState) -> String {
    let left = state.trade_responders_left();
    if left.is_empty() {
        return "Trade answered · proposer picks".into();
    }
    let players: Vec<String> = left
        .into_iter()
        .map(|player| (player.index() + 1).to_string())
        .collect();
    format!("Trade offer · waiting on {}", players.join(", "))
}

/// The dice rolled on the current turn, once the active player has rolled.
pub(super) fn rolled_this_turn(state: &GameState) -> Option<Dice> {
    state
        .rolled_this_turn()
        .then(|| state.last_roll())
        .flatten()
}

fn dice(screen: &mut Screen<'_>, dice: Option<Dice>) {
    die(screen, DICE_X, dice.map(|dice| dice.first));
    die(
        screen,
        DICE_X + DIE_SIZE + DIE_GAP,
        dice.map(|dice| dice.second),
    );
}

/// One die at `x` showing `face`, or blank before the roll.
fn die(screen: &mut Screen<'_>, x: f32, face: Option<u32>) {
    let colour = if face.is_some() { DIE_FACE } else { DIE_BLANK };
    screen.panel([x, PHASE_ROW_Y, DIE_SIZE, DIE_SIZE], colour, radius::CARD);
    for pip in face.map_or(&[][..], pips) {
        let pip_x = x + 10.0 + 13.0 * pip.column as f32;
        let pip_y = PHASE_ROW_Y + 10.0 + 13.0 * pip.row as f32;
        screen.panel([pip_x, pip_y, 6.0, 6.0], DARK, radius::PIP);
    }
}

/// A pip on a die face, on a three-by-three grid.
struct Pip {
    column: u32,
    row: u32,
}

const TOP_LEFT: Pip = Pip { column: 0, row: 0 };
const TOP_RIGHT: Pip = Pip { column: 2, row: 0 };
const MIDDLE_LEFT: Pip = Pip { column: 0, row: 1 };
const CENTRE: Pip = Pip { column: 1, row: 1 };
const MIDDLE_RIGHT: Pip = Pip { column: 2, row: 1 };
const BOTTOM_LEFT: Pip = Pip { column: 0, row: 2 };
const BOTTOM_RIGHT: Pip = Pip { column: 2, row: 2 };

fn pips(face: u32) -> &'static [Pip] {
    match face {
        1 => &[CENTRE],
        2 => &[TOP_LEFT, BOTTOM_RIGHT],
        3 => &[TOP_LEFT, CENTRE, BOTTOM_RIGHT],
        4 => &[TOP_LEFT, TOP_RIGHT, BOTTOM_LEFT, BOTTOM_RIGHT],
        5 => &[TOP_LEFT, TOP_RIGHT, CENTRE, BOTTOM_LEFT, BOTTOM_RIGHT],
        6 => &[
            TOP_LEFT,
            TOP_RIGHT,
            MIDDLE_LEFT,
            MIDDLE_RIGHT,
            BOTTOM_LEFT,
            BOTTOM_RIGHT,
        ],
        _ => &[],
    }
}

/// The phase button's label and the command it runs, when it can run now.
#[derive(Debug, PartialEq, Eq)]
struct PhaseButton {
    label: &'static str,
    command: Option<TurnCommand>,
}

/// Roll before the roll and End turn after it, disabled while the dice tumble and in the
/// phases that must be played out first.
fn phase_button(state: &GameState, tumbling: bool) -> PhaseButton {
    match state.phase() {
        Phase::Roll if tumbling => PhaseButton::disabled("Rolling…"),
        Phase::Roll => PhaseButton {
            label: "Roll",
            command: Some(TurnCommand::Roll),
        },
        Phase::Main => PhaseButton {
            label: "End turn",
            command: Some(TurnCommand::EndTurn),
        },
        _ if state.rolled_this_turn() => PhaseButton::disabled("End turn"),
        _ => PhaseButton::disabled("Roll"),
    }
}

impl PhaseButton {
    fn disabled(label: &'static str) -> Self {
        Self {
            label,
            command: None,
        }
    }

    /// The HUD id the button takes clicks as, while it can be pressed.
    fn id(&self) -> Option<&'static str> {
        self.command.and_then(|command| match command {
            TurnCommand::Roll => Some(ROLL),
            TurnCommand::EndTurn => Some(END_TURN),
            TurnCommand::Build(_) | TurnCommand::BuyDevelopmentCard => None,
        })
    }
}

/// The large phase button right of the dice, filled gold while it can be pressed.
fn phase(screen: &mut Screen<'_>, state: &GameState, tumbling: bool) {
    let button = phase_button(state, tumbling);
    let id = button.id();
    screen.sized_button(
        [PHASE_X, PHASE_ROW_Y, WIDTH - PADDING - PHASE_X, DIE_SIZE],
        button.label,
        id,
        id.is_some(),
        PHASE_TEXT_SIZE,
    );
}

/// The trade and bank trade entries along the bottom, which open after the roll.
fn entries(screen: &mut Screen<'_>, state: &GameState) {
    let main = state.phase() == Phase::Main;
    let entries = [
        Entry {
            label: "Trade".to_owned(),
            id: main.then_some(TRADE_OPEN),
        },
        Entry {
            label: "Bank trade".to_owned(),
            id: main.then_some(BANK_OPEN),
        },
    ];
    let width = (WIDTH - 2.0 * PADDING - ENTRY_GAP) / 2.0;
    for (index, entry) in entries.iter().enumerate() {
        let x = PADDING + (width + ENTRY_GAP) * index as f32;
        screen.button(
            [x, ENTRY_Y, width, ENTRY_HEIGHT],
            &entry.label,
            entry.id,
            false,
        );
    }
}

/// A button along the bottom of the panel, which opens a dialog.
struct Entry {
    label: String,
    /// The HUD id the button takes clicks as, while the dialog can open.
    id: Option<&'static str>,
}

fn placement_name(placement: Placement) -> &'static str {
    match placement {
        Placement::Road => "Road",
        Placement::Settlement => "Settlement",
        Placement::City => "City",
    }
}

pub(in super::super) fn resource_name(resource: Resource) -> &'static str {
    match resource {
        Resource::Wood => "Wood",
        Resource::Wheat => "Wheat",
        Resource::Sheep => "Sheep",
        Resource::Brick => "Brick",
        Resource::Stone => "Stone",
    }
}

#[cfg(test)]
mod tests;
