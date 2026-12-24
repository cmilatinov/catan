//! The question that comes before a lobby or a game is left for a Steam friend's.

use calyx_engine::ui::{Element, UiContext, UiRect};

use super::game_menu::MENU_ACTION;
use super::gamepad::MenuInput;
use super::screens::{text_height, veiled, FooterAction, Screen, BUTTON_HEIGHT, DIALOG_PADDING};
use super::style::{NOTE, TITLE};

/// The veil over the screen, which takes every click beside the question.
const VEIL: &str = "invite-veil";
pub(super) const STAY: &str = "invite-stay";
pub(super) const JOIN: &str = "invite-join";

const WIDTH: f32 = 480.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Stay,
    Join,
}

/// The player's answer, if they gave it now.
pub(super) fn answer(input: &MenuInput<'_>) -> Option<Answer> {
    if input.clicked(JOIN) {
        return Some(Answer::Join);
    }
    let stays = input.clicked(STAY) || input.input.action(MENU_ACTION).just_pressed();
    stays.then_some(Answer::Stay)
}

/// Asks whether to leave for the game of `friend`. `costs` says what leaving does.
pub(super) fn hud(ui: &UiContext, viewport: UiRect, friend: &str, costs: &str) -> Element {
    let inner = WIDTH - 2.0 * DIALOG_PADDING;
    let title = format!("Leave this game and join {friend}?");
    let title_height = text_height(ui, TITLE, &title, inner).max(24.0);
    let note = 16.0 + title_height + 8.0;
    let note_height = text_height(ui, NOTE, costs, inner).max(24.0);
    let buttons = note + note_height + 12.0;
    let height = buttons + BUTTON_HEIGHT + DIALOG_PADDING;
    let mut screen = Screen::centered(ui, viewport, WIDTH, height);
    screen.frame(WIDTH, height);
    screen.text([DIALOG_PADDING, 16.0, inner, title_height], title, TITLE);
    screen.text([DIALOG_PADDING, note, inner, note_height], costs, NOTE);
    let actions = [
        FooterAction::secondary("Stay", Some(STAY)),
        FooterAction::primary("Leave and join", Some(JOIN)),
    ];
    screen.footer(WIDTH, buttons, &[], &actions);
    veiled(viewport, VEIL, screen.build())
}
