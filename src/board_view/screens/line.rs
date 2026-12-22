//! One line of HUD text, set against an edge or the middle of its node and cut short with
//! an ellipsis when it does not fit.

use calyx_engine::ui::{
    LayoutNode, PaintCommand, Style, TextAnchor, TextLabel, UiFont, UiPoint, UiSize, UiWidget,
};

/// Which part of its node a line is set against. Every line is centred vertically.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Align {
    Left,
    Centre,
    Right,
}

/// A line of text in its node's text colour and font size.
pub(super) struct Line {
    pub(super) text: String,
    pub(super) align: Align,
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
        commands.push(PaintCommand::Label(TextLabel {
            position: UiPoint::new(x, (rect.min.y + rect.max.y) * 0.5),
            text: self.text.clone(),
            font: UiFont::Bold,
            font_size: node.style.font_size,
            scale: 1.0,
            color: node.style.text_color.with_alpha(node.style.opacity),
            anchor,
            max_width: Some(rect.width()),
            outline: None,
        }));
    }
}

/// How wide `text` is at `font_size` in the HUD's font, rounded up by a few percent. The
/// engine only measures text as it paints it, so a box that fits its text is sized from
/// this.
pub(super) fn estimated_width(text: &str, font_size: f32) -> f32 {
    text.chars().map(character_width).sum::<f32>() * font_size
}

/// How wide `character` is in Barlow Bold, in font sizes, by its kind.
fn character_width(character: char) -> f32 {
    match character {
        'i' | 'j' | 'l' | 'I' | ' ' | '·' | ',' | '.' => 0.27,
        'f' | 'r' | 't' | '1' => 0.39,
        'm' | 'w' | 'M' | 'W' => 0.84,
        _ => 0.58,
    }
}
