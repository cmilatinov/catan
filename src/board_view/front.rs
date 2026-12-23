//! The screens before a game: the main menu over the live table, the local game's setup,
//! the forms to host or join an online game, and its lobby. The menu grows with its
//! entries.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiRect};

use crate::online_session::{Launch, Opening};
use crate::rules::MapStyle;

use super::screens::{ButtonRole, Screen};

mod colors;
mod lobby;
mod map_row;
mod online_form;
mod setup;
pub(super) use lobby::{LobbyCommand, LobbyView};
pub(super) use map_row::MapCommand;
use online_form::{FormKind, OnlineForm};
pub(super) use setup::Setup;

/// The longest name a player can type. Every screen shows it whole.
const NAME_MAX_CHARS: usize = 50;

const MENU_WIDTH: f32 = 200.0;
const MENU_PADDING: f32 = 12.0;
const ENTRY_HEIGHT: f32 = 36.0;
const ENTRY_GAP: f32 = 8.0;

/// What the player sees before a game starts.
#[derive(Default)]
pub(super) struct FrontScreen {
    page: Page,
    setup: Setup,
    online: OnlineForm,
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
    HostOnline,
    JoinOnline,
    Quit,
}

impl MenuEntry {
    const ALL: [Self; 4] = [
        Self::LocalGame,
        Self::HostOnline,
        Self::JoinOnline,
        Self::Quit,
    ];

    fn id(self) -> &'static str {
        match self {
            Self::LocalGame => "menu-local-game",
            Self::HostOnline => "menu-host-online",
            Self::JoinOnline => "menu-join-online",
            Self::Quit => "menu-quit",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::LocalGame => "Local game",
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
        self.open_menu();
    }

    /// Returns to the form of `opening` with the `problem` that kept it from a lobby.
    pub(super) fn online_failed(&mut self, opening: Opening, problem: String) {
        self.open_form(match opening {
            Opening::Host { .. } => FormKind::Host,
            Opening::Join { .. } => FormKind::Join,
        });
        self.online.show_failure(problem);
    }

    /// What the online form says went wrong.
    #[cfg(test)]
    pub(super) fn online_problem(&self) -> Option<&str> {
        self.online.problem()
    }

    pub(super) fn update(&mut self, input: &Input) -> Option<FrontCommand> {
        match self.page {
            Page::Menu => {
                let clicked = |entry: &MenuEntry| input.hud_clicked(entry.id());
                self.choose(MenuEntry::ALL.into_iter().find(clicked)?)
            }
            Page::Setup => {
                self.setup.update(input);
                if input.hud_clicked(setup::BACK) {
                    self.open_menu();
                }
                if input.hud_clicked(setup::START) {
                    return Some(FrontCommand::StartLocal);
                }
                MapCommand::clicked(input).map(|command| FrontCommand::Map { command })
            }
            Page::Online(kind) => {
                if input.hud_clicked(online_form::BACK) {
                    self.page = Page::Menu;
                }
                let launch = self.online.update(kind, input)?;
                Some(FrontCommand::OpenOnline { launch })
            }
        }
    }

    fn choose(&mut self, entry: MenuEntry) -> Option<FrontCommand> {
        match entry {
            MenuEntry::LocalGame => {
                self.open_setup();
                None
            }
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
    pub(super) fn hud(&self, ui: &mut UiArena, viewport: UiRect, style: MapStyle) -> UiNodeHandle {
        match self.page {
            Page::Menu => menu(ui, viewport),
            Page::Setup => self.setup.hud(ui, viewport, style),
            Page::Online(kind) => self.online.hud(ui, viewport, kind),
        }
    }
}

fn menu(ui: &mut UiArena, viewport: UiRect) -> UiNodeHandle {
    let entries = MenuEntry::ALL.len() as f32;
    let height = 2.0 * MENU_PADDING + entries * (ENTRY_HEIGHT + ENTRY_GAP) - ENTRY_GAP;
    let mut screen = Screen::beside_board(ui, viewport, MENU_WIDTH, height);
    screen.frame(MENU_WIDTH, height);
    for (line, entry) in MenuEntry::ALL.into_iter().enumerate() {
        let y = MENU_PADDING + (ENTRY_HEIGHT + ENTRY_GAP) * line as f32;
        let rect = [
            MENU_PADDING,
            y,
            MENU_WIDTH - 2.0 * MENU_PADDING,
            ENTRY_HEIGHT,
        ];
        let role = ButtonRole::Choice { chosen: false };
        screen.button(rect, entry.label(), Some(entry.id()), role);
    }
    screen.root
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
