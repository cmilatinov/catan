//! The chat at the bottom left, above the control hints: the newest entries over the field a
//! message is typed in. It is higher while it is open.

use std::sync::{Arc, Mutex, PoisonError};

use calyx_engine::ui::{ScrollArea, TextField, UiArena, UiNodeHandle, UiPoint, UiRect, UiSize};

use crate::online::MESSAGE_MAX_CHARS;
use crate::rules::GameState;

use super::super::chat::{Chat, Entry, Part, Tone, CHAT_INPUT};
use super::super::style::{
    color_swatch, TextStyle, BORDER_MUTED, CAPTION, CAPTION_NAME, FOREGROUND, HINT,
    MUTED_FOREGROUND,
};
use super::{hud_scale, line, roll_chart, scaled, turn, Screen, BUTTON_HEIGHT, MARGIN};

/// The chat's size, in HUD units. It is lower where the scoreboard and the chart of the rolls
/// leave less room.
const WIDTH: f32 = 330.0;
const CLOSED_HEIGHT: f32 = 170.0;
const OPEN_HEIGHT: f32 = 460.0;
const LEAST_HEIGHT: f32 = 110.0;
/// The space to the hints below and to the panels above.
const GAP: f32 = 8.0;
const PADDING: f32 = 10.0;
const INNER_WIDTH: f32 = WIDTH - 2.0 * PADDING;
const FIELD_HEIGHT: f32 = 34.0;
const LINE_HEIGHT: f32 = 19.0;
/// The space between two entries.
const ENTRY_GAP: f32 = 3.0;
/// The area the open chat's log scrolls in.
const LOG: &str = "catan-chat-log";
/// The width of the log's scrollbar, which lies in the padding beside the text.
const BAR_WIDTH: f32 = 4.0;
/// How strong the bar is while the pointer is elsewhere.
const BAR_ALPHA: f32 = 0.55;
/// The space between the scrollbar and the edge of the chat.
const BAR_GAP: f32 = 3.0;
/// The keys that open the chat, from left to right in its empty field.
const KEYS: [&str; 2] = ["Enter", "T"];
const KEY_HEIGHT: f32 = 20.0;
const KEY_PADDING: f32 = 6.0;
const KEY_GAP: f32 = 6.0;

/// A stretch of a line in one look, `left` units into it.
#[derive(Clone, Debug, PartialEq)]
struct Segment {
    text: String,
    tone: Tone,
    left: f32,
    width: f32,
}

impl Segment {
    fn right(&self) -> f32 {
        self.left + self.width
    }
}

type TextLine = Vec<Segment>;

/// The lines an entry wrapped to when it was last drawn. Wrapping measures every word, which
/// takes too long to do for a whole log in every frame. It says nothing about the entry, so
/// all are equal.
#[derive(Debug, Default)]
pub(in super::super) struct Wrapping {
    last: Mutex<Option<Wrapped>>,
}

#[derive(Clone, Debug)]
struct Wrapped {
    measure: Measure,
    lines: Arc<Vec<TextLine>>,
}

/// What the width of a text depends on: the screen's scale, and the width of a sample, which
/// changes with the pixel density of the display.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Measure {
    scale: f32,
    sample: f32,
}

impl Measure {
    fn of(screen: &Screen<'_>) -> Self {
        Self {
            scale: screen.scale,
            sample: screen.text_width("Sample", CAPTION),
        }
    }
}

impl Clone for Wrapping {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for Wrapping {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for Wrapping {}

impl Wrapping {
    /// The lines from the last time, or those of `wrap` if `measure` changed since.
    fn lines(&self, measure: Measure, wrap: impl FnOnce() -> Vec<TextLine>) -> Arc<Vec<TextLine>> {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(last) = last.as_ref().filter(|last| last.measure == measure) {
            return last.lines.clone();
        }
        let lines = Arc::new(wrap());
        *last = Some(Wrapped {
            measure,
            lines: lines.clone(),
        });
        lines
    }
}

/// Where the chat is in `viewport`: under the scoreboard and the `chart` of the rolls if that
/// is open, and higher while the chat is `open`.
pub(super) fn chat_rect(viewport: UiRect, state: &GameState, chart: bool, open: bool) -> UiRect {
    let scale = hud_scale(viewport);
    let above = roll_chart::bottom(viewport, state, chart) / scale + GAP;
    let bottom = turn::hint_corner(viewport).y - BUTTON_HEIGHT - GAP;
    let wanted = if open { OPEN_HEIGHT } else { CLOSED_HEIGHT };
    let height = wanted.min(bottom - above).max(LEAST_HEIGHT);
    let min = UiPoint::new(MARGIN, bottom - height);
    scaled(
        UiRect::from_min_size(min, UiSize::new(WIDTH, height)),
        scale,
    )
}

/// The chat drawn over `rect`.
pub(super) fn view(ui: &mut UiArena, viewport: UiRect, rect: UiRect, chat: &Chat) -> UiNodeHandle {
    let scale = hud_scale(viewport);
    let mut screen = Screen::new(ui, viewport, (rect.min.x, rect.min.y), scale);
    let height = rect.height() / scale;
    screen.frame(WIDTH, height);
    let field_top = height - PADDING - FIELD_HEIGHT;
    let bottom = field_top - PADDING * 0.5;
    if chat.is_open() {
        log(&mut screen, chat, bottom);
    } else {
        newest(&mut screen, chat, bottom);
    }
    let field = TextField::new(CHAT_INPUT, chat.draft())
        .placeholder("Chat")
        .max_chars(MESSAGE_MAX_CHARS);
    screen.text_field([PADDING, field_top, INNER_WIDTH, FIELD_HEIGHT], field);
    if !chat.is_open() && chat.draft().is_empty() {
        keys(&mut screen, field_top);
    }
    screen.root
}

/// The newest entries from `bottom` up, as many lines as fit below the top padding.
fn newest(screen: &mut Screen<'_>, chat: &Chat, bottom: f32) {
    let mut top = bottom;
    for entry in chat.entries().rev() {
        for line in wrapped(screen, entry).iter().rev() {
            top -= LINE_HEIGHT;
            if top < PADDING * 0.5 {
                return;
            }
            draw(screen, line, PADDING, top);
        }
        top -= ENTRY_GAP;
    }
}

/// Every entry in an area that ends at `bottom` and scrolls, with its bar beside the text.
fn log(screen: &mut Screen<'_>, chat: &Chat, bottom: f32) {
    let measure = Measure::of(screen);
    let entries: Vec<_> = chat
        .entries()
        .map(|entry| entry.wrapping.lines(measure, || wrapped(screen, entry)))
        .collect();
    let lines = entries.iter().map(|lines| lines.len()).sum::<usize>() as f32;
    let gaps = entries.len().saturating_sub(1) as f32;
    let height = lines * LINE_HEIGHT + gaps * ENTRY_GAP;
    let top = PADDING * 0.5;
    let area = ScrollArea::new(LOG)
        .stick_to_end()
        .bar_color(MUTED_FOREGROUND.with_alpha(BAR_ALPHA));
    let rect = [PADDING, top, WIDTH - PADDING - BAR_GAP, bottom - top];
    screen.scroll_area(rect, area, BAR_WIDTH, height, |content| {
        let mut top = 0.0;
        for lines in &entries {
            for line in lines.iter() {
                draw(content, line, 0.0, top);
                top += LINE_HEIGHT;
            }
            top += ENTRY_GAP;
        }
    });
}

/// Draws `line` at `left` and `top`.
fn draw(screen: &mut Screen<'_>, line: &TextLine, left: f32, top: f32) {
    for segment in line {
        let rect = [left + segment.left, top, segment.width, LINE_HEIGHT];
        screen.text(rect, segment.text.as_str(), look(segment.tone));
    }
}

/// The keys that open the chat, at the right end of its field at `top`.
fn keys(screen: &mut Screen<'_>, top: f32) {
    let mut right = WIDTH - PADDING - KEY_GAP;
    for key in KEYS.into_iter().rev() {
        let width = screen.text_width(key, HINT) + 2.0 * KEY_PADDING;
        let top = top + (FIELD_HEIGHT - KEY_HEIGHT) * 0.5;
        let rect = [right - width, top, width, KEY_HEIGHT];
        screen.outline(rect, BORDER_MUTED);
        screen.centred_text(rect, key, HINT);
        right -= width + KEY_GAP;
    }
}

fn look(tone: Tone) -> TextStyle {
    match tone {
        Tone::Player { color } => CAPTION_NAME.colored(color_swatch(color)),
        Tone::Said => CAPTION.colored(FOREGROUND),
        Tone::Action => CAPTION,
    }
}

/// `entry` over as many lines as it takes.
fn wrapped(screen: &Screen<'_>, entry: &Entry) -> Vec<TextLine> {
    let mut lines = vec![TextLine::new()];
    let mut after_space = false;
    for part in &entry.parts {
        for (index, word) in part.text.split_whitespace().enumerate() {
            let spaced = index > 0 || after_space || part.text.starts_with(' ');
            let style = look(part.tone);
            let (size, width) = (style.size * screen.scale, INNER_WIDTH * screen.scale);
            let pieces = line::wrap(screen.ui, style.font, size, word, width);
            for (index, piece) in pieces.iter().enumerate() {
                push_word(screen, &mut lines, part, piece, spaced && index == 0);
            }
        }
        after_space = part.text.ends_with(' ');
    }
    lines
}

/// Adds `word` of `part` to the last of `lines`, or to a new one where it does not fit. A word
/// that is not `spaced`, such as the colon after a name, takes the word before it along.
fn push_word(
    screen: &Screen<'_>,
    lines: &mut Vec<TextLine>,
    part: &Part,
    word: &str,
    spaced: bool,
) {
    let style = look(part.tone);
    let line = lines.last_mut().expect("an entry has a line");
    let space = if spaced && !line.is_empty() { " " } else { "" };
    if let Some(last) = line.last_mut().filter(|last| last.tone == part.tone) {
        let longer = format!("{}{space}{word}", last.text);
        let width = screen.text_width(&longer, style);
        if last.left + width <= INNER_WIDTH {
            last.text = longer;
            last.width = width;
            return;
        }
    } else {
        let text = format!("{space}{word}");
        let left = line.last().map_or(0.0, Segment::right);
        let width = screen.text_width(&text, style);
        if left + width <= INNER_WIDTH || line.is_empty() {
            line.push(Segment {
                text,
                tone: part.tone,
                left,
                width,
            });
            return;
        }
    }
    let width = screen.text_width(word, style);
    let mut next = TextLine::new();
    if !spaced {
        next.extend(take_last_word(screen, line, INNER_WIDTH - width));
    }
    next.push(Segment {
        text: word.to_owned(),
        tone: part.tone,
        left: next.last().map_or(0.0, Segment::right),
        width,
    });
    lines.push(next);
}

/// Takes the last word off `line`, for the start of the next one. It stays if it is alone in its
/// segment or wider than `most`.
fn take_last_word(screen: &Screen<'_>, line: &mut TextLine, most: f32) -> Option<Segment> {
    let last = line.last_mut()?;
    let style = look(last.tone);
    let (kept, word) = last.text.rsplit_once(' ')?;
    let width = screen.text_width(word, style);
    if kept.is_empty() || width > most {
        return None;
    }
    let taken = Segment {
        text: word.to_owned(),
        tone: last.tone,
        left: 0.0,
        width,
    };
    last.text = kept.to_owned();
    last.width = screen.text_width(&last.text, style);
    Some(taken)
}

#[cfg(test)]
mod tests;
