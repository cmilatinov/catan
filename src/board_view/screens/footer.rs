//! The bottom of a dialog: what the mouse does at the left, and the dialog's actions at the
//! right with the main one last.

use calyx_engine::ui::{UiPoint, UiRect, UiSize};

use super::super::style::{HINT, LABEL, MUTED_FOREGROUND, PRIMARY};
use super::button::ButtonRole;
use super::{corners, Screen, BUTTON_HEIGHT, DIALOG_PADDING};

const ACTION_MIN_WIDTH: f32 = 96.0;
/// The space between an action's border and its label.
const ACTION_PADDING: f32 = 16.0;
const ACTION_GAP: f32 = 8.0;
const HINT_ICON: UiSize = UiSize {
    width: 16.0,
    height: 16.0,
};
/// The space between a hint's icon and its text.
const HINT_ICON_GAP: f32 = 5.0;
const HINT_GAP: f32 = 14.0;

/// The mouse button a hint explains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum MouseButton {
    Left,
    Right,
}

impl MouseButton {
    /// The texture of the pressed button, drawn over the mouse's outline.
    fn icon(self) -> &'static str {
        match self {
            MouseButton::Left => "icons/mouse_left",
            MouseButton::Right => "icons/mouse_right",
        }
    }
}

/// What a mouse button does in a dialog, in two or three words.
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

/// Where each hint goes, icon and text together, given how wide their `texts` are: from the
/// left padding, level with the middle of the actions from `top`.
fn hint_rects(top: f32, texts: &[f32]) -> Vec<UiRect> {
    let mut left = DIALOG_PADDING;
    texts
        .iter()
        .map(|text| {
            let size = UiSize::new(HINT_ICON.width + HINT_ICON_GAP + text, BUTTON_HEIGHT);
            let rect = UiRect::from_min_size(UiPoint::new(left, top), size);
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
        let measure = |text: &str, style| self.text_width(text, style);
        let texts: Vec<f32> = hints
            .iter()
            .map(|hint| measure(hint.action, HINT))
            .collect();
        let labels: Vec<f32> = actions
            .iter()
            .map(|action| measure(&action.label, LABEL))
            .collect();
        for (hint, rect) in hints.iter().zip(hint_rects(top, &texts)) {
            self.hint(*hint, rect);
        }
        for (action, rect) in actions.iter().zip(action_rects(width, top, &labels)) {
            let id = action.id.as_deref();
            self.button(corners(rect), &action.label, id, action.role);
        }
    }

    fn hint(&mut self, hint: Hint, rect: UiRect) {
        let top = (rect.min.y + rect.max.y - HINT_ICON.height) * 0.5;
        let icon = UiRect::from_min_size(UiPoint::new(rect.min.x, top), HINT_ICON);
        self.image(icon, "icons/mouse", MUTED_FOREGROUND);
        self.image(icon, hint.button.icon(), PRIMARY);
        let left = icon.max.x + HINT_ICON_GAP;
        let text = [left, rect.min.y, rect.max.x - left, rect.height()];
        self.text(text, hint.action, HINT);
    }
}

#[cfg(test)]
mod tests {
    use calyx_engine::ui::UiArena;

    use super::super::super::style::TextStyle;
    use super::*;

    const WIDTH: f32 = 620.0;
    const TOP: f32 = 172.0;

    /// How wide each of `texts` is in `style`.
    fn widths(texts: &[&str], style: TextStyle) -> Vec<f32> {
        let ui = UiArena::default();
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
        let rects = hint_rects(TOP, &hints);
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
