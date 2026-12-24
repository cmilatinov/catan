//! The screens before a game: the main menu over the live table, the local game's setup,
//! the forms to host or join an online game, and its lobby. The menu grows with its
//! entries.

use calyx_engine::steam::JoinRequest;
use calyx_engine::ui::{Element, UiContext, UiRect};

use crate::online_session::{Launch, Opening};
use crate::rules::MapStyle;

use super::gamepad::MenuInput;
use super::screens::{text_height, ButtonRole, Screen};
use super::style::{CAPTION, FOREGROUND};

mod colors;
mod lobby;
mod map_row;
mod online_form;
mod setup;
pub(super) use lobby::{LobbyCommand, LobbyView, Sharing, LEAVE as LOBBY_LEAVE};
pub(super) use map_row::MapCommand;
use online_form::{FormKind, OnlineForm};
pub(super) use online_form::{BACK as FORM_BACK, SUBMIT as FORM_SUBMIT};
pub(super) use setup::{Setup, BACK as SETUP_BACK, START as SETUP_START};

const MENU_WIDTH: f32 = 236.0;
const MENU_PADDING: f32 = 12.0;
const ENTRY_HEIGHT: f32 = 36.0;
const ENTRY_GAP: f32 = 8.0;
/// The space between the Steam entry and the note under it.
const NOTE_GAP: f32 = 4.0;
/// How to get the Steam entry, while it is greyed out.
const NO_STEAM: &str = "Start Steam, then restart Catan";

/// What the player sees before a game starts.
#[derive(Default)]
pub(super) struct FrontScreen {
    page: Page,
    setup: Setup,
    online: OnlineForm,
    /// The player's Steam name, or `None` without Steam.
    pub(super) steam_name: Option<String>,
    /// Why the last game with Steam friends did not get a lobby.
    steam_problem: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Menu,
    Setup,
    Online(FormKind),
}

/// What a click on the front screens asks of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum FrontCommand {
    /// Change the map of the next game.
    Map { command: MapCommand },
    /// Start a local game with the players in [`FrontScreen::setup`].
    StartLocal,
    /// Open a lobby or join one.
    OpenOnline { launch: Launch },
    /// Close the player.
    Quit,
}

/// One line of the main menu, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuEntry {
    LocalGame,
    SteamFriends,
    HostOnline,
    JoinOnline,
    Quit,
}

impl MenuEntry {
    const ALL: [Self; 5] = [
        Self::LocalGame,
        Self::SteamFriends,
        Self::HostOnline,
        Self::JoinOnline,
        Self::Quit,
    ];

    fn id(self) -> &'static str {
        match self {
            Self::LocalGame => "menu-local-game",
            Self::SteamFriends => "menu-steam-friends",
            Self::HostOnline => "menu-host-online",
            Self::JoinOnline => "menu-join-online",
            Self::Quit => "menu-quit",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::LocalGame => "Local game",
            Self::SteamFriends => "Play with Steam friends",
            Self::HostOnline => "Host online",
            Self::JoinOnline => "Join online",
            Self::Quit => "Quit",
        }
    }
}

impl FrontScreen {
    /// The players of the next local game.
    pub(super) fn setup(&self) -> &Setup {
        &self.setup
    }

    /// Opens the main menu, wherever the player was before.
    pub(super) fn open_menu(&mut self) {
        self.page = Page::Menu;
    }

    /// Opens the local setup, which keeps the names and colors of the last game.
    fn open_setup(&mut self) {
        self.page = Page::Setup;
        self.clear_failure();
    }

    /// Shows in the setup that the game did not start.
    pub(super) fn start_failed(&mut self) {
        self.setup.start_failed = true;
    }

    /// Forgets that the last game did not start.
    pub(super) fn clear_failure(&mut self) {
        self.setup.start_failed = false;
    }

    fn open_form(&mut self, kind: FormKind) {
        self.page = Page::Online(kind);
        self.online.clear_problem();
    }

    /// Fills in the form `launch` stands for, and leaves the menu to return to once its
    /// game is over.
    pub(super) fn opening_online(&mut self, launch: &Launch) {
        self.online.fill(launch);
        self.steam_problem = None;
        self.open_menu();
    }

    /// Returns to where `opening` was asked for, its form or the menu, with the `problem` that
    /// kept it from a lobby.
    pub(super) fn online_failed(&mut self, opening: &Opening, problem: String) {
        let form = match opening {
            Opening::Host { .. } => FormKind::Host,
            Opening::Join { .. } => FormKind::Join,
            Opening::HostSteam | Opening::JoinSteam { .. } => {
                self.open_menu();
                self.steam_problem = Some(problem);
                return;
            }
        };
        self.open_form(form);
        self.online.show_failure(problem);
    }

    /// The game with a Steam friend that `request` asks for.
    pub(super) fn friend_launch(&self, request: JoinRequest) -> Launch {
        self.steam_launch(Opening::JoinSteam { request })
    }

    fn steam_launch(&self, opening: Opening) -> Launch {
        Launch {
            opening,
            name: self.steam_name.clone().unwrap_or_default(),
            start_at: None,
        }
    }

    /// What the menu says under the Steam entry.
    fn steam_note(&self) -> Option<&str> {
        let missing = self.steam_name.is_none().then_some(NO_STEAM);
        self.steam_problem.as_deref().or(missing)
    }

    /// What the online form says went wrong.
    #[cfg(test)]
    pub(super) fn online_problem(&self) -> Option<&str> {
        self.online.problem()
    }

    pub(super) fn update(&mut self, input: &MenuInput<'_>) -> Option<FrontCommand> {
        match self.page {
            Page::Menu => {
                let clicked = |entry: &MenuEntry| input.clicked(entry.id());
                self.choose(MenuEntry::ALL.into_iter().find(clicked)?)
            }
            Page::Setup => {
                self.setup.update(input);
                if input.clicked(setup::BACK) {
                    self.open_menu();
                }
                if self.setup.starts(input) {
                    return Some(FrontCommand::StartLocal);
                }
                MapCommand::clicked(input).map(|command| FrontCommand::Map { command })
            }
            Page::Online(kind) => {
                if input.clicked(online_form::BACK) {
                    self.page = Page::Menu;
                }
                let launch = self.online.update(kind, input)?;
                Some(FrontCommand::OpenOnline { launch })
            }
        }
    }

    fn choose(&mut self, entry: MenuEntry) -> Option<FrontCommand> {
        self.steam_problem = None;
        match entry {
            MenuEntry::LocalGame => {
                self.open_setup();
                None
            }
            MenuEntry::SteamFriends => Some(FrontCommand::OpenOnline {
                launch: self.steam_launch(Opening::HostSteam),
            }),
            MenuEntry::HostOnline => {
                self.open_form(FormKind::Host);
                None
            }
            MenuEntry::JoinOnline => {
                self.open_form(FormKind::Join);
                None
            }
            MenuEntry::Quit => Some(FrontCommand::Quit),
        }
    }

    /// The open page, over a map in `style`.
    pub(super) fn hud(&self, ui: &UiContext, viewport: UiRect, style: MapStyle) -> Element {
        match self.page {
            Page::Menu => self.menu(ui, viewport),
            Page::Setup => self.setup.hud(ui, viewport, style),
            Page::Online(kind) => self.online.hud(ui, viewport, kind),
        }
    }

    fn menu(&self, ui: &UiContext, viewport: UiRect) -> Element {
        let width = MENU_WIDTH - 2.0 * MENU_PADDING;
        let note = self.steam_note();
        let note_height = note.map_or(0.0, |note| text_height(ui, CAPTION, note, width));
        let note_space = note.map_or(0.0, |_| NOTE_GAP + note_height);
        let entries = MenuEntry::ALL.len() as f32;
        let height =
            2.0 * MENU_PADDING + entries * (ENTRY_HEIGHT + ENTRY_GAP) - ENTRY_GAP + note_space;
        let mut screen = Screen::beside_board(ui, viewport, MENU_WIDTH, height);
        screen.frame(MENU_WIDTH, height);
        let role = ButtonRole::Choice { chosen: false };
        let mut top = MENU_PADDING;
        for entry in MenuEntry::ALL {
            let rect = [MENU_PADDING, top, width, ENTRY_HEIGHT];
            let usable = entry != MenuEntry::SteamFriends || self.steam_name.is_some();
            screen.button(rect, entry.label(), usable.then_some(entry.id()), role);
            top += ENTRY_HEIGHT;
            if let (MenuEntry::SteamFriends, Some(note)) = (entry, note) {
                let style = match self.steam_problem {
                    Some(_) => CAPTION.colored(FOREGROUND),
                    None => CAPTION,
                };
                let rect = [MENU_PADDING, top + NOTE_GAP, width, note_height];
                screen.text(rect, note, style);
                top += note_space;
            }
            top += ENTRY_GAP;
        }
        screen.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_opens_on_the_menu() {
        assert_eq!(FrontScreen::default().page, Page::Menu);
    }

    #[test]
    fn local_game_opens_the_setup() {
        let mut front = FrontScreen::default();
        assert_eq!(front.choose(MenuEntry::LocalGame), None);
        assert_eq!(front.page, Page::Setup);
    }

    #[test]
    fn steam_friends_get_a_lobby_under_the_players_steam_name() {
        let mut front = FrontScreen {
            steam_name: Some("Ann".to_owned()),
            ..Default::default()
        };
        let launch = Launch {
            opening: Opening::HostSteam,
            name: "Ann".to_owned(),
            start_at: None,
        };
        assert_eq!(
            front.choose(MenuEntry::SteamFriends),
            Some(FrontCommand::OpenOnline { launch })
        );
        assert_eq!(front.page, Page::Menu);
    }

    #[test]
    fn quit_asks_the_player_to_close() {
        let mut front = FrontScreen::default();
        assert_eq!(front.choose(MenuEntry::Quit), Some(FrontCommand::Quit));
    }

    #[test]
    fn opening_the_setup_again_clears_the_last_failure() {
        let mut front = FrontScreen::default();
        front.open_setup();
        front.start_failed();
        assert!(front.setup().start_failed);
        front.open_setup();
        assert!(!front.setup().start_failed);
    }
}
