use egui::Color32;

use super::super::super::style::{CARD_ART_TINT, CARD_FRAME};
use super::*;

/// The most a channel may be off, as the HUD does not use a plain power of the colour.
const TOLERANCE: u8 = 6;

/// A see-through colour as the HUD paints it: each channel is its share of the blend.
fn painted(colour: UiColor) -> Color32 {
    Color32::from_rgba_unmultiplied(colour.r, colour.g, colour.b, colour.a)
}

#[test]
fn a_solid_card_keeps_its_colours() {
    assert_eq!(faded(CARD_FRAME, 1.0), CARD_FRAME);
}

#[test]
fn a_fading_card_never_brightens_the_table() {
    for step in 1..10 {
        let opacity = step as f32 / 10.0;
        for colour in [CARD_ART_TINT, CARD_FRAME] {
            let shown = painted(faded(colour, opacity));
            let share = f32::from(colour.r) * opacity;
            assert!(
                shown.r().abs_diff(share.round() as u8) <= TOLERANCE,
                "{colour:?} at {opacity} paints {shown:?}"
            );
        }
    }
}
