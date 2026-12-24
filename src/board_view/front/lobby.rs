//! The online lobby: who is in and with which color, until the host starts or this
//! machine leaves. While a join is on its way it shows only that.

use std::net::SocketAddr;

use calyx_engine::ui::{Element, UiContext, UiPoint, UiRect};

use crate::online::{LobbyPlayer, MAX_LOBBY_PLAYERS};
use crate::rules::game::MIN_PLAYERS;
use crate::rules::{MapStyle, PlayerColor};

use super::super::gamepad::MenuInput;
use super::super::screens::{
    color_name, ButtonRole, FooterAction, Screen, BUTTON_HEIGHT, DIALOG_PADDING,
};
use super::super::style::{color_swatch, LABEL, NOTE, TITLE};
use super::colors::{ColorRow, COLOR_SIDE};
use super::map_row::{map_row, style_name, MapCommand, MAP_ROW_HEIGHT};

const START: &str = "lobby-start";
pub(in super::super) const LEAVE: &str = "lobby-leave";
const INVITE: &str = "lobby-invite";

const WIDTH: f32 = 480.0;
const INNER: f32 = WIDTH - 2.0 * DIALOG_PADDING;
const LINE_HEIGHT: f32 = 24.0;
/// Where the button to invite friends lies, in place of the address line.
const INVITE_BUTTON: [f32; 4] = [DIALOG_PADDING, 48.0, 136.0, 28.0];
const PLAYERS_TOP: f32 = 84.0;
const PLAYER_STEP: f32 = 28.0;
const COLORS_LEFT: f32 = 274.0;
/// The room for a player's name, clear of the mark on the own line.
const NAME_WIDTH: f32 = INNER - 22.0 - YOU_WIDTH - 8.0;
/// The room for the mark on the line of the player at this machine.
const YOU_WIDTH: f32 = 32.0;

/// What the lobby screen shows of an online game that has not started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in super::super) enum LobbyView {
    /// Waiting for `host`, an address or a Steam friend's name, to answer.
    Joining { host: String },
    Open {
        /// Everyone in the lobby in join order, the host first.
        players: Vec<LobbyPlayer>,
        /// The player at this machine.
        own: LobbyPlayer,
        /// How the map on the table is laid out.
        style: MapStyle,
        /// How friends get in, on the host's machine.
        sharing: Option<Sharing>,
    },
}

/// How a host's friends get into its lobby.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Sharing {
    /// They type `address`.
    Address { address: SocketAddr },
    /// The host invites them in Steam, once Steam has the lobby `open`.
    Steam { open: bool },
}

/// A click in the lobby.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum LobbyCommand {
    ChooseColor {
        color: PlayerColor,
    },
    Map {
        command: MapCommand,
    },
    /// Invite Steam friends.
    Invite,
    Start,
    Leave,
}

impl LobbyView {
    /// What was clicked, if anything.
    pub(in super::super) fn update(&self, input: &MenuInput<'_>) -> Option<LobbyCommand> {
        if input.clicked(LEAVE) {
            return Some(LobbyCommand::Leave);
        }
        if input.clicked(START) {
            return Some(LobbyCommand::Start);
        }
        if input.clicked(INVITE) {
            return Some(LobbyCommand::Invite);
        }
        if let Some(command) = MapCommand::clicked(input) {
            return Some(LobbyCommand::Map { command });
        }
        PlayerColor::ALL
            .into_iter()
            .find(|&color| input.clicked(&color_id(color)))
            .map(|color| LobbyCommand::ChooseColor { color })
    }

    pub(in super::super) fn hud(&self, ui: &UiContext, viewport: UiRect) -> Element {
        match self {
            Self::Joining { host } => joining(ui, viewport, host),
            Self::Open {
                players,
                own,
                style,
                sharing,
            } => open(ui, viewport, players, own, *style, *sharing),
        }
    }
}

fn joining(ui: &UiContext, viewport: UiRect, host: &str) -> Element {
    let buttons = 84.0;
    let height = buttons + BUTTON_HEIGHT + DIALOG_PADDING;
    let mut screen = Screen::beside_board(ui, viewport, WIDTH, height);
    screen.frame(WIDTH, height);
    screen.text([DIALOG_PADDING, 16.0, INNER, LINE_HEIGHT], "Joining", TITLE);
    let line = format!("Waiting for {host} to answer.");
    screen.text([DIALOG_PADDING, 48.0, INNER, LINE_HEIGHT], line, NOTE);
    let cancel = FooterAction::secondary("Cancel", Some(LEAVE));
    screen.footer(WIDTH, buttons, &[], &[cancel]);
    screen.build()
}

fn open(
    ui: &UiContext,
    viewport: UiRect,
    players: &[LobbyPlayer],
    own: &LobbyPlayer,
    style: MapStyle,
    sharing: Option<Sharing>,
) -> Element {
    // Every seat keeps its line, so the panel does not move as players come and go.
    let colors = PLAYERS_TOP + PLAYER_STEP * MAX_LOBBY_PLAYERS as f32 + 8.0;
    let map = colors + COLOR_SIDE + 8.0;
    let status = map + MAP_ROW_HEIGHT + 8.0;
    let buttons = status + LINE_HEIGHT + 8.0;
    let height = buttons + BUTTON_HEIGHT + DIALOG_PADDING;
    let mut screen = Screen::beside_board(ui, viewport, WIDTH, height);
    screen.frame(WIDTH, height);
    screen.text([DIALOG_PADDING, 16.0, INNER, LINE_HEIGHT], "Lobby", TITLE);
    let line = [DIALOG_PADDING, 48.0, INNER, LINE_HEIGHT];
    match sharing {
        Some(Sharing::Address { address }) => {
            screen.text(line, format!("Friends join at {address}"), NOTE);
        }
        Some(Sharing::Steam { open }) => {
            let id = open.then_some(INVITE);
            screen.button(INVITE_BUTTON, "Invite friends", id, ButtonRole::Secondary);
        }
        None => screen.text(line, format!("Hosted by {}", host_name(players)), NOTE),
    }
    for seat in 0..MAX_LOBBY_PLAYERS {
        let top = PLAYERS_TOP + PLAYER_STEP * seat as f32;
        player_line(&mut screen, top, players.get(seat), own);
    }
    screen.text(
        [DIALOG_PADDING, colors, 180.0, COLOR_SIDE],
        "Your color",
        LABEL,
    );
    let row = ColorRow {
        chosen: own.color,
        available: &|color| {
            own.color == color || players.iter().all(|player| player.color != color)
        },
        id: &color_id,
    };
    row.draw(&mut screen, UiPoint::new(COLORS_LEFT, colors));
    let hosting = sharing.is_some();
    if hosting {
        map_row(&mut screen, map, WIDTH, style);
    } else {
        let line = [DIALOG_PADDING, map, 180.0, MAP_ROW_HEIGHT];
        screen.text(line, "Map", LABEL);
        let right = [
            COLORS_LEFT,
            map,
            WIDTH - DIALOG_PADDING - COLORS_LEFT,
            MAP_ROW_HEIGHT,
        ];
        screen.text(right, style_name(style), NOTE);
    }
    screen.text(
        [DIALOG_PADDING, status, INNER, LINE_HEIGHT],
        status_line(players, hosting),
        NOTE,
    );
    footer(&mut screen, buttons, hosting.then(|| can_start(players)));
    screen.build()
}

/// One seat's line: its player, or that it is still open.
fn player_line(screen: &mut Screen<'_>, top: f32, player: Option<&LobbyPlayer>, own: &LobbyPlayer) {
    let name = [DIALOG_PADDING + 22.0, top, NAME_WIDTH, LINE_HEIGHT];
    let Some(player) = player else {
        screen.text(name, "Open seat", NOTE);
        return;
    };
    let swatch = [DIALOG_PADDING, top + 6.0, 12.0, 12.0];
    screen.panel(swatch, color_swatch(player.color));
    if player.name == own.name {
        let left = DIALOG_PADDING + INNER - YOU_WIDTH;
        screen.text([left, top, YOU_WIDTH, LINE_HEIGHT], "You", NOTE);
    }
    screen.text(name, player.name.as_str(), LABEL);
}

/// The buttons from `top`: Leave, and on the host Start, which takes clicks while
/// `can_start` holds.
fn footer(screen: &mut Screen<'_>, top: f32, can_start: Option<bool>) {
    let mut actions = vec![FooterAction::secondary("Leave", Some(LEAVE))];
    if let Some(can_start) = can_start {
        let start = can_start.then_some(START);
        actions.push(FooterAction::primary("Start game", start));
    }
    screen.footer(WIDTH, top, &[], &actions);
}

fn can_start(players: &[LobbyPlayer]) -> bool {
    (MIN_PLAYERS..=MAX_LOBBY_PLAYERS).contains(&players.len())
}

fn host_name(players: &[LobbyPlayer]) -> &str {
    players.first().map_or("", |host| &host.name)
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

fn color_id(color: PlayerColor) -> String {
    format!("lobby-color-{}", color_name(color))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players(names: &[&str]) -> Vec<LobbyPlayer> {
        let named = names.iter().zip(PlayerColor::ALL);
        named
            .map(|(name, color)| LobbyPlayer {
                name: (*name).to_owned(),
                color,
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
