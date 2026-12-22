//! The local game's setup: 2 to 4 players, each with a typed name and a colour.

use calyx_engine::input::Input;
use calyx_engine::ui::{TextField, UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::game::{MAX_PLAYERS, MIN_PLAYERS};
use crate::rules::{PlayerColour, PlayerId, Seat};

use super::super::screens::{colour_name, Screen, BUTTON_HEIGHT, DIALOG_PADDING};
use super::super::style::{CAPTION, INK, NOTE, TITLE};
use super::colours::{ColourRow, COLOUR_SIDE};
use super::NAME_MAX_CHARS;

pub(super) const START: &str = "setup-start";
pub(super) const BACK: &str = "setup-back";

/// How many play until the player picks another number.
const USUAL_PLAYERS: usize = 3;

const WIDTH: f32 = 420.0;
const ROWS_TOP: f32 = 68.0;
const ROW_STEP: f32 = 42.0;
const ROW_HEIGHT: f32 = COLOUR_SIDE;
const NAME_WIDTH: f32 = 180.0;
const COLOURS_LEFT: f32 = 214.0;
/// The left edge of the first player count button, which ends the row level with the
/// colours below.
const COUNTS_LEFT: f32 = 290.0;
const COUNT_STEP: f32 = 38.0;

/// The players of the next local game. All four seats keep their name and colour while
/// fewer play.
pub(in super::super) struct Setup {
    seats: Vec<Seat>,
    playing: usize,
    pub(super) start_failed: bool,
}

impl Default for Setup {
    fn default() -> Self {
        let seats = PlayerColour::ALL
            .into_iter()
            .take(MAX_PLAYERS)
            .map(|colour| Seat {
                colour,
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
                "" => Seat::numbered(player, seat.colour),
                name => Seat {
                    colour: seat.colour,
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

    /// Whether no other playing seat has `colour`.
    fn colour_available(&self, player: PlayerId, colour: PlayerColour) -> bool {
        self.playing_seats()
            .all(|(other, seat)| other == player || seat.colour != colour)
    }

    /// Lets `playing` seats play. A seat that joins gives up a colour taken meanwhile.
    fn set_playing(&mut self, playing: usize) {
        self.playing = playing;
        let players: Vec<PlayerId> = self.playing_seats().map(|(player, _)| player).collect();
        for player in players {
            if self.colour_available(player, self.seats[player.index()].colour) {
                continue;
            }
            let free = PlayerColour::ALL
                .into_iter()
                .find(|&colour| self.colour_available(player, colour));
            self.seats[player.index()].colour = free.expect("more colours than seats");
        }
    }

    fn choose_colour(&mut self, player: PlayerId, colour: PlayerColour) {
        if self.colour_available(player, colour) {
            self.seats[player.index()].colour = colour;
        }
    }

    fn type_name(&mut self, player: PlayerId, name: &str) {
        name.clone_into(&mut self.seats[player.index()].name);
    }

    pub(super) fn update(&mut self, input: &Input) {
        for count in MIN_PLAYERS..=MAX_PLAYERS {
            if input.hud_clicked(&count_id(count)) {
                self.set_playing(count);
            }
        }
        for player in (0..self.playing).map(PlayerId::from_index) {
            if let Some(name) = input.hud_text(&name_id(player)) {
                self.type_name(player, name);
            }
            for colour in PlayerColour::ALL {
                if input.hud_clicked(&colour_id(player, colour)) {
                    self.choose_colour(player, colour);
                }
            }
        }
    }

    pub(super) fn hud(&self, ui: &mut UiArena, viewport: UiRect) -> UiNodeHandle {
        let footer = ROWS_TOP + ROW_STEP * self.playing as f32 + 10.0;
        let height = footer + BUTTON_HEIGHT + DIALOG_PADDING;
        let mut screen = Screen::beside_board(ui, viewport, WIDTH, height);
        screen.frame(WIDTH, height);
        screen.text([DIALOG_PADDING, 16.0, 180.0, 34.0], "Local game", TITLE);
        let players = [COLOURS_LEFT, 16.0, COUNTS_LEFT - COLOURS_LEFT, ROW_HEIGHT];
        screen.text(players, "Players", NOTE);
        for (index, count) in (MIN_PLAYERS..=MAX_PLAYERS).enumerate() {
            let left = COUNTS_LEFT + COUNT_STEP * index as f32;
            let rect = [left, 16.0, COLOUR_SIDE, ROW_HEIGHT];
            let label = count.to_string();
            let selected = count == self.playing;
            screen.button(rect, &label, Some(&count_id(count)), selected);
        }
        for (row, (player, seat)) in self.playing_seats().enumerate() {
            let top = ROWS_TOP + ROW_STEP * row as f32;
            self.player_row(&mut screen, player, seat, top);
        }
        self.footer(&mut screen, footer);
        screen.root
    }

    /// One player's line from `top`: the name field and a swatch per colour, dimmed where
    /// another player has it.
    fn player_row(&self, screen: &mut Screen<'_>, player: PlayerId, seat: &Seat, top: f32) {
        let numbered = Seat::numbered(player, seat.colour).name;
        let field = TextField::new(name_id(player), seat.name.as_str())
            .placeholder(numbered)
            .max_chars(NAME_MAX_CHARS);
        screen.text_field([DIALOG_PADDING, top, NAME_WIDTH, ROW_HEIGHT], field);
        let colours = ColourRow {
            chosen: seat.colour,
            available: &|colour| self.colour_available(player, colour),
            id: &|colour| colour_id(player, colour),
        };
        colours.draw(screen, UiPoint::new(COLOURS_LEFT, top));
    }

    fn footer(&self, screen: &mut Screen<'_>, top: f32) {
        let start_left = 114.0;
        screen.button(
            [DIALOG_PADDING, top, 86.0, BUTTON_HEIGHT],
            "Back",
            Some(BACK),
            false,
        );
        let rect = [
            start_left,
            top,
            WIDTH - DIALOG_PADDING - start_left,
            BUTTON_HEIGHT,
        ];
        screen.button(rect, "Start game", Some(START), true);
        if self.start_failed {
            screen.text(
                [
                    DIALOG_PADDING,
                    top + BUTTON_HEIGHT,
                    WIDTH - 2.0 * DIALOG_PADDING,
                    18.0,
                ],
                "Could not start the game.",
                CAPTION.coloured(INK),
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

fn colour_id(player: PlayerId, colour: PlayerColour) -> String {
    format!("setup-colour-{}-{}", player.index(), colour_name(colour))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{GameState, Seed};

    const FIRST: PlayerId = PlayerId(0);
    const SECOND: PlayerId = PlayerId(1);

    fn colours(setup: &Setup) -> Vec<PlayerColour> {
        setup.players().iter().map(|seat| seat.colour).collect()
    }

    fn names(setup: &Setup) -> Vec<String> {
        setup.players().into_iter().map(|seat| seat.name).collect()
    }

    #[test]
    fn a_taken_colour_stays_with_its_player() {
        let mut setup = Setup::default();
        setup.choose_colour(FIRST, PlayerColour::Blue);
        assert_eq!(setup.players()[0].colour, PlayerColour::Red);
        setup.choose_colour(FIRST, PlayerColour::Purple);
        assert_eq!(setup.players()[0].colour, PlayerColour::Purple);
    }

    #[test]
    fn a_fourth_player_takes_an_unused_colour() {
        let mut setup = Setup::default();
        setup.choose_colour(SECOND, PlayerColour::Orange);
        setup.set_playing(4);
        let four = colours(&setup);
        assert_eq!(four.len(), 4);
        assert!(PlayerColour::ALL.into_iter().all(|colour| four
            .iter()
            .filter(|&&taken| taken == colour)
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
