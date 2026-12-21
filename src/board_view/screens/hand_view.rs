//! Draws the hand's layout: each card with its art, tilted and stacked as the layout
//! places it.

use calyx_engine::ui::{
    Border, CornerRadius, EdgeInsets, PointerEvents, StylePatch, UiArena, UiLength, UiNodeHandle,
    UiPoint, UiRect, UiSize, UiTransform,
};

use crate::rules::{DevelopmentCard, Resource};

use super::super::development::card_name;
use super::super::hand::{CardFace, CardPlacement, HandLayout};
use super::super::style::{
    card_colour, radius, CARD_ART_TINT, CARD_FRAME, CARD_NAME, CARD_SELECTED, CARD_SELECTED_WIDTH,
};

/// Where the card sits in its art texture, which is square with the card in the middle:
/// the card's share of the texture's width and height.
const ART_CARD_WIDTH: f32 = 848.0 / 1024.0;
const ART_CARD_HEIGHT: f32 = 993.0 / 1024.0;

/// The placeholder face's proportions, as shares of the card's width and height.
const FRAME_INSET: f32 = 0.07;
const ILLUSTRATION_HEIGHT: f32 = 0.66;
const NAME_TOP: f32 = 0.78;
/// The placeholder name's size per pixel of card height.
const NAME_SIZE: f32 = 0.075;

/// The hand as a full-viewport layer, cards back to front.
pub(in super::super) fn hand(
    ui: &mut UiArena,
    viewport: UiRect,
    layout: &HandLayout,
) -> UiNodeHandle {
    let root = ui
        .stack()
        .width(ui, UiLength::Px(viewport.width()))
        .height(ui, UiLength::Px(viewport.height()))
        .pointer_events(ui, PointerEvents::None);
    for card in layout.paint_order() {
        let node = card_node(ui, card);
        root.child(ui, node);
        if card.selected {
            let outline = selected_outline(ui, card);
            root.child(ui, outline);
        }
    }
    root
}

/// The gold outline around a card selected for a dialog, tilted with the card.
fn selected_outline(ui: &mut UiArena, card: &CardPlacement) -> UiNodeHandle {
    let scale = card.rect.height() / card.slot.height();
    let width = CARD_SELECTED_WIDTH * scale;
    let size = UiSize::new(card.rect.width() + width, card.rect.height() + width);
    tilted(ui, centred(card.rect, size), card.rotation).style(
        ui,
        StylePatch {
            border: Some(Border::solid(CARD_SELECTED, width)),
            radius: Some(CornerRadius::all(radius::CARD * scale)),
            ..Default::default()
        },
    )
}

/// The texture key of a card's art, for the cards that have art.
fn art(face: CardFace) -> Option<&'static str> {
    match face {
        CardFace::Resource(resource) => Some(resource_art(resource)),
        CardFace::Development(DevelopmentCard::Knight) => Some("card_knight"),
        CardFace::Development(_) => None,
    }
}

pub(super) fn resource_art(resource: Resource) -> &'static str {
    match resource {
        Resource::Wood => "card_forest",
        Resource::Wheat => "card_wheat",
        Resource::Sheep => "card_sheep",
        Resource::Brick => "card_brick",
        Resource::Stone => "card_stone",
    }
}

fn card_node(ui: &mut UiArena, card: &CardPlacement) -> UiNodeHandle {
    match (art(card.id.face), card.id.face) {
        (Some(texture), _) => art_card(ui, card, texture),
        (None, CardFace::Development(development)) => placeholder_card(ui, card, development),
        (None, CardFace::Resource(_)) => unreachable!("every resource card has art"),
    }
}

/// A card drawn from its art texture, which reaches past the card on every side.
fn art_card(ui: &mut UiArena, card: &CardPlacement, texture: &str) -> UiNodeHandle {
    let texture_rect = art_rect(card.rect);
    let size = texture_rect.size();
    let node = tilted(ui, texture_rect, card.rotation);
    let image = ui
        .image(texture)
        .width(ui, UiLength::Px(size.width))
        .height(ui, UiLength::Px(size.height))
        .style(
            ui,
            StylePatch {
                text_color: Some(CARD_ART_TINT),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    node.child(ui, image)
}

/// A development card without art yet: the card frame, an illustration area in the
/// card's colour and its name.
fn placeholder_card(
    ui: &mut UiArena,
    card: &CardPlacement,
    development: DevelopmentCard,
) -> UiNodeHandle {
    let rect = card.rect;
    let node = tilted(ui, rect, card.rotation).style(
        ui,
        StylePatch {
            background: Some(CARD_FRAME),
            ..Default::default()
        },
    );
    let inset = FRAME_INSET * rect.width();
    let illustration = UiRect::from_min_size(
        UiPoint::new(inset, inset),
        UiSize::new(
            rect.width() - 2.0 * inset,
            rect.height() * ILLUSTRATION_HEIGHT,
        ),
    );
    let area = fill(ui, illustration, card_colour(development));
    let name_rect = UiRect::from_min_size(
        UiPoint::new(inset, rect.height() * NAME_TOP),
        UiSize::new(rect.width() - 2.0 * inset, rect.height() * (1.0 - NAME_TOP)),
    );
    let name = ui.text(card_name(development));
    let name = placed(ui, name, name_rect).style(
        ui,
        StylePatch {
            text_color: Some(CARD_NAME.colour),
            font_size: Some(rect.height() * NAME_SIZE),
            ..Default::default()
        },
    );
    node.child(ui, area).child(ui, name)
}

/// A stack over `rect`, tilted clockwise by `rotation` radians about its centre.
fn tilted(ui: &mut UiArena, rect: UiRect, rotation: f32) -> UiNodeHandle {
    let node = ui.stack();
    placed(ui, node, rect).style(
        ui,
        StylePatch {
            transform: Some(UiTransform {
                rotate_z: rotation,
                ..UiTransform::default()
            }),
            ..Default::default()
        },
    )
}

/// A coloured box over `rect`, relative to its parent.
fn fill(ui: &mut UiArena, rect: UiRect, colour: calyx_engine::ui::UiColor) -> UiNodeHandle {
    let node = ui.sized_box();
    placed(ui, node, rect).style(
        ui,
        StylePatch {
            background: Some(colour),
            ..Default::default()
        },
    )
}

/// `node` sized to `rect` and placed at its top left, relative to its parent, without
/// taking pointer events: the layout hit-tests the hand itself.
fn placed(ui: &mut UiArena, node: UiNodeHandle, rect: UiRect) -> UiNodeHandle {
    node.margin(
        ui,
        EdgeInsets {
            left: rect.min.x,
            top: rect.min.y,
            ..EdgeInsets::ZERO
        },
    )
    .width(ui, UiLength::Px(rect.width()))
    .height(ui, UiLength::Px(rect.height()))
    .pointer_events(ui, PointerEvents::None)
}

/// Where a card's art texture is drawn so the card in it fills `card`: the texture reaches
/// past the card on every side.
pub(super) fn art_rect(card: UiRect) -> UiRect {
    let size = UiSize::new(
        card.width() / ART_CARD_WIDTH,
        card.height() / ART_CARD_HEIGHT,
    );
    centred(card, size)
}

/// A rect of `size` with the same centre as `rect`.
fn centred(rect: UiRect, size: UiSize) -> UiRect {
    let min = UiPoint::new(
        (rect.min.x + rect.max.x - size.width) * 0.5,
        (rect.min.y + rect.max.y - size.height) * 0.5,
    );
    UiRect::from_min_size(min, size)
}
