//! The active player's turn: the phase button in the bottom right that rolls or ends the
//! turn, the prompt line above it that says what to do next, and their hand fanned out
//! along the bottom, which they arrange and play development cards from by dragging. A player
//! who must discard after a 7 gets the same button and prompt for it, whoever's turn it is.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect, UiSize};

use crate::rules::{Dice, GameState, Phase, PlayerId, Resource, RobberStep, SetupStep};

use super::super::chat::Chat;
use super::super::development;
use super::super::hand::{self, CardFace, CardId, HandLayout};
use super::super::hand_motion::HandMotion;
use super::super::local_seat::LocalSeat;
use super::super::pieces::Placement;
use super::super::style::{BACKGROUND, BORDER, LABEL, PRIMARY};
use super::action_column::{self, ColumnItem};
use super::tooltip::HudSpot;
use super::{
    corners, hud_scale, player_label, roll_chart, scaled, scoreboard_rect, waiting, ButtonRole,
    Hint, MouseButton, Screen, MARGIN,
};

const ROLL: &str = "catan-roll";
const END_TURN: &str = "catan-end-turn";
/// The button that sorts the hand on the screen.
pub(in super::super) const SORT_HAND: &str = "catan-sort-hand";

const PHASE_WIDTH: f32 = 130.0;
const PHASE_HEIGHT: f32 = 48.0;
const SORT_ICON: f32 = 24.0;
const SORT_GAP: f32 = 8.0;
/// The widest a prompt gets. A longer one goes over two lines.
const PROMPT_MAX_WIDTH: f32 = 345.0;
const PROMPT_HEIGHT: f32 = 36.0;
const PROMPT_GAP: f32 = 8.0;
const PROMPT_PADDING: f32 = 12.0;

/// What a click does to a card while its player discards.
const DISCARD_HINT: Hint = Hint {
    button: MouseButton::Left,
    action: "Pick or put back",
};
/// What dragging a card along the hand does.
const ARRANGE_HINT: Hint = Hint {
    button: MouseButton::LeftDrag,
    action: "Arrange hand",
};
/// What dragging with the wheel pressed does.
const MOVE_VIEW_HINT: Hint = Hint {
    button: MouseButton::MiddleDrag,
    action: "Move view",
};
/// What dragging with the right button does.
const ROTATE_VIEW_HINT: Hint = Hint {
    button: MouseButton::RightDrag,
    action: "Rotate view",
};

/// A turn button the player clicked.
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
        ColumnItem::ALL
            .into_iter()
            .find(|item| input.hud_clicked(item.id()))
            .and_then(|item| match item {
                ColumnItem::Piece(placement) => Some(Self::Build(placement)),
                ColumnItem::DevelopmentCard => Some(Self::BuyDevelopmentCard),
                // The trade dialog follows its own clicks.
                ColumnItem::Trade => None,
            })
    }
}

/// Where the phase button sits in `viewport`, in HUD units: the bottom right corner.
fn phase_rect(viewport: UiRect) -> UiRect {
    let scale = hud_scale(viewport);
    let min = UiPoint::new(
        viewport.width() / scale - MARGIN - PHASE_WIDTH,
        viewport.height() / scale - MARGIN - PHASE_HEIGHT,
    );
    UiRect::from_min_size(min, UiSize::new(PHASE_WIDTH, PHASE_HEIGHT))
}

/// Where the button that sorts the hand sits in `viewport`, in HUD units: left of the phase
/// button.
fn sort_rect(viewport: UiRect) -> UiRect {
    let phase = phase_rect(viewport);
    let min = UiPoint::new(phase.min.x - SORT_GAP - PHASE_HEIGHT, phase.min.y);
    UiRect::from_min_size(min, UiSize::new(PHASE_HEIGHT, PHASE_HEIGHT))
}

/// Where the button that sorts the hand is in `viewport`.
pub(super) fn sort_button_rect(viewport: UiRect) -> UiRect {
    scaled(sort_rect(viewport), hud_scale(viewport))
}

/// Where the prompt line may be in `viewport`, in HUD units: above the phase button, clear
/// of the board and the hand.
fn prompt_area(viewport: UiRect) -> UiRect {
    let phase = phase_rect(viewport);
    let min = UiPoint::new(
        phase.max.x - PROMPT_MAX_WIDTH,
        phase.min.y - PROMPT_GAP - PROMPT_HEIGHT,
    );
    UiRect::from_min_size(min, UiSize::new(PROMPT_MAX_WIDTH, PROMPT_HEIGHT))
}

/// The box around a prompt `text` wide, in HUD units: as wide as its text, but no narrower than the
/// phase button below it, whose right edge it shares.
fn prompt_rect(viewport: UiRect, text: f32) -> UiRect {
    let area = prompt_area(viewport);
    let width = (text + 2.0 * PROMPT_PADDING).clamp(PHASE_WIDTH, PROMPT_MAX_WIDTH);
    UiRect {
        min: UiPoint::new(area.max.x - width, area.min.y),
        max: area.max,
    }
}

/// The pointer in HUD coordinates, with the viewport it is in.
pub(in super::super) struct HudPointer {
    pub(in super::super) viewport: UiRect,
    pub(in super::super) at: UiPoint,
}

impl HudPointer {
    /// The viewport the HUD is laid out in, wherever the pointer is.
    pub(in super::super) fn viewport(input: &Input) -> Option<UiRect> {
        let surface = input.surface_rect()?;
        let size = UiSize::new(surface.width(), surface.height());
        Some(UiRect::from_min_size(UiPoint::ZERO, size))
    }

    /// The pointer over the game's surface, while it is there.
    pub(in super::super) fn of(input: &Input) -> Option<Self> {
        let (surface, pointer) = (input.surface_rect()?, input.pointer_pos()?);
        Some(Self {
            viewport: Self::viewport(input)?,
            at: UiPoint::new(pointer.x - surface.min.x, pointer.y - surface.min.y),
        })
    }
}

/// Whether `point` is over a HUD panel or button, or over a card of the hand
/// on the screen at `seat`, so a click there is not a board pick.
pub(super) fn on_hud(viewport: UiRect, state: &GameState, seat: LocalSeat, point: UiPoint) -> bool {
    let scale = hud_scale(viewport);
    let panels = [
        phase_rect(viewport),
        sort_rect(viewport),
        prompt_area(viewport),
    ];
    panels
        .into_iter()
        .any(|panel| scaled(panel, scale).contains(point))
        || scoreboard_rect(viewport, state).contains(point)
        || roll_chart::icon_rect(viewport, state).contains(point)
        || action_column::item_at(viewport, point).is_some()
        || hand_layout(state, seat, viewport, None).contains(point)
}

/// The part of a viewport the hand may fill: centred, as wide as fits between the prompt
/// line and the same space on the left, full height.
pub(in super::super) fn hand_area(viewport: UiRect) -> UiRect {
    let side = (PROMPT_MAX_WIDTH + 2.0 * MARGIN) * hud_scale(viewport);
    let side = side.min(viewport.width() * 0.5);
    UiRect {
        min: UiPoint::new(side, 0.0),
        max: UiPoint::new(viewport.width() - side, viewport.height()),
    }
}

/// The hand of the player at `seat` laid out in `viewport` as if they never arranged it, with
/// `hovered` raised. However they arrange it, it covers the same part of the screen.
pub(in super::super) fn hand_layout(
    state: &GameState,
    seat: LocalSeat,
    viewport: UiRect,
    hovered: Option<CardId>,
) -> HandLayout {
    let cards = hand::cards_of(state, seat.player(state));
    hand::layout(&cards, hand_area(viewport), hovered)
}

/// `layout` of the hand of the player at `seat` with the development cards that cannot be
/// played this turn dimmed.
pub(in super::super) fn play_hand(
    state: &GameState,
    seat: LocalSeat,
    layout: HandLayout,
) -> HandLayout {
    layout.dimming(|card| match card.face {
        CardFace::Resource(_) => true,
        CardFace::Development(_) => seat.acts(state) && development::can_play(state, card),
    })
}

/// What the play screen shows besides the game state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in super::super) struct TurnView<'a> {
    /// Who plays at the screen, whose hand it shows.
    pub(in super::super) seat: LocalSeat,
    /// The piece the active player picked to build, while they place it.
    pub(in super::super) build: Option<Placement>,
    /// Whether the dice are tumbling, so the roll is not in yet.
    pub(in super::super) tumbling: bool,
    /// The part of the HUD under the pointer, whose tooltip shows.
    pub(in super::super) spot: Option<HudSpot>,
    /// Whether the chart of the rolls is open.
    pub(in super::super) chart: bool,
    pub(in super::super) chat: &'a Chat,
    /// The cards of the hand on the screen, wherever they are on their way.
    pub(in super::super) hand: &'a HandMotion,
}

impl TurnView<'_> {
    /// The player whose victory point cards the screen may count: the one whose own screen
    /// it is, or the one whose hand a shared screen shows now.
    pub(super) fn points_shown_to(&self) -> Option<PlayerId> {
        self.seat.owner().or_else(|| self.hand.player())
    }
}

/// The phase button and the prompt line, which names who an online game waits for while the
/// player at the screen can only watch. Without `enabled` the button takes no clicks.
pub(super) fn controls(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    turn: TurnView,
    enabled: bool,
) -> UiNodeHandle {
    let mut screen = Screen::new(ui, viewport, (0.0, 0.0), hud_scale(viewport));
    let button = phase_button(state, turn.tumbling);
    let id = button.id().filter(|_| enabled);
    let rect = corners(phase_rect(viewport));
    screen.button(rect, button.label, id, ButtonRole::Primary);
    let waits = turn.seat.waits(state);
    let prompt = if waits {
        waiting::note(state, turn.tumbling)
    } else {
        status(state, turn)
    };
    if !prompt.is_empty() {
        prompt_line(&mut screen, viewport, prompt);
    }
    let corner = hint_corner(viewport);
    if turn.hand.arrangeable() {
        sort_button(&mut screen, viewport);
        screen.hint_box(corner, &[ARRANGE_HINT, MOVE_VIEW_HINT, ROTATE_VIEW_HINT]);
    } else {
        screen.hint_box(corner, &[MOVE_VIEW_HINT, ROTATE_VIEW_HINT]);
    }
    screen.root
}

fn sort_button(screen: &mut Screen<'_>, viewport: UiRect) {
    let button = sort_rect(viewport);
    screen.tile(button, Some(SORT_HAND), false);
    let inset = (PHASE_HEIGHT - SORT_ICON) * 0.5;
    let icon = UiRect::from_min_size(
        UiPoint::new(button.min.x + inset, button.min.y + inset),
        UiSize::new(SORT_ICON, SORT_ICON),
    );
    screen.image(icon, "icons/sort_hand", PRIMARY);
}

/// The bottom left of the box of hints in `viewport`, in HUD units: the bottom left corner,
/// level with the phase button.
pub(super) fn hint_corner(viewport: UiRect) -> UiPoint {
    UiPoint::new(MARGIN, phase_rect(viewport).max.y)
}

/// The discard after a 7 that the player at the screen owes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in super::super) struct OwedDiscard {
    pub(in super::super) owed: u32,
    /// How many cards of the hand are picked for it.
    pub(in super::super) picked: u32,
    /// The id the button takes clicks as, once the pick can be discarded.
    pub(in super::super) confirm: Option<String>,
}

impl OwedDiscard {
    fn prompt(&self) -> String {
        match self.owed {
            1 => "You must discard 1 card".to_owned(),
            owed => format!("You must discard {owed} cards"),
        }
    }

    fn label(&self) -> String {
        format!("Discard {}/{}", self.picked, self.owed)
    }
}

/// The controls of a player who picks a discard from their hand: the phase button submits
/// it, the prompt line says how many cards, and the bottom left explains the mouse.
pub(super) fn discard_controls(
    ui: &mut UiArena,
    viewport: UiRect,
    discard: &OwedDiscard,
) -> UiNodeHandle {
    let mut screen = Screen::new(ui, viewport, (0.0, 0.0), hud_scale(viewport));
    let button = phase_rect(viewport);
    let id = discard.confirm.as_deref();
    let role = ButtonRole::Primary;
    screen.button(corners(button), &discard.label(), id, role);
    prompt_line(&mut screen, viewport, discard.prompt());
    sort_button(&mut screen, viewport);
    let hints = [DISCARD_HINT, MOVE_VIEW_HINT, ROTATE_VIEW_HINT];
    screen.hint_box(hint_corner(viewport), &hints);
    screen.root
}

/// Draws `prompt` above the phase button.
fn prompt_line(screen: &mut Screen<'_>, viewport: UiRect, prompt: String) {
    let rect = corners(prompt_rect(viewport, screen.text_width(&prompt, LABEL)));
    let [left, top, width, height] = rect;
    screen.panel(rect, BACKGROUND);
    screen.outline(rect, BORDER);
    let text_width = width - 2.0 * PROMPT_PADDING;
    let text = [left + PROMPT_PADDING, top, text_width, height];
    screen.centred_text(text, prompt, LABEL);
}

/// What the active player does next, in a few words.
fn status(state: &GameState, turn: TurnView) -> String {
    match state.phase() {
        Phase::SetupForward(step) | Phase::SetupReverse(step) => match step {
            SetupStep::Settlement => "Place a settlement".into(),
            SetupStep::Road { .. } => "Place a road next to it".into(),
        },
        Phase::Roll if turn.tumbling => "Rolling…".into(),
        Phase::Roll => "Roll the dice".into(),
        Phase::Main => main_status(state, turn.build),
        Phase::Robber(step) => robber_status(state, step),
        Phase::TradeResponse { .. } => trade_status(state),
        Phase::RoadBuilding { roads_left: 1 } => "Place a free road".into(),
        Phase::RoadBuilding { roads_left } => format!("Place {roads_left} free roads"),
        Phase::GameOver { .. } => String::new(),
    }
}

/// The roll, and the piece being placed.
fn main_status(state: &GameState, build: Option<Placement>) -> String {
    let rolled = rolled_this_turn(state).map(Dice::total);
    let placing = build.map(placement_name);
    match (rolled, placing) {
        (Some(total), Some(piece)) => format!("Rolled {total}, place the {piece}"),
        (Some(total), None) => format!("Rolled {total}"),
        (None, Some(piece)) => format!("Place the {piece}"),
        (None, None) => String::new(),
    }
}

/// The robber step in a few words. A knight starts at the move, so only a discard says a
/// 7 was rolled.
fn robber_status(state: &GameState, step: RobberStep) -> String {
    match step {
        RobberStep::Discard => match state.discarding_players().as_slice() {
            [player] => format!("Rolled 7, {} discards", player_label(state, *player)),
            players => format!("Rolled 7, {} players discard", players.len()),
        },
        RobberStep::Move => "Move the robber".into(),
        RobberStep::Steal { .. } => "Pick a player to steal from".into(),
    }
}

/// Who the open offer still waits on, or that the proposer picks.
fn trade_status(state: &GameState) -> String {
    match state.trade_responders_left().as_slice() {
        [] => "Trade answered".into(),
        [player] => format!("Trade offer, waiting on {}", player_label(state, *player)),
        players => format!("Trade offer, waiting on {} players", players.len()),
    }
}

/// The dice rolled on the current turn, once the active player has rolled.
pub(super) fn rolled_this_turn(state: &GameState) -> Option<Dice> {
    state
        .rolled_this_turn()
        .then(|| state.last_roll())
        .flatten()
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

fn placement_name(placement: Placement) -> &'static str {
    match placement {
        Placement::Road => "road",
        Placement::Settlement => "settlement",
        Placement::City => "city",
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
