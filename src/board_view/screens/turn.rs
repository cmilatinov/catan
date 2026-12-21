//! The active player's turn panel: the dice, their hand, and the roll, build, trade,
//! development card and end-turn buttons.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiRect};

use crate::rules::{
    Action, Dice, GameState, Phase, Resource, ResourceCounts, RobberStep, SetupStep,
};

use super::super::bank_trade::BANK_OPEN;
use super::super::development::DEVELOPMENT_OPEN;
use super::super::pieces::Placement;
use super::super::player_trade::TRADE_OPEN;
use super::super::style::{
    radius, resource_colour, CARD_COUNT, CARD_FRAME, CARD_NAME, DARK, DIE_BLANK, DIE_FACE,
    EMPTY_CARD_ALPHA, LABEL, STATUS,
};
use super::{colour_name, colour_swatch, Screen};

const ROLL: &str = "catan-roll";
const BUILD_ROAD: &str = "catan-build-road";
const BUILD_SETTLEMENT: &str = "catan-build-settlement";
const BUILD_CITY: &str = "catan-build-city";
const END_TURN: &str = "catan-end-turn";
const BUY_DEVELOPMENT: &str = "catan-buy-development";

const WIDTH: f32 = 1050.0;
const HEIGHT: f32 = 172.0;
const MARGIN: f32 = 14.0;
const CARD_WIDTH: f32 = 76.0;
const CARD_HEIGHT: f32 = 104.0;
const DIE_SIZE: f32 = 52.0;
const DICE_X: f32 = 448.0;
const BUTTONS_X: f32 = 584.0;
const BUILD_WIDTH: f32 = 104.0;
/// The development card column, right of the build buttons.
const DEVELOPMENT_X: f32 = BUTTONS_X + 3.0 * BUILD_WIDTH + 3.0 * BUTTON_GAP;
const DEVELOPMENT_WIDTH: f32 = 120.0;
const BUTTON_GAP: f32 = 6.0;
const TOP_ROW_Y: f32 = 52.0;
const BOTTOM_ROW_Y: f32 = 116.0;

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
        if input.hud_clicked(BUY_DEVELOPMENT) {
            return Some(Self::BuyDevelopmentCard);
        }
        Placement::BUILDS
            .into_iter()
            .find(|&placement| input.hud_clicked(build_id(placement)))
            .map(Self::Build)
    }
}

/// Where the panel sits in a viewport: bottom centre, scaled down to fit.
struct PanelFrame {
    origin: (f32, f32),
    scale: f32,
}

impl PanelFrame {
    fn new(viewport_width: f32, viewport_height: f32) -> Self {
        let scale = 1.0_f32
            .min(viewport_width / (WIDTH + 2.0 * MARGIN))
            .min(viewport_height / (3.0 * HEIGHT));
        Self {
            origin: (
                (viewport_width - WIDTH * scale) * 0.5,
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

/// Whether the pointer is over the turn panel, so a click there is not a board pick.
pub(in super::super) fn pointer_on_panel(input: &Input) -> bool {
    let (Some(rect), Some(pointer)) = (input.surface_rect(), input.pointer_pos()) else {
        return false;
    };
    PanelFrame::new(rect.width(), rect.height())
        .contains(pointer.x - rect.min.x, pointer.y - rect.min.y)
}

/// What the turn panel shows besides the game state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) struct TurnView {
    /// The piece the active player picked to build, while they place it.
    pub(in super::super) build: Option<Placement>,
    /// Whether the dice are tumbling, so the roll is not in yet.
    pub(in super::super) tumbling: bool,
}

pub(super) fn panel(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    turn: TurnView,
) -> UiNodeHandle {
    let TurnView { build, tumbling } = turn;
    let frame = PanelFrame::new(viewport.width(), viewport.height());
    let mut screen = Screen::new(ui, viewport, frame.origin, frame.scale);
    screen.frame(WIDTH, HEIGHT);
    header(&mut screen, state, turn);
    hand(&mut screen, &state.player(state.active_player()).hand);
    dice(&mut screen, rolled_this_turn(state));
    controls(&mut screen, state, build, tumbling);
    screen.root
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
        [38.0, 12.0, 190.0, 26.0],
        format!("Player {} · {}", player.index() + 1, colour_name(colour)),
        LABEL,
    );
    screen.text([232.0, 14.0, 640.0, 24.0], status(state, turn), STATUS);
}

/// What the active player does next, in a few words.
fn status(state: &GameState, turn: TurnView) -> String {
    let TurnView { build, tumbling } = turn;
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
        Phase::Robber(step) => robber_status(step),
        Phase::TradeResponse { .. } => "Trade offer pending".into(),
        Phase::RoadBuilding { roads_left: 1 } => "Place a free road".into(),
        Phase::RoadBuilding { roads_left } => format!("Place {roads_left} free roads"),
        Phase::GameOver { .. } => String::new(),
    }
}

/// The robber step in a few words. A knight starts at the move, so only a discard says a
/// 7 was rolled.
fn robber_status(step: RobberStep) -> String {
    match step {
        RobberStep::Discard { player } => {
            format!("Rolled 7 · Player {} discards", player.index() + 1)
        }
        RobberStep::Move => "Move the robber to a highlighted tile".into(),
        RobberStep::Steal { .. } => "Pick a player to steal from".into(),
    }
}

/// The dice rolled on the current turn, once the active player has rolled.
fn rolled_this_turn(state: &GameState) -> Option<Dice> {
    state
        .rolled_this_turn()
        .then(|| state.last_roll())
        .flatten()
}

/// One card per resource with the number held. The engine HUD paints images with a
/// placeholder texture, so cards are drawn as framed colour fields with a label.
fn hand(screen: &mut Screen<'_>, hand: &ResourceCounts) {
    for (index, resource) in Resource::ALL.into_iter().enumerate() {
        let x = 16.0 + (CARD_WIDTH + 8.0) * index as f32;
        let count = hand.get(resource);
        let alpha = if count == 0 { EMPTY_CARD_ALPHA } else { 1.0 };
        screen.panel(
            [x, TOP_ROW_Y, CARD_WIDTH, CARD_HEIGHT],
            CARD_FRAME.with_alpha(alpha),
            radius::CARD,
        );
        screen.panel(
            [x + 5.0, TOP_ROW_Y + 5.0, CARD_WIDTH - 10.0, 62.0],
            resource_colour(resource).with_alpha(alpha),
            radius::INSET,
        );
        screen.text(
            [x + 10.0, TOP_ROW_Y + 18.0, CARD_WIDTH - 20.0, 36.0],
            count.to_string(),
            CARD_COUNT.faded(alpha),
        );
        screen.text(
            [x + 6.0, TOP_ROW_Y + 74.0, CARD_WIDTH - 12.0, 22.0],
            resource_name(resource),
            CARD_NAME.faded(alpha),
        );
    }
}

fn dice(screen: &mut Screen<'_>, dice: Option<Dice>) {
    die(screen, DICE_X, dice.map(|dice| dice.first));
    die(
        screen,
        DICE_X + DIE_SIZE + 12.0,
        dice.map(|dice| dice.second),
    );
}

/// One die at `x` showing `face`, or blank before the roll.
fn die(screen: &mut Screen<'_>, x: f32, face: Option<u32>) {
    let colour = if face.is_some() { DIE_FACE } else { DIE_BLANK };
    screen.panel([x, TOP_ROW_Y, DIE_SIZE, DIE_SIZE], colour, radius::CARD);
    for pip in face.map_or(&[][..], pips) {
        let pip_x = x + 10.0 + 13.0 * pip.column as f32;
        let pip_y = TOP_ROW_Y + 10.0 + 13.0 * pip.row as f32;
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

fn controls(screen: &mut Screen<'_>, state: &GameState, build: Option<Placement>, tumbling: bool) {
    let rolling = state.phase() == Phase::Roll && !tumbling;
    screen.button(
        [DICE_X, BOTTOM_ROW_Y, 2.0 * DIE_SIZE + 12.0, 40.0],
        "Roll dice",
        rolling.then_some(ROLL),
        rolling,
    );
    let mut x = BUTTONS_X;
    for placement in Placement::BUILDS {
        build_button(screen, state, build, placement, x);
        x += BUILD_WIDTH + BUTTON_GAP;
    }
    let main = state.phase() == Phase::Main;
    let turn_buttons = [
        ("Trade", TRADE_OPEN),
        ("Bank trade", BANK_OPEN),
        ("End turn", END_TURN),
    ];
    let mut x = BUTTONS_X;
    for (label, id) in turn_buttons {
        screen.button(
            [x, BOTTOM_ROW_Y, BUILD_WIDTH, 40.0],
            label,
            main.then_some(id),
            false,
        );
        x += BUILD_WIDTH + BUTTON_GAP;
    }
    development_buttons(screen, state);
}

/// Buy, enabled only when the rules accept a purchase, and the Cards button opening the
/// active player's own cards before or after rolling.
fn development_buttons(screen: &mut Screen<'_>, state: &GameState) {
    let player = state.active_player();
    let buy = state.check(&Action::buy_development_card(player)).is_ok();
    screen.button(
        [DEVELOPMENT_X, TOP_ROW_Y, DEVELOPMENT_WIDTH, DIE_SIZE],
        "Buy card",
        buy.then_some(BUY_DEVELOPMENT),
        false,
    );
    let cards = matches!(state.phase(), Phase::Roll | Phase::Main);
    screen.button(
        [DEVELOPMENT_X, BOTTOM_ROW_Y, DEVELOPMENT_WIDTH, 40.0],
        &format!("Cards ({})", state.development_cards(player).len()),
        cards.then_some(DEVELOPMENT_OPEN),
        false,
    );
}

/// The build button at column `x`: enabled while the player can build `placement`, and
/// selected while they place it.
fn build_button(
    screen: &mut Screen<'_>,
    state: &GameState,
    build: Option<Placement>,
    placement: Placement,
    x: f32,
) {
    screen.button(
        [x, TOP_ROW_Y, BUILD_WIDTH, DIE_SIZE],
        placement_name(placement),
        placement.can_build(state).then_some(build_id(placement)),
        build == Some(placement),
    );
}

fn build_id(placement: Placement) -> &'static str {
    match placement {
        Placement::Road => BUILD_ROAD,
        Placement::Settlement => BUILD_SETTLEMENT,
        Placement::City => BUILD_CITY,
    }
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
