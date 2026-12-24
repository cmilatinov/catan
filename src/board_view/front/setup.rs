//! The local game's setup: 2 to 4 players, each with a typed name and a color.

use calyx_engine::ui::{Element, TextField, UiContext, UiPoint, UiRect};

use crate::online::NAME_MAX_CHARS;
use crate::rules::game::{MAX_PLAYERS, MIN_PLAYERS};
use crate::rules::{MapStyle, PlayerColor, PlayerId, Seat};

use super::super::gamepad::MenuInput;
use super::super::screens::{
    color_name, ButtonRole, FooterAction, Screen, BUTTON_HEIGHT, DIALOG_PADDING,
};
use super::super::style::{CAPTION, FOREGROUND, NOTE, TITLE};
use super::colors::{ColorRow, COLOR_SIDE};
use super::map_row::{map_row, MAP_ROW_HEIGHT};

pub(in super::super) const START: &str = "setup-start";
pub(in super::super) const BACK: &str = "setup-back";

/// How many play until the player picks another number.
const USUAL_PLAYERS: usize = 3;

const WIDTH: f32 = 420.0;
const ROWS_TOP: f32 = 68.0;
const ROW_STEP: f32 = 42.0;
const ROW_HEIGHT: f32 = COLOR_SIDE;
const NAME_WIDTH: f32 = 180.0;
const COLORS_LEFT: f32 = 214.0;
/// The left edge of the first player count button, which ends the row level with the
/// colors below.
const COUNTS_LEFT: f32 = 290.0;
const COUNT_STEP: f32 = 38.0;

/// The players of the next local game. All four seats keep their name and color while
/// fewer play.
pub(in super::super) struct Setup {
    seats: Vec<Seat>,
    playing: usize,
    pub(super) start_failed: bool,
}

impl Default for Setup {
    fn default() -> Self {
        let seats = PlayerColor::ALL
            .into_iter()
            .take(MAX_PLAYERS)
            .map(|color| Seat {
                color,
                name: String::new(),
            })
            .collect();
        Self {
            seats,
            playing: USUAL_PLAYERS,
            start_failed: false,
        }
    }
}

impl Setup {
    /// Who plays, in turn order. A seat without a name takes its number.
    pub(in super::super) fn players(&self) -> Vec<Seat> {
        self.playing_seats()
            .map(|(player, seat)| match seat.name.trim() {
                "" => Seat::numbered(player, seat.color),
                name => Seat {
                    color: seat.color,
                    name: name.to_owned(),
                },
            })
            .collect()
    }

    fn playing_seats(&self) -> impl Iterator<Item = (PlayerId, &Seat)> {
        self.seats
            .iter()
            .take(self.playing)
            .enumerate()
            .map(|(index, seat)| (PlayerId::from_index(index), seat))
    }

    /// Whether no other playing seat has `color`.
    fn color_available(&self, player: PlayerId, color: PlayerColor) -> bool {
        self.playing_seats()
            .all(|(other, seat)| other == player || seat.color != color)
    }

    /// Lets `playing` seats play. A seat that joins gives up a color taken meanwhile.
    fn set_playing(&mut self, playing: usize) {
        self.playing = playing;
        let players: Vec<PlayerId> = self.playing_seats().map(|(player, _)| player).collect();
        for player in players {
            if self.color_available(player, self.seats[player.index()].color) {
                continue;
            }
            let free = PlayerColor::ALL
                .into_iter()
                .find(|&color| self.color_available(player, color));
            self.seats[player.index()].color = free.expect("more colors than seats");
        }
    }

    fn choose_color(&mut self, player: PlayerId, color: PlayerColor) {
        if self.color_available(player, color) {
            self.seats[player.index()].color = color;
        }
    }

    fn type_name(&mut self, player: PlayerId, name: &str) {
        name.clone_into(&mut self.seats[player.index()].name);
    }

    pub(super) fn update(&mut self, input: &MenuInput<'_>) {
        for count in MIN_PLAYERS..=MAX_PLAYERS {
            if input.clicked(&count_id(count)) {
                self.set_playing(count);
            }
        }
        for player in (0..self.playing).map(PlayerId::from_index) {
            if let Some(name) = input.input.hud_text(&name_id(player)) {
                self.type_name(player, name);
            }
            for color in PlayerColor::ALL {
                if input.clicked(&color_id(player, color)) {
                    self.choose_color(player, color);
                }
            }
        }
    }

    /// Whether the player asks for the game to start, with the button or with Enter in a name.
    pub(super) fn starts(&self, input: &MenuInput<'_>) -> bool {
        let mut players = (0..self.playing).map(PlayerId::from_index);
        let entered = players.any(|player| input.input.hud_submitted(&name_id(player)).is_some());
        entered || input.clicked(START)
    }

    /// The setup of a game on a map in `style`, which lies on the table.
    pub(super) fn hud(&self, ui: &UiContext, viewport: UiRect, style: MapStyle) -> Element {
        let map = ROWS_TOP + ROW_STEP * self.playing as f32 + 6.0;
        let footer = map + MAP_ROW_HEIGHT + 18.0;
        let height = footer + BUTTON_HEIGHT + DIALOG_PADDING;
        let mut screen = Screen::beside_board(ui, viewport, WIDTH, height);
        screen.frame(WIDTH, height);
        screen.text([DIALOG_PADDING, 16.0, 180.0, 34.0], "Local game", TITLE);
        let players = [COLORS_LEFT, 16.0, COUNTS_LEFT - COLORS_LEFT, ROW_HEIGHT];
        screen.text(players, "Players", NOTE);
        for (index, count) in (MIN_PLAYERS..=MAX_PLAYERS).enumerate() {
            let left = COUNTS_LEFT + COUNT_STEP * index as f32;
            let rect = [left, 16.0, COLOR_SIDE, ROW_HEIGHT];
            let label = count.to_string();
            let selected = count == self.playing;
            let role = ButtonRole::Choice { chosen: selected };
            screen.button(rect, &label, Some(&count_id(count)), role);
        }
        for (row, (player, seat)) in self.playing_seats().enumerate() {
            let top = ROWS_TOP + ROW_STEP * row as f32;
            self.player_row(&mut screen, player, seat, top);
        }
        map_row(&mut screen, map, WIDTH, style);
        self.footer(&mut screen, footer);
        screen.build()
    }

    /// One player's line from `top`: the name field and a swatch per color, dimmed where
    /// another player has it.
    fn player_row(&self, screen: &mut Screen<'_>, player: PlayerId, seat: &Seat, top: f32) {
        let numbered = Seat::numbered(player, seat.color).name;
        let field = TextField::new(name_id(player), seat.name.as_str())
            .placeholder(numbered)
            .max_chars(NAME_MAX_CHARS);
        screen.text_field([DIALOG_PADDING, top, NAME_WIDTH, ROW_HEIGHT], field);
        let colors = ColorRow {
            chosen: seat.color,
            available: &|color| self.color_available(player, color),
            id: &|color| color_id(player, color),
        };
        colors.draw(screen, UiPoint::new(COLORS_LEFT, top));
    }

    fn footer(&self, screen: &mut Screen<'_>, top: f32) {
        let actions = [
            FooterAction::secondary("Back", Some(BACK)),
            FooterAction::primary("Start game", Some(START)),
        ];
        screen.footer(WIDTH, top, &[], &actions);
        if self.start_failed {
            screen.text(
                [
                    DIALOG_PADDING,
                    top + BUTTON_HEIGHT,
                    WIDTH - 2.0 * DIALOG_PADDING,
                    18.0,
                ],
                "Could not start the game.",
                CAPTION.colored(FOREGROUND),
            );
        }
    }
}

fn count_id(count: usize) -> String {
    format!("setup-{count}-players")
}

fn name_id(player: PlayerId) -> String {
    format!("setup-name-{}", player.index())
}

fn color_id(player: PlayerId, color: PlayerColor) -> String {
    format!("setup-color-{}-{}", player.index(), color_name(color))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{GameState, Seed};

    const FIRST: PlayerId = PlayerId(0);
    const SECOND: PlayerId = PlayerId(1);

    fn colors(setup: &Setup) -> Vec<PlayerColor> {
        setup.players().iter().map(|seat| seat.color).collect()
    }

    fn names(setup: &Setup) -> Vec<String> {
        setup.players().into_iter().map(|seat| seat.name).collect()
    }

    #[test]
    fn a_taken_color_stays_with_its_player() {
        let mut setup = Setup::default();
        setup.choose_color(FIRST, PlayerColor::Blue);
        assert_eq!(setup.players()[0].color, PlayerColor::Red);
        setup.choose_color(FIRST, PlayerColor::Purple);
        assert_eq!(setup.players()[0].color, PlayerColor::Purple);
    }

    #[test]
    fn a_fourth_player_takes_an_unused_color() {
        let mut setup = Setup::default();
        setup.choose_color(SECOND, PlayerColor::Orange);
        setup.set_playing(4);
        let four = colors(&setup);
        assert_eq!(four.len(), 4);
        assert!(PlayerColor::ALL.into_iter().all(|color| four
            .iter()
            .filter(|&&taken| taken == color)
            .count()
            <= 1));
        setup.set_playing(3);
        assert_eq!(setup.players().len(), 3);
    }

    #[test]
    fn two_players_can_start_a_game() {
        let mut setup = Setup::default();
        setup.set_playing(2);
        assert_eq!(names(&setup), ["Player 1", "Player 2"]);
        let game = GameState::with_seats(&setup.players(), Seed(7));
        assert_eq!(game.map(|game| game.players().len()), Ok(2));
    }

    #[test]
    fn typed_names_reach_the_players() {
        let mut setup = Setup::default();
        setup.type_name(FIRST, " Alice ");
        setup.type_name(SECOND, "   ");
        assert_eq!(names(&setup), ["Alice", "Player 2", "Player 3"]);
    }

    #[test]
    fn a_fourth_players_name_survives_a_switch_to_three() {
        let mut setup = Setup::default();
        setup.set_playing(4);
        setup.type_name(PlayerId(3), "Dan");
        setup.set_playing(3);
        assert_eq!(names(&setup).len(), 3);
        setup.set_playing(4);
        assert_eq!(names(&setup)[3], "Dan");
    }
}
