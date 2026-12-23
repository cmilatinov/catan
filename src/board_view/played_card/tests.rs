use super::*;
use crate::board_view::test_games::{after_setup, play_until};
use crate::rules::{Action, GameState, Knight, Phase, Resource, ResourceCounts};

const ANN: PlayerId = PlayerId(0);
const BOB: PlayerId = PlayerId(1);
const FRAME: f32 = 1.0 / 60.0;

fn viewport() -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1920.0, 1080.0))
}

fn knight(player: PlayerId) -> Play {
    Play {
        player,
        card: DevelopmentCard::Knight(Knight::Officer),
    }
}

/// How long each of the players in `cards` is shown, in order.
fn seconds_shown(cards: &mut PlayedCards) -> Vec<(PlayerId, f32)> {
    let mut shown: Vec<(PlayerId, f32)> = Vec::new();
    while let Some(reveal) = cards.shown() {
        let player = reveal.play.player;
        match shown.last_mut() {
            Some((last, seconds)) if *last == player => *seconds += FRAME,
            _ => shown.push((player, FRAME)),
        }
        cards.advance(FRAME);
    }
    shown
}

/// The plays told of when the active player of [`full_hand`] applies `action`.
fn plays(action: impl Fn(PlayerId) -> Action) -> Vec<Play> {
    let mut state = full_hand();
    let player = state.active_player();
    let events = state.apply(&action(player)).expect("a legal play");
    events.iter().filter_map(Play::of).collect()
}

#[test]
fn every_card_that_can_be_played_is_shown() {
    let player = full_hand().active_player();
    let shown = |card| vec![Play { player, card }];
    let plenty = ResourceCounts {
        wood: 2,
        ..ResourceCounts::default()
    };
    assert_eq!(
        plays(|player| Action::play_knight(player, Knight::Officer)),
        shown(DevelopmentCard::Knight(Knight::Officer))
    );
    assert_eq!(
        plays(Action::play_road_building),
        shown(DevelopmentCard::RoadBuilding)
    );
    assert_eq!(
        plays(|player| { Action::play_year_of_plenty(player, plenty) }),
        shown(DevelopmentCard::YearOfPlenty)
    );
    assert_eq!(
        plays(|player| { Action::play_monopoly(player, Resource::Wood) }),
        shown(DevelopmentCard::Monopoly)
    );
}

#[test]
fn a_bought_card_and_the_effects_of_a_play_are_not_shown() {
    let quiet = [
        Event::DevelopmentCardBought { player: ANN },
        Event::LargestArmyChanged { holder: ANN },
        Event::MonopolyCardsTaken {
            player: ANN,
            victim: BOB,
            resource: Resource::Wood,
            count: 3,
        },
        Event::GameWon {
            player: ANN,
            points: 10,
        },
    ];
    assert!(quiet.iter().all(|event| Play::of(event).is_none()));
}

#[test]
fn a_card_shows_for_two_seconds_and_a_bit() {
    let mut cards = PlayedCards::default();
    cards.show(knight(ANN), None);
    let shown = seconds_shown(&mut cards);
    assert_eq!(shown.len(), 1);
    assert!((2.2..2.5).contains(&shown[0].1), "{shown:?}");
    assert!(cards.is_empty());
}

#[test]
fn plays_in_a_row_show_one_after_the_other() {
    let mut cards = PlayedCards::default();
    cards.show(knight(ANN), None);
    cards.show(knight(BOB), None);
    let shown = seconds_shown(&mut cards);
    let players: Vec<PlayerId> = shown.iter().map(|&(player, _)| player).collect();
    assert_eq!(players, [ANN, BOB]);
    assert!((1.3..1.6).contains(&shown[0].1), "{shown:?}");
    assert!((2.2..2.5).contains(&shown[1].1), "{shown:?}");
}

#[test]
fn a_slow_frame_does_not_skip_a_card() {
    let mut cards = PlayedCards::default();
    cards.show(knight(ANN), None);
    cards.advance(10.0);
    let reveal = cards.shown().expect("the card is still to be seen");
    assert_eq!(reveal.stage, Stage::Resting);
}

fn hand_pose() -> CardPose {
    CardPose {
        rect: UiRect::from_min_size(UiPoint::new(900.0, 700.0), UiSize::new(145.0, 170.0)),
        rotation: 0.2,
    }
}

/// The largest distance between the edges of two rects.
fn apart(one: UiRect, other: UiRect) -> f32 {
    let edges = |rect: UiRect| [rect.min.x, rect.min.y, rect.max.x, rect.max.y];
    let gaps = edges(one).into_iter().zip(edges(other));
    gaps.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

#[test]
fn a_card_goes_from_the_hand_to_its_rest_and_leaves_without_a_jump() {
    let from = hand_pose();
    let mut cards = PlayedCards::default();
    cards.show(knight(ANN), Some(from));
    let mut last = from;
    let first = cards.shown().expect("just shown").pose(viewport(), from);
    assert!(apart(first.rect, from.rect) < 1.0);
    while let Some(reveal) = cards.shown() {
        let pose = reveal.pose(viewport(), from);
        assert!(apart(pose.rect, last.rect) < 90.0, "{last:?} to {pose:?}");
        if reveal.stage == Stage::Resting {
            assert_eq!(pose.rect, rest_rect(viewport()));
            assert_eq!(reveal.opacity(), 1.0);
            assert_eq!(reveal.caption_opacity(), 1.0);
        }
        last = pose;
        cards.advance(FRAME);
    }
    assert!(last.rect.height() < 0.6 * rest_rect(viewport()).height());
}

/// A game after its first turn whose active player rolled and holds a card of every kind.
pub(super) fn full_hand() -> GameState {
    let later = |state: &GameState| state.turn_number() > 0 && state.phase() == Phase::Main;
    let mut state = play_until(after_setup(7), later).expect("a second turn");
    let player = state.active_player();
    for card in [
        DevelopmentCard::Knight(Knight::Officer),
        DevelopmentCard::RoadBuilding,
        DevelopmentCard::YearOfPlenty,
        DevelopmentCard::Monopoly,
        DevelopmentCard::VictoryPoint,
    ] {
        state.deal_development_card(player, card, 0);
    }
    state
}

/// The hand keeps the knights that were not played, and everyone sees the one that was.
#[test]
fn the_knight_that_was_played_is_the_one_that_shows() {
    for knight in Knight::ALL {
        let mut state = full_hand();
        let player = state.active_player();
        for other in [Knight::Cowboy, Knight::Soldier] {
            state.deal_development_card(player, DevelopmentCard::Knight(other), 0);
        }
        let events = state
            .apply(&Action::play_knight(player, knight))
            .expect("a legal play");
        let card = DevelopmentCard::Knight(knight);
        let shown: Vec<Play> = events.iter().filter_map(Play::of).collect();
        assert_eq!(shown, [Play { player, card }]);
        let held = state.development_cards(player);
        let knights: Vec<Knight> = Knight::ALL
            .into_iter()
            .filter(|&left| {
                let card = DevelopmentCard::Knight(left);
                held.iter().any(|held| held.card == card)
            })
            .collect();
        assert!(knights.len() == 2 && !knights.contains(&knight));
    }
}
