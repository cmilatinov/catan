//! The screens before a game: the main menu over the live table, and the local game's
//! setup. The menu grows with its entries, so an online entry is one more [`MenuEntry`].

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiRect};

use super::screens::Screen;

mod setup;
pub(super) use setup::Setup;

const MENU_WIDTH: f32 = 200.0;
const MENU_PADDING: f32 = 12.0;
const ENTRY_HEIGHT: f32 = 36.0;
const ENTRY_GAP: f32 = 8.0;

/// What the player sees before a game starts.
#[derive(Default)]
pub(super) struct FrontScreen {
    page: Page,
    setup: Setup,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Menu,
    Setup,
}

/// What a click on the front screens asks of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrontCommand {
    /// Start a local game with the players in [`FrontScreen::setup`].
    StartLocal,
    /// Close the player.
    Quit,
}

/// One line of the main menu, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuEntry {
    LocalGame,
    Quit,
}

impl MenuEntry {
    const ALL: [Self; 2] = [Self::LocalGame, Self::Quit];

    fn id(self) -> &'static str {
        match self {
            Self::LocalGame => "menu-local-game",
            Self::Quit => "menu-quit",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::LocalGame => "Local game",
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

    /// Opens the local setup, which keeps the names and colours of the last game.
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
                let start = input.hud_clicked(setup::START);
                start.then_some(FrontCommand::StartLocal)
            }
        }
    }

    fn choose(&mut self, entry: MenuEntry) -> Option<FrontCommand> {
        match entry {
            MenuEntry::LocalGame => {
                self.open_setup();
                None
            }
            MenuEntry::Quit => Some(FrontCommand::Quit),
        }
    }

    pub(super) fn hud(&self, ui: &mut UiArena, viewport: UiRect) -> UiNodeHandle {
        match self.page {
            Page::Menu => menu(ui, viewport),
            Page::Setup => self.setup.hud(ui, viewport),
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
        screen.button(rect, entry.label(), Some(entry.id()), false);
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
