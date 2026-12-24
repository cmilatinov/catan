//! Score, turn and win screens, and the drawing every screen and dialog shares.

use calyx_engine::input::Input;
use calyx_engine::ui::{
    image, sized_box, stack, Border, CornerRadius, EdgeInsets, Element, PointerEvents, ScrollArea,
    StylePatch, TextField, UiColor, UiContext, UiLength, UiPoint, UiRect, UiSize,
};

use crate::rules::{DevelopmentCard, GameState, PlayerColor, PlayerId};

use super::bank_trade::BankDialog;
use super::chat::Chat;
use super::development::DevelopmentDialog;
use super::hand;
use super::local_seat::LocalSeat;
use super::online_game::OnlineNote;
use super::played_card::Reveal;
use super::player_trade::TradeDialog;
use super::robber::RobberDialog;
use super::style::{
    self, TextStyle, BACKGROUND, BORDER, DISPLAY, LABEL, NOTE, PAUSE_VEIL, PRIMARY, TITLE,
};

mod action_column;
mod awards;
mod button;
mod card_shape;
mod chat_view;
mod flights_view;
mod footer;
mod hand_view;
mod line;
mod played_card_view;
mod resource_row;
mod roll_chart;
mod scoreboard;
mod tooltip;
mod turn;
mod waiting;
use button::ButtonLook;
pub(super) use button::ButtonRole;
pub(super) use chat_view::Wrapping;
pub(super) use flights_view::FlightView;
pub(super) use footer::{FooterAction, Hint, MouseButton};
use line::{Align, Line};
pub(super) use resource_row::{ResourceRow, RowCards};
pub(super) use roll_chart::TOGGLE_ROLLS;
pub(super) use scoreboard::scoreboard_rect;
pub(super) use tooltip::HudSpot;
pub(super) use turn::{
    hand_area, play_hand, resource_name, HudPointer, OwedDiscard, TurnCommand, TurnView, SORT_HAND,
};

/// The dialogs that can open during play.
#[derive(Clone, Copy)]
pub(super) struct Dialogs<'a> {
    pub(super) development: &'a DevelopmentDialog,
    pub(super) trade: &'a TradeDialog,
    pub(super) bank: &'a BankDialog,
    pub(super) robber: &'a RobberDialog,
}

/// The button that leaves the win screen.
pub(super) const CLOSE_GAME: &str = "catan-close-game";
/// The button that leaves an online game.
pub(super) const LEAVE_ONLINE: &str = "catan-leave-online";
/// The label of the button from an ended online game to the main menu.
const CONTINUE: &str = "Continue";

pub(super) use super::style::color_swatch;

/// The screen during play: the scoreboard, the action column, the phase button and the
/// prompt line, an open cards, robber, trade or bank dialog, and the hand on the screen in
/// `turn`, which is empty while a dialog passes the screen to another player. While a dialog
/// is open, or others choose in an online game, the buttons outside the dialog take no
/// clicks. A player who owes a discard picks it from the hand, and the phase button submits
/// it. The development card `played` last lies under an open dialog.
pub(super) fn play(
    ui: &UiContext,
    viewport: UiRect,
    state: &GameState,
    turn: TurnView<'_>,
    dialogs: Dialogs<'_>,
    flights: FlightView<'_>,
    played: Option<&Reveal>,
) -> Element {
    let dialog = dialogs
        .development
        .hud(ui, viewport, state)
        .or_else(|| dialogs.robber.hud(ui, viewport, state, turn.seat))
        .or_else(|| dialogs.trade.hud(ui, viewport, state, turn.seat))
        .or_else(|| dialogs.bank.hud(ui, viewport, state));
    let waits = turn.seat.waits(state);
    let discard = dialogs.robber.owed_discard(state, turn.seat);
    let dialog_open = dialog.is_some();
    let enabled = !dialog_open && discard.is_none() && !waits;
    let hand = hand_view::hand(viewport, &turn.hand.drawn());
    let scores = scoreboard::scoreboard(ui, viewport, state, turn, flights.flights);
    let rolls = roll_chart::icon(ui, viewport, state, turn.chart);
    let chart = turn
        .chart
        .then(|| roll_chart::chart(ui, viewport, state, dialog_open));
    let chat = chat_view::chat_rect(viewport, state, turn.chart, turn.chat.is_open());
    let chat = chat_view::view(ui, viewport, chat, turn.chat);
    let column = action_column::column(ui, viewport, state, turn.build, enabled);
    let controls = match discard {
        Some(discard) => turn::discard_controls(ui, viewport, &discard),
        None => turn::controls(ui, viewport, state, turn, enabled),
    };
    let flying = flights_view::layer(viewport, state, turn.hand, flights);
    let played = played.map(|card| played_card_view::layer(ui, viewport, state, turn.seat, card));
    let tooltip = turn.spot.map(|spot| {
        let player = turn.seat.player(state);
        tooltip::view(ui, viewport, state, player, spot)
    });
    let layers = [scores, rolls, chat, column, controls].into_iter();
    let layers = layers
        .chain(chart)
        .chain(played)
        .chain(dialog)
        .chain([hand, flying])
        .chain(tooltip);
    stack()
        .width(UiLength::Px(viewport.width()))
        .height(UiLength::Px(viewport.height()))
        .pointer_events(PointerEvents::None)
        .children(layers)
}

/// Whether the pointer is over a part of the play screen that takes clicks, or over a card
/// of the hand on the screen at `seat`, or over the `chat`, or over the chart of the rolls
/// while `chart` says it is open.
pub(super) fn pointer_on_hud(
    input: &Input,
    state: &GameState,
    seat: LocalSeat,
    chart: bool,
    chat: &Chat,
) -> bool {
    HudPointer::of(input).is_some_and(|pointer| {
        let on_chart = chart && roll_chart::chart_at(pointer.viewport, state, pointer.at);
        on_chart
            || pointer_on_chat(input, state, chart, chat)
            || turn::on_hud(pointer.viewport, state, seat, pointer.at)
    })
}

/// Whether the pointer is over the `chat`, below the chart of the rolls if `chart` is open.
pub(super) fn pointer_on_chat(input: &Input, state: &GameState, chart: bool, chat: &Chat) -> bool {
    HudPointer::of(input).is_some_and(|pointer| {
        chat_view::chat_rect(pointer.viewport, state, chart, chat.is_open()).contains(pointer.at)
    })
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

/// Where a dialog is drawn: its top left, and how many points one of its units takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DialogPlace {
    origin: UiPoint,
    scale: f32,
}

impl DialogPlace {
    /// A dialog of `size` centred in `area`, a part of `viewport`, at `zoom` times the
    /// HUD's scale or smaller where that does not fit with a margin.
    pub(super) fn centred(viewport: UiRect, area: UiRect, size: UiSize, zoom: f32) -> Self {
        let scale = (area.width() / (size.width + MARGIN))
            .min(area.height() / (size.height + MARGIN))
            .min(hud_scale(viewport) * zoom);
        let origin = UiPoint::new(
            area.min.x + (area.width() - size.width * scale) * 0.5,
            area.min.y + (area.height() - size.height * scale) * 0.5,
        );
        Self { origin, scale }
    }

    /// The dialog's top left.
    pub(super) fn origin(self) -> UiPoint {
        self.origin
    }

    /// `point` of the viewport in the dialog's units.
    pub(super) fn units(self, point: UiPoint) -> UiPoint {
        UiPoint::new(
            (point.x - self.origin.x) / self.scale,
            (point.y - self.origin.y) / self.scale,
        )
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

/// Who won, with a button to the setup of another local game, or on from an online game to
/// the main menu. The development card that won the game, `played` just before, lies under it,
/// and the `chat` stays.
pub(super) fn win(
    ui: &UiContext,
    viewport: UiRect,
    state: &GameState,
    seat: LocalSeat,
    winner: PlayerId,
    played: Option<&Reveal>,
    chat: &Chat,
) -> Element {
    let played = played.map(|card| played_card_view::layer(ui, viewport, state, seat, card));
    let chat_rect = chat_view::chat_rect(viewport, state, false, chat.is_open());
    let chat = chat_view::view(ui, viewport, chat_rect, chat);
    let color = state.player(winner).color;
    let mut screen = Screen::centered(ui, viewport, 450.0, 223.0);
    screen.frame(450.0, 223.0);
    screen.panel([25.0, 34.0, 20.0, 20.0], color_swatch(color));
    screen.text(
        [57.0, 23.0, 370.0, 42.0],
        format!("{} wins", player_label(state, winner)),
        DISPLAY,
    );
    screen.text(
        [26.0, 75.0, 380.0, 28.0],
        format!(
            "{}, {} victory points",
            color_name(color),
            state.total_victory_points(winner)
        ),
        NOTE,
    );
    screen.text(
        [26.0, 105.0, 400.0, 26.0],
        victory_point_cards_note(state, winner),
        LABEL.colored(PRIMARY),
    );
    let label = match seat {
        LocalSeat::HotSeat => "New game",
        LocalSeat::Fixed(_) => CONTINUE,
    };
    let close = FooterAction::primary(label, Some(CLOSE_GAME));
    screen.footer(450.0, 158.0, &[], &[close]);
    let win = screen.build();
    stack()
        .width(UiLength::Px(viewport.width()))
        .height(UiLength::Px(viewport.height()))
        .pointer_events(PointerEvents::None)
        .children(played.into_iter().chain([chat, win]))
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

/// The size of the banner over a paused game, in HUD units.
const BANNER: UiSize = UiSize {
    width: 560.0,
    height: 64.0,
};

/// Where the paused banner is in `viewport`: centred at its top edge.
fn banner_rect(viewport: UiRect) -> UiRect {
    let scale = hud_scale(viewport);
    let left = (viewport.width() / scale - BANNER.width) * 0.5;
    scaled(
        UiRect::from_min_size(UiPoint::new(left, MARGIN), BANNER),
        scale,
    )
}

/// The play screen `game` under a veil, and a banner that says who the paused game waits
/// for, with a button to leave it.
pub(super) fn paused(
    ui: &UiContext,
    viewport: UiRect,
    game: Element,
    note: &OnlineNote,
) -> Element {
    let scale = hud_scale(viewport);
    let banner = banner_rect(viewport);
    let origin = (banner.min.x, banner.min.y);
    let mut screen = Screen::new(ui, viewport, origin, scale);
    let veil = UiRect {
        min: UiPoint::new(-origin.0, -origin.1),
        max: UiPoint::new(viewport.width() - origin.0, viewport.height() - origin.1),
    };
    screen.panel(corners(scaled(veil, 1.0 / scale)), PAUSE_VEIL);
    screen.frame(BANNER.width, BANNER.height);
    let leave_left = BANNER.width - 14.0 - LEAVE_WIDTH;
    let text_width = leave_left - 28.0;
    screen.text([14.0, 9.0, text_width, 22.0], note.title, TITLE);
    screen.text([14.0, 32.0, text_width, 28.0], note.line.as_str(), NOTE);
    let leave = [leave_left, 14.0, LEAVE_WIDTH, BUTTON_HEIGHT];
    screen.button(leave, "Leave", Some(LEAVE_ONLINE), ButtonRole::Secondary);
    let banner = screen.build();
    stack()
        .width(UiLength::Px(viewport.width()))
        .height(UiLength::Px(viewport.height()))
        .pointer_events(PointerEvents::None)
        .children([game, banner])
}

/// `dialog` over a veil called `id`, which takes every click beside it.
pub(super) fn veiled(viewport: UiRect, id: &'static str, dialog: Element) -> Element {
    stack()
        .id(id)
        .tab_stop(false)
        .width(UiLength::Px(viewport.width()))
        .height(UiLength::Px(viewport.height()))
        .style(StylePatch {
            background: Some(PAUSE_VEIL),
            pointer_events: Some(PointerEvents::Auto),
            ..Default::default()
        })
        .child(dialog)
}

/// The width of the paused banner's button.
const LEAVE_WIDTH: f32 = 84.0;

/// Says that the game's board is on its way, where the setup or the lobby was.
pub(super) fn starting(ui: &UiContext, viewport: UiRect) -> Element {
    let (width, height) = (420.0, 92.0);
    let mut screen = Screen::beside_board(ui, viewport, width, height);
    screen.frame(width, height);
    let inner = width - 2.0 * DIALOG_PADDING;
    screen.text([DIALOG_PADDING, 16.0, inner, 24.0], "Starting game", TITLE);
    let line = "Setting up the board.";
    screen.text([DIALOG_PADDING, 48.0, inner, 24.0], line, NOTE);
    screen.build()
}

/// A note in place of the game, before it began or once it is over, with a button back to
/// the main menu.
pub(super) fn online_note(ui: &UiContext, viewport: UiRect, note: &OnlineNote) -> Element {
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
    let leave = FooterAction::primary(CONTINUE, Some(LEAVE_ONLINE));
    screen.footer(width, 84.0, &[], &[leave]);
    screen.build()
}

/// How high `text` is in `style` over as many lines as it takes at `width`, in HUD units.
pub(super) fn text_height(ui: &UiContext, style: TextStyle, text: &str, width: f32) -> f32 {
    line::height(ui, style.font, style.size, text, width)
}

/// A dialog that hides every hand until `player` takes the screen and clicks `id`.
pub(super) fn handover(
    ui: &UiContext,
    viewport: UiRect,
    state: &GameState,
    player: PlayerId,
    note: &str,
    id: &str,
) -> Element {
    let width = 480.0;
    let inner = width - 2.0 * DIALOG_PADDING;
    let note_height = text_height(ui, NOTE, note, inner).max(24.0);
    let height = 116.0 + note_height;
    let mut screen = Screen::centered(ui, viewport, width, height);
    screen.frame(width, height);
    let title = format!("Pass the screen to {}", player_label(state, player));
    dialog_title(&mut screen, state, player, &title, width - DIALOG_PADDING);
    screen.text([DIALOG_PADDING, 48.0, inner, note_height], note, NOTE);
    let label = format!("I am {}", player_label(state, player));
    let actions = [FooterAction::primary(label, Some(id))];
    screen.footer(width, 60.0 + note_height, &[], &actions);
    screen.build()
}

/// The space inside a dialog's border, in HUD units.
pub(super) const DIALOG_PADDING: f32 = 20.0;
/// The height of a dialog's button.
pub(super) const BUTTON_HEIGHT: f32 = 36.0;

/// A dialog's title up to `right`, after the color swatch of the player it concerns.
pub(super) fn dialog_title(
    screen: &mut Screen<'_>,
    state: &GameState,
    player: PlayerId,
    text: &str,
    right: f32,
) {
    let color = state.player(player).color;
    let swatch = [DIALOG_PADDING, 22.0, 12.0, 12.0];
    screen.panel(swatch, color_swatch(color));
    let left = DIALOG_PADDING + 22.0;
    screen.text([left, 9.0, right - left, 38.0], text, TITLE);
}

/// The name of `player` for a sentence or a button.
pub(super) fn player_label(state: &GameState, player: PlayerId) -> &str {
    &state.player(player).name
}

pub(super) fn color_name(color: PlayerColor) -> &'static str {
    match color {
        PlayerColor::Red => "Red",
        PlayerColor::Blue => "Blue",
        PlayerColor::Green => "Green",
        PlayerColor::Orange => "Orange",
        PlayerColor::Purple => "Purple",
    }
}

/// The space left of a screen beside the board, in HUD units.
const BESIDE_BOARD_LEFT: f32 = 72.0;
/// The space between a text field's border and its text, in HUD units.
const TEXT_FIELD_INSET: f32 = 10.0;
/// The least space between a button's border and its label, in HUD units.
const BUTTON_INSET: f32 = 6.0;

pub(super) struct Screen<'a> {
    ui: &'a UiContext,
    root: Element,
    /// What the screen shows, back to front.
    elements: Vec<Element>,
    origin: (f32, f32),
    scale: f32,
}

impl<'a> Screen<'a> {
    pub(super) fn new(ui: &'a UiContext, viewport: UiRect, origin: (f32, f32), scale: f32) -> Self {
        let root = stack()
            .width(UiLength::Px(viewport.width()))
            .height(UiLength::Px(viewport.height()))
            .pointer_events(PointerEvents::None);
        Self {
            ui,
            root,
            elements: Vec::new(),
            origin,
            scale,
        }
    }

    /// The screen with everything drawn on it.
    pub(super) fn build(self) -> Element {
        self.root.children(self.elements)
    }

    pub(super) fn centered(ui: &'a UiContext, viewport: UiRect, width: f32, height: f32) -> Self {
        let place = DialogPlace::centred(viewport, viewport, UiSize::new(width, height), 1.0);
        Self::at(ui, viewport, place)
    }

    /// A screen drawn at `place` in `viewport`.
    pub(super) fn at(ui: &'a UiContext, viewport: UiRect, place: DialogPlace) -> Self {
        Self::new(ui, viewport, (place.origin.x, place.origin.y), place.scale)
    }

    /// A screen of `width` by `height` at the left of `viewport`, beside the board.
    pub(super) fn beside_board(
        ui: &'a UiContext,
        viewport: UiRect,
        width: f32,
        height: f32,
    ) -> Self {
        let scale = Self::fit_scale(viewport, width, height);
        let centred = (viewport.width() - width * scale) * 0.5;
        let origin = (
            centred.min(BESIDE_BOARD_LEFT * scale),
            (viewport.height() - height * scale) * 0.5,
        );
        Self::new(ui, viewport, origin, scale)
    }

    /// The scale a screen of `width` by `height` is drawn at: the HUD's scale in `viewport`,
    /// or smaller where that does not fit with a margin.
    fn fit_scale(viewport: UiRect, width: f32, height: f32) -> f32 {
        (viewport.width() / (width + MARGIN))
            .min(viewport.height() / (height + MARGIN))
            .min(hud_scale(viewport))
    }

    fn place(&mut self, element: Element, [x, y, w, h]: [f32; 4], style: StylePatch) {
        let element = element
            .style(style)
            .margin(EdgeInsets {
                left: self.origin.0 + x * self.scale,
                top: self.origin.1 + y * self.scale,
                ..EdgeInsets::ZERO
            })
            .width(UiLength::Px(w * self.scale))
            .height(UiLength::Px(h * self.scale));
        self.elements.push(element);
    }

    /// The panel behind a whole dialog of `width` by `height`, with a thin border.
    pub(super) fn frame(&mut self, width: f32, height: f32) {
        let rect = [0.0, 0.0, width, height];
        self.panel(rect, BACKGROUND);
        self.outline(rect, BORDER);
    }

    pub(super) fn panel(&mut self, rect: [f32; 4], color: UiColor) {
        self.place(
            sized_box(),
            rect,
            StylePatch {
                background: Some(color),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    }

    /// A thin border around `rect`.
    pub(super) fn outline(&mut self, rect: [f32; 4], color: UiColor) {
        self.thick_outline(rect, color, style::BORDER_WIDTH);
    }

    /// A border `width` wide around `rect`.
    fn thick_outline(&mut self, rect: [f32; 4], color: UiColor, width: f32) {
        let border = self.border(color, width);
        self.place(
            sized_box(),
            rect,
            StylePatch {
                border: Some(border),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    }

    fn border(&self, color: UiColor, width: f32) -> Border {
        Border::solid(color, width * self.scale)
    }

    /// Text at the left of `rect`, centred vertically.
    pub(super) fn text(&mut self, rect: [f32; 4], text: impl Into<String>, style: TextStyle) {
        self.aligned_text(rect, text, style, Align::Left);
    }

    /// How wide `text` is in `style`, in this screen's units. It is a pixel more than the
    /// text, so rounding never cuts a box of this width short.
    fn text_width(&self, text: &str, style: TextStyle) -> f32 {
        let size = style.size * self.scale;
        (self.ui.measure_text(style.font, size, text).width + 1.0) / self.scale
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
        let (line, size) = self.fitted(rect, &text.into(), style, align);
        self.place(
            line,
            rect,
            StylePatch {
                text_color: Some(style.color),
                font_size: Some(size),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    }

    /// An element with `text` in `style`, small enough for `rect`, and its font size in points.
    fn fitted(&self, rect: [f32; 4], text: &str, style: TextStyle, align: Align) -> (Element, f32) {
        let [_, _, width, height] = rect;
        let room = UiSize::new(width * self.scale, height * self.scale);
        let fitted = line::fit(self.ui, style.font, style.size * self.scale, text, room);
        let line = Element::new(Line {
            font: style.font,
            lines: fitted.lines,
            align,
        });
        (line, fitted.size)
    }

    /// The image `texture` stretched over `rect` in its own colors. It lets clicks
    /// through to whatever is under it.
    fn art(&mut self, rect: UiRect, texture: &str) {
        self.image(rect, texture, style::CARD_ART_TINT);
    }

    /// The image `texture` stretched over `rect` and tinted `tint`, which colors a white
    /// icon. It lets clicks through to whatever is under it.
    fn image(&mut self, rect: UiRect, texture: &str, tint: UiColor) {
        self.place(
            image(texture),
            corners(rect),
            StylePatch {
                text_color: Some(tint),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    }

    /// A square button over `rect` for an icon drawn on top of it. It takes clicks as
    /// `id`, or is drawn disabled without one, and is outlined in the accent color while
    /// `selected`.
    pub(super) fn tile(&mut self, rect: UiRect, id: Option<&str>, selected: bool) {
        let role = ButtonRole::Choice { chosen: selected };
        let look = ButtonLook::resting(role, id.is_some());
        let width = if selected {
            style::SELECTED_BORDER_WIDTH
        } else {
            style::BORDER_WIDTH
        };
        let hover = self.patch(&ButtonLook::hovered(role), style::BORDER_WIDTH);
        let look = self.patch(&look, width);
        self.clickable(sized_box(), corners(rect), id, look, hover);
    }

    /// A button with `label` in its middle, in the look of its `role`. It takes clicks as
    /// `id`, or is drawn disabled without one.
    pub(super) fn button(
        &mut self,
        rect: [f32; 4],
        label: &str,
        id: Option<&str>,
        role: ButtonRole,
    ) {
        let [left, top, width, height] = rect;
        let inner = [left, top, width - 2.0 * BUTTON_INSET, height];
        let (line, size) = self.fitted(inner, label, LABEL, Align::Centre);
        let look = ButtonLook::resting(role, id.is_some());
        let sized = |look: StylePatch| StylePatch {
            font_size: Some(size),
            ..look
        };
        let resting = sized(self.patch(&look, style::BORDER_WIDTH));
        let hover = sized(self.patch(&ButtonLook::hovered(role), style::BORDER_WIDTH));
        self.clickable(line, rect, id, resting, hover);
    }

    /// A single-line text field over `rect`, in the look of a button.
    pub(super) fn text_field(&mut self, rect: [f32; 4], field: TextField) {
        let look = ButtonLook::resting(ButtonRole::Choice { chosen: false }, true);
        let inset = EdgeInsets::symmetric(TEXT_FIELD_INSET * self.scale, 0.0);
        let patch = StylePatch {
            padding: Some(inset),
            radius: Some(CornerRadius::all(0.0)),
            ..self.patch(&look, style::BORDER_WIDTH)
        };
        self.place(field.font(NOTE.font).build(), rect, patch);
    }

    /// An area at `rect` over what `draw` draws, `height` high, in units from the area's top
    /// left corner. It scrolls where that is higher than the area.
    fn scroll_area(
        &mut self,
        rect: [f32; 4],
        area: ScrollArea,
        bar_width: f32,
        height: f32,
        draw: impl FnOnce(&mut Screen<'_>),
    ) {
        let size = UiSize::new(rect[2] * self.scale, height * self.scale);
        let whole = UiRect::from_min_size(UiPoint::ZERO, size);
        let mut content = Screen::new(self.ui, whole, (0.0, 0.0), self.scale);
        draw(&mut content);
        let area = area.bar_width(bar_width * self.scale).build();
        self.place(area.child(content.build()), rect, StylePatch::default());
    }

    /// The style of a button with `look` and a border `width` wide.
    fn patch(&self, look: &ButtonLook, width: f32) -> StylePatch {
        StylePatch {
            background: Some(look.background),
            text_color: Some(look.label),
            font_size: Some(LABEL.size * self.scale),
            border: Some(self.border(look.border, width)),
            ..Default::default()
        }
    }

    /// Places `element` drawn as `look`, taking clicks as `id` and drawn as `hover` under the
    /// pointer, or taking none without an `id`.
    fn clickable(
        &mut self,
        element: Element,
        rect: [f32; 4],
        id: Option<&str>,
        look: StylePatch,
        hover: StylePatch,
    ) {
        let (element, events) = match id {
            Some(id) => (element.id(id).hover_style(hover), PointerEvents::Auto),
            None => (element, PointerEvents::None),
        };
        let look = StylePatch {
            pointer_events: Some(events),
            ..look
        };
        self.place(element, rect, look);
    }
}

/// A rect in the `[x, y, width, height]` form [`Screen`] places elements with.
fn corners(rect: UiRect) -> [f32; 4] {
    [rect.min.x, rect.min.y, rect.width(), rect.height()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_paused_banner_is_clear_of_the_scoreboard() {
        let state = crate::board_view::test_games::after_setup(7);
        for size in [
            UiSize::new(1920.0, 1080.0),
            UiSize::new(1280.0, 720.0),
            UiSize::new(1024.0, 576.0),
        ] {
            let viewport = UiRect::from_min_size(UiPoint::ZERO, size);
            let banner = banner_rect(viewport);
            assert!(
                banner.min.x >= scoreboard_rect(viewport, &state).max.x,
                "{size:?}"
            );
            assert!(banner.max.x <= size.width, "{size:?}");
        }
    }

    #[test]
    fn the_win_screen_reveals_the_winners_victory_point_cards() {
        let mut state = crate::board_view::test_games::after_setup(7);
        let winner = PlayerId(0);
        assert_eq!(
            victory_point_cards_note(&state, winner),
            "No victory point cards"
        );
        state.deal_development_card(winner, DevelopmentCard::VictoryPoint, 0);
        state.deal_development_card(
            winner,
            DevelopmentCard::Knight(crate::rules::Knight::Officer),
            0,
        );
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
}
