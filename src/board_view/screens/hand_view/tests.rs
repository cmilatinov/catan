use calyx_engine::ui::{PaintCommand, Theme, UiInput, UiRuntime};
use egui::Color32;

use super::super::super::hand::{layout, numbered};
use super::super::super::style::{CARD_ART_TINT, CARD_FRAME};
use super::super::hand_area;
use super::*;

/// The most a channel may be off, as the HUD does not use a plain power of the color.
const TOLERANCE: u8 = 6;

/// A see-through color as the HUD paints it: each channel is its share of the blend.
fn painted(color: UiColor) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a)
}

#[test]
fn a_solid_card_keeps_its_colors() {
    assert_eq!(faded(CARD_FRAME, 1.0), CARD_FRAME);
}

#[test]
fn a_fading_card_never_brightens_the_table() {
    for step in 1..10 {
        let opacity = step as f32 / 10.0;
        for color in [CARD_ART_TINT, CARD_FRAME] {
            let shown = painted(faded(color, opacity));
            let share = f32::from(color.r) * opacity;
            assert!(
                shown.r().abs_diff(share.round() as u8) <= TOLERANCE,
                "{color:?} at {opacity} paints {shown:?}"
            );
        }
    }
}

/// The sizes the pictures of a resting hand of `count` cards are drawn at.
fn drawn_sizes(viewport: UiRect, count: usize) -> Vec<UiSize> {
    let faces = std::iter::repeat_n(CardFace::Resource(Resource::Brick), count);
    let placed = layout(&numbered(faces), hand_area(viewport), None).cards;
    let cards: Vec<DrawnCard> = placed
        .iter()
        .map(|card| DrawnCard {
            face: card.id.face,
            pose: card.pose(),
            scale: 1.0,
            selected: false,
            dimmed: false,
            opacity: 1.0,
        })
        .collect();
    let mut ui = UiArena::default();
    let root = hand(&mut ui, viewport, &cards);
    let input = UiInput::default();
    let frame = UiRuntime::default().frame(&ui, root, viewport, input, &Theme::default());
    let size = |command| match command {
        PaintCommand::Image { rect, .. } => Some(rect.size()),
        _ => None,
    };
    frame.paint_commands.into_iter().filter_map(size).collect()
}

#[test]
fn every_card_of_a_hand_is_drawn_as_big_however_many_there_are() {
    for (width, height) in [(1280.0, 720.0), (1920.0, 1080.0), (1024.0, 768.0)] {
        let viewport = UiRect::from_min_size(UiPoint::ZERO, UiSize::new(width, height));
        let alone = drawn_sizes(viewport, 1)[0];
        for count in [7, 12, 25] {
            let sizes = drawn_sizes(viewport, count);
            assert_eq!(sizes.len(), count);
            for size in sizes {
                assert!((size.width - alone.width).abs() < 0.01, "{count} cards");
                assert!((size.height - alone.height).abs() < 0.01, "{count} cards");
            }
        }
    }
}
