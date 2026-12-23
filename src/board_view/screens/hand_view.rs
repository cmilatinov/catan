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
use super::card_shape::{art_area, CardShape, Cut, Look};

/// The width and height of every card's art texture, in pixels.
const TEXTURE_SIDE: f32 = 1024.0;

/// Where a card sits in its art texture, in pixels.
struct ArtCard {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

/// Most of the cards.
const ART_CARD: ArtCard = ArtCard {
    left: 86.0,
    top: 15.0,
    width: 852.0,
    height: 994.0,
};
/// The sheep, which is narrower and off to the right.
const SHEEP_CARD: ArtCard = ArtCard {
    left: 107.0,
    top: 18.0,
    width: 828.0,
    height: 994.0,
};
/// The cowboy and the soldier, which are a little larger.
const LARGE_CARD: ArtCard = ArtCard {
    left: 84.0,
    top: 13.0,
    width: 856.0,
    height: 998.0,
};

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
    for (index, card) in cards.iter().enumerate() {
        let cuts = Cut::all(card.pose, &cards[index + 1..]);
        let nodes = [
            card_back(ui, card, cuts.clone()),
            card_node(ui, card),
            card_edge(ui, card, cuts),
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
    let border = Border::solid(faded(CARD_SELECTED, card.opacity), width);
    let outline = CardShape::from(Look::Edged(border));
    shaped(ui, card, centred(rect, size), outline)
}

/// The card's frame, which its art lies in.
fn card_back(ui: &mut UiArena, card: &DrawnCard, cuts: Vec<Cut>) -> UiNodeHandle {
    let frame = if card.dimmed {
        dimmed(CARD_FRAME)
    } else {
        CARD_FRAME
    };
    let look = Look::Filled(faded(frame, card.opacity));
    shaped(ui, card, card.pose.rect, CardShape { look, cuts })
}

/// The thin border around a card.
fn card_edge(ui: &mut UiArena, card: &DrawnCard, cuts: Vec<Cut>) -> UiNodeHandle {
    let border = Border::solid(faded(BORDER, card.opacity), BORDER_WIDTH);
    let look = Look::Edged(border);
    shaped(ui, card, card.pose.rect, CardShape { look, cuts })
}

/// `shape` over `rect`, a part of `card`, with the card's tilt.
fn shaped(ui: &mut UiArena, card: &DrawnCard, rect: UiRect, shape: CardShape) -> UiNodeHandle {
    let node = tilted(ui, card, rect);
    let shape = ui
        .alloc_node(shape)
        .width(ui, UiLength::Px(rect.width()))
        .height(ui, UiLength::Px(rect.height()))
        .pointer_events(ui, PointerEvents::None);
    node.child(ui, shape)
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

/// Where the card of `face` sits in its art texture.
fn art_card(face: CardFace) -> ArtCard {
    match face {
        CardFace::Resource(Resource::Sheep) => SHEEP_CARD,
        CardFace::Development(DevelopmentCard::Knight(Knight::Cowboy | Knight::Soldier)) => {
            LARGE_CARD
        }
        CardFace::Resource(_) | CardFace::Development(_) => ART_CARD,
    }
}

/// A card drawn from its art texture, which reaches past the card on every side.
fn card_node(ui: &mut UiArena, card: &DrawnCard) -> UiNodeHandle {
    let texture_rect = art_rect(card.face, card.pose.rect);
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

/// Where the art texture of `face` is drawn so the card in it lies in the frame of the card at
/// `card`: the texture reaches past the card on every side.
pub(super) fn art_rect(face: CardFace, card: UiRect) -> UiRect {
    let (area, art) = (art_area(card), art_card(face));
    let (across, down) = (area.width() / art.width, area.height() / art.height);
    let min = UiPoint::new(area.min.x - art.left * across, area.min.y - art.top * down);
    UiRect::from_min_size(min, UiSize::new(TEXTURE_SIDE * across, TEXTURE_SIDE * down))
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
