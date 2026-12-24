//! The menu that Escape or Start opens over a game, to leave the game or close Catan.

use calyx_engine::ui::{stack, Element, PointerEvents, StylePatch, UiContext, UiLength, UiRect};

use super::gamepad::MenuInput;
use super::local_seat::LocalSeat;
use super::screens::{text_height, ButtonRole, Screen, DIALOG_PADDING};
use super::style::{NOTE, PAUSE_VEIL, TITLE};

/// The key and the controller button that open and close the menu.
const MENU_ACTION: &str = "game_menu";
/// The veil over the game, which takes every click beside the menu.
const VEIL: &str = "game-menu-veil";
pub(super) const RESUME: &str = "game-menu-resume";
pub(super) const LEAVE: &str = "game-menu-leave";
pub(super) const QUIT: &str = "game-menu-quit";
/// The menu's buttons, from top to bottom.
const ENTRIES: [(&str, &str); 3] = [
    (RESUME, "Resume"),
    (LEAVE, "Leave game"),
    (QUIT, "Quit Catan"),
];

const WIDTH: f32 = 420.0;
const ENTRY_HEIGHT: f32 = 36.0;
const ENTRY_GAP: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct GameMenu {
    open: bool,
}

/// How the player ends the game from the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuCommand {
    Leave,
    Quit,
}

impl GameMenu {
    pub(super) fn is_open(self) -> bool {
        self.open
    }

    /// Opens or closes the menu and returns what was clicked in it. It closes by itself when
    /// the game is no longer `in_play`.
    pub(super) fn update(&mut self, input: &MenuInput<'_>, in_play: bool) -> Option<MenuCommand> {
        if !in_play {
            self.open = false;
            return None;
        }
        let toggled = input.input.action(MENU_ACTION).just_pressed();
        if !self.open {
            self.open = toggled;
            return None;
        }
        if input.clicked(LEAVE) {
            return Some(MenuCommand::Leave);
        }
        if input.clicked(QUIT) {
            return Some(MenuCommand::Quit);
        }
        self.open = !input.clicked(RESUME) && !toggled;
        None
    }

    pub(super) fn close(&mut self) {
        self.open = false;
    }
}

/// What leaving a game played at `seat` costs. `hosts` says whether this machine hosts it.
fn leaving_costs(seat: LocalSeat, hosts: bool) -> &'static str {
    match seat {
        LocalSeat::HotSeat => "If you leave or quit, this game is lost.",
        LocalSeat::Fixed(_) if hosts => "If you leave or quit, the game ends for everyone.",
        LocalSeat::Fixed(_) => "If you leave or quit, the others wait until you join again.",
    }
}

/// The menu over a game played at `seat`.
pub(super) fn hud(ui: &UiContext, viewport: UiRect, seat: LocalSeat, hosts: bool) -> Element {
    let inner = WIDTH - 2.0 * DIALOG_PADDING;
    let note = leaving_costs(seat, hosts);
    let note_height = text_height(ui, NOTE, note, inner);
    let first = 48.0 + note_height + 16.0;
    let entries = ENTRIES.len() as f32 * (ENTRY_HEIGHT + ENTRY_GAP) - ENTRY_GAP;
    let height = first + entries + DIALOG_PADDING;
    let mut screen = Screen::centered(ui, viewport, WIDTH, height);
    screen.frame(WIDTH, height);
    screen.text([DIALOG_PADDING, 16.0, inner, 24.0], "Game menu", TITLE);
    screen.text([DIALOG_PADDING, 48.0, inner, note_height], note, NOTE);
    let mut top = first;
    for (id, label) in ENTRIES {
        let rect = [DIALOG_PADDING, top, inner, ENTRY_HEIGHT];
        screen.button(rect, label, Some(id), ButtonRole::Choice { chosen: false });
        top += ENTRY_HEIGHT + ENTRY_GAP;
    }
    stack()
        .id(VEIL)
        .tab_stop(false)
        .width(UiLength::Px(viewport.width()))
        .height(UiLength::Px(viewport.height()))
        .style(StylePatch {
            background: Some(PAUSE_VEIL),
            pointer_events: Some(PointerEvents::Auto),
            ..Default::default()
        })
        .child(screen.build())
}
