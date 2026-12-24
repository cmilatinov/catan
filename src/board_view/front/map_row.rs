//! The choice of the map for the setup and the online lobby: how it is laid out, and a button
//! that draws another one. The map itself lies on the table behind them.

use crate::rules::{MapChoice, MapStyle};

use super::super::gamepad::MenuInput;
use super::super::randomness;
use super::super::screens::{ButtonRole, Screen, DIALOG_PADDING};
use super::super::style::LABEL;

const NEW_MAP: &str = "map-new";

/// The row's height, in HUD units.
pub(super) const MAP_ROW_HEIGHT: f32 = 34.0;
const BUTTON_WIDTH: f32 = 92.0;
const BUTTON_GAP: f32 = 6.0;

/// A click in the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum MapCommand {
    Lay { style: MapStyle },
    DrawAnother,
}

impl MapCommand {
    pub(super) fn clicked(input: &MenuInput<'_>) -> Option<Self> {
        if input.clicked(NEW_MAP) {
            return Some(Self::DrawAnother);
        }
        let mut styles = MapStyle::ALL.into_iter();
        let style = styles.find(|&style| input.clicked(style_id(style)))?;
        Some(Self::Lay { style })
    }

    /// The map this makes of `map`.
    pub(in super::super) fn change(self, map: MapChoice) -> MapChoice {
        match self {
            Self::Lay { style } => MapChoice { style, ..map },
            Self::DrawAnother => MapChoice {
                seed: randomness::fresh_seed(),
                ..map
            },
        }
    }
}

/// Draws the row from `top` in a screen `width` wide, with `chosen` marked.
pub(super) fn map_row(screen: &mut Screen<'_>, top: f32, width: f32, chosen: MapStyle) {
    let step = BUTTON_WIDTH + BUTTON_GAP;
    let mut left = width - DIALOG_PADDING + BUTTON_GAP - 3.0 * step;
    let label = [DIALOG_PADDING, top, left - DIALOG_PADDING, MAP_ROW_HEIGHT];
    screen.text(label, "Map", LABEL);
    for style in MapStyle::ALL {
        let rect = [left, top, BUTTON_WIDTH, MAP_ROW_HEIGHT];
        let role = ButtonRole::Choice {
            chosen: style == chosen,
        };
        screen.button(rect, style_name(style), Some(style_id(style)), role);
        left += step;
    }
    let rect = [left, top, BUTTON_WIDTH, MAP_ROW_HEIGHT];
    screen.button(rect, "New map", Some(NEW_MAP), ButtonRole::Secondary);
}

pub(super) fn style_name(style: MapStyle) -> &'static str {
    match style {
        MapStyle::Balanced => "Balanced",
        MapStyle::Random => "Random",
    }
}

fn style_id(style: MapStyle) -> &'static str {
    match style {
        MapStyle::Balanced => "map-balanced",
        MapStyle::Random => "map-random",
    }
}
