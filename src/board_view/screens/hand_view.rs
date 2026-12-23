//! Draws the hand's cards: each with its art, tilted and stacked, dimmed while it cannot be
//! played and see-through as it leaves for the table.

use calyx_engine::ui::{
    Border, EdgeInsets, PointerEvents, StylePatch, UiArena, UiColor, UiLength, UiNodeHandle,
    UiPoint, UiRect, UiSize, UiTransform,
};

use crate::rules::{DevelopmentCard, Knight, Resource};

use super::super::hand::{CardFace, DrawnCard};
use super::super::style::{
    BORDER, BORDER_WIDTH, CARD_ART_TINT, CARD_DIMMED_TINT, CARD_FRAME, CARD_SELECTED,
    CARD_SELECTED_WIDTH,
};

/// Where the card sits in its art texture, which is square with the card in the middle:
/// the card's share of the texture's width and height.
const ART_CARD_WIDTH: f32 = 848.0 / 1024.0;
const ART_CARD_HEIGHT: f32 = 993.0 / 1024.0;

/// The exponent that turns a stored color into linear light.
const GAMMA: f32 = 2.2;

/// The hand as a full-viewport layer, cards back to front.
pub(in super::super) fn hand(
    ui: &mut UiArena,
    viewport: UiRect,
    cards: &[DrawnCard],
) -> UiNodeHandle {
    let root = ui
        .stack()
        .width(ui, UiLength::Px(viewport.width()))
        .height(ui, UiLength::Px(viewport.height()))
        .pointer_events(ui, PointerEvents::None);
    for card in cards {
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
fn selected_outline(ui: &mut UiArena, card: &DrawnCard) -> UiNodeHandle {
    let width = CARD_SELECTED_WIDTH * card.scale;
    let rect = card.pose.rect;
    let size = UiSize::new(rect.width() + width, rect.height() + width);
    tilted(ui, card, centred(rect, size)).style(
        ui,
        StylePatch {
            border: Some(Border::solid(faded(CARD_SELECTED, card.opacity), width)),
            ..Default::default()
        },
    )
}

/// The card's square of frame color, which fills the rounded corners of its art.
fn card_back(ui: &mut UiArena, card: &DrawnCard) -> UiNodeHandle {
    let frame = if card.dimmed {
        dimmed(CARD_FRAME)
    } else {
        CARD_FRAME
    };
    tilted(ui, card, card.pose.rect).style(
        ui,
        StylePatch {
            background: Some(faded(frame, card.opacity)),
            ..Default::default()
        },
    )
}

/// The thin border around a card.
fn card_edge(ui: &mut UiArena, card: &DrawnCard) -> UiNodeHandle {
    tilted(ui, card, card.pose.rect).style(
        ui,
        StylePatch {
            border: Some(Border::solid(faded(BORDER, card.opacity), BORDER_WIDTH)),
            ..Default::default()
        },
    )
}

/// `color` as the dimmed tint shows it, which multiplies the art's colors.
fn dimmed(color: UiColor) -> UiColor {
    let channel = |value: u8, tint: u8| (u32::from(value) * u32::from(tint) / 255) as u8;
    UiColor::rgba(
        channel(color.r, CARD_DIMMED_TINT.r),
        channel(color.g, CARD_DIMMED_TINT.g),
        channel(color.b, CARD_DIMMED_TINT.b),
        color.a,
    )
}

/// `color` made see-through. The HUD scales a see-through color in linear light but blends
/// it as stored, which brightens it, so it is darkened here by as much.
pub(super) fn faded(color: UiColor, opacity: f32) -> UiColor {
    let shade = opacity.powf(1.0 - 1.0 / GAMMA);
    let channel = |value: u8| (f32::from(value) * shade).round() as u8;
    UiColor::rgba(
        channel(color.r),
        channel(color.g),
        channel(color.b),
        color.a,
    )
    .with_alpha(opacity)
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

/// The art of a development card. The faces are plain pictures in `assets`,
/// whether supplied or rendered by `tools/art/cards`.
fn development_art(card: DevelopmentCard) -> &'static str {
    match card {
        DevelopmentCard::Knight(Knight::Officer) => "card_knight",
        DevelopmentCard::Knight(Knight::Cowboy) => "card_knight_cowboy",
        DevelopmentCard::Knight(Knight::Soldier) => "card_knight_soldier",
        DevelopmentCard::RoadBuilding => "card_road_building",
        DevelopmentCard::YearOfPlenty => "card_year_of_plenty",
        DevelopmentCard::Monopoly => "card_monopoly",
        DevelopmentCard::VictoryPoint => "card_victory_point",
    }
}

/// A card drawn from its art texture, which reaches past the card on every side.
fn card_node(ui: &mut UiArena, card: &DrawnCard) -> UiNodeHandle {
    let texture_rect = art_rect(card.pose.rect);
    let size = texture_rect.size();
    let node = tilted(ui, card, texture_rect);
    let tint = if card.dimmed {
        CARD_DIMMED_TINT
    } else {
        CARD_ART_TINT
    };
    let image = ui
        .image(art(card.face))
        .width(ui, UiLength::Px(size.width))
        .height(ui, UiLength::Px(size.height))
        .style(
            ui,
            StylePatch {
                text_color: Some(faded(tint, card.opacity)),
                pointer_events: Some(PointerEvents::None),
                ..Default::default()
            },
        );
    node.child(ui, image)
}

/// A stack over `rect`, a part of `card`, with the card's tilt.
fn tilted(ui: &mut UiArena, card: &DrawnCard, rect: UiRect) -> UiNodeHandle {
    let node = ui.stack();
    placed(ui, node, rect).style(
        ui,
        StylePatch {
            transform: Some(UiTransform {
                rotate_z: card.pose.rotation,
                ..UiTransform::default()
            }),
            ..Default::default()
        },
    )
}

/// `node` sized to `rect` and placed at its top left, relative to its parent, without
/// taking pointer events: the layout hit-tests the hand itself. The UI shrinks a node to the
/// room its margins leave it, so the negative ones keep a card whole that hangs over the
/// screen's edge, as the outer cards of a large hand do.
fn placed(ui: &mut UiArena, node: UiNodeHandle, rect: UiRect) -> UiNodeHandle {
    node.margin(
        ui,
        EdgeInsets {
            left: rect.min.x,
            top: rect.min.y,
            right: -rect.max.x,
            bottom: -rect.max.y,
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

#[cfg(test)]
mod tests;
