//! How a button looks: its role decides its colours at rest, under the pointer and disabled.

use calyx_engine::ui::UiColor;

use super::super::style::{
    BACKGROUND, BORDER, BORDER_MUTED, DESTRUCTIVE, DESTRUCTIVE_FOREGROUND, DISABLED_FOREGROUND,
    FOREGROUND, MUTED, MUTED_FOREGROUND, PRIMARY, PRIMARY_FOREGROUND, PRIMARY_HOVER, RING,
    SECONDARY, SECONDARY_FOREGROUND, SECONDARY_HOVER,
};

/// What a button is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum ButtonRole {
    /// The positive action, which a dialog leads the player to.
    Primary,
    /// An action that stands back, such as Cancel or Back.
    Secondary,
    /// An action that declines or deletes something. It turns red under the pointer.
    Destructive,
    /// One of several equal choices.
    Choice { chosen: bool },
}

/// The colours of a button in one of its states.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ButtonLook {
    pub(super) background: UiColor,
    pub(super) label: UiColor,
    pub(super) border: UiColor,
}

impl ButtonLook {
    /// A button away from the pointer.
    pub(super) fn resting(role: ButtonRole, enabled: bool) -> Self {
        match role {
            ButtonRole::Choice { chosen: true } => Self {
                background: MUTED,
                label: FOREGROUND,
                border: RING,
            },
            _ if !enabled => Self {
                background: BACKGROUND,
                label: DISABLED_FOREGROUND,
                border: BORDER_MUTED,
            },
            ButtonRole::Primary => Self {
                background: PRIMARY,
                label: PRIMARY_FOREGROUND,
                border: PRIMARY,
            },
            ButtonRole::Secondary | ButtonRole::Destructive => Self {
                background: SECONDARY,
                label: SECONDARY_FOREGROUND,
                border: BORDER_MUTED,
            },
            ButtonRole::Choice { chosen: false } => Self {
                background: BACKGROUND,
                label: FOREGROUND,
                border: BORDER,
            },
        }
    }

    /// An enabled button under the pointer.
    pub(super) fn hovered(role: ButtonRole) -> Self {
        match role {
            ButtonRole::Primary => Self {
                background: PRIMARY_HOVER,
                label: PRIMARY_FOREGROUND,
                border: FOREGROUND,
            },
            ButtonRole::Secondary => Self {
                background: SECONDARY_HOVER,
                label: FOREGROUND,
                border: MUTED_FOREGROUND,
            },
            ButtonRole::Destructive => Self {
                background: DESTRUCTIVE,
                label: DESTRUCTIVE_FOREGROUND,
                border: DESTRUCTIVE,
            },
            ButtonRole::Choice { .. } => Self {
                background: MUTED,
                label: FOREGROUND,
                border: RING,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_main_action_is_filled_with_the_accent() {
        let filled = |role| ButtonLook::resting(role, true).background == PRIMARY;
        assert!(filled(ButtonRole::Primary));
        for role in [
            ButtonRole::Secondary,
            ButtonRole::Destructive,
            ButtonRole::Choice { chosen: false },
            ButtonRole::Choice { chosen: true },
        ] {
            assert!(!filled(role), "{role:?}");
        }
    }

    #[test]
    fn a_destructive_action_is_grey_until_the_pointer_is_on_it() {
        let grey = ButtonLook::resting(ButtonRole::Secondary, true);
        assert_eq!(ButtonLook::resting(ButtonRole::Destructive, true), grey);
        let red = |role| ButtonLook::hovered(role).background == DESTRUCTIVE;
        assert!(red(ButtonRole::Destructive));
        assert!(!red(ButtonRole::Secondary));
    }

    #[test]
    fn a_disabled_action_looks_the_same_whatever_its_role() {
        let disabled = ButtonLook::resting(ButtonRole::Primary, false);
        for role in [ButtonRole::Secondary, ButtonRole::Destructive] {
            assert_eq!(ButtonLook::resting(role, false), disabled);
        }
    }
}
