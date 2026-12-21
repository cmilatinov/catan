use super::*;
use crate::rules::{PlayerColour, Seed, SetupStep};

const PROPOSER: PlayerId = PlayerId(0);
const RECIPIENT: PlayerId = PlayerId(1);

/// A three-player game played through setup with the first legal spots, then rolled into
/// the main phase, or `None` when the roll is a 7.
fn rolled_game(seed: u64) -> Option<GameState> {
    let colours = [PlayerColour::Red, PlayerColour::Blue, PlayerColour::Green];
    let mut state = GameState::new(&colours, Seed(seed)).expect("three distinct colours");
    while let Some(step) = state.phase().setup_step() {
        let player = state.active_player();
        let action = match step {
            SetupStep::Settlement => Action::place_settlement(player, state.legal_corners()[0]),
            SetupStep::Road { .. } => Action::place_road(player, state.legal_edges()[0]),
        };
        state.apply(&action).expect("a legal setup placement");
    }
    state
        .apply(&Action::roll(
            PROPOSER,
            crate::board_view::randomness::stand_in_dice(&state),
        ))
        .expect("the first roll");
    (state.phase() == Phase::Main).then_some(state)
}

fn held(state: &GameState, player: PlayerId) -> Vec<Resource> {
    let hand = state.player(player).hand;
    Resource::ALL
        .into_iter()
        .filter(|&resource| hand.get(resource) > 0)
        .collect()
}

/// A main-phase game with a resource the proposer can give and a different one the
/// recipient can give back.
fn tradeable_game() -> (GameState, Resource, Resource) {
    (0..)
        .filter_map(rolled_game)
        .find_map(|state| {
            let give = *held(&state, PROPOSER).first()?;
            let want = held(&state, RECIPIENT)
                .into_iter()
                .find(|&resource| resource != give)?;
            Some((state, give, want))
        })
        .expect("some seed deals tradeable hands")
}

fn adjust(side: Side, resource: Resource, step: Step) -> TradeClick {
    TradeClick::Adjust {
        side,
        resource,
        step,
    }
}

fn draft(dialog: TradeDialog) -> OfferDraft {
    match dialog {
        TradeDialog::Building(draft) => draft,
        other => panic!("expected the offer dialog, found {other:?}"),
    }
}

/// Opens the dialog and offers one `give` for one `want` to the recipient.
fn offer(state: &mut GameState, give: Resource, want: Resource) -> TradeDialog {
    let mut dialog = TradeDialog::Closed;
    for click in [
        TradeClick::Open,
        TradeClick::Recipient(RECIPIENT),
        adjust(Side::Give, give, Step::More),
        adjust(Side::Want, want, Step::More),
        TradeClick::Send,
    ] {
        dialog.handle(state, click);
    }
    dialog
}

#[test]
fn an_empty_offer_cannot_be_sent() {
    let (mut state, give, _) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    dialog.handle(&mut state, TradeClick::Open);
    assert_eq!(draft(dialog).check(&state), Err(Rejection::EmptyTradeSide));
    dialog.handle(&mut state, adjust(Side::Give, give, Step::More));
    dialog.handle(&mut state, TradeClick::Send);
    assert!(matches!(dialog, TradeDialog::Building(_)));
    assert_eq!(state.phase(), Phase::Main);
}

#[test]
fn the_offer_gives_only_held_cards_and_never_one_resource_both_ways() {
    let (mut state, give, _) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    dialog.handle(&mut state, TradeClick::Open);
    let held = state.player(PROPOSER).hand.get(give);
    for _ in 0..held + 2 {
        dialog.handle(&mut state, adjust(Side::Give, give, Step::More));
    }
    assert_eq!(draft(dialog).give.get(give), held);
    dialog.handle(&mut state, adjust(Side::Want, give, Step::More));
    assert_eq!(draft(dialog).want.get(give), 0);
    for _ in 0..held + 1 {
        dialog.handle(&mut state, adjust(Side::Give, give, Step::Fewer));
    }
    assert_eq!(draft(dialog).give, ResourceCounts::default());
}

#[test]
fn the_proposer_cannot_pick_themselves() {
    let (mut state, _, _) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    dialog.handle(&mut state, TradeClick::Open);
    dialog.handle(&mut state, TradeClick::Recipient(PROPOSER));
    assert_eq!(draft(dialog).recipient, RECIPIENT);
}

#[test]
fn the_dialog_opens_only_in_the_main_phase() {
    let (mut state, _, _) = tradeable_game();
    state.apply(&Action::end_turn(PROPOSER)).unwrap();
    let mut dialog = TradeDialog::Closed;
    dialog.handle(&mut state, TradeClick::Open);
    assert_eq!(dialog, TradeDialog::Closed);
}

#[test]
fn an_accepted_offer_hands_over_and_swaps_both_hands() {
    let (mut state, give, want) = tradeable_game();
    let before = state.clone();
    let mut dialog = offer(&mut state, give, want);
    assert_eq!(dialog, TradeDialog::PassToRecipient);
    assert_eq!(dialog.shown_hand(&state), None);
    dialog.handle(&mut state, TradeClick::Accept);
    assert_eq!(dialog, TradeDialog::PassToRecipient);
    dialog.handle(&mut state, TradeClick::Reveal);
    assert_eq!(dialog.shown_hand(&state), Some(RECIPIENT));
    dialog.handle(&mut state, TradeClick::Accept);
    assert!(matches!(
        dialog,
        TradeDialog::PassBack { accepted: true, .. }
    ));
    assert_eq!(dialog.shown_hand(&state), None);
    let proposer = state.player(PROPOSER).hand;
    let recipient = state.player(RECIPIENT).hand;
    let proposer_before = before.player(PROPOSER).hand;
    let recipient_before = before.player(RECIPIENT).hand;
    assert_eq!(proposer.get(give) + 1, proposer_before.get(give));
    assert_eq!(proposer.get(want), proposer_before.get(want) + 1);
    assert_eq!(recipient.get(give), recipient_before.get(give) + 1);
    assert_eq!(recipient.get(want) + 1, recipient_before.get(want));
    dialog.handle(&mut state, TradeClick::Continue);
    assert_eq!(dialog, TradeDialog::Closed);
    assert_eq!(state.phase(), Phase::Main);
}

#[test]
fn a_declined_offer_leaves_both_hands() {
    let (mut state, give, want) = tradeable_game();
    let before = state.clone();
    let mut dialog = offer(&mut state, give, want);
    dialog.handle(&mut state, TradeClick::Reveal);
    dialog.handle(&mut state, TradeClick::Decline);
    assert!(matches!(
        dialog,
        TradeDialog::PassBack {
            accepted: false,
            ..
        }
    ));
    assert_eq!(state.players(), before.players());
}

#[test]
fn the_building_dialog_shows_only_the_proposers_hand() {
    let (mut state, _, _) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    assert_eq!(dialog.shown_hand(&state), None);
    dialog.handle(&mut state, TradeClick::Open);
    assert_eq!(dialog.shown_hand(&state), Some(PROPOSER));
}

#[test]
fn every_click_has_its_own_id() {
    let ids: Vec<String> = TradeClick::all(4).map(TradeClick::id).collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len());
}
