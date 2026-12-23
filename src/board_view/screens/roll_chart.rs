//! The rolls of the game so far: a small button under the scoreboard, and the bar chart of
//! the dice totals that it opens and closes below it. The chart keeps clear of the hand and of
//! an open dialog.

use calyx_engine::ui::{UiArena, UiColor, UiNodeHandle, UiPoint, UiRect, UiSize};

use crate::rules::{Dice, GameState};

use super::super::style::{
    BORDER_MUTED, CAPTION, CHART_BAR, CHART_EXPECTED, FOREGROUND, MUTED_FOREGROUND, NOTE, PRIMARY,
    TITLE,
};
use super::super::trade_tabs;
use super::{hud_scale, scoreboard_rect, Align, Screen};

/// The button that opens and closes the chart.
pub(in super::super) const TOGGLE_ROLLS: &str = "catan-toggle-rolls";

/// The space between the scoreboard, the icon and the chart, in HUD units.
const GAP: f32 = 8.0;
const ICON_SIZE: f32 = 32.0;
const ICON_BAR_WIDTH: f32 = 4.0;
const ICON_BAR_GAP: f32 = 2.0;
/// The heights of the icon's bars, from left to right.
const ICON_BARS: [f32; 3] = [8.0, 16.0, 11.0];

/// How much bigger than the rest of the HUD the chart is drawn, so its counts read easily.
const ZOOM: f32 = 1.45;
/// The chart's size, which [`ZOOM`] then enlarges.
const WIDTH: f32 = 220.0;
const HEIGHT: f32 = 204.0;
const PADDING: f32 = 12.0;
const INNER_WIDTH: f32 = WIDTH - 2.0 * PADDING;
const LINE_HEIGHT: f32 = 24.0;
/// The height of a count, a total under its bar and the key.
const CAPTION_HEIGHT: f32 = 18.0;
/// The line the bars stand on, and how high above it the highest reaches.
const BASELINE: f32 = 148.0;
const PLOT_HEIGHT: f32 = 84.0;
const BASELINE_WIDTH: f32 = 1.0;
const BAR_WIDTH: f32 = 8.0;
/// The bar of the expected count, which shows on both sides of the bar before it.
const EXPECTED_WIDTH: f32 = 14.0;
const KEY_TOP: f32 = 174.0;
const KEY_SIZE: f32 = 8.0;
const KEY_GAP: f32 = 6.0;
/// The count the plot has room for at least, so the first bars start small.
const FEWEST_COUNT: f32 = 4.0;

/// What the chart shows of one total.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bar {
    total: u32,
    count: u32,
    /// How often fair dice show the total on average in as many rolls.
    expected: f32,
    /// Whether the last roll showed this total.
    last: bool,
}

impl Bar {
    /// The count its higher bar reaches: rolled or expected.
    fn top(&self) -> f32 {
        self.expected.max(self.count as f32)
    }
}

/// The bars from the lowest total up.
fn bars(state: &GameState) -> Vec<Bar> {
    let counts = state.roll_counts();
    let last = state.last_roll().map(Dice::total);
    let bar = |total, count| Bar {
        total,
        count,
        expected: counts.expected(total),
        last: last == Some(total),
    };
    let rolled = counts.iter();
    rolled.map(|roll| bar(roll.total, roll.count)).collect()
}

/// Where the icon is in `viewport`: under the scoreboard, level with its left edge.
pub(super) fn icon_rect(viewport: UiRect, state: &GameState) -> UiRect {
    let scale = hud_scale(viewport);
    let scores = scoreboard_rect(viewport, state);
    let min = UiPoint::new(scores.min.x, scores.max.y + GAP * scale);
    UiRect::from_min_size(min, UiSize::new(ICON_SIZE * scale, ICON_SIZE * scale))
}

/// Where the chart is in `viewport`: under its icon. In a small window it shrinks beside an
/// open dialog, so it covers none of it.
fn chart_rect(viewport: UiRect, state: &GameState, dialog_open: bool) -> UiRect {
    let gap = GAP * hud_scale(viewport);
    let icon = icon_rect(viewport, state);
    let min = UiPoint::new(icon.min.x, icon.max.y + gap);
    let largest = hud_scale(viewport) * ZOOM;
    let scale = if dialog_open {
        let room = trade_tabs::leftmost_edge(viewport, state) - gap - min.x;
        largest.min(room / WIDTH)
    } else {
        largest
    };
    UiRect::from_min_size(min, UiSize::new(WIDTH * scale, HEIGHT * scale))
}

/// Where the icon ends in `viewport`, or the chart below it if that is `open`.
pub(super) fn bottom(viewport: UiRect, state: &GameState, open: bool) -> f32 {
    if open {
        chart_rect(viewport, state, false).max.y
    } else {
        icon_rect(viewport, state).max.y
    }
}

/// Whether `point` is over the open chart. Without a dialog it covers the most.
pub(super) fn chart_at(viewport: UiRect, state: &GameState, point: UiPoint) -> bool {
    chart_rect(viewport, state, false).contains(point)
}

/// The button, outlined while the chart is `open`.
pub(super) fn icon(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    open: bool,
) -> UiNodeHandle {
    let at = icon_rect(viewport, state).min;
    let mut screen = Screen::new(ui, viewport, (at.x, at.y), hud_scale(viewport));
    let size = UiSize::new(ICON_SIZE, ICON_SIZE);
    let button = UiRect::from_min_size(UiPoint::ZERO, size);
    screen.tile(button, Some(TOGGLE_ROLLS), open);
    let mark = if open { FOREGROUND } else { MUTED_FOREGROUND };
    let step = ICON_BAR_WIDTH + ICON_BAR_GAP;
    let left = (ICON_SIZE - step * ICON_BARS.len() as f32 + ICON_BAR_GAP) * 0.5;
    let bottom = ICON_SIZE - (ICON_SIZE - ICON_BARS[1]) * 0.5;
    for (index, height) in ICON_BARS.into_iter().enumerate() {
        let x = left + step * index as f32;
        screen.panel([x, bottom - height, ICON_BAR_WIDTH, height], mark);
    }
    screen.root
}

/// The chart as a full-viewport layer that takes no pointer events.
pub(super) fn chart(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    dialog_open: bool,
) -> UiNodeHandle {
    let rect = chart_rect(viewport, state, dialog_open);
    let origin = (rect.min.x, rect.min.y);
    let mut screen = Screen::new(ui, viewport, origin, rect.width() / WIDTH);
    screen.frame(WIDTH, HEIGHT);
    let title = [PADDING, PADDING, INNER_WIDTH, LINE_HEIGHT];
    screen.text(title, "Dice rolls", TITLE);
    plot(&mut screen, &bars(state));
    match state.last_roll() {
        Some(last) => {
            let rolls = rolls_label(state.roll_counts().rolls());
            screen.aligned_text(title, rolls, NOTE, Align::Right);
            key(&mut screen, last);
        }
        None => {
            let middle = [PADDING, BASELINE - PLOT_HEIGHT, INNER_WIDTH, PLOT_HEIGHT];
            screen.centred_text(middle, "No rolls yet", NOTE);
        }
    }
    screen.root
}

fn rolls_label(rolls: u32) -> String {
    match rolls {
        1 => "1 roll".to_owned(),
        _ => format!("{rolls} rolls"),
    }
}

/// The bars, each with its count above it, over their totals.
fn plot(screen: &mut Screen<'_>, bars: &[Bar]) {
    let highest = bars.iter().map(Bar::top).fold(FEWEST_COUNT, f32::max);
    let unit = PLOT_HEIGHT / highest;
    let column = INNER_WIDTH / bars.len() as f32;
    for (index, bar) in bars.iter().enumerate() {
        let left = PADDING + column * index as f32;
        let mut stand = |width: f32, count: f32, color: UiColor| {
            let height = unit * count;
            let x = left + (column - width) * 0.5;
            screen.panel([x, BASELINE - height, width, height], color);
        };
        stand(EXPECTED_WIDTH, bar.expected, CHART_EXPECTED);
        let color = if bar.last { PRIMARY } else { CHART_BAR };
        stand(BAR_WIDTH, bar.count as f32, color);
        if bar.count > 0 {
            let top = BASELINE - unit * bar.count as f32 - CAPTION_HEIGHT;
            let above = [left, top, column, CAPTION_HEIGHT];
            screen.centred_text(above, bar.count.to_string(), CAPTION.colored(FOREGROUND));
        }
        let below = [left, BASELINE + 2.0, column, CAPTION_HEIGHT];
        screen.centred_text(below, bar.total.to_string(), CAPTION);
    }
    let line = [PADDING, BASELINE, INNER_WIDTH, BASELINE_WIDTH];
    screen.panel(line, BORDER_MUTED);
}

/// Says which bar is the last roll's and what the wide bars mean.
fn key(screen: &mut Screen<'_>, last: Dice) {
    key_entry(screen, 0.0, PRIMARY, format!("Last: {}", last.total()));
    key_entry(
        screen,
        INNER_WIDTH * 0.5,
        CHART_EXPECTED,
        "Expected".to_owned(),
    );
}

fn key_entry(screen: &mut Screen<'_>, x: f32, color: UiColor, text: String) {
    let left = PADDING + x;
    let swatch_top = KEY_TOP + (CAPTION_HEIGHT - KEY_SIZE) * 0.5;
    screen.panel([left, swatch_top, KEY_SIZE, KEY_SIZE], color);
    let text_left = left + KEY_SIZE + KEY_GAP;
    let width = INNER_WIDTH * 0.5 - KEY_SIZE - KEY_GAP;
    screen.text([text_left, KEY_TOP, width, CAPTION_HEIGHT], text, CAPTION);
}

#[cfg(test)]
mod tests;
