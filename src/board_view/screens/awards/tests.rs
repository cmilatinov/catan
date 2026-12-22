use super::*;
use crate::board_view::test_games::after_setup;
use crate::rules::{PlayerColour, Seed};

fn new_game() -> GameState {
    let colours = [PlayerColour::Red, PlayerColour::Blue, PlayerColour::Green];
    GameState::new(&colours, Seed(7)).expect("three distinct colours")
}

#[test]
fn nobody_holds_an_award_in_a_new_game() {
    let state = new_game();
    for seat in 0..state.players().len() {
        let player = PlayerId::from_index(seat);
        assert!(Award::held_by(&state, player).is_empty());
    }
}

#[test]
fn an_unclaimed_award_says_what_it_takes() {
    let state = after_setup(7);
    let player = PlayerId::from_index(0);
    assert_eq!(Award::LongestRoad.standing(&state, player), "1 · needs 5");
    assert_eq!(Award::LargestArmy.standing(&state, player), "0 · needs 3");
}

#[test]
fn only_the_holders_row_shows_the_points() {
    let holder = PlayerId::from_index(1);
    let other = PlayerId::from_index(0);
    let count = 6;
    assert_eq!(
        Award::LongestRoad.describe(count, Some(holder), holder),
        "6 · +2 points"
    );
    assert_eq!(Award::LongestRoad.describe(count, Some(holder), other), "6");
}
