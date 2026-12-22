//! Draws the hand's layout: each card with its art, tilted and stacked as the layout
//! places it, and dimmed while it cannot be played.

use calyx_engine::ui::{
    Border, EdgeInsets, PointerEvents, StylePatch, UiArena, UiColor, UiLength, UiNodeHandle,
    UiPoint, UiRect, UiSize, UiTransform,
};

use crate::rules::{DevelopmentCard, Resource};

use super::super::hand::{CardFace, CardPlacement, HandLayout};
use super::super::style::{
    CARD_ART_TINT, CARD_DIMMED_TINT, CARD_FRAME, CARD_SELECTED, CARD_SELECTED_WIDTH, EDGE,
    EDGE_WIDTH,
};

/// Where the card sits in its art texture, which is square with the card in the middle:
/// the card's share of the texture's width and height.
const ART_CARD_WIDTH: f32 = 848.0 / 1024.0;
const ART_CARD_HEIGHT: f32 = 993.0 / 1024.0;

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
        let nodes = [
            card_back(ui, card),
            card_node(ui, card),
            card_edge(ui, card),
        ];
        root.children(ui, nodes);
        if card.selected {
            let outline = selected_outline(ui, card);
            root.child(ui, outline);
        }
    }
    root
}

/// The outline around a card selected for a dialog, tilted with the card.
fn selected_outline(ui: &mut UiArena, card: &CardPlacement) -> UiNodeHandle {
    let scale = card.rect.height() / card.slot.height();
    let width = CARD_SELECTED_WIDTH * scale;
    let size = UiSize::new(card.rect.width() + width, card.rect.height() + width);
    tilted(ui, centred(card.rect, size), card.rotation).style(
        ui,
        StylePatch {
            border: Some(Border::solid(CARD_SELECTED, width)),
            ..Default::default()
        },
    )
}

/// The card's square of frame colour, which fills the rounded corners of its art.
fn card_back(ui: &mut UiArena, card: &CardPlacement) -> UiNodeHandle {
    let background = Some(if card.dimmed {
        dimmed(CARD_FRAME)
    } else {
        CARD_FRAME
    });
    tilted(ui, card.rect, card.rotation).style(
        ui,
        StylePatch {
            background,
            ..Default::default()
        },
    )
}

/// The thin border around a card.
fn card_edge(ui: &mut UiArena, card: &CardPlacement) -> UiNodeHandle {
    tilted(ui, card.rect, card.rotation).style(
        ui,
        StylePatch {
            border: Some(Border::solid(EDGE, EDGE_WIDTH)),
            ..Default::default()
        },
    )
}

/// `colour` as the dimmed tint shows it, which multiplies the art's colours.
fn dimmed(colour: UiColor) -> UiColor {
    let channel = |value: u8, tint: u8| (u32::from(value) * u32::from(tint) / 255) as u8;
    UiColor::rgba(
        channel(colour.r, CARD_DIMMED_TINT.r),
        channel(colour.g, CARD_DIMMED_TINT.g),
        channel(colour.b, CARD_DIMMED_TINT.b),
        colour.a,
    )
}

/// The texture key of a card's art.
fn art(face: CardFace) -> &'static str {
    match face {
        CardFace::Resource(resource) => resource_art(resource),
        CardFace::Development(card) => development_art(card),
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

/// The art of a development card. Every card but the knight has a placeholder face on
/// the knight card's frame, written by the `card_faces` example, until real art replaces
/// the file.
fn development_art(card: DevelopmentCard) -> &'static str {
    match card {
        DevelopmentCard::Knight => "card_knight",
        DevelopmentCard::RoadBuilding => "card_road_building",
        DevelopmentCard::YearOfPlenty => "card_year_of_plenty",
        DevelopmentCard::Monopoly => "card_monopoly",
        DevelopmentCard::VictoryPoint => "card_victory_point",
    }
}

/// A card drawn from its art texture, which reaches past the card on every side.
fn card_node(ui: &mut UiArena, card: &CardPlacement) -> UiNodeHandle {
    let texture_rect = art_rect(card.rect);
    let size = texture_rect.size();
    let node = tilted(ui, texture_rect, card.rotation);
    let tint = if card.dimmed {
        CARD_DIMMED_TINT
    } else {
        CARD_ART_TINT
    };
    let image = ui
        .image(art(card.id.face))
        .width(ui, UiLength::Px(size.width))
        .height(ui, UiLength::Px(size.height))
        .style(
            ui,
            StylePatch {
                text_color: Some(tint),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    node.child(ui, image)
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
