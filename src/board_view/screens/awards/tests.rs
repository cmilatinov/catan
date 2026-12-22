use super::*;
use crate::rules::{PlayerColour, Seed};

fn new_game() -> GameState {
    let colours = [PlayerColour::Red, PlayerColour::Blue, PlayerColour::Green];
    GameState::new(&colours, Seed(7)).expect("three distinct colours")
}

#[test]
fn a_new_game_has_both_awards_unclaimed() {
    let state = new_game();
    for award in Award::ALL {
        assert_eq!(
            award.standing(&state),
            Standing {
                holder: None,
                count: 0
            }
        );
    }
    let road = Award::LongestRoad.summary(Award::LongestRoad.standing(&state), None);
    assert_eq!(road, "Longest Road · unclaimed · needs Road 5");
    let army = Award::LargestArmy.summary(Award::LargestArmy.standing(&state), None);
    assert_eq!(army, "Largest Army · unclaimed · needs Knights 3");
}

#[test]
fn a_held_award_names_the_holder_count_and_points() {
    let state = new_game();
    let standing = Standing {
        holder: Some(PlayerId::from_index(1)),
        count: 6,
    };
    assert_eq!(
        Award::LongestRoad.summary(standing, Some(&state.players()[1])),
        "Longest Road · Player 2 · Blue · Road 6 · +2 pts"
    );
    let standing = Standing {
        holder: Some(PlayerId::from_index(0)),
        count: 3,
    };
    assert_eq!(
        Award::LargestArmy.summary(standing, Some(&state.players()[0])),
        "Largest Army · Player 1 · Red · Knights 3 · +2 pts"
    );
}

#[test]
fn counts_start_at_zero_for_every_player() {
    let state = new_game();
    for index in 0..state.players().len() {
        let player = PlayerId::from_index(index);
        assert_eq!(Award::LongestRoad.count(&state, player), 0);
        assert_eq!(Award::LargestArmy.count(&state, player), 0);
    }
}
