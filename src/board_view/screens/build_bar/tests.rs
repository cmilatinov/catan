use super::*;
use crate::board_view::test_games::{after_setup, play_until};
use crate::rules::Phase;

/// A game in its main phase, with the active player's hand set to `hand`.
fn main_phase_with(hand: ResourceCounts) -> GameState {
    let mut state = play_until(after_setup(7), |state| state.phase() == Phase::Main)
        .expect("a main phase within 500 turns");
    let player = state.active_player();
    state.clear_hand(player);
    state.deal_resources(player, &hand);
    state
}

#[test]
fn each_cost_shows_one_icon_per_card() {
    assert_eq!(
        cost_cards(&CITY_COST),
        vec![
            Resource::Wheat,
            Resource::Wheat,
            Resource::Stone,
            Resource::Stone,
            Resource::Stone
        ]
    );
    for item in BarItem::ALL {
        let cost = item.cost();
        assert_eq!(cost_cards(&cost).len(), cost.total() as usize);
    }
}

#[test]
fn pieces_use_the_icon_in_the_players_colour() {
    assert_eq!(
        BarItem::Piece(Placement::Settlement).icon(PlayerColour::Blue),
        "icons/settlement_blue"
    );
    assert_eq!(
        BarItem::DevelopmentCard.icon(PlayerColour::Red),
        "icons/development_card"
    );
}

#[test]
fn only_what_the_hand_affords_is_available() {
    let state = main_phase_with(ROAD_COST);
    assert!(BarItem::Piece(Placement::Road).available(&state));
    assert!(!BarItem::Piece(Placement::City).available(&state));
    assert!(!BarItem::DevelopmentCard.available(&state));

    let state = main_phase_with(DEVELOPMENT_COST);
    assert!(BarItem::DevelopmentCard.available(&state));
    assert!(!BarItem::Piece(Placement::Road).available(&state));
}

#[test]
fn nothing_is_available_before_the_roll() {
    let mut state = after_setup(7);
    let player = state.active_player();
    state.clear_hand(player);
    state.deal_resources(player, &ResourceCounts::uniform(5));
    assert!(BarItem::ALL.into_iter().all(|item| !item.available(&state)));
}

#[test]
fn used_up_pieces_are_not_available() {
    let mut state = main_phase_with(ResourceCounts::uniform(5));
    assert!(BarItem::Piece(Placement::Road).available(&state));
    let player = state.active_player();
    state.set_pieces(
        player,
        crate::rules::Pieces {
            roads: 0,
            ..state.player(player).pieces
        },
    );
    assert_eq!(BarItem::Piece(Placement::Road).left(&state), 0);
    assert!(!BarItem::Piece(Placement::Road).available(&state));
}

#[test]
fn the_bar_fits_four_tiles() {
    let origin = UiPoint::new(16.0, 0.0);
    let last = tile_rect(origin, BarItem::ALL.len() - 1);
    assert_eq!(last.max.x, origin.x + WIDTH);
    assert_eq!(last.height(), HEIGHT);
}
