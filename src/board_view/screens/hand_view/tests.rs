use egui::Color32;

use super::super::super::style::{CARD_ART_TINT, CARD_FRAME};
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
