//! HUD text set against an edge or the middle of its node. Text too long for its box is drawn
//! smaller, and over several lines where the box is high enough, so all of it shows.

use calyx_engine::ui::{
    LayoutNode, PaintCommand, Style, TextAnchor, TextLabel, UiContext, UiFont, UiPoint, UiSize,
    UiWidget,
};

/// The height of a line, as a share of its font size.
const LINE_HEIGHT: f32 = 1.15;
/// The smallest share of its size that text shrinks to before it goes over several lines.
const FIRST_SHRINK: f32 = 0.8;
/// The smallest share of its size that text shrinks to at all.
const LAST_SHRINK: f32 = 0.6;
const SHRINK_STEP: f32 = 0.05;

/// Which part of its node text is set against. It is always centred vertically.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Align {
    Left,
    Centre,
    Right,
}

/// Text in its node's text color and font size, drawn in `font`.
pub(super) struct Line {
    pub(super) font: UiFont,
    pub(super) lines: Vec<String>,
    pub(super) align: Align,
}

/// How a text fits a box: its lines, and the font size they are drawn at.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fitted {
    pub(super) lines: Vec<String>,
    pub(super) size: f32,
}

/// `text` in `font` at `size`, or as much smaller as it takes to fit in `room`.
pub(super) fn fit(ui: &UiContext, font: UiFont, size: f32, text: &str, room: UiSize) -> Fitted {
    let width = |size: f32| ui.measure_text(font, size, text).width;
    let one_line = shrinking(1.0, FIRST_SHRINK).find(|share| width(size * share) <= room.width);
    if let Some(share) = one_line {
        return Fitted {
            lines: vec![text.to_owned()],
            size: size * share,
        };
    }
    let mut fitted = Fitted {
        lines: Vec::new(),
        size,
    };
    for share in shrinking(1.0, LAST_SHRINK) {
        fitted.size = size * share;
        fitted.lines = wrap(ui, font, fitted.size, text, room.width);
        let most = (room.height / (fitted.size * LINE_HEIGHT)).max(1.0);
        if fitted.lines.len() <= most as usize {
            return fitted;
        }
    }
    let most = (room.height / (fitted.size * LINE_HEIGHT)).max(1.0) as usize;
    let rest = fitted.lines.split_off(most - 1);
    fitted.lines.push(rest.join(" "));
    fitted
}

/// The shares from `first` down to `last`.
fn shrinking(first: f32, last: f32) -> impl Iterator<Item = f32> {
    let steps = ((first - last) / SHRINK_STEP).round() as u32;
    (0..=steps).map(move |step| first - SHRINK_STEP * step as f32)
}

/// `text` over as many lines as it takes at `width`. A word longer than a line goes over
/// several.
pub(super) fn wrap(ui: &UiContext, font: UiFont, size: f32, text: &str, width: f32) -> Vec<String> {
    let fits = |line: &str| ui.measure_text(font, size, line).width <= width;
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let longer = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if fits(&longer) {
            line = longer;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        for character in word.chars() {
            line.push(character);
            if !fits(&line) && line.chars().count() > 1 {
                line.pop();
                lines.push(std::mem::replace(&mut line, character.to_string()));
            }
        }
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

/// How high `text` is in `font` at `size` over the lines it takes at `width`.
pub(super) fn height(ui: &UiContext, font: UiFont, size: f32, text: &str, width: f32) -> f32 {
    wrap(ui, font, size, text, width).len() as f32 * size * LINE_HEIGHT
}

impl UiWidget for Line {
    fn default_size(&self, style: &Style, max: UiSize) -> UiSize {
        UiSize::new(max.width, style.font_size)
    }

    fn paint(&self, node: &LayoutNode, commands: &mut Vec<PaintCommand>) {
        let rect = node.content_rect;
        let (x, anchor) = match self.align {
            Align::Left => (rect.min.x, TextAnchor::CenterLeft),
            Align::Centre => ((rect.min.x + rect.max.x) * 0.5, TextAnchor::Center),
            Align::Right => (rect.max.x, TextAnchor::CenterRight),
        };
        let step = node.style.font_size * LINE_HEIGHT;
        let middle = (rect.min.y + rect.max.y) * 0.5;
        let first = middle - step * (self.lines.len() as f32 - 1.0) * 0.5;
        for (index, line) in self.lines.iter().enumerate() {
            commands.push(PaintCommand::Label(TextLabel {
                position: UiPoint::new(x, first + step * index as f32),
                text: line.clone(),
                font: self.font,
                font_size: node.style.font_size,
                scale: 1.0,
                color: node.style.text_color.with_alpha(node.style.opacity),
                anchor,
                // A pixel more than the box, so rounding never cuts text that was measured to fit.
                max_width: Some(rect.width() + 1.0),
                outline: None,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: f32 = 16.0;

    fn fitted(text: &str, width: f32, height: f32) -> Fitted {
        let ui = UiContext::default();
        fit(&ui, UiFont::Medium, SIZE, text, UiSize::new(width, height))
    }

    #[test]
    fn text_with_room_keeps_its_size() {
        let short = fitted("Ann", 200.0, 24.0);
        assert_eq!(short.lines, ["Ann"]);
        assert_eq!(short.size, SIZE);
    }

    #[test]
    fn text_a_little_too_long_shrinks_on_one_line() {
        let wide = UiContext::default().measure_text(UiFont::Medium, SIZE, "Alexandra the Great");
        let shrunk = fitted("Alexandra the Great", wide.width * 0.9, 24.0);
        assert_eq!(shrunk.lines.len(), 1);
        assert!(shrunk.size < SIZE && shrunk.size >= SIZE * FIRST_SHRINK);
    }

    #[test]
    fn long_text_goes_over_lines_that_fit_the_box_whole() {
        let ui = UiContext::default();
        for text in ["Alexandra ".repeat(5), "Bartholomew".repeat(5)] {
            let fitted = fitted(&text, 228.0, 36.0);
            assert!(fitted.lines.len() > 1);
            assert!(fitted.lines.len() as f32 * fitted.size * LINE_HEIGHT <= 36.0);
            for line in &fitted.lines {
                assert!(ui.measure_text(UiFont::Medium, fitted.size, line).width <= 228.0);
            }
            let letters = |text: &str| text.replace(' ', "");
            assert_eq!(letters(&fitted.lines.concat()), letters(&text));
        }
    }
}
