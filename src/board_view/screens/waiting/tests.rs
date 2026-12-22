use super::*;
use crate::board_view::test_games::{after_setup, play_until};
use crate::rules::{Action, PlayerColour, ResourceCounts, Seat, Seed};

#[test]
fn the_note_names_who_the_game_waits_for() {
    let seats = [
        ("Ann", PlayerColour::Red),
        ("Bob", PlayerColour::Blue),
        ("Cleo", PlayerColour::Green),
    ]
    .map(|(name, colour)| Seat {
        name: name.to_owned(),
        colour,
    });
    let state = GameState::with_seats(&seats, Seed(7)).unwrap();
    assert_eq!(note(&state, false), "Waiting for Ann to place a settlement");
}

#[test]
fn the_note_follows_the_dice_and_the_answers_to_a_trade() {
    let mut state = after_setup(7);
    assert_eq!(note(&state, false), "Waiting for Player 1 to roll");
    assert_eq!(note(&state, true), "Player 1 rolls…");
    state = play_until(state, |state| state.phase() == Phase::Main).unwrap();
    let proposer = state.active_player();
    let hand = state.player(proposer).hand;
    let held = |held| {
        crate::rules::Resource::ALL
            .into_iter()
            .find(|&resource| (hand.get(resource) > 0) == held)
            .expect("the hand holds some resources and misses others")
    };
    let mut give = ResourceCounts::default();
    give.add(held(true), 1);
    let mut want = ResourceCounts::default();
    want.add(held(false), 1);
    state
        .apply(&Action::offer_trade(proposer, give, want))
        .unwrap();
    for left in (1..=2).rev() {
        let next = state.trade_responders_left();
        assert_eq!(next.len(), left);
        let text = note(&state, false);
        assert!(
            next.iter()
                .all(|&player| text.contains(player_label(&state, player))),
            "{text}"
        );
        state.apply(&Action::decline_trade(next[0])).unwrap();
    }
    assert!(note(&state, false).ends_with("to pick a partner"));
}
