//! The online lobby: who is in and with which colour, until the host starts or this
//! machine leaves. While a join is on its way it shows only that.

use std::net::SocketAddr;

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::online::{LobbyPlayer, MAX_LOBBY_PLAYERS};
use crate::rules::game::MIN_PLAYERS;
use crate::rules::PlayerColour;

use super::super::screens::{colour_name, Screen, BUTTON_HEIGHT, DIALOG_PADDING};
use super::super::style::{colour_swatch, INK, LABEL, NOTE, TITLE};
use super::colours::{ColourRow, COLOUR_SIDE};

const START: &str = "lobby-start";
const LEAVE: &str = "lobby-leave";

const WIDTH: f32 = 420.0;
const INNER: f32 = WIDTH - 2.0 * DIALOG_PADDING;
const LINE_HEIGHT: f32 = 24.0;
const PLAYERS_TOP: f32 = 84.0;
const PLAYER_STEP: f32 = 28.0;
const COLOURS_LEFT: f32 = 214.0;

/// What the lobby screen shows of an online game that has not started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in super::super) enum LobbyView {
    /// Waiting for the host at `address` to answer.
    Joining { address: SocketAddr },
    Open {
        /// Everyone in the lobby in join order, the host first.
        players: Vec<LobbyPlayer>,
        /// The player at this machine.
        own: LobbyPlayer,
        /// The address friends join at, on the host's machine.
        shared: Option<SocketAddr>,
    },
}

/// A click in the lobby.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum LobbyCommand {
    ChooseColour { colour: PlayerColour },
    Start,
    Leave,
}

impl LobbyView {
    /// What was clicked, if anything.
    pub(in super::super) fn update(&self, input: &Input) -> Option<LobbyCommand> {
        if input.hud_clicked(LEAVE) {
            return Some(LobbyCommand::Leave);
        }
        if input.hud_clicked(START) {
            return Some(LobbyCommand::Start);
        }
        PlayerColour::ALL
            .into_iter()
            .find(|&colour| input.hud_clicked(&colour_id(colour)))
            .map(|colour| LobbyCommand::ChooseColour { colour })
    }

    pub(in super::super) fn hud(&self, ui: &mut UiArena, viewport: UiRect) -> UiNodeHandle {
        match self {
            Self::Joining { address } => joining(ui, viewport, *address),
            Self::Open {
                players,
                own,
                shared,
            } => open(ui, viewport, players, own, *shared),
        }
    }
}

fn joining(ui: &mut UiArena, viewport: UiRect, address: SocketAddr) -> UiNodeHandle {
    let buttons = 84.0;
    let height = buttons + BUTTON_HEIGHT + DIALOG_PADDING;
    let mut screen = Screen::beside_board(ui, viewport, WIDTH, height);
    screen.frame(WIDTH, height);
    screen.text([DIALOG_PADDING, 16.0, INNER, LINE_HEIGHT], "Joining", TITLE);
    let line = format!("Waiting for {address} to answer.");
    screen.text([DIALOG_PADDING, 48.0, INNER, LINE_HEIGHT], line, NOTE);
    let cancel = [DIALOG_PADDING, buttons, INNER, BUTTON_HEIGHT];
    screen.button(cancel, "Cancel", Some(LEAVE), false);
    screen.root
}

fn open(
    ui: &mut UiArena,
    viewport: UiRect,
    players: &[LobbyPlayer],
    own: &LobbyPlayer,
    shared: Option<SocketAddr>,
) -> UiNodeHandle {
    // Every seat keeps its line, so the panel does not move as players come and go.
    let colours = PLAYERS_TOP + PLAYER_STEP * MAX_LOBBY_PLAYERS as f32 + 8.0;
    let status = colours + COLOUR_SIDE + 8.0;
    let buttons = status + LINE_HEIGHT + 8.0;
    let height = buttons + BUTTON_HEIGHT + DIALOG_PADDING;
    let mut screen = Screen::beside_board(ui, viewport, WIDTH, height);
    screen.frame(WIDTH, height);
    screen.text([DIALOG_PADDING, 16.0, INNER, LINE_HEIGHT], "Lobby", TITLE);
    let line = match shared {
        Some(address) => format!("Friends join at {address}"),
        None => format!("Hosted by {}", host_name(players)),
    };
    screen.text([DIALOG_PADDING, 48.0, INNER, LINE_HEIGHT], line, NOTE);
    for seat in 0..MAX_LOBBY_PLAYERS {
        let top = PLAYERS_TOP + PLAYER_STEP * seat as f32;
        player_line(&mut screen, top, players.get(seat), own);
    }
    screen.text(
        [DIALOG_PADDING, colours, 180.0, COLOUR_SIDE],
        "Your colour",
        LABEL,
    );
    let row = ColourRow {
        chosen: own.colour,
        available: &|colour| {
            own.colour == colour || players.iter().all(|player| player.colour != colour)
        },
        id: &colour_id,
    };
    row.draw(&mut screen, UiPoint::new(COLOURS_LEFT, colours));
    let hosting = shared.is_some();
    screen.text(
        [DIALOG_PADDING, status, INNER, LINE_HEIGHT],
        status_line(players, hosting),
        NOTE,
    );
    footer(&mut screen, buttons, hosting.then(|| can_start(players)));
    screen.root
}

/// One seat's line: its player, or that it is still open.
fn player_line(screen: &mut Screen<'_>, top: f32, player: Option<&LobbyPlayer>, own: &LobbyPlayer) {
    let name = [DIALOG_PADDING + 22.0, top, INNER - 22.0, LINE_HEIGHT];
    let Some(player) = player else {
        screen.text(name, "Open seat", NOTE);
        return;
    };
    let swatch = [DIALOG_PADDING, top + 6.0, 12.0, 12.0];
    screen.panel(swatch, colour_swatch(player.colour));
    if player.name == own.name {
        screen.text(name, format!("{} (you)", player.name), LABEL.coloured(INK));
    } else {
        screen.text(name, player.name.as_str(), LABEL);
    }
}

/// The buttons from `top`: Leave, and on the host Start, which takes clicks while
/// `can_start` holds.
fn footer(screen: &mut Screen<'_>, top: f32, can_start: Option<bool>) {
    let Some(can_start) = can_start else {
        let leave = [DIALOG_PADDING, top, INNER, BUTTON_HEIGHT];
        screen.button(leave, "Leave", Some(LEAVE), false);
        return;
    };
    let leave = [DIALOG_PADDING, top, 86.0, BUTTON_HEIGHT];
    screen.button(leave, "Leave", Some(LEAVE), false);
    let left = 114.0;
    let start = [left, top, WIDTH - DIALOG_PADDING - left, BUTTON_HEIGHT];
    screen.button(start, "Start game", can_start.then_some(START), can_start);
}

fn can_start(players: &[LobbyPlayer]) -> bool {
    (MIN_PLAYERS..=MAX_LOBBY_PLAYERS).contains(&players.len())
}

fn host_name(players: &[LobbyPlayer]) -> &str {
    players.first().map_or("", |host| host.name.as_str())
}

/// What the lobby waits for.
fn status_line(players: &[LobbyPlayer], hosting: bool) -> String {
    match (MIN_PLAYERS.saturating_sub(players.len()), hosting) {
        (0, true) => "Ready to start.".to_owned(),
        (0, false) => format!("Waiting for {} to start.", host_name(players)),
        (1, _) => "Waiting for 1 more player.".to_owned(),
        (missing, _) => format!("Waiting for {missing} more players."),
    }
}

fn colour_id(colour: PlayerColour) -> String {
    format!("lobby-colour-{}", colour_name(colour))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players(names: &[&str]) -> Vec<LobbyPlayer> {
        let named = names.iter().zip(PlayerColour::ALL);
        named
            .map(|(name, colour)| LobbyPlayer {
                name: (*name).to_owned(),
                colour,
            })
            .collect()
    }

    #[test]
    fn the_status_says_what_the_lobby_waits_for() {
        let two = players(&["Ann", "Bob"]);
        assert_eq!(status_line(&two[..1], true), "Waiting for 1 more player.");
        assert_eq!(status_line(&two, true), "Ready to start.");
        let three = players(&["Ann", "Bob", "Cleo"]);
        assert_eq!(status_line(&three, true), "Ready to start.");
        assert_eq!(status_line(&three, false), "Waiting for Ann to start.");
    }

    #[test]
    fn a_game_starts_with_two_to_four_players() {
        let four = players(&["Ann", "Bob", "Cleo", "Dan"]);
        assert!(!can_start(&four[..1]));
        assert!(can_start(&four[..2]));
        assert!(can_start(&four[..3]));
        assert!(can_start(&four));
    }
}
