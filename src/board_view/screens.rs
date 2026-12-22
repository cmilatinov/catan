//! Start, score, turn and win screens for the hot-seat game.

use calyx_engine::input::Input;
use calyx_engine::ui::{
    Border, EdgeInsets, PointerEvents, StylePatch, UiArena, UiColor, UiLength, UiNodeHandle,
    UiPoint, UiRect, UiSize,
};

use crate::rules::{DevelopmentCard, GameState, Phase, PlayerColour, PlayerId};

use super::bank_trade::BankDialog;
use super::development::DevelopmentDialog;
use super::hand;
use super::local_seat::LocalSeat;
use super::online_game::OnlineNote;
use super::player_trade::TradeDialog;
use super::robber::RobberDialog;
use super::style::{
    self, TextStyle, ACCENT, ACCENT_HOVER, CAPTION, DISABLED, DISPLAY, EDGE, EDGE_DISABLED, INK,
    LABEL, NOTE, ON_ACCENT, PANEL, RAISED, TITLE,
};

mod action_column;
mod awards;
mod flights_view;
mod hand_view;
mod line;
mod resource_row;
mod scoreboard;
mod tooltip;
mod turn;
mod waiting;
pub(super) use flights_view::FlightView;
pub(super) use hand_view::hand;
use line::{Align, Line};
pub(super) use resource_row::{ResourceRow, RowCards};
pub(super) use scoreboard::scoreboard_rect;
pub(super) use tooltip::HudSpot;
pub(super) use turn::{hand_area, hand_layout, resource_name, HudPointer, TurnCommand, TurnView};

/// The dialogs that can open during play.
#[derive(Clone, Copy)]
pub(super) struct Dialogs<'a> {
    pub(super) development: &'a DevelopmentDialog,
    pub(super) trade: &'a TradeDialog,
    pub(super) bank: &'a BankDialog,
    pub(super) robber: &'a RobberDialog,
}

pub(super) const NEW_GAME: &str = "catan-new-game";
/// The button that leaves an online game.
pub(super) const LEAVE_ONLINE: &str = "catan-leave-online";
const THREE_PLAYERS: &str = "catan-three-players";
const FOUR_PLAYERS: &str = "catan-four-players";

pub(super) use super::style::colour_swatch;

#[derive(Clone, Copy)]
pub(super) struct Lobby {
    seats: usize,
    colours: [PlayerColour; 4],
    pub(super) start_failed: bool,
}

impl Default for Lobby {
    fn default() -> Self {
        Self {
            seats: 3,
            colours: [
                PlayerColour::Red,
                PlayerColour::Blue,
                PlayerColour::Green,
                PlayerColour::Orange,
            ],
            start_failed: false,
        }
    }
}

impl Lobby {
    pub(super) fn colours(&self) -> &[PlayerColour] {
        &self.colours[..self.seats]
    }

    fn colour_available(&self, seat: usize, colour: PlayerColour) -> bool {
        self.colours()
            .iter()
            .enumerate()
            .all(|(other, &current)| other == seat || current != colour)
    }

    fn set_seats(&mut self, seats: usize) {
        if seats == 4 && self.colours[..3].contains(&self.colours[3]) {
            self.colours[3] = PlayerColour::ALL
                .into_iter()
                .find(|colour| !self.colours[..3].contains(colour))
                .expect("five colours for three existing players");
        }
        self.seats = seats;
    }

    fn choose_colour(&mut self, seat: usize, colour: PlayerColour) {
        if self.colour_available(seat, colour) {
            self.colours[seat] = colour;
        }
    }

    pub(super) fn update(&mut self, input: &Input) {
        if input.hud_clicked(THREE_PLAYERS) {
            self.set_seats(3);
        } else if input.hud_clicked(FOUR_PLAYERS) {
            self.set_seats(4);
        }
        for seat in 0..self.seats {
            for colour in PlayerColour::ALL {
                if input.hud_clicked(&colour_id(seat, colour)) {
                    self.choose_colour(seat, colour);
                }
            }
        }
    }
}

pub(super) fn start(ui: &mut UiArena, viewport: UiRect, lobby: &Lobby) -> UiNodeHandle {
    let footer_y = 124.0 + 44.0 * lobby.seats as f32;
    let height = footer_y + 61.0;
    let mut screen = Screen::centered(ui, viewport, 545.0, height);
    screen.frame(545.0, height);
    screen.text([25.0, 23.0, 280.0, 38.0], "Players", TITLE);
    screen.button(
        [366.0, 23.0, 72.0, 35.0],
        "3",
        Some(THREE_PLAYERS),
        lobby.seats == 3,
    );
    screen.button(
        [448.0, 23.0, 72.0, 35.0],
        "4",
        Some(FOUR_PLAYERS),
        lobby.seats == 4,
    );
    screen.text([25.0, 76.0, 480.0, 28.0], "Player colours", NOTE);
    for (seat, &selected) in lobby.colours().iter().enumerate() {
        let y = 107.0 + 44.0 * seat as f32;
        screen.text(
            [25.0, y + 6.0, 105.0, 24.0],
            format!("Player {}", seat + 1),
            LABEL,
        );
        for (index, colour) in PlayerColour::ALL.into_iter().enumerate() {
            let rect = [133.0 + 79.0 * index as f32, y, 71.0, 35.0];
            let available = lobby.colour_available(seat, colour);
            let id = colour_id(seat, colour);
            screen.button(
                rect,
                colour_name(colour),
                available.then_some(id.as_str()),
                selected == colour,
            );
            let cue = colour_swatch(colour).with_alpha(if available { 1.0 } else { 0.30 });
            let bar = [rect[0] + 7.0, rect[1] + 28.0, 57.0, 3.0];
            if selected == colour {
                // Sets the cue off from the accent fill, which is close to the blue.
                let backing = [bar[0] - 1.0, bar[1] - 1.0, bar[2] + 2.0, bar[3] + 2.0];
                screen.panel(backing, ON_ACCENT);
            }
            screen.panel(bar, cue);
        }
    }
    screen.button(
        [25.0, footer_y, 495.0, 42.0],
        "New game",
        Some(NEW_GAME),
        true,
    );
    if lobby.start_failed {
        screen.text(
            [25.0, footer_y + 43.0, 495.0, 18.0],
            "Could not start the game.",
            CAPTION.coloured(INK),
        );
    }
    screen.root
}

/// The screen during play: the scoreboard, the action column, the phase button and the
/// prompt line, and either an open cards, robber, trade or bank dialog or the hand
/// of the player at the screen, so a dialog never shows one player's hand or cards to
/// another. While a dialog is open, or others choose in an online game, the buttons outside
/// the dialog take no clicks.
pub(super) fn play(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    turn: TurnView,
    dialogs: Dialogs<'_>,
    flights: FlightView<'_>,
) -> UiNodeHandle {
    let dialog = dialogs
        .development
        .hud(ui, viewport, state)
        .or_else(|| dialogs.robber.hud(ui, viewport, state, turn.seat))
        .or_else(|| dialogs.trade.hud(ui, viewport, state, turn.seat))
        .or_else(|| dialogs.bank.hud(ui, viewport, state));
    let waits = turn.seat.waits(state);
    let enabled = dialog.is_none() && !waits;
    let front = match dialog {
        Some(dialog) => Some(dialog),
        None if !waits && matches!(state.phase(), Phase::TradeResponse { .. }) => None,
        None => Some(turn::hand_at_screen(ui, viewport, state, turn)),
    };
    let screen = ui
        .stack()
        .width(ui, UiLength::Px(viewport.width()))
        .height(ui, UiLength::Px(viewport.height()))
        .pointer_events(ui, PointerEvents::None);
    let scores = scoreboard::scoreboard(ui, viewport, state, flights.flights);
    let column = action_column::column(ui, viewport, state, turn.build, enabled);
    let controls = turn::controls(ui, viewport, state, turn, enabled);
    let flying = flights_view::layer(ui, viewport, state, turn.seat, flights);
    let tooltip = turn.spot.map(|spot| {
        let player = turn.seat.player(state);
        tooltip::view(ui, viewport, state, player, spot)
    });
    let layers = [scores, column, controls].into_iter().chain(front);
    let layers = layers.chain([flying]).chain(tooltip);
    screen.children(ui, layers)
}

/// Whether the pointer is over a part of the play screen that takes clicks, or over a card
/// of the hand on the screen at `seat`.
pub(super) fn pointer_on_hud(input: &Input, state: &GameState, seat: LocalSeat) -> bool {
    HudPointer::of(input)
        .is_some_and(|pointer| turn::on_hud(pointer.viewport, state, seat, pointer.at))
}

/// The space between the HUD's panels and the viewport's edges, in HUD units.
const MARGIN: f32 = 24.0;
/// The viewport a HUD unit is one point in; the HUD scales with the viewport.
const REFERENCE_VIEWPORT: UiSize = UiSize {
    width: 1920.0,
    height: 1080.0,
};
/// The smallest scale the HUD takes, so its text stays legible in a small window.
const MIN_HUD_SCALE: f32 = 0.8;
/// The size of the smallest viewport the HUD fits in at its smallest scale. It shrinks
/// further in a viewport smaller than this.
const MIN_VIEWPORT: UiSize = UiSize {
    width: 800.0,
    height: 480.0,
};

/// How many points a HUD unit spans in `viewport`.
fn hud_scale(viewport: UiRect) -> f32 {
    let fit = |size: UiSize| (viewport.width() / size.width).min(viewport.height() / size.height);
    fit(REFERENCE_VIEWPORT).max(MIN_HUD_SCALE * fit(MIN_VIEWPORT).min(1.0))
}

/// `rect` in HUD units as points.
fn scaled(rect: UiRect, scale: f32) -> UiRect {
    UiRect {
        min: UiPoint::new(rect.min.x * scale, rect.min.y * scale),
        max: UiPoint::new(rect.max.x * scale, rect.max.y * scale),
    }
}

/// Where a dialog that picks from the hand is centred: over the hand, clear of the highest
/// a card of it reaches and of the scoreboard on the left.
pub(super) fn above_hand(viewport: UiRect, state: &GameState) -> UiRect {
    let side = scoreboard_rect(viewport, state).max.x;
    UiRect {
        min: UiPoint::new(side, 0.0),
        max: UiPoint::new(viewport.width() - side, hand::reach(viewport)),
    }
}

pub(super) fn win(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    winner: PlayerId,
) -> UiNodeHandle {
    let colour = state.player(winner).colour;
    let mut screen = Screen::centered(ui, viewport, 450.0, 223.0);
    screen.frame(450.0, 223.0);
    screen.panel([25.0, 34.0, 20.0, 20.0], colour_swatch(colour));
    screen.text(
        [57.0, 23.0, 370.0, 42.0],
        format!("{} wins", player_label(state, winner)),
        DISPLAY,
    );
    screen.text(
        [26.0, 75.0, 380.0, 28.0],
        format!(
            "{} · {} victory points",
            colour_name(colour),
            state.total_victory_points(winner)
        ),
        NOTE,
    );
    screen.text(
        [26.0, 105.0, 400.0, 26.0],
        victory_point_cards_note(state, winner),
        LABEL.coloured(ACCENT),
    );
    screen.button([25.0, 158.0, 400.0, 42.0], "New game", Some(NEW_GAME), true);
    screen.root
}

/// Reveals the winner's victory point cards, which stay hidden until the game ends.
fn victory_point_cards_note(state: &GameState, winner: PlayerId) -> String {
    let cards = state
        .development_cards(winner)
        .iter()
        .filter(|held| held.card == DevelopmentCard::VictoryPoint)
        .count();
    match cards {
        0 => "No victory point cards".to_owned(),
        1 => "Including 1 victory point card".to_owned(),
        _ => format!("Including {cards} victory point cards"),
    }
}

/// A note that covers the screen while an online game cannot go on, with a button to leave
/// it.
pub(super) fn online_note(ui: &mut UiArena, viewport: UiRect, note: &OnlineNote) -> UiNodeHandle {
    let (width, height) = (480.0, 140.0);
    let mut screen = Screen::centered(ui, viewport, width, height);
    screen.frame(width, height);
    let inner = width - 2.0 * DIALOG_PADDING;
    screen.text([DIALOG_PADDING, 16.0, inner, 24.0], note.title, TITLE);
    screen.text(
        [DIALOG_PADDING, 48.0, inner, 24.0],
        note.line.as_str(),
        NOTE,
    );
    let leave = [DIALOG_PADDING, 84.0, inner, BUTTON_HEIGHT];
    screen.button(leave, "Leave", Some(LEAVE_ONLINE), false);
    screen.root
}

/// A dialog that hides every hand until `player` takes the screen and clicks `id`.
pub(super) fn handover(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    player: PlayerId,
    note: &str,
    id: &str,
) -> UiNodeHandle {
    let (width, height) = (400.0, 140.0);
    let mut screen = Screen::centered(ui, viewport, width, height);
    screen.frame(width, height);
    let title = format!("Pass the screen to {}", player_label(state, player));
    dialog_title(&mut screen, state, player, &title);
    screen.text([DIALOG_PADDING, 48.0, width - 40.0, 24.0], note, NOTE);
    let label = format!("I am {}", player_label(state, player));
    let button = [DIALOG_PADDING, 84.0, width - 40.0, BUTTON_HEIGHT];
    screen.button(button, &label, Some(id), true);
    screen.root
}

/// The space inside a dialog's border, in HUD units.
pub(super) const DIALOG_PADDING: f32 = 20.0;
/// The height of a dialog's button.
pub(super) const BUTTON_HEIGHT: f32 = 36.0;

/// A dialog's title, after the colour swatch of the player it concerns.
pub(super) fn dialog_title(
    screen: &mut Screen<'_>,
    state: &GameState,
    player: PlayerId,
    text: &str,
) {
    let colour = state.player(player).colour;
    let swatch = [DIALOG_PADDING, 22.0, 12.0, 12.0];
    screen.panel(swatch, colour_swatch(colour));
    screen.text([DIALOG_PADDING + 22.0, 16.0, 520.0, 24.0], text, TITLE);
}

/// The name `player` goes by.
pub(super) fn player_label(state: &GameState, player: PlayerId) -> &str {
    &state.player(player).name
}

fn colour_id(seat: usize, colour: PlayerColour) -> String {
    format!("catan-seat-{seat}-{}", colour_name(colour))
}

pub(super) fn colour_name(colour: PlayerColour) -> &'static str {
    match colour {
        PlayerColour::Red => "Red",
        PlayerColour::Blue => "Blue",
        PlayerColour::Green => "Green",
        PlayerColour::Orange => "Orange",
        PlayerColour::Purple => "Purple",
    }
}

pub(super) struct Screen<'a> {
    ui: &'a mut UiArena,
    pub(super) root: UiNodeHandle,
    origin: (f32, f32),
    scale: f32,
}

impl<'a> Screen<'a> {
    pub(super) fn new(
        ui: &'a mut UiArena,
        viewport: UiRect,
        origin: (f32, f32),
        scale: f32,
    ) -> Self {
        let root = ui
            .stack()
            .width(ui, UiLength::Px(viewport.width()))
            .height(ui, UiLength::Px(viewport.height()))
            .pointer_events(ui, PointerEvents::None);
        Self {
            ui,
            root,
            origin,
            scale,
        }
    }

    pub(super) fn centered(ui: &'a mut UiArena, viewport: UiRect, width: f32, height: f32) -> Self {
        Self::centered_in(ui, viewport, viewport, width, height)
    }

    /// A screen of `width` by `height` centred in `area`, a part of `viewport`.
    pub(super) fn centered_in(
        ui: &'a mut UiArena,
        viewport: UiRect,
        area: UiRect,
        width: f32,
        height: f32,
    ) -> Self {
        let scale = Self::fit_scale(viewport, area, width, height);
        let origin = (
            area.min.x + (area.width() - width * scale) * 0.5,
            area.min.y + (area.height() - height * scale) * 0.5,
        );
        Self::new(ui, viewport, origin, scale)
    }

    /// The scale a screen of `width` by `height` centred in `area` is drawn at: the HUD's
    /// scale in `viewport`, or smaller where that does not fit with a margin.
    pub(super) fn fit_scale(viewport: UiRect, area: UiRect, width: f32, height: f32) -> f32 {
        (area.width() / (width + MARGIN))
            .min(area.height() / (height + MARGIN))
            .min(hud_scale(viewport))
    }

    fn place(&mut self, node: UiNodeHandle, [x, y, w, h]: [f32; 4], style: StylePatch) {
        let node = node
            .style(self.ui, style)
            .margin(
                self.ui,
                EdgeInsets {
                    left: self.origin.0 + x * self.scale,
                    top: self.origin.1 + y * self.scale,
                    ..EdgeInsets::ZERO
                },
            )
            .width(self.ui, UiLength::Px(w * self.scale))
            .height(self.ui, UiLength::Px(h * self.scale));
        self.root.child(self.ui, node);
    }

    /// The panel behind a whole dialog of `width` by `height`, with a thin border.
    pub(super) fn frame(&mut self, width: f32, height: f32) {
        let rect = [0.0, 0.0, width, height];
        self.panel(rect, PANEL);
        self.outline(rect, EDGE);
    }

    pub(super) fn panel(&mut self, rect: [f32; 4], colour: UiColor) {
        let node = self.ui.sized_box();
        self.place(
            node,
            rect,
            StylePatch {
                background: Some(colour),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    }

    /// A thin border around `rect`.
    pub(super) fn outline(&mut self, rect: [f32; 4], colour: UiColor) {
        self.thick_outline(rect, colour, style::EDGE_WIDTH);
    }

    /// A border `width` wide around `rect`.
    fn thick_outline(&mut self, rect: [f32; 4], colour: UiColor, width: f32) {
        let node = self.ui.sized_box();
        let border = self.border(colour, width);
        self.place(
            node,
            rect,
            StylePatch {
                border: Some(border),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    }

    fn border(&self, colour: UiColor, width: f32) -> Border {
        Border::solid(colour, width * self.scale)
    }

    /// A line of text at the left of `rect`, centred vertically.
    pub(super) fn text(&mut self, rect: [f32; 4], text: impl Into<String>, style: TextStyle) {
        self.aligned_text(rect, text, style, Align::Left);
    }

    /// A line of text centred in `rect`.
    pub(super) fn centred_text(
        &mut self,
        rect: [f32; 4],
        text: impl Into<String>,
        style: TextStyle,
    ) {
        self.aligned_text(rect, text, style, Align::Centre);
    }

    fn aligned_text(
        &mut self,
        rect: [f32; 4],
        text: impl Into<String>,
        style: TextStyle,
        align: Align,
    ) {
        let text = text.into();
        let node = self.ui.alloc_node(Line { text, align });
        self.place(
            node,
            rect,
            StylePatch {
                text_color: Some(style.colour),
                font_size: Some(style.size * self.scale),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    }

    /// The image `texture` stretched over `rect` in its own colours. It lets clicks
    /// through to whatever is under it.
    fn art(&mut self, rect: UiRect, texture: &str) {
        self.image(rect, texture, style::CARD_ART_TINT);
    }

    /// The image `texture` stretched over `rect` and tinted `tint`, which colours a white
    /// icon. It lets clicks through to whatever is under it.
    fn image(&mut self, rect: UiRect, texture: &str, tint: UiColor) {
        let node = self.ui.image(texture);
        self.place(
            node,
            corners(rect),
            StylePatch {
                text_color: Some(tint),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    }

    /// A square button over `rect` for an icon drawn on top of it. It takes clicks as
    /// `id`, or is drawn disabled without one, and is outlined in the accent colour while
    /// `selected`.
    fn tile(&mut self, rect: UiRect, id: Option<&str>, selected: bool) {
        let node = self.ui.sized_box();
        let look = if selected {
            ButtonLook {
                background: RAISED,
                label: INK,
                edge: ACCENT,
            }
        } else {
            ButtonLook::of(false, id.is_some())
        };
        let width = if selected {
            style::SELECTED_EDGE_WIDTH
        } else {
            style::EDGE_WIDTH
        };
        let hover = ButtonLook::hovered(false);
        self.clickable(node, corners(rect), id, self.patch(&look, width), hover);
    }

    /// A button with `label` in its middle. It takes clicks as `id`, or is drawn disabled
    /// without one, and is filled with the accent colour while `selected`.
    pub(super) fn button(&mut self, rect: [f32; 4], label: &str, id: Option<&str>, selected: bool) {
        let node = self.ui.alloc_node(Line {
            text: label.to_owned(),
            align: Align::Centre,
        });
        let look = ButtonLook::of(selected, id.is_some());
        let hover = ButtonLook::hovered(selected);
        self.clickable(node, rect, id, self.patch(&look, style::EDGE_WIDTH), hover);
    }

    /// The style of a button with `look` and a border `width` wide.
    fn patch(&self, look: &ButtonLook, width: f32) -> StylePatch {
        StylePatch {
            background: Some(look.background),
            text_color: Some(look.label),
            font_size: Some(LABEL.size * self.scale),
            border: Some(self.border(look.edge, width)),
            ..Default::default()
        }
    }

    /// Places `node` drawn as `look`, taking clicks as `id` and drawn as `hover` under the
    /// pointer, or taking none without an `id`.
    fn clickable(
        &mut self,
        node: UiNodeHandle,
        rect: [f32; 4],
        id: Option<&str>,
        look: StylePatch,
        hover: ButtonLook,
    ) {
        let (node, events) = match id {
            Some(id) => {
                let hover = self.patch(&hover, style::EDGE_WIDTH);
                let node = node.id(self.ui, id).hover_style(self.ui, hover);
                (node, PointerEvents::Auto)
            }
            None => (node, PointerEvents::None),
        };
        let look = StylePatch {
            pointer_events: Some(events),
            ..look
        };
        self.place(node, rect, look);
    }
}

/// A rect in the `[x, y, width, height]` form [`Screen`] places nodes with.
fn corners(rect: UiRect) -> [f32; 4] {
    [rect.min.x, rect.min.y, rect.width(), rect.height()]
}

/// The colours of a button in one of its states.
struct ButtonLook {
    background: UiColor,
    label: UiColor,
    edge: UiColor,
}

impl ButtonLook {
    fn of(selected: bool, enabled: bool) -> Self {
        match (selected, enabled) {
            (true, _) => Self {
                background: ACCENT,
                label: ON_ACCENT,
                edge: ACCENT,
            },
            (false, true) => Self {
                background: PANEL,
                label: INK,
                edge: EDGE,
            },
            (false, false) => Self {
                background: PANEL,
                label: DISABLED,
                edge: EDGE_DISABLED,
            },
        }
    }

    /// An enabled button under the pointer.
    fn hovered(selected: bool) -> Self {
        if selected {
            Self {
                background: ACCENT_HOVER,
                label: ON_ACCENT,
                edge: INK,
            }
        } else {
            Self {
                background: RAISED,
                label: INK,
                edge: ACCENT,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_win_screen_reveals_the_winners_victory_point_cards() {
        let mut state = crate::board_view::test_games::after_setup(7);
        let winner = PlayerId(0);
        assert_eq!(
            victory_point_cards_note(&state, winner),
            "No victory point cards"
        );
        state.deal_development_card(winner, DevelopmentCard::VictoryPoint, 0);
        state.deal_development_card(winner, DevelopmentCard::Knight, 0);
        assert_eq!(
            victory_point_cards_note(&state, winner),
            "Including 1 victory point card"
        );
        state.deal_development_card(winner, DevelopmentCard::VictoryPoint, 0);
        assert_eq!(
            victory_point_cards_note(&state, winner),
            "Including 2 victory point cards"
        );
    }

    #[test]
    fn selecting_a_taken_colour_does_not_change_the_seat() {
        let mut lobby = Lobby::default();
        lobby.choose_colour(0, PlayerColour::Blue);
        assert_eq!(lobby.colours()[0], PlayerColour::Red);
        lobby.choose_colour(0, PlayerColour::Purple);
        assert_eq!(lobby.colours()[0], PlayerColour::Purple);
    }

    #[test]
    fn a_fourth_player_takes_an_unused_colour() {
        let mut lobby = Lobby::default();
        lobby.choose_colour(1, PlayerColour::Orange);
        lobby.set_seats(4);
        assert_eq!(lobby.colours().len(), 4);
        assert_eq!(lobby.colours()[1], PlayerColour::Orange);
        assert!(!lobby.colours()[..3].contains(&lobby.colours()[3]));
        lobby.set_seats(3);
        assert_eq!(lobby.colours().len(), 3);
    }
}
