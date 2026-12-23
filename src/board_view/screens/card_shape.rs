//! The rounded shape every card is drawn in: its frame, and the lines around it. The UI turns
//! straight edges with a tilted node but not round corners, so the corners are made of points.
//!
//! The cards of a fan lie on an arc, so the corner of a covered card would stick out a little
//! past the top edge of the card over it. The shape is cut along that edge.

use std::f32::consts::FRAC_PI_2;

use calyx_engine::ui::{
    Border, LayoutNode, PaintCommand, Style, UiColor, UiPoint, UiRect, UiSize, UiWidget,
};

use super::super::hand::{centre, CardPose, DrawnCard};

/// The radius of a card's corners, as a share of its width.
const CORNER: f32 = 0.065;
/// How far inside the card its art starts, as a share of its width: enough for the rounded
/// corners to take in the square ones of the art.
const ART_INSET: f32 = 0.02;
/// The straight pieces each corner is made of.
const CORNER_STEPS: usize = 10;

/// The most of a card that a cut takes off, as a share of its height. A card that sticks out
/// further, such as a raised one, is meant to.
const DEEPEST_CUT: f32 = 0.02;

/// The top edge of a card lying over another, which it is cut along. Both the point on the edge
/// and the upwards normal are seen from the cut card: from its middle, and turned with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cut {
    at: UiPoint,
    up: UiPoint,
}

impl Cut {
    /// The cut `over` makes in `card`, if it lies over a part of it.
    fn of(card: CardPose, over: CardPose) -> Option<Self> {
        let (middle, over_middle) = (centre(card.rect), centre(over.rect));
        let apart = UiPoint::new(over_middle.x - middle.x, over_middle.y - middle.y);
        if apart.x.abs() >= card.rect.width() {
            return None;
        }
        let up = turned(UiPoint::new(0.0, -1.0), over.rotation);
        let half = over.rect.height() * 0.5;
        let edge = UiPoint::new(apart.x + up.x * half, apart.y + up.y * half);
        Some(Self {
            at: turned(edge, -card.rotation),
            up: turned(up, -card.rotation),
        })
    }

    /// The cuts the cards `over` make in `card`.
    pub(super) fn all(card: CardPose, over: &[DrawnCard]) -> Vec<Self> {
        let over = over.iter().filter_map(|other| Self::of(card, other.pose));
        over.collect()
    }

    /// How far `point` of the card at `rect` is past the edge.
    fn past(&self, rect: UiRect, point: UiPoint) -> f32 {
        let middle = centre(rect);
        let (x, y) = (
            point.x - middle.x - self.at.x,
            point.y - middle.y - self.at.y,
        );
        x * self.up.x + y * self.up.y
    }

    /// The outline `points` of the card at `rect` without what is past the edge.
    fn apply(&self, rect: UiRect, points: Vec<UiPoint>) -> Vec<UiPoint> {
        let past = |point: &UiPoint| self.past(rect, *point);
        let deepest = points.iter().map(past).fold(0.0, f32::max);
        if deepest <= 0.0 || deepest > rect.height() * DEEPEST_CUT {
            return points;
        }
        let next = points.iter().cycle().skip(1);
        let mut kept = Vec::with_capacity(points.len() + 1);
        for (&from, &to) in points.iter().zip(next) {
            let (before, after) = (past(&from), past(&to));
            if before <= 0.0 {
                kept.push(from);
            }
            if (before <= 0.0) != (after <= 0.0) {
                let along = before / (before - after);
                kept.push(UiPoint::new(
                    from.x + (to.x - from.x) * along,
                    from.y + (to.y - from.y) * along,
                ));
            }
        }
        kept
    }
}

/// `vector` turned clockwise by `angle`.
fn turned(vector: UiPoint, angle: f32) -> UiPoint {
    let (sin, cos) = angle.sin_cos();
    UiPoint::new(
        vector.x * cos - vector.y * sin,
        vector.x * sin + vector.y * cos,
    )
}

/// How a card's shape is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Look {
    /// Filled with a color.
    Filled(UiColor),
    /// A line along the edge.
    Edged(Border),
}

/// A card's shape over its whole node.
pub(super) struct CardShape {
    pub(super) look: Look,
    pub(super) cuts: Vec<Cut>,
}

impl From<Look> for CardShape {
    fn from(look: Look) -> Self {
        Self {
            look,
            cuts: Vec::new(),
        }
    }
}

impl UiWidget for CardShape {
    fn default_size(&self, _style: &Style, max: UiSize) -> UiSize {
        max
    }

    fn paint(&self, node: &LayoutNode, commands: &mut Vec<PaintCommand>) {
        let cut = |points, cut: &Cut| cut.apply(node.rect, points);
        let points = self.cuts.iter().fold(outline(node.rect), cut);
        match self.look {
            Look::Filled(color) => commands.push(PaintCommand::FillPolygon { points, color }),
            Look::Edged(border) => commands.extend(edges(&points, border)),
        }
    }
}

/// The radius of the corners of a card `width` wide.
pub(super) fn corner_radius(width: f32) -> f32 {
    width * CORNER
}

/// Where the art goes in the card at `rect`, inside its frame.
pub(super) fn art_area(rect: UiRect) -> UiRect {
    let inset = rect.width() * ART_INSET;
    UiRect {
        min: UiPoint::new(rect.min.x + inset, rect.min.y + inset),
        max: UiPoint::new(rect.max.x - inset, rect.max.y - inset),
    }
}

/// The points around the card at `rect`, clockwise from the left end of its top left corner.
fn outline(rect: UiRect) -> Vec<UiPoint> {
    let radius = corner_radius(rect.width());
    let (left, right) = (rect.min.x + radius, rect.max.x - radius);
    let (top, bottom) = (rect.min.y + radius, rect.max.y - radius);
    let centers = [(left, top), (right, top), (right, bottom), (left, bottom)];
    let corner = |(turn, (x, y)): (usize, (f32, f32))| {
        (0..=CORNER_STEPS).map(move |step| {
            let along = step as f32 / CORNER_STEPS as f32;
            let (sin, cos) = ((turn as f32 + along) * FRAC_PI_2).sin_cos();
            UiPoint::new(x - cos * radius, y - sin * radius)
        })
    };
    centers.into_iter().enumerate().flat_map(corner).collect()
}

/// A line between each two neighbors of `points`, and from the last back to the first.
fn edges(points: &[UiPoint], border: Border) -> impl Iterator<Item = PaintCommand> + '_ {
    let next = points.iter().cycle().skip(1);
    points
        .iter()
        .zip(next)
        .map(move |(&start, &end)| PaintCommand::Line {
            start,
            end,
            color: border.color,
            width: border.width,
        })
}

#[cfg(test)]
mod tests {
    use super::super::super::hand::{layout, numbered, CardFace, HandLayout};
    use super::super::hand_area;
    use super::*;
    use crate::rules::Resource;

    fn hand_of(count: usize) -> HandLayout {
        let viewport = UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1920.0, 1080.0));
        let faces = std::iter::repeat_n(CardFace::Resource(Resource::Brick), count);
        layout(&numbered(faces), hand_area(viewport), None)
    }

    #[test]
    fn a_covered_card_never_sticks_out_past_the_card_over_it() {
        for count in [2, 7, 14, 25] {
            let cards = hand_of(count).cards;
            for pair in cards.windows(2) {
                let (card, over) = (pair[0].pose(), pair[1].pose());
                let cut = Cut::of(card, over).expect("they overlap");
                let past = |points: &[UiPoint]| {
                    let past = points.iter().map(|point| cut.past(card.rect, *point));
                    past.fold(f32::MIN, f32::max)
                };
                let whole = outline(card.rect);
                assert!(past(&whole) > 0.1, "{count} cards need no cut");
                assert!(past(&cut.apply(card.rect, whole)) < 0.01, "{count} cards");
            }
        }
    }

    #[test]
    fn a_raised_card_is_left_whole() {
        let cards = hand_of(5).cards;
        let (mut card, over) = (cards[1].pose(), cards[2].pose());
        card.rect.min.y -= 42.0;
        card.rect.max.y -= 42.0;
        let cut = Cut::of(card, over).expect("they overlap");
        let whole = outline(card.rect);
        assert_eq!(cut.apply(card.rect, whole.clone()), whole);
    }

    fn card() -> UiRect {
        UiRect::from_min_size(UiPoint::new(30.0, 50.0), UiSize::new(100.0, 117.0))
    }

    #[test]
    fn the_outline_touches_every_side_of_the_card_and_never_leaves_it() {
        let (card, points) = (card(), outline(card()));
        let reaches = |value: fn(&UiPoint) -> f32, side: f32| {
            points
                .iter()
                .any(|point| (value(point) - side).abs() < 1e-3)
        };
        assert!(reaches(|point| point.x, card.min.x) && reaches(|point| point.x, card.max.x));
        assert!(reaches(|point| point.y, card.min.y) && reaches(|point| point.y, card.max.y));
        for point in &points {
            assert!(point.x > card.min.x - 1e-3 && point.x < card.max.x + 1e-3);
            assert!(point.y > card.min.y - 1e-3 && point.y < card.max.y + 1e-3);
        }
    }

    #[test]
    fn the_corners_take_in_the_square_corners_of_the_art() {
        let (card, art) = (card(), art_area(card()));
        let radius = corner_radius(card.width());
        let center = UiPoint::new(card.min.x + radius, card.min.y + radius);
        let reach = (center.x - art.min.x).hypot(center.y - art.min.y);
        assert!(reach <= radius, "{reach} of {radius}");
    }

    #[test]
    fn the_line_around_a_card_is_closed() {
        let points = outline(card());
        let lines: Vec<_> = edges(&points, Border::solid(UiColor::WHITE, 1.0)).collect();
        assert_eq!(lines.len(), points.len());
        let ends = |line: &PaintCommand| match line {
            PaintCommand::Line { start, end, .. } => (*start, *end),
            other => panic!("{other:?}"),
        };
        for pair in lines.windows(2) {
            assert_eq!(ends(&pair[0]).1, ends(&pair[1]).0);
        }
        assert_eq!(ends(&lines[lines.len() - 1]).1, ends(&lines[0]).0);
    }
}
