use super::*;
use calyx_engine::ui::UiSize;

use crate::board_view::hand::{self, CardFace, HandLayout};
use crate::board_view::screens::hand_area;
use crate::board_view::test_games::{after_setup, play_until};

impl BankDialog {
    /// Clicks and applies the action the click asks for, as the session does.
    fn handle(&mut self, state: &mut GameState, click: BankClick) {
        let Some(action) = self.clicked(state, LocalSeat::HotSeat, click) else {
            return;
        };
        if let Ok(events) = state.apply(&action) {
            self.applied(&events);
        }
    }
}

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

fn ratio(state: &GameState, resource: Resource) -> u32 {
    state.trade_ratios(state.active_player()).get(resource)
}

fn draft(dialog: &BankDialog) -> &BankDraft {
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

/// A 1920x1080 viewport, as the player opens.
fn viewport() -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1920.0, 1080.0))
}

/// Clicks the first card of `resource` in the hand that is not given yet, near its left
/// edge where no other card covers it, the way a player's click reaches the dialog.
fn click_card(dialog: &mut BankDialog, state: &mut GameState, resource: Resource) {
    let layout = hand_of(dialog, state);
    let card = layout
        .cards
        .iter()
        .find(|card| card.id.face == CardFace::Resource(resource) && !card.selected)
        .copied()
        .expect("a card of the resource not given yet");
    let at = UiPoint::new(
        card.rect.min.x + 6.0,
        (card.rect.min.y + card.rect.max.y) * 0.5,
    );
    assert_eq!(layout.card_at(at), Some(card.id));
    let click = dialog.card_click(card.id);
    assert_eq!(click, Some(BankClick::Card(card.id)));
    dialog.handle(state, BankClick::Card(card.id));
}

/// The active player's hand as the dialog shows it.
fn hand_of(dialog: &BankDialog, state: &GameState) -> HandLayout {
    let Some(DialogHand::Shown(picked)) = dialog.hand(state) else {
        panic!("the dialog shows a hand to give from");
    };
    let cards = hand::cards_of(state, picked.player);
    picked.mark(hand::layout(&cards, hand_area(viewport()), None))
}

#[test]
fn the_dialog_opens_only_in_the_main_phase_and_closes() {
    let mut state = after_setup(1);
    assert_eq!(state.phase(), Phase::Roll);
    assert_eq!(open(&mut state), BankDialog::Closed);
    let (mut state, _) = tradeable_game();
    let mut dialog = open(&mut state);
    assert_eq!(dialog, BankDialog::Open(BankDraft::new(&state)));
    dialog.handle(&mut state, BankClick::Close);
    assert_eq!(dialog, BankDialog::Closed);
}

#[test]
fn clicking_cards_in_the_hand_makes_the_trade_at_the_players_ratio() {
    let (mut state, give) = tradeable_game();
    let receive = other_than(give);
    let player = state.active_player();
    let count = ratio(&state, give);
    let hand = state.player(player).hand;
    let mut dialog = open(&mut state);
    for _ in 0..count {
        click_card(&mut dialog, &mut state, give);
    }
    dialog.handle(&mut state, BankClick::Receive(receive));
    let trade = draft(&dialog).trade().expect("both sides chosen");
    let expected = Action::trade_with_bank(player, give, count, receive);
    assert_eq!(trade.action(&state), expected);
    assert_eq!(draft(&dialog).check(&state), Some(Ok(())));
    dialog.handle(&mut state, BankClick::Trade);
    let after = state.player(player).hand;
    assert_eq!(after.get(give), hand.get(give) - count);
    assert_eq!(after.get(receive), hand.get(receive) + 1);
    assert_eq!(draft(&dialog).last, Some(trade));
    assert_eq!(draft(&dialog).given(), ResourceCounts::default());
    assert!(status_message(&state, draft(&dialog)).starts_with("Traded"));
}

#[test]
fn a_give_row_card_picks_exactly_its_ratio_in_place_of_the_picks() {
    let (mut state, give) = tradeable_game();
    let mut dialog = open(&mut state);
    click_card(&mut dialog, &mut state, give);
    dialog.handle(&mut state, BankClick::Give(give));
    let mut expected = ResourceCounts::default();
    expected.add(give, ratio(&state, give));
    assert_eq!(draft(&dialog).given(), expected);
}

#[test]
fn nothing_trades_until_both_sides_are_chosen() {
    let (mut state, give) = tradeable_game();
    let before = state.clone();
    let mut dialog = open(&mut state);
    dialog.handle(&mut state, BankClick::Trade);
    dialog.handle(&mut state, BankClick::Give(give));
    assert_eq!(draft(&dialog).check(&state), None);
    dialog.handle(&mut state, BankClick::Trade);
    assert_eq!(state, before);
}

#[test]
fn too_few_cards_are_refused_with_the_ratio() {
    let (mut state, give) = tradeable_game();
    let count = ratio(&state, give);
    let before = state.clone();
    let mut dialog = open(&mut state);
    for _ in 0..count - 1 {
        click_card(&mut dialog, &mut state, give);
    }
    dialog.handle(&mut state, BankClick::Receive(other_than(give)));
    let rejection = Rejection::WrongTradeRatio { ratio: count };
    assert_eq!(draft(&dialog).check(&state), Some(Err(rejection)));
    dialog.handle(&mut state, BankClick::Trade);
    assert_eq!(state, before);
    let trade = draft(&dialog).trade().expect("both sides chosen");
    let expected = format!("The bank takes {count} {}.", resource_name(give));
    assert_eq!(rejection_message(rejection, trade), expected);
}

#[test]
fn mixed_cards_make_no_trade() {
    let (mut state, give) = tradeable_game();
    let player = state.active_player();
    let other = Resource::ALL
        .into_iter()
        .find(|&resource| resource != give && state.player(player).hand.get(resource) > 0);
    let Some(other) = other else {
        return;
    };
    let mut dialog = open(&mut state);
    dialog.handle(&mut state, BankClick::Give(give));
    click_card(&mut dialog, &mut state, other);
    dialog.handle(&mut state, BankClick::Receive(other_than(give)));
    assert!(draft(&dialog).mixed());
    assert_eq!(draft(&dialog).trade(), None);
    assert_eq!(
        status_message(&state, draft(&dialog)),
        "The bank takes cards of one resource at a time."
    );
}

#[test]
fn a_trade_the_rules_reject_is_not_made_and_says_why() {
    let (mut state, give) = tradeable_game();
    let before = state.clone();
    let mut dialog = open(&mut state);
    dialog.handle(&mut state, BankClick::Give(give));
    dialog.handle(&mut state, BankClick::Receive(give));
    let rejection = Rejection::SameResourceTrade;
    assert_eq!(draft(&dialog).check(&state), Some(Err(rejection)));
    dialog.handle(&mut state, BankClick::Trade);
    assert_eq!(state, before);
    assert_eq!(draft(&dialog).last, None);
    let trade = draft(&dialog).trade().expect("both sides chosen");
    assert_eq!(
        rejection_message(rejection, trade),
        "Give and get different resources."
    );
}

#[test]
fn trading_again_without_the_cards_is_refused() {
    let (mut state, give) = tradeable_game();
    let player = state.active_player();
    let mut dialog = open(&mut state);
    dialog.handle(&mut state, BankClick::Receive(other_than(give)));
    loop {
        dialog.handle(&mut state, BankClick::Give(give));
        if draft(&dialog).check(&state) != Some(Ok(())) {
            break;
        }
        dialog.handle(&mut state, BankClick::Trade);
    }
    assert!(state.player(player).hand.get(give) < ratio(&state, give));
    let held = state.player(player).hand;
    dialog.handle(&mut state, BankClick::Trade);
    assert_eq!(state.player(player).hand, held);
}

#[test]
fn every_click_has_its_own_id() {
    let ids: Vec<String> = BankClick::all().map(BankClick::id).collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len());
}

#[test]
fn the_players_tab_leaves_the_bank_trade_for_an_offer() {
    let (mut state, _) = tradeable_game();
    let mut dialog = open(&mut state);
    dialog.handle(&mut state, BankClick::Players);
    assert!(matches!(dialog, BankDialog::Closed));
    assert_eq!(BankClick::Players.id(), TRADE_OPEN);
}

#[test]
fn a_right_click_takes_back_the_whole_ratio_of_a_given_card() {
    let (mut state, give) = tradeable_game();
    let mut dialog = open(&mut state);
    dialog.handle(&mut state, BankClick::Give(give));
    let BankDialog::Open(draft) = &mut dialog else {
        panic!("expected the bank dialog to be open");
    };
    let picked = draft.given();
    draft.lower_at(&state, UiPoint::new(1.0, 1.0));
    assert_eq!(draft.given(), picked, "nothing is under the pointer");
    let card = ResourceRow::card_rect(GIVE_AT, CARD_WIDTH, give);
    draft.lower_at(&state, UiPoint::new(card.min.x + 1.0, card.min.y + 1.0));
    assert_eq!(draft.given(), ResourceCounts::default());
}
