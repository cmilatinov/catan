//! Start, score, turn and win screens for the hot-seat game.

use std::time::{SystemTime, UNIX_EPOCH};

use calyx_engine::input::Input;
use calyx_engine::ui::{
    Border, CornerRadius, EdgeInsets, PointerEvents, StylePatch, UiArena, UiColor, UiLength,
    UiNodeHandle, UiPoint, UiRect,
};

use crate::rules::{DevelopmentCard, GameState, Phase, PlayerColour, PlayerId, Seed};

use super::bank_trade::BankDialog;
use super::development::DevelopmentDialog;
use super::pieces::Placement;
use super::player_trade::TradeDialog;
use super::robber::RobberDialog;

mod turn;
pub(super) use turn::{resource_name, TurnCommand};

/// The dialogs that can cover the turn panel during play.
#[derive(Clone, Copy)]
pub(super) struct Dialogs<'a> {
    pub(super) development: &'a DevelopmentDialog,
    pub(super) trade: &'a TradeDialog,
    pub(super) bank: &'a BankDialog,
    pub(super) robber: &'a RobberDialog,
}

pub(super) const NEW_GAME: &str = "catan-new-game";
const THREE_PLAYERS: &str = "catan-three-players";
const FOUR_PLAYERS: &str = "catan-four-players";
const SEED_CLEAR: &str = "catan-seed-clear";
const SEED_BACKSPACE: &str = "catan-seed-backspace";
const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

pub(super) const INK: UiColor = UiColor::rgba(246, 239, 219, 255);
pub(super) const MUTED: UiColor = UiColor::rgba(191, 187, 167, 255);
pub(super) const PANEL: UiColor = UiColor::rgba(37, 38, 29, 248);
const CONTROL: UiColor = UiColor::rgba(67, 66, 49, 255);
pub(super) const GOLD: UiColor = UiColor::rgba(246, 199, 101, 255);
const DARK: UiColor = UiColor::rgba(41, 32, 18, 255);

#[derive(Clone, Copy)]
pub(super) struct Lobby {
    seats: usize,
    colours: [PlayerColour; 4],
    seed: Option<u64>,
    pub(super) start_failed: bool,
}

impl Default for Lobby {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Lobby {
    pub(super) fn new(seed: Option<u64>) -> Self {
        Self {
            seats: 3,
            colours: [
                PlayerColour::Red,
                PlayerColour::Blue,
                PlayerColour::Green,
                PlayerColour::Orange,
            ],
            seed,
            start_failed: false,
        }
    }

    pub(super) fn colours(&self) -> &[PlayerColour] {
        &self.colours[..self.seats]
    }

    pub(super) fn game_seed(self) -> Seed {
        Seed(self.seed.unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64
        }))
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

    fn append_digit(&mut self, digit: u64) {
        if let Some(value) = self
            .seed
            .unwrap_or(0)
            .checked_mul(10)
            .and_then(|n| n.checked_add(digit))
        {
            self.seed = Some(value);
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
        if input.hud_clicked(SEED_CLEAR) {
            self.seed = None;
        } else if input.hud_clicked(SEED_BACKSPACE) {
            self.seed = self.seed.filter(|&n| n >= 10).map(|n| n / 10);
        } else if let Some(digit) = DIGITS
            .iter()
            .position(|label| input.hud_clicked(&digit_id(label)))
        {
            self.append_digit(digit as u64);
        }
    }
}

pub(super) fn start(ui: &mut UiArena, viewport: UiRect, lobby: &Lobby) -> UiNodeHandle {
    let seed_y = 124.0 + 44.0 * lobby.seats as f32;
    let height = seed_y + 153.0;
    let mut screen = Screen::centered(ui, viewport, 550.0, height);
    screen.panel([0.0, 0.0, 550.0, height], PANEL, 18.0);
    screen.text([25.0, 23.0, 280.0, 38.0], "Players", 26.0, INK);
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
    screen.text([25.0, 76.0, 480.0, 28.0], "Player colours", 17.0, MUTED);
    for (seat, &selected) in lobby.colours().iter().enumerate() {
        let y = 107.0 + 44.0 * seat as f32;
        screen.text(
            [25.0, y + 6.0, 105.0, 24.0],
            format!("Player {}", seat + 1),
            17.0,
            INK,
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
            screen.panel([rect[0] + 7.0, rect[1] + 29.0, 57.0, 2.0], cue, 1.0);
        }
    }
    screen.text([25.0, seed_y + 6.0, 75.0, 28.0], "Seed", 17.0, INK);
    screen.panel([119.0, seed_y, 311.0, 34.0], CONTROL, 6.0);
    screen.text(
        [130.0, seed_y + 6.0, 290.0, 25.0],
        lobby
            .seed
            .map_or_else(|| "Random".to_owned(), |seed| seed.to_string()),
        17.0,
        INK,
    );
    screen.button(
        [445.0, seed_y, 75.0, 34.0],
        "Clear",
        Some(SEED_CLEAR),
        false,
    );
    for (index, label) in DIGITS.into_iter().enumerate() {
        screen.button(
            [25.0 + 45.0 * index as f32, seed_y + 43.0, 39.0, 33.0],
            label,
            Some(&digit_id(label)),
            false,
        );
    }
    screen.button(
        [475.0, seed_y + 43.0, 45.0, 33.0],
        "Del",
        Some(SEED_BACKSPACE),
        false,
    );
    screen.button(
        [25.0, seed_y + 92.0, 495.0, 42.0],
        "New game",
        Some(NEW_GAME),
        true,
    );
    if lobby.start_failed {
        screen.text(
            [25.0, seed_y + 135.0, 495.0, 18.0],
            "Could not start the game.",
            13.0,
            INK,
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
    build: Option<Placement>,
    dialogs: Dialogs<'_>,
) -> UiNodeHandle {
    let scores = scoreboard(ui, viewport, state);
    let dialog = dialogs
        .development
        .hud(ui, viewport, state)
        .or_else(|| dialogs.robber.hud(ui, viewport, state))
        .or_else(|| dialogs.trade.hud(ui, viewport, state))
        .or_else(|| dialogs.bank.hud(ui, viewport, state));
    let front = match dialog {
        Some(dialog) => Some(dialog),
        None if matches!(state.phase(), Phase::TradeResponse { .. }) => None,
        None => Some(turn::panel(ui, viewport, state, build)),
    };
    let screen = ui
        .stack()
        .width(ui, UiLength::Px(viewport.width()))
        .height(ui, UiLength::Px(viewport.height()))
        .pointer_events(ui, PointerEvents::None)
        .child(ui, scores);
    match front {
        Some(front) => screen.child(ui, front),
        None => screen,
    }
}

/// Whether the pointer is over a play-screen panel that takes clicks.
pub(super) fn pointer_on_hud(input: &Input) -> bool {
    turn::pointer_on_panel(input)
}

fn scoreboard(ui: &mut UiArena, viewport: UiRect, state: &GameState) -> UiNodeHandle {
    let height = 49.0 + 37.0 * state.players().len() as f32;
    let scale = 1.0_f32
        .min(viewport.width() / SCOREBOARD_FIT_WIDTH)
        .min(viewport.height() / 340.0);
    let mut screen = Screen::new(ui, viewport, (14.0 * scale, 14.0 * scale), scale);
    let width = 326.0 + DEVELOPMENT_COLUMN_WIDTH + awards::COLUMNS_WIDTH;
    screen.panel(
        [0.0, 0.0, width, height + awards::FOOTER_HEIGHT],
        PANEL,
        12.0,
    );
    screen.text([14.0, 11.0, 280.0, 26.0], "Scoreboard", 19.0, INK);
    for (seat, player) in state.players().iter().enumerate() {
        let player_id = PlayerId::from_index(seat);
        let y = 42.0 + 37.0 * seat as f32;
        if player_id == state.active_player() {
            screen.panel([9.0, y, width - 19.0, 32.0], CONTROL, 6.0);
            screen.panel([9.0, y + 3.0, 3.0, 26.0], GOLD, 2.0);
        }
        screen.panel(
            [17.0, y + 10.0, 12.0, 12.0],
            colour_swatch(player.colour),
            3.0,
        );
        screen.text(
            [37.0, y + 6.0, 146.0, 24.0],
            format!("Player {} · {}", seat + 1, colour_name(player.colour)),
            14.0,
            INK,
        );
        screen.text(
            [192.0, y + 6.0, 55.0, 24.0],
            format!("{} pts", state.victory_points(player_id)),
            14.0,
            INK,
        );
        screen.text(
            [249.0, y + 6.0, 65.0, 24.0],
            format!("{} cards", player.hand.total()),
            14.0,
            MUTED,
        );
        // Only the count: the cards themselves stay hidden from the other players.
        screen.text(
            [319.0, y + 6.0, DEVELOPMENT_COLUMN_WIDTH - 5.0, 24.0],
            format!("{} dev", state.development_cards(player_id).len()),
            14.0,
            MUTED,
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
        width - 34.0,
    );
    screen.root
}

mod awards;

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
    screen.panel([0.0, 0.0, 450.0, 223.0], PANEL, 18.0);
    screen.panel([25.0, 34.0, 20.0, 20.0], colour_swatch(colour), 4.0);
    screen.text(
        [57.0, 23.0, 370.0, 42.0],
        format!("Player {} wins", winner.index() + 1),
        28.0,
        INK,
    );
    screen.text(
        [26.0, 75.0, 380.0, 28.0],
        format!(
            "{} · {} victory points",
            colour_name(colour),
            state.total_victory_points(winner)
        ),
        18.0,
        MUTED,
    );
    screen.text(
        [26.0, 105.0, 400.0, 26.0],
        victory_point_cards_note(state, winner),
        16.0,
        GOLD,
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
    screen.panel([0.0, 0.0, 460.0, 196.0], PANEL, 18.0);
    dialog_title(
        &mut screen,
        state,
        player,
        &format!("Pass the screen to {}", player_label(player)),
    );
    screen.text([25.0, 76.0, 410.0, 26.0], note, 16.0, MUTED);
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
    screen.panel([25.0, 32.0, 18.0, 18.0], colour_swatch(colour), 4.0);
    screen.text([55.0, 22.0, 520.0, 38.0], text, 24.0, INK);
}

pub(super) fn player_label(player: PlayerId) -> String {
    format!("Player {}", player.index() + 1)
}

fn colour_id(seat: usize, colour: PlayerColour) -> String {
    format!("catan-seat-{seat}-{}", colour_name(colour))
}

fn digit_id(label: &str) -> String {
    format!("catan-seed-{label}")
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

pub(super) fn colour_swatch(colour: PlayerColour) -> UiColor {
    match colour {
        PlayerColour::Red => UiColor::rgba(241, 95, 86, 255),
        PlayerColour::Blue => UiColor::rgba(99, 162, 249, 255),
        PlayerColour::Green => UiColor::rgba(140, 211, 111, 255),
        PlayerColour::Orange => UiColor::rgba(247, 154, 69, 255),
        PlayerColour::Purple => UiColor::rgba(192, 137, 245, 255),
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
        let scale = (viewport.width() / (width + 28.0))
            .min(viewport.height() / (height + 28.0))
            .min(1.20);
        let origin = (
            (viewport.width() - width * scale) * 0.5,
            (viewport.height() - height * scale) * 0.5,
        );
        Self::new(ui, viewport, origin, scale)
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

    pub(super) fn text(
        &mut self,
        rect: [f32; 4],
        text: impl Into<String>,
        size: f32,
        colour: UiColor,
    ) {
        let node = self.ui.text(text);
        self.place(
            node,
            rect,
            StylePatch {
                text_color: Some(colour),
                font_size: Some(size * self.scale),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    }

    /// A card count in a dialog row whose top left is `at`.
    pub(super) fn count(&mut self, at: UiPoint, value: u32) {
        self.text([at.x, at.y + 7.0, 40.0, 24.0], value.to_string(), 17.0, INK);
    }

    pub(super) fn button(&mut self, rect: [f32; 4], label: &str, id: Option<&str>, selected: bool) {
        let mut node = self.ui.button(label);
        if let Some(id) = id {
            node = node.id(self.ui, id).hover_style(
                self.ui,
                StylePatch {
                    border: Some(Border::solid(INK, self.scale)),
                    ..Default::default()
                },
            );
        }
        let (background, foreground) = match (selected, id.is_some()) {
            (true, _) => (GOLD, DARK),
            (false, true) => (CONTROL, INK),
            (false, false) => (CONTROL.with_alpha(0.5), MUTED.with_alpha(0.55)),
        };
        self.place(
            node,
            rect,
            StylePatch {
                background: Some(background),
                text_color: Some(foreground),
                font_size: Some(15.0 * self.scale),
                radius: Some(CornerRadius::all(7.0 * self.scale)),
                padding: Some(EdgeInsets::all(8.0 * self.scale)),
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

    #[test]
    fn seed_input_preserves_zero_and_rejects_overflow() {
        let mut lobby = Lobby::default();
        assert_eq!(lobby.seed, None);
        lobby.append_digit(0);
        assert_eq!(lobby.game_seed(), Seed(0));
        lobby.append_digit(9);
        lobby.append_digit(2);
        assert_eq!(lobby.game_seed(), Seed(92));
        let mut full = Lobby::new(Some(u64::MAX));
        full.append_digit(9);
        assert_eq!(full.game_seed(), Seed(u64::MAX));
    }
}
