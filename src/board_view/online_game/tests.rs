use super::*;
use crate::board_view::test_games::after_setup;

#[test]
fn the_paused_note_names_every_dropped_player() {
    let game = after_setup(7);
    let note = paused_note(&game, &[PlayerId(1), PlayerId(2)], false).expect("a paused game");
    assert_eq!(note.stop, Stop::Paused);
    assert_eq!(note.line, "Waiting for Player 2, Player 3 to rejoin");
    let note = paused_note(&game, &[PlayerId(1)], true).expect("a paused game");
    assert_eq!(
        note.line,
        "Waiting for Player 2, who can rejoin through Steam"
    );
}

#[test]
fn a_game_with_everyone_in_it_goes_on() {
    assert_eq!(paused_note(&after_setup(7), &[], true), None);
}
