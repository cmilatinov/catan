use super::*;
use crate::board_view::test_games::{after_setup, play_until};

/// The resource the active player holds enough of to trade at their ratio, if any.
fn tradeable(state: &GameState) -> Option<Resource> {
    let player = state.active_player();
    let ratios = state.trade_ratios(player);
    let hand = state.player(player).hand;
    Resource::ALL
        .into_iter()
        .find(|&resource| hand.get(resource) >= ratios.get(resource))
}

/// A main-phase game where the active player can trade `give` with the bank.
fn tradeable_game() -> (GameState, Resource) {
    let state = play_until(after_setup(1), |state| {
        state.phase() == Phase::Main && tradeable(state).is_some()
    })
    .expect("someone gathers enough cards to trade");
    let give = tradeable(&state).expect("checked above");
    (state, give)
}

fn other_than(resource: Resource) -> Resource {
    Resource::ALL
        .into_iter()
        .find(|&other| other != resource)
        .expect("five resources")
}

fn draft(dialog: BankDialog) -> BankDraft {
    match dialog {
        BankDialog::Open(draft) => draft,
        BankDialog::Closed => panic!("expected the bank dialog to be open"),
    }
}

fn open(state: &mut GameState) -> BankDialog {
    let mut dialog = BankDialog::Closed;
    dialog.handle(state, BankClick::Open);
    dialog
}

#[test]
fn the_dialog_opens_only_in_the_main_phase_and_closes() {
    let mut state = after_setup(1);
    assert_eq!(state.phase(), Phase::Roll);
    assert_eq!(open(&mut state), BankDialog::Closed);
    let (mut state, _) = tradeable_game();
    let mut dialog = open(&mut state);
    assert_eq!(dialog, BankDialog::Open(BankDraft::default()));
    dialog.handle(&mut state, BankClick::Close);
    assert_eq!(dialog, BankDialog::Closed);
}

#[test]
fn the_trade_takes_the_players_ratio_from_the_rules() {
    let (mut state, give) = tradeable_game();
    let mut dialog = open(&mut state);
    dialog.handle(&mut state, BankClick::Give(give));
    dialog.handle(&mut state, BankClick::Receive(other_than(give)));
    let ratio = state.trade_ratios(state.active_player()).get(give);
    let trade = draft(dialog).trade(&state).expect("both sides chosen");
    assert_eq!(trade.count, ratio);
}

#[test]
fn a_port_ratio_is_labelled_with_its_port() {
    assert_eq!(ratio_label(BANK_RATIO), "4:1");
    assert_eq!(ratio_label(3), "3:1 port");
    assert_eq!(ratio_label(2), "2:1 port");
}

#[test]
fn nothing_trades_until_both_sides_are_chosen() {
    let (mut state, give) = tradeable_game();
    let before = state.clone();
    let mut dialog = open(&mut state);
    dialog.handle(&mut state, BankClick::Trade);
    dialog.handle(&mut state, BankClick::Give(give));
    assert_eq!(draft(dialog).check(&state), None);
    dialog.handle(&mut state, BankClick::Trade);
    assert_eq!(state, before);
}

#[test]
fn a_trade_the_rules_reject_is_not_made_and_says_why() {
    let (mut state, give) = tradeable_game();
    let before = state.clone();
    let mut dialog = open(&mut state);
    dialog.handle(&mut state, BankClick::Give(give));
    dialog.handle(&mut state, BankClick::Receive(give));
    let rejection = Rejection::SameResourceTrade;
    assert_eq!(draft(dialog).check(&state), Some(Err(rejection)));
    dialog.handle(&mut state, BankClick::Trade);
    assert_eq!(state, before);
    assert_eq!(draft(dialog).last, None);
    let trade = draft(dialog).trade(&state).expect("both sides chosen");
    assert_eq!(
        rejection_message(rejection, trade),
        "Give and receive different resources."
    );
}

#[test]
fn a_confirmed_trade_updates_the_hand_and_the_dialog_stays_open() {
    let (mut state, give) = tradeable_game();
    let receive = other_than(give);
    let player = state.active_player();
    let ratio = state.trade_ratios(player).get(give);
    let hand = state.player(player).hand;
    let mut dialog = open(&mut state);
    dialog.handle(&mut state, BankClick::Give(give));
    dialog.handle(&mut state, BankClick::Receive(receive));
    assert_eq!(draft(dialog).check(&state), Some(Ok(())));
    dialog.handle(&mut state, BankClick::Trade);
    let after = state.player(player).hand;
    assert_eq!(after.get(give), hand.get(give) - ratio);
    assert_eq!(after.get(receive), hand.get(receive) + 1);
    let trade = BankTrade {
        give,
        count: ratio,
        receive,
    };
    assert_eq!(draft(dialog).last, Some(trade));
    assert_eq!(draft(dialog).give, Some(give));
}

#[test]
fn trading_again_without_the_cards_is_refused() {
    let (mut state, give) = tradeable_game();
    let player = state.active_player();
    let mut dialog = open(&mut state);
    dialog.handle(&mut state, BankClick::Give(give));
    dialog.handle(&mut state, BankClick::Receive(other_than(give)));
    while draft(dialog).check(&state) == Some(Ok(())) {
        dialog.handle(&mut state, BankClick::Trade);
    }
    let ratio = state.trade_ratios(player).get(give);
    assert!(state.player(player).hand.get(give) < ratio);
    let held = state.player(player).hand;
    dialog.handle(&mut state, BankClick::Trade);
    assert_eq!(state.player(player).hand, held);
    assert!(matches!(
        draft(dialog).check(&state),
        Some(Err(Rejection::CannotAfford { .. }))
    ));
}
