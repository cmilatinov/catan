//! The menus with a controller: the D-pad and the left stick move the HUD's focus between the
//! buttons, A presses the focused one and B the one that goes back. The engine takes this over
//! with cmilatinov/calyx-rust#800, and this module goes.

use calyx_engine::input::{Input, InputState};
use calyx_engine::ui::{
    layout_tree, Element, ElementId, InteractionState, LayoutNode, PointerEvents, Theme, UiContext,
    UiRect,
};

use super::friend_invite::STAY;
use super::front::{FORM_BACK, FORM_SUBMIT, LOBBY_LEAVE, SETUP_BACK, SETUP_START};
use super::game_menu::RESUME;
use super::pieces::PLACE_ACTION;
use super::screens::{HudPointer, LEAVE_ONLINE};

const PRESS_ACTION: &str = "menu_press";
const BACK_ACTION: &str = "menu_back";
/// The button that opens the game menu, which the `game_menu` action also has. This one tells
/// it from Escape.
const START_ACTION: &str = "menu_start";
const X_AXIS: &str = "menu_x";
const Y_AXIS: &str = "menu_y";

/// The button B presses. A screen has one of them at most.
const BACK_BUTTONS: [&str; 6] = [
    SETUP_BACK,
    FORM_BACK,
    LOBBY_LEAVE,
    LEAVE_ONLINE,
    RESUME,
    STAY,
];
/// The button a screen opens on, where that is not its first.
const START_BUTTONS: [&str; 2] = [SETUP_START, FORM_SUBMIT];

/// How long a direction is held before the selection moves on by itself, in seconds.
const REPEAT_DELAY: f32 = 0.4;
/// The time between two moves from then on.
const REPEAT_EVERY: f32 = 0.12;

/// The input of a menu: the mouse and keyboard, and the button the controller pressed.
pub(super) struct MenuInput<'a> {
    pub(super) input: &'a Input<'a>,
    pub(super) pressed: Option<ElementId>,
}

impl MenuInput<'_> {
    /// Whether the button `id` was clicked, or pressed with the controller.
    pub(super) fn clicked(&self, id: &str) -> bool {
        let pressed = self.pressed.as_ref();
        self.input.hud_clicked(id) || pressed.is_some_and(|pressed| pressed.as_str() == id)
    }
}

/// The button the controller selected.
#[derive(Default)]
pub(super) struct Selection {
    /// `None` until the controller is used, and again once the mouse or the keyboard is.
    selected: Option<ElementId>,
    held: Option<Direction>,
    /// The seconds until the held direction moves the selection again.
    repeat_in: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    fn held(input: &Input) -> Option<Self> {
        let (x, y) = (input.axis(X_AXIS), input.axis(Y_AXIS));
        if x == 0.0 && y == 0.0 {
            None
        } else if y.abs() >= x.abs() {
            Some(if y > 0.0 { Self::Up } else { Self::Down })
        } else {
            Some(if x > 0.0 { Self::Right } else { Self::Left })
        }
    }
}

impl Selection {
    #[cfg(test)]
    pub(super) fn selected(&self) -> Option<&str> {
        self.selected.as_ref().map(ElementId::as_str)
    }

    /// Moves the selection, and returns the button the controller pressed. `menu` draws the menu
    /// on the screen, or nothing while there is none, when the controller does nothing.
    pub(super) fn update(
        &mut self,
        input: &Input,
        focus: &mut InputState,
        seconds: f32,
        menu: impl FnOnce(&UiContext, UiRect) -> Option<Element>,
    ) -> Option<ElementId> {
        let direction = self.step(Direction::held(input), seconds);
        let press = input.action(PRESS_ACTION).just_pressed();
        let back = input.action(BACK_ACTION).just_pressed();
        if input.action(PLACE_ACTION).just_pressed() {
            self.selected = None;
        }
        let selected = self.selected.as_ref();
        let lost = selected.is_some_and(|id| !input.hud_focused(id.as_str()));
        if !lost && !press && !back && direction.is_none() {
            return None;
        }
        let buttons = HudPointer::viewport(input)
            .and_then(|viewport| Some(buttons(&menu(&UiContext::default(), viewport)?, viewport)))
            .unwrap_or_default();
        if lost {
            let gone = !buttons.iter().any(|button| Some(&button.id) == selected);
            self.selected = None;
            if gone {
                // The screen changed, or the button is disabled now.
                self.select(start(&buttons), focus);
                return None;
            }
        }
        if back {
            let mut buttons = buttons.iter();
            let back = buttons.find(|button| BACK_BUTTONS.contains(&button.id.as_str()));
            if back.is_some() {
                self.select(back, focus);
            }
            return back.map(|button| button.id.clone());
        }
        let selected = self.selected.as_ref();
        let Some(from) = buttons.iter().find(|button| Some(&button.id) == selected) else {
            // The first press only shows where the selection is.
            let focused = |button: &&Button| input.hud_focused(button.id.as_str());
            let shown = buttons.iter().find(focused).or_else(|| start(&buttons));
            if press || direction.is_some() {
                self.select(shown, focus);
            }
            return None;
        };
        if press {
            return Some(from.id.clone());
        }
        let next = direction.and_then(|direction| nearest(&buttons, from.rect, direction));
        if next.is_some() {
            self.select(next, focus);
        }
        None
    }

    /// Selects `id` in the menu that just opened, if the controller opened it.
    pub(super) fn opened_on(&mut self, id: &str, input: &Input, focus: &mut InputState) {
        if input.action(START_ACTION).just_pressed() {
            self.selected = Some(id.into());
            focus.focus_hud(id);
        }
    }

    fn select(&mut self, button: Option<&Button>, focus: &mut InputState) {
        self.selected = button.map(|button| button.id.clone());
        if let Some(id) = &self.selected {
            focus.focus_hud(id.clone());
        }
    }

    /// The direction to move in this frame, with `held` held for `seconds` more: once at first,
    /// and then again and again.
    fn step(&mut self, held: Option<Direction>, seconds: f32) -> Option<Direction> {
        if held != self.held {
            self.held = held;
            self.repeat_in = REPEAT_DELAY;
            return held;
        }
        self.repeat_in -= seconds;
        if self.repeat_in > 0.0 {
            return None;
        }
        self.repeat_in = REPEAT_EVERY;
        held
    }
}

/// A button or a text field of a menu that can be used now.
struct Button {
    id: ElementId,
    rect: UiRect,
}

/// The buttons and fields of `menu`, in the order they are drawn.
fn buttons(menu: &Element, viewport: UiRect) -> Vec<Button> {
    fn collect(node: &LayoutNode, found: &mut Vec<Button>) {
        let usable = node.tab_stop && node.style.pointer_events == PointerEvents::Auto;
        if let Some(id) = node.id.clone().filter(|_| usable) {
            found.push(Button {
                id,
                rect: node.rect,
            });
        }
        for child in &node.children {
            collect(child, found);
        }
    }
    let state = InteractionState::default();
    let mut found = Vec::new();
    collect(
        &layout_tree(menu, viewport, &Theme::default(), &state),
        &mut found,
    );
    found
}

/// Where the selection starts on a screen with `buttons`.
fn start(buttons: &[Button]) -> Option<&Button> {
    let starts = |button: &&Button| START_BUTTONS.contains(&button.id.as_str());
    buttons.iter().find(starts).or_else(|| buttons.first())
}

/// The button next to `from` in `direction`. Up and down go to the closest one of the next row,
/// and left and right stay in the row.
fn nearest(buttons: &[Button], from: UiRect, direction: Direction) -> Option<&Button> {
    let vertical = matches!(direction, Direction::Up | Direction::Down);
    let distance = |to: UiRect| match direction {
        Direction::Up => from.min.y - to.max.y,
        Direction::Down => to.min.y - from.max.y,
        Direction::Left => from.min.x - to.max.x,
        Direction::Right => to.min.x - from.max.x,
    };
    let aside = |to: UiRect| (to.min.x + to.max.x - from.min.x - from.max.x).abs();
    let ahead = |button: &&Button| {
        let to = button.rect;
        let in_row = to.min.y < from.max.y && to.max.y > from.min.y;
        distance(to) >= 0.0 && (vertical || in_row)
    };
    buttons.iter().filter(ahead).min_by(|a, b| {
        let by_distance = distance(a.rect).total_cmp(&distance(b.rect));
        by_distance.then(aside(a.rect).total_cmp(&aside(b.rect)))
    })
}
