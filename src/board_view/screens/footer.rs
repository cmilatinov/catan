//! The bottom of a dialog: what the mouse does at the left, and the dialog's actions at the
//! right with the main one last. Hints for the play screen itself go in a box of their own.

use calyx_engine::ui::{UiPoint, UiRect, UiSize};

use super::super::style::{BACKGROUND, BORDER, HINT, LABEL, MUTED_FOREGROUND, PRIMARY};
use super::button::ButtonRole;
use super::{corners, Screen, BUTTON_HEIGHT, DIALOG_PADDING};

const ACTION_MIN_WIDTH: f32 = 96.0;
/// The space between an action's border and its label.
const ACTION_PADDING: f32 = 16.0;
const ACTION_GAP: f32 = 8.0;
/// The size of the mouse in a hint, and how wide it is with the arrows of a drag.
const MOUSE_SIZE: f32 = 16.0;
const DRAG_WIDTH: f32 = 28.0;
/// The space between a hint's icon and its text.
const HINT_ICON_GAP: f32 = 5.0;
const HINT_GAP: f32 = 14.0;
/// The space between the sides of a box of hints and the hints.
const HINT_PADDING: f32 = 12.0;

/// The mouse button a hint explains, and whether the mouse moves while it is down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum MouseButton {
    Left,
    Right,
    LeftDrag,
    MiddleDrag,
    RightDrag,
}

impl MouseButton {
    /// The texture of the pressed button and the movement, drawn over the mouse's outline.
    fn icon(self) -> &'static str {
        match self {
            MouseButton::Left => "icons/mouse_left",
            MouseButton::Right => "icons/mouse_right",
            MouseButton::LeftDrag => "icons/mouse_left_drag",
            MouseButton::MiddleDrag => "icons/mouse_middle_drag",
            MouseButton::RightDrag => "icons/mouse_right_drag",
        }
    }

    /// How wide the icon is.
    fn width(self) -> f32 {
        match self {
            MouseButton::Left | MouseButton::Right => MOUSE_SIZE,
            MouseButton::LeftDrag | MouseButton::MiddleDrag | MouseButton::RightDrag => DRAG_WIDTH,
        }
    }
}

/// What a mouse button does, in two or three words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) struct Hint {
    pub(in super::super) button: MouseButton,
    pub(in super::super) action: &'static str,
}

/// A button of a dialog's footer. Without an id it is disabled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in super::super) struct FooterAction {
    role: ButtonRole,
    label: String,
    id: Option<String>,
}

impl FooterAction {
    pub(in super::super) fn primary(
        label: impl Into<String>,
        id: Option<impl Into<String>>,
    ) -> Self {
        Self::new(ButtonRole::Primary, label, id)
    }

    pub(in super::super) fn secondary(
        label: impl Into<String>,
        id: Option<impl Into<String>>,
    ) -> Self {
        Self::new(ButtonRole::Secondary, label, id)
    }

    pub(in super::super) fn destructive(
        label: impl Into<String>,
        id: Option<impl Into<String>>,
    ) -> Self {
        Self::new(ButtonRole::Destructive, label, id)
    }

    fn new(role: ButtonRole, label: impl Into<String>, id: Option<impl Into<String>>) -> Self {
        Self {
            role,
            label: label.into(),
            id: id.map(Into::into),
        }
    }

    /// How wide the button of a label `label` wide is.
    fn width(label: f32) -> f32 {
        (label + 2.0 * ACTION_PADDING).max(ACTION_MIN_WIDTH)
    }
}

/// Where each action goes in a dialog `width` wide, given how wide their `labels` are: from
/// `top`, in order, the last one against the right padding. They narrow alike where they
/// would not fit.
fn action_rects(width: f32, top: f32, labels: &[f32]) -> Vec<UiRect> {
    let gaps = ACTION_GAP * labels.len().saturating_sub(1) as f32;
    let widths = labels.iter().map(|&label| FooterAction::width(label));
    let wanted: f32 = widths.clone().sum();
    let room = width - 2.0 * DIALOG_PADDING - gaps;
    let fit = (room / wanted).min(1.0);
    let mut left = width - DIALOG_PADDING - gaps - wanted * fit;
    widths
        .map(|action| {
            let size = UiSize::new(action * fit, BUTTON_HEIGHT);
            let rect = UiRect::from_min_size(UiPoint::new(left, top), size);
            left = rect.max.x + ACTION_GAP;
            rect
        })
        .collect()
}

/// Where each hint goes, given how wide each is: rightwards from `at`, as high as a button.
fn hint_rects(at: UiPoint, widths: &[f32]) -> Vec<UiRect> {
    let mut left = at.x;
    widths
        .iter()
        .map(|&width| {
            let size = UiSize::new(width, BUTTON_HEIGHT);
            let rect = UiRect::from_min_size(UiPoint::new(left, at.y), size);
            left = rect.max.x + HINT_GAP;
            rect
        })
        .collect()
}

impl Screen<'_> {
    /// The footer of a dialog `width` wide, its buttons' top at `top`.
    pub(in super::super) fn footer(
        &mut self,
        width: f32,
        top: f32,
        hints: &[Hint],
        actions: &[FooterAction],
    ) {
        let labels: Vec<f32> = actions
            .iter()
            .map(|action| self.text_width(&action.label, LABEL))
            .collect();
        let at = UiPoint::new(DIALOG_PADDING, top);
        for (hint, rect) in hints.iter().zip(self.hint_places(at, hints)) {
            self.hint(*hint, rect);
        }
        for (action, rect) in actions.iter().zip(action_rects(width, top, &labels)) {
            let id = action.id.as_deref();
            self.button(corners(rect), &action.label, id, action.role);
        }
    }

    fn hint_places(&self, at: UiPoint, hints: &[Hint]) -> Vec<UiRect> {
        let width =
            |hint: &Hint| hint.button.width() + HINT_ICON_GAP + self.text_width(hint.action, HINT);
        let widths: Vec<f32> = hints.iter().map(width).collect();
        hint_rects(at, &widths)
    }

    /// The hints of a screen without a dialog, in a box whose bottom left is `corner`.
    pub(super) fn hint_box(&mut self, corner: UiPoint, hints: &[Hint]) {
        let top = corner.y - BUTTON_HEIGHT;
        let rects = self.hint_places(UiPoint::new(corner.x + HINT_PADDING, top), hints);
        let right = rects.last().map_or(corner.x, |last| last.max.x);
        let width = right + HINT_PADDING - corner.x;
        let frame = [corner.x, top, width, BUTTON_HEIGHT];
        self.panel(frame, BACKGROUND);
        self.outline(frame, BORDER);
        for (hint, rect) in hints.iter().zip(rects) {
            self.hint(*hint, rect);
        }
    }

    fn hint(&mut self, hint: Hint, rect: UiRect) {
        let top = (rect.min.y + rect.max.y - MOUSE_SIZE) * 0.5;
        let size = UiSize::new(hint.button.width(), MOUSE_SIZE);
        let icon = UiRect::from_min_size(UiPoint::new(rect.min.x, top), size);
        let mouse_left = icon.min.x + (size.width - MOUSE_SIZE) * 0.5;
        let mouse = UiRect::from_min_size(
            UiPoint::new(mouse_left, top),
            UiSize::new(MOUSE_SIZE, MOUSE_SIZE),
        );
        self.image(mouse, "icons/mouse", MUTED_FOREGROUND);
        self.image(icon, hint.button.icon(), PRIMARY);
        let left = icon.max.x + HINT_ICON_GAP;
        let text = [left, rect.min.y, rect.max.x - left, rect.height()];
        self.text(text, hint.action, HINT);
    }
}

#[cfg(test)]
mod tests {
    use calyx_engine::ui::UiContext;

    use super::super::super::style::TextStyle;
    use super::*;

    const WIDTH: f32 = 620.0;
    const TOP: f32 = 172.0;

    /// How wide each of `texts` is in `style`.
    fn widths(texts: &[&str], style: TextStyle) -> Vec<f32> {
        let ui = UiContext::default();
        let width = |text: &&str| ui.measure_text(style.font, style.size, text).width;
        texts.iter().map(width).collect()
    }

    fn offer() -> Vec<f32> {
        widths(&["Cancel", "Offer"], LABEL)
    }

    #[test]
    fn the_last_action_ends_at_the_bottom_right() {
        let rects = action_rects(WIDTH, TOP, &offer());
        assert!((rects[1].max.x - (WIDTH - DIALOG_PADDING)).abs() < 0.01);
        assert!(rects[0].max.x < rects[1].min.x);
        assert!(rects[0].min.x > WIDTH * 0.5);
    }

    #[test]
    fn the_hints_start_at_the_bottom_left_and_keep_clear_of_the_actions() {
        let hints = widths(&["Raise count", "Lower count"], HINT);
        let rects = hint_rects(UiPoint::new(DIALOG_PADDING, TOP), &hints);
        assert_eq!(rects[0].min.x, DIALOG_PADDING);
        assert!(rects[0].max.x < rects[1].min.x);
        assert!(rects[1].max.x < action_rects(WIDTH, TOP, &offer())[0].min.x);
    }

    #[test]
    fn many_actions_narrow_to_fit_the_dialog() {
        let actions = widths(
            &[
                "Withdraw",
                "Trade with Bartholomew",
                "Trade with Wilhelmina",
                "Trade with Maximilian",
            ],
            LABEL,
        );
        let rects = action_rects(WIDTH, TOP, &actions);
        assert!((rects[0].min.x - DIALOG_PADDING).abs() < 0.01);
        assert!((rects[3].max.x - (WIDTH - DIALOG_PADDING)).abs() < 0.01);
    }
}
