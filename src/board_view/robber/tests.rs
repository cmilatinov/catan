use super::*;
use crate::board_view::test_games::{after_setup, play_out_robber, play_until};

/// A game just after a 7, waiting on a discard from a player other than the roller.
fn discarding_game() -> GameState {
    (0..)
        .find_map(|seed| {
            play_until(after_setup(seed), |state| match state.phase() {
                Phase::Robber(RobberStep::Discard { player }) => player != state.active_player(),
                _ => false,
            })
        })
        .expect("some seed rolls a 7 against a full hand")
}

/// A game waiting on the robber move, every discard done.
fn moving_game() -> GameState {
    let mut state = discarding_game();
    let mut dialog = RobberDialog::Closed;
    discard_all(&mut state, &mut dialog);
    state
}

/// A game waiting on the steal, with at least one player to rob.
fn stealing_game() -> GameState {
    let mut state = moving_game();
    let tile = state
        .legal_robber_tiles()
        .into_iter()
        .find(|&tile| {
            let mut tried = state.clone();
            tried
                .apply(&Action::move_robber(tried.active_player(), tile))
                .is_ok_and(|_| matches!(tried.phase(), Phase::Robber(RobberStep::Steal { .. })))
        })
        .expect("a tile next to a robbable player");
    state
        .apply(&Action::move_robber(state.active_player(), tile))
        .expect("a legal robber move");
    state
}

/// A game where the active player has just played a knight, buying every development card
/// they can afford until one is a knight they may play.
fn knight_game() -> GameState {
    (0..)
        .find_map(|seed| knight_game_on(after_setup(seed)))
        .expect("some seed deals a knight")
}

fn knight_game_on(mut state: GameState) -> Option<GameState> {
    for _ in 0..300 {
        let player = state.active_player();
        if state.apply(&Action::play_knight(player)).is_ok() {
            return Some(state);
        }
        let dice = crate::board_view::randomness::stand_in_dice(&state);
        state.apply(&Action::roll(player, dice)).ok()?;
        play_out_robber(&mut state);
        if state.check(&Action::buy_development_card(player)).is_ok() {
            state.apply(&Action::buy_development_card(player)).ok()?;
        }
        state.apply(&Action::end_turn(player)).ok()?;
    }
    None
}

fn discarding_player(state: &GameState) -> Option<PlayerId> {
    match state.phase() {
        Phase::Robber(RobberStep::Discard { player }) => Some(player),
        _ => None,
    }
}

/// Plays every discard through the dialog, checking each hand-over on the way.
fn discard_all(state: &mut GameState, dialog: &mut RobberDialog) {
    while let Some(player) = discarding_player(state) {
        if player != state.active_player() {
            assert_eq!(dialog.followed(state), RobberDialog::PassTo { player });
            assert_eq!(dialog.shown_hand(state), None);
            dialog.handle(state, RobberClick::Reveal);
        }
        assert_eq!(dialog.shown_hand(state), Some(player));
        for resource in Resource::ALL {
            for _ in 0..state.player(player).hand.get(resource) {
                dialog.handle(state, more(resource));
            }
        }
        dialog.handle(state, RobberClick::Confirm);
    }
}

fn more(resource: Resource) -> RobberClick {
    RobberClick::Adjust {
        resource,
        step: Step::More,
    }
}

fn chosen(dialog: RobberDialog) -> ResourceCounts {
    match dialog {
        RobberDialog::Discarding { cards, .. } => cards,
        other => panic!("expected the discard dialog, found {other:?}"),
    }
}

#[test]
fn each_discarder_takes_the_screen_in_turn_and_hands_it_back() {
    let mut state = discarding_game();
    let before = state.clone();
    let mut dialog = RobberDialog::Closed;
    discard_all(&mut state, &mut dialog);
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    for (seat, player) in before.players().iter().enumerate() {
        let id = PlayerId::from_index(seat);
        let held = player.hand.total();
        let expected = if held > 7 { held - held / 2 } else { held };
        assert_eq!(state.player(id).hand.total(), expected);
    }
    assert_eq!(dialog, RobberDialog::PassBack);
    dialog.handle(&mut state, RobberClick::Continue);
    assert_eq!(dialog, RobberDialog::Closed);
    assert!(dialog.holds_screen(&state));
}

#[test]
fn the_discard_takes_only_held_cards_up_to_the_count_owed() {
    let mut state = discarding_game();
    let player = discarding_player(&state).unwrap();
    let owed = state.cards_to_discard(player);
    let mut dialog = RobberDialog::Closed;
    dialog.handle(&mut state, RobberClick::Reveal);
    let resource = Resource::ALL
        .into_iter()
        .max_by_key(|&resource| state.player(player).hand.get(resource))
        .unwrap();
    let held = state.player(player).hand.get(resource);
    for _ in 0..held + 2 {
        dialog.handle(&mut state, more(resource));
    }
    assert_eq!(chosen(dialog).get(resource), held.min(owed));
    for resource in Resource::ALL {
        for _ in 0..10 {
            dialog.handle(&mut state, more(resource));
        }
    }
    assert_eq!(chosen(dialog).total(), owed);
}

#[test]
fn a_short_discard_is_refused() {
    let mut state = discarding_game();
    let player = discarding_player(&state).unwrap();
    let mut dialog = RobberDialog::Closed;
    dialog.handle(&mut state, RobberClick::Reveal);
    dialog.handle(&mut state, RobberClick::Confirm);
    assert_eq!(discarding_player(&state), Some(player));
    assert!(matches!(dialog, RobberDialog::Discarding { .. }));
}

#[test]
fn the_robber_moves_only_to_a_legal_tile() {
    let mut state = moving_game();
    let mut dialog = RobberDialog::Closed;
    let current = state.board().robber;
    dialog.handle(&mut state, RobberClick::Tile(current));
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    let tile = state.legal_robber_tiles()[0];
    dialog.handle(&mut state, RobberClick::Tile(tile));
    assert_eq!(state.board().robber, tile);
}

#[test]
fn a_tile_with_nobody_to_rob_skips_the_steal() {
    let state = moving_game();
    let (mut state, mut dialog) = state
        .legal_robber_tiles()
        .into_iter()
        .find_map(|tile| {
            let mut tried = state.clone();
            let mut dialog = RobberDialog::Closed;
            dialog.handle(&mut tried, RobberClick::Tile(tile));
            (dialog == RobberDialog::Outcome(RobberOutcome::NothingToSteal))
                .then_some((tried, dialog))
        })
        .expect("a tile with nobody to rob");
    assert_eq!(state.phase(), Phase::Main);
    assert!(dialog.holds_screen(&state));
    dialog.handle(&mut state, RobberClick::Continue);
    assert!(!dialog.holds_screen(&state));
}

#[test]
fn the_steal_takes_a_card_only_from_a_legal_target() {
    let mut state = stealing_game();
    let thief = state.active_player();
    let mut dialog = RobberDialog::Closed;
    dialog.handle(&mut state, RobberClick::Victim(thief));
    assert!(matches!(
        state.phase(),
        Phase::Robber(RobberStep::Steal { .. })
    ));
    let victim = state.legal_steal_targets()[0];
    let held = state.player(victim).hand.total();
    dialog.handle(&mut state, RobberClick::Victim(victim));
    assert!(matches!(
        dialog,
        RobberDialog::Outcome(RobberOutcome::Stole { thief: t, victim: v, .. })
            if t == thief && v == victim
    ));
    assert_eq!(state.player(victim).hand.total() + 1, held);
    assert_eq!(state.phase(), Phase::Main);
}

#[test]
fn a_knight_goes_straight_to_the_move() {
    let state = knight_game();
    let dialog = RobberDialog::Closed;
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    assert_eq!(dialog.followed(&state), RobberDialog::Closed);
    assert!(dialog.holds_screen(&state));
}

#[test]
fn a_click_inside_a_tile_picks_it() {
    let grid = HexGrid::standard();
    let tile = TileId(4);
    let centre = grid.tile_position(tile, TILE_RADIUS);
    assert_eq!(pick_tile(&grid, centre), Some(tile));
    let corner = grid.corner_position(grid.tile_corners(tile)[0], TILE_RADIUS);
    assert_eq!(pick_tile(&grid, corner), None);
}

#[test]
fn every_button_has_its_own_id() {
    let ids: Vec<String> = RobberClick::buttons(4).map(RobberClick::id).collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len());
}
