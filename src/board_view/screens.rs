//! Start, score, turn and win screens for the hot-seat game.

use calyx_engine::input::Input;
use calyx_engine::ui::{
    Border, CornerRadius, EdgeInsets, PointerEvents, StylePatch, UiArena, UiColor, UiLength,
    UiNodeHandle, UiPoint, UiRect, UiSize,
};

use crate::rules::{DevelopmentCard, GameState, Phase, PlayerColour, PlayerId};

use super::animation::Flights;
use super::bank_trade::BankDialog;
use super::development::DevelopmentDialog;
use super::hand;
use super::local_seat::LocalSeat;
use super::online_game::OnlineNote;
use super::player_trade::TradeDialog;
use super::robber::RobberDialog;
use super::style::{
    self, radius, TextStyle, CAPTION, CELL, COLUMN, CONTROL, CONTROL_DISABLED, CONTROL_EDGE,
    CONTROL_HOVER, DARK, DISPLAY, GOLD, HEADING, HIGHLIGHT, INK, LABEL, LABEL_DISABLED, MUTED,
    NOTE, SUBTITLE, TITLE,
};

mod awards;
mod build_bar;
mod flights_view;
mod hand_view;
mod resource_row;
mod turn;
mod waiting;
pub(super) use flights_view::FlightView;
pub(super) use hand_view::hand;
pub(super) use resource_row::{ResourceRow, RowCards};
pub(super) use turn::{hand_layout, resource_name, HudPointer, TurnCommand, TurnView};

/// The dialogs that can cover the turn panel during play.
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
    let mut screen = Screen::centered(ui, viewport, 550.0, height);
    screen.frame(550.0, height);
    screen.text([25.0, 23.0, 280.0, 38.0], "Players", TITLE);
    screen.button(
        [367.0, 23.0, 72.0, 35.0],
        "3",
        Some(THREE_PLAYERS),
        lobby.seats == 3,
    );
    screen.button(
        [449.0, 23.0, 72.0, 35.0],
        "4",
        Some(FOUR_PLAYERS),
        lobby.seats == 4,
    );
    screen.text(
        [25.0, 76.0, 480.0, 28.0],
        "Player colours",
        LABEL.coloured(MUTED),
    );
    for (seat, &selected) in lobby.colours().iter().enumerate() {
        let y = 107.0 + 44.0 * seat as f32;
        screen.text(
            [25.0, y + 6.0, 105.0, 24.0],
            format!("Player {}", seat + 1),
            LABEL,
        );
        for (index, colour) in PlayerColour::ALL.into_iter().enumerate() {
            let rect = [133.0 + 78.0 * index as f32, y, 71.0, 35.0];
            let available = lobby.colour_available(seat, colour);
            let id = colour_id(seat, colour);
            screen.button(
                rect,
                colour_name(colour),
                available.then_some(id.as_str()),
                selected == colour,
            );
            let cue = colour_swatch(colour).with_alpha(if available { 1.0 } else { 0.30 });
            screen.panel([rect[0] + 7.0, rect[1] + 29.0, 57.0, 2.0], cue, radius::PIP);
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

/// The screen during play: the scoreboard, and either an open cards, robber, trade or bank
/// dialog or the active player's turn panel, so a dialog never shows one player's hand or
/// cards to another.
pub(super) fn play(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    turn: TurnView,
    dialogs: Dialogs<'_>,
    flights: FlightView<'_>,
) -> UiNodeHandle {
    let scores = scoreboard(ui, viewport, state, flights.flights);
    let dialog = dialogs
        .development
        .hud(ui, viewport, state)
        .or_else(|| dialogs.robber.hud(ui, viewport, state, turn.seat))
        .or_else(|| dialogs.trade.hud(ui, viewport, state, turn.seat))
        .or_else(|| dialogs.bank.hud(ui, viewport, state));
    let front = match dialog {
        Some(dialog) => Some(dialog),
        None if turn.seat.waits(state) => Some(waiting::panel(ui, viewport, state, turn)),
        None if matches!(state.phase(), Phase::TradeResponse { .. }) => None,
        None => Some(turn::panel(ui, viewport, state, turn)),
    };
    let screen = ui
        .stack()
        .width(ui, UiLength::Px(viewport.width()))
        .height(ui, UiLength::Px(viewport.height()))
        .pointer_events(ui, PointerEvents::None)
        .child(ui, scores);
    let screen = match front {
        Some(front) => screen.child(ui, front),
        None => screen,
    };
    let flying = flights_view::layer(ui, viewport, state, turn.seat, flights);
    screen.child(ui, flying)
}

/// Whether the pointer is over a play-screen panel that takes clicks, or over a card of
/// the hand on the screen at `seat`.
pub(super) fn pointer_on_hud(input: &Input, state: &GameState, seat: LocalSeat) -> bool {
    turn::pointer_on_panel(input) || turn::pointer_on_hand(input, state, seat)
}

/// The scoreboard's scale in a viewport.
fn scoreboard_scale(viewport: UiRect) -> f32 {
    1.0_f32
        .min(viewport.width() / SCOREBOARD_FIT_WIDTH)
        .min(viewport.height() / 340.0)
}

/// The scoreboard's height in its own units, before scaling.
fn scoreboard_height(state: &GameState) -> f32 {
    49.0 + 37.0 * state.players().len() as f32
}

/// The scoreboard's width in its own units, before scaling.
const SCOREBOARD_WIDTH: f32 = 326.0 + DEVELOPMENT_COLUMN_WIDTH + awards::COLUMNS_WIDTH;

/// Where the scoreboard sits in `viewport`, so a dialog can keep clear of it.
pub(super) fn scoreboard_rect(viewport: UiRect, state: &GameState) -> UiRect {
    let scale = scoreboard_scale(viewport);
    let height = scoreboard_height(state) + awards::FOOTER_HEIGHT;
    let min = UiPoint::new(14.0 * scale, 14.0 * scale);
    UiRect::from_min_size(min, UiSize::new(SCOREBOARD_WIDTH * scale, height * scale))
}

/// The smallest scale a dialog over the hand takes in the band below the scoreboard
/// before it moves right of the scoreboard instead.
const BELOW_SCOREBOARD_MIN_SCALE: f32 = 0.9;

/// Where a dialog of `width` by `height` that picks from the hand is centred, clear of the
/// scoreboard and of the highest a card of the hand reaches. It is the band across the
/// viewport below the scoreboard, which keeps the dialog over the hand, while that band
/// fits the dialog at nearly full size. Otherwise it is whichever of that band and the one
/// right of the scoreboard fits it larger.
pub(super) fn above_hand(viewport: UiRect, state: &GameState, width: f32, height: f32) -> UiRect {
    let scoreboard = scoreboard_rect(viewport, state);
    let reach = hand::reach(viewport);
    let below = UiRect {
        min: UiPoint::new(0.0, scoreboard.max.y),
        max: UiPoint::new(viewport.width(), reach),
    };
    let beside = UiRect {
        min: UiPoint::new(scoreboard.max.x, 0.0),
        max: UiPoint::new(viewport.width(), reach),
    };
    let fit = |area| Screen::fit_scale(area, width, height);
    if fit(below) >= BELOW_SCOREBOARD_MIN_SCALE || fit(below) >= fit(beside) {
        below
    } else {
        beside
    }
}

/// Where a card flying to `player`'s scoreboard row lands: a small card on their card
/// count.
pub(super) fn scoreboard_card(viewport: UiRect, player: PlayerId) -> UiRect {
    let scale = scoreboard_scale(viewport);
    let height = SCOREBOARD_CARD_HEIGHT * scale;
    let size = UiSize::new(height * hand::CARD_ASPECT, height);
    let row_middle = ROW_TOP + ROW_STEP * player.index() as f32 + ROW_HEIGHT * 0.5;
    let min = UiPoint::new(
        (14.0 + CARDS_COLUMN_X) * scale,
        (14.0 + row_middle) * scale - height * 0.5,
    );
    UiRect::from_min_size(min, size)
}

/// The top of the first scoreboard row and the step to the next, in scoreboard units.
const ROW_TOP: f32 = 42.0;
const ROW_STEP: f32 = 37.0;
const ROW_HEIGHT: f32 = 32.0;
/// The left of the scoreboard's card count column.
const CARDS_COLUMN_X: f32 = 249.0;
/// The height of a card landing on a scoreboard row, in scoreboard units.
const SCOREBOARD_CARD_HEIGHT: f32 = 34.0;

fn scoreboard(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    flights: &Flights,
) -> UiNodeHandle {
    let height = scoreboard_height(state);
    let scale = scoreboard_scale(viewport);
    let mut screen = Screen::new(ui, viewport, (14.0 * scale, 14.0 * scale), scale);
    screen.frame(SCOREBOARD_WIDTH, height + awards::FOOTER_HEIGHT);
    screen.text([14.0, 11.0, 280.0, 26.0], "Scoreboard", HEADING);
    for (seat, player) in state.players().iter().enumerate() {
        let player_id = PlayerId::from_index(seat);
        let y = ROW_TOP + ROW_STEP * seat as f32;
        if player_id == state.active_player() {
            screen.panel(
                [9.0, y, SCOREBOARD_WIDTH - 19.0, ROW_HEIGHT],
                CONTROL,
                radius::CONTROL,
            );
            screen.panel([9.0, y + 3.0, 3.0, 26.0], GOLD, radius::PIP);
        }
        screen.panel(
            [17.0, y + 10.0, 12.0, 12.0],
            colour_swatch(player.colour),
            radius::SWATCH,
        );
        screen.text(
            [37.0, y + 6.0, 146.0, 24.0],
            format!("{} · {}", player.name, colour_name(player.colour)),
            CELL,
        );
        screen.text(
            [192.0, y + 6.0, 55.0, 24.0],
            format!("{} pts", state.victory_points(player_id)),
            CELL,
        );
        // A card still flying to the player counts once it lands.
        let landed = player.hand.total() - flights.arriving(player_id).total();
        screen.text(
            [CARDS_COLUMN_X, y + 6.0, 65.0, 24.0],
            format!("{landed} cards"),
            COLUMN,
        );
        // Only the count: the cards themselves stay hidden from the other players.
        screen.text(
            [319.0, y + 6.0, DEVELOPMENT_COLUMN_WIDTH - 5.0, 24.0],
            format!("{} dev", state.development_cards(player_id).len()),
            COLUMN,
        );
        let awards_x = 322.0 + DEVELOPMENT_COLUMN_WIDTH;
        awards::columns(
            &mut screen,
            state,
            player_id,
            UiPoint::new(awards_x, y + 6.0),
        );
    }
    awards::footer(
        &mut screen,
        state,
        UiPoint::new(17.0, height - 4.0),
        SCOREBOARD_WIDTH - 34.0,
    );
    screen.root
}

/// The viewport width below which the scoreboard scales down.
const SCOREBOARD_FIT_WIDTH: f32 = 590.0;
/// The scoreboard column with each player's development card count.
const DEVELOPMENT_COLUMN_WIDTH: f32 = 70.0;

pub(super) fn win(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    winner: PlayerId,
) -> UiNodeHandle {
    let colour = state.player(winner).colour;
    let mut screen = Screen::centered(ui, viewport, 450.0, 223.0);
    screen.frame(450.0, 223.0);
    screen.panel(
        [25.0, 34.0, 20.0, 20.0],
        colour_swatch(colour),
        radius::SWATCH,
    );
    screen.text(
        [57.0, 23.0, 370.0, 42.0],
        format!("Player {} wins", winner.index() + 1),
        DISPLAY,
    );
    screen.text(
        [26.0, 75.0, 380.0, 28.0],
        format!(
            "{} · {} victory points",
            colour_name(colour),
            state.total_victory_points(winner)
        ),
        SUBTITLE,
    );
    screen.text(
        [26.0, 105.0, 400.0, 26.0],
        victory_point_cards_note(state, winner),
        HIGHLIGHT,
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
    let mut screen = Screen::centered(ui, viewport, 560.0, 196.0);
    screen.frame(560.0, 196.0);
    screen.text([25.0, 22.0, 510.0, 38.0], note.title, TITLE);
    screen.text([25.0, 76.0, 510.0, 26.0], note.line.as_str(), NOTE);
    let leave = Some(LEAVE_ONLINE);
    screen.button([25.0, 128.0, 510.0, 42.0], "Leave", leave, false);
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
    let mut screen = Screen::centered(ui, viewport, 460.0, 196.0);
    screen.frame(460.0, 196.0);
    dialog_title(
        &mut screen,
        state,
        player,
        &format!("Pass the screen to {}", player_label(player)),
    );
    screen.text([25.0, 76.0, 410.0, 26.0], note, NOTE);
    screen.button(
        [25.0, 128.0, 410.0, 42.0],
        &format!("I am {}", player_label(player)),
        Some(id),
        true,
    );
    screen.root
}

/// A dialog's title, after the colour swatch of the player it concerns.
pub(super) fn dialog_title(
    screen: &mut Screen<'_>,
    state: &GameState,
    player: PlayerId,
    text: &str,
) {
    let colour = state.player(player).colour;
    screen.panel(
        [25.0, 32.0, 18.0, 18.0],
        colour_swatch(colour),
        radius::SWATCH,
    );
    screen.text([55.0, 22.0, 520.0, 38.0], text, TITLE);
}

pub(super) fn player_label(player: PlayerId) -> String {
    format!("Player {}", player.index() + 1)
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
        let scale = Self::fit_scale(area, width, height);
        let origin = (
            area.min.x + (area.width() - width * scale) * 0.5,
            area.min.y + (area.height() - height * scale) * 0.5,
        );
        Self::new(ui, viewport, origin, scale)
    }

    /// The scale a screen of `width` by `height` centred in `area` is drawn at: as large
    /// as fits with a margin, up to 1.2.
    pub(super) fn fit_scale(area: UiRect, width: f32, height: f32) -> f32 {
        (area.width() / (width + 28.0))
            .min(area.height() / (height + 28.0))
            .min(1.20)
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

    /// The panel behind a whole screen or dialog of `width` by `height`: dark and
    /// translucent, edged in gold, with a gold accent bar along its top.
    pub(super) fn frame(&mut self, width: f32, height: f32) {
        let node = self.ui.sized_box();
        self.place(
            node,
            [0.0, 0.0, width, height],
            StylePatch {
                background: Some(style::PANEL),
                border: Some(Border::solid(style::PANEL_EDGE, style::EDGE_WIDTH)),
                radius: Some(CornerRadius::all(radius::PANEL * self.scale)),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
        let accent = [
            radius::PANEL * 2.0,
            0.0,
            width - radius::PANEL * 4.0,
            style::ACCENT_HEIGHT,
        ];
        self.panel(accent, GOLD, radius::PIP);
    }

    pub(super) fn panel(&mut self, rect: [f32; 4], colour: UiColor, radius: f32) {
        let node = self.ui.sized_box();
        self.place(
            node,
            rect,
            StylePatch {
                background: Some(colour),
                radius: Some(CornerRadius::all(radius * self.scale)),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    }

    pub(super) fn text(&mut self, rect: [f32; 4], text: impl Into<String>, style: TextStyle) {
        let node = self.ui.text(text);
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

    /// A button with `label`. It takes clicks as `id`, or is drawn disabled without one,
    /// and is filled gold while `selected`.
    pub(super) fn button(&mut self, rect: [f32; 4], label: &str, id: Option<&str>, selected: bool) {
        self.sized_button(rect, label, id, selected, style::BUTTON_TEXT_SIZE);
    }

    /// The image `texture` stretched over `rect`, drawn at `opacity`. It lets clicks
    /// through to whatever is under it.
    pub(super) fn image(&mut self, rect: UiRect, texture: &str, opacity: f32) {
        let node = self.ui.image(texture);
        self.place(
            node,
            corners(rect),
            StylePatch {
                text_color: Some(style::ICON_TINT),
                opacity: Some(opacity),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    }

    /// A clickable tile over `rect` for icons drawn on top of it. It takes clicks as
    /// `id`, or is drawn disabled without one, and is edged in gold while `selected`.
    pub(super) fn tile(&mut self, rect: UiRect, id: Option<&str>, selected: bool) {
        let mut node = self.ui.sized_box();
        if let Some(id) = id {
            node = node
                .id(self.ui, id)
                .hover_style(self.ui, hover_style(selected));
        }
        let look = TileLook::of(selected, id.is_some());
        let events = if id.is_some() {
            PointerEvents::Auto
        } else {
            PointerEvents::None
        };
        self.place(
            node,
            corners(rect),
            StylePatch {
                background: Some(look.background),
                border: Some(look.edge),
                radius: Some(CornerRadius::all(radius::CONTROL * self.scale)),
                pointer_events: Some(events),
                ..Default::default()
            },
        );
    }

    /// A button whose label is `text_size` high; see [`Self::button`].
    pub(super) fn sized_button(
        &mut self,
        rect: [f32; 4],
        label: &str,
        id: Option<&str>,
        selected: bool,
        text_size: f32,
    ) {
        let mut node = self.ui.button(label);
        if let Some(id) = id {
            node = node
                .id(self.ui, id)
                .hover_style(self.ui, hover_style(selected));
        }
        let look = ButtonLook::of(selected, id.is_some());
        self.place(
            node,
            rect,
            StylePatch {
                background: Some(look.background),
                text_color: Some(look.label),
                border: Some(Border::solid(look.edge, style::EDGE_WIDTH)),
                font_size: Some(text_size * self.scale),
                radius: Some(CornerRadius::all(radius::CONTROL * self.scale)),
                padding: Some(EdgeInsets::all(style::BUTTON_PADDING * self.scale)),
                pointer_events: Some(if id.is_some() {
                    PointerEvents::Auto
                } else {
                    PointerEvents::None
                }),
                ..Default::default()
            },
        );
    }
}

/// A rect in the `[x, y, width, height]` form [`Screen`] places nodes with.
fn corners(rect: UiRect) -> [f32; 4] {
    [rect.min.x, rect.min.y, rect.width(), rect.height()]
}

/// The colours of a tile in one of its states.
struct TileLook {
    background: UiColor,
    edge: Border,
}

impl TileLook {
    fn of(selected: bool, enabled: bool) -> Self {
        match (selected, enabled) {
            (true, _) => Self {
                background: CONTROL_HOVER,
                edge: Border::solid(GOLD, style::SELECTED_EDGE_WIDTH),
            },
            (false, true) => Self {
                background: CONTROL,
                edge: Border::solid(CONTROL_EDGE, style::EDGE_WIDTH),
            },
            (false, false) => Self {
                background: CONTROL_DISABLED,
                edge: Border::solid(UiColor::TRANSPARENT, style::EDGE_WIDTH),
            },
        }
    }
}

/// Under the pointer, an enabled button lights up and its edge turns gold.
fn hover_style(selected: bool) -> StylePatch {
    StylePatch {
        background: (!selected).then_some(CONTROL_HOVER),
        border: Some(Border::solid(
            if selected { INK } else { GOLD },
            style::EDGE_WIDTH,
        )),
        ..Default::default()
    }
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
                background: GOLD,
                label: DARK,
                edge: GOLD,
            },
            (false, true) => Self {
                background: CONTROL,
                label: INK,
                edge: CONTROL_EDGE,
            },
            (false, false) => Self {
                background: CONTROL_DISABLED,
                label: LABEL_DISABLED,
                edge: UiColor::TRANSPARENT,
            },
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
