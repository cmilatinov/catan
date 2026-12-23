use super::*;
use crate::board_view::test_games::{after_setup, play_out_robber, play_until};
use crate::rules::{Knight, PlayerId, RobberStep};

impl DevelopmentDialog {
    /// Clicks and applies the action the click asks for, as the session does.
    fn handle(&mut self, state: &mut GameState, click: DevelopmentClick) {
        let Some(action) = self.clicked(state, click) else {
            return;
        };
        if let Ok(events) = state.apply(&action) {
            self.applied(&events);
        }
    }

    /// Drags `card` out of the hand, and returns whether it was taken.
    fn play(&mut self, state: &mut GameState, card: DevelopmentCard) -> bool {
        match self.start(state, card) {
            CardPlay::Refused => false,
            CardPlay::Dialog => true,
            CardPlay::Act(action) => state.apply(&action).is_ok(),
        }
    }
}

/// A main-phase game past the first turn, so a card dealt as bought on an earlier turn
/// is playable.
fn later_main_phase() -> GameState {
    play_until(after_setup(7), |state| {
        state.phase() == Phase::Main && state.turn_number() > 0
    })
    .expect("a main phase past the first turn")
}

/// A main-phase game whose active player holds `card`, bought on the turn before.
fn holding(card: DevelopmentCard) -> GameState {
    let mut state = later_main_phase();
    let player = state.active_player();
    state.deal_development_card(player, card, state.turn_number() - 1);
    state
}

/// The hand's copy `copy` of `card`.
fn in_hand(card: DevelopmentCard, copy: u32) -> CardId {
    CardId {
        face: CardFace::Development(card),
        copy,
    }
}

/// `card` dragged out of the hand and accepted, with its dialog open if it has one.
fn played(state: &mut GameState, card: DevelopmentCard) -> DevelopmentDialog {
    let mut dialog = DevelopmentDialog::default();
    assert!(can_play(state, in_hand(card, 0)));
    assert!(dialog.play(state, card));
    dialog
}

fn click_all(dialog: &mut DevelopmentDialog, state: &mut GameState, clicks: &[DevelopmentClick]) {
    for &click in clicks {
        dialog.handle(state, click);
    }
}

const TAKE: DevelopmentClick = DevelopmentClick::Button(DialogButton::Take);
const CLEAR: DevelopmentClick = DevelopmentClick::Button(DialogButton::Clear);
const BACK: DevelopmentClick = DevelopmentClick::Button(DialogButton::Back);
const CLOSE: DevelopmentClick = DevelopmentClick::Button(DialogButton::Close);

#[test]
fn every_button_id_is_distinct() {
    let mut ids: Vec<_> = DialogButton::ALL.map(DialogButton::id).to_vec();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), DialogButton::ALL.len());
}

#[test]
fn a_card_bought_this_turn_is_dimmed_and_falls_back() {
    let mut state = later_main_phase();
    let player = state.active_player();
    state.deal_development_card(
        player,
        DevelopmentCard::Knight(Knight::Officer),
        state.turn_number(),
    );
    assert!(!can_play(
        &state,
        in_hand(DevelopmentCard::Knight(Knight::Officer), 0)
    ));
    let mut dialog = DevelopmentDialog::default();
    assert!(!dialog.play(&mut state, DevelopmentCard::Knight(Knight::Officer)));
    assert_eq!(state.knights_played(player), 0);
}

#[test]
fn only_the_copies_bought_before_this_turn_are_playable() {
    let mut state = holding(DevelopmentCard::Knight(Knight::Officer));
    let player = state.active_player();
    state.deal_development_card(
        player,
        DevelopmentCard::Knight(Knight::Officer),
        state.turn_number(),
    );
    assert!(can_play(
        &state,
        in_hand(DevelopmentCard::Knight(Knight::Officer), 0)
    ));
    assert!(!can_play(
        &state,
        in_hand(DevelopmentCard::Knight(Knight::Officer), 1)
    ));
}

#[test]
fn resource_cards_are_never_played() {
    let state = later_main_phase();
    let wood = CardId {
        face: CardFace::Resource(Resource::Wood),
        copy: 0,
    };
    assert!(!can_play(&state, wood));
}

#[test]
fn a_knight_hands_over_to_the_robber_move() {
    let mut state = holding(DevelopmentCard::Knight(Knight::Officer));
    let player = state.active_player();
    let dialog = played(&mut state, DevelopmentCard::Knight(Knight::Officer));
    assert!(!dialog.is_open());
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    assert_eq!(state.knights_played(player), 1);
    assert!(state.rolled_this_turn());
}

#[test]
fn a_knight_before_rolling_leaves_the_turn_unrolled() {
    let mut state = later_main_phase();
    state
        .apply(&Action::end_turn(state.active_player()))
        .expect("the turn ends");
    assert_eq!(state.phase(), Phase::Roll);
    let player = state.active_player();
    state.deal_development_card(
        player,
        DevelopmentCard::Knight(Knight::Officer),
        state.turn_number() - 1,
    );
    played(&mut state, DevelopmentCard::Knight(Knight::Officer));
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    assert!(!state.rolled_this_turn());
    play_out_robber(&mut state);
    assert_eq!(state.phase(), Phase::Roll);
}

#[test]
fn road_building_hands_over_to_free_road_placement() {
    let mut state = holding(DevelopmentCard::RoadBuilding);
    let dialog = played(&mut state, DevelopmentCard::RoadBuilding);
    assert!(!dialog.is_open());
    assert!(matches!(state.phase(), Phase::RoadBuilding { .. }));
}

#[test]
fn year_of_plenty_takes_the_same_resource_twice() {
    let mut state = holding(DevelopmentCard::YearOfPlenty);
    let player = state.active_player();
    let hand = state.player(player).hand;
    let mut dialog = played(&mut state, DevelopmentCard::YearOfPlenty);
    click_all(
        &mut dialog,
        &mut state,
        &[
            TAKE,
            DevelopmentClick::Pick(Resource::Wheat),
            TAKE,
            DevelopmentClick::Pick(Resource::Wheat),
            DevelopmentClick::Pick(Resource::Stone),
        ],
    );
    let mut picked = ResourceCounts::default();
    picked.add(Resource::Wheat, 2);
    assert_eq!(dialog.view, DialogView::YearOfPlenty { picked });

    dialog.handle(&mut state, TAKE);
    assert!(!dialog.is_open());
    let mut expected = hand;
    expected.add_counts(&picked);
    assert_eq!(state.player(player).hand, expected);
    assert!(state.development_cards(player).is_empty());
}

#[test]
fn year_of_plenty_clears_its_picks_and_takes_two_resources() {
    let mut state = holding(DevelopmentCard::YearOfPlenty);
    let player = state.active_player();
    let hand = state.player(player).hand;
    let mut dialog = played(&mut state, DevelopmentCard::YearOfPlenty);
    click_all(
        &mut dialog,
        &mut state,
        &[
            DevelopmentClick::Pick(Resource::Wood),
            CLEAR,
            DevelopmentClick::Pick(Resource::Stone),
            DevelopmentClick::Pick(Resource::Sheep),
            TAKE,
        ],
    );
    assert!(!dialog.is_open());
    let mut expected = hand;
    expected.add(Resource::Stone, 1);
    expected.add(Resource::Sheep, 1);
    assert_eq!(state.player(player).hand, expected);
}

#[test]
fn back_leaves_a_dialog_keeping_the_card() {
    let mut state = holding(DevelopmentCard::Monopoly);
    let mut dialog = played(&mut state, DevelopmentCard::Monopoly);
    assert_eq!(dialog.view, DialogView::Monopoly);
    dialog.handle(&mut state, BACK);
    assert!(!dialog.is_open());
    assert!(can_play(&state, in_hand(DevelopmentCard::Monopoly, 0)));
}

#[test]
fn monopoly_takes_every_card_of_the_clicked_resource_and_says_how_many() {
    let mut state = holding(DevelopmentCard::Monopoly);
    let player = state.active_player();
    let others: u32 = (0..state.players().len())
        .map(PlayerId::from_index)
        .filter(|&other| other != player)
        .map(|other| state.player(other).hand.get(Resource::Wood))
        .sum();
    let before = state.player(player).hand.get(Resource::Wood);
    let mut dialog = played(&mut state, DevelopmentCard::Monopoly);
    dialog.handle(&mut state, DevelopmentClick::Pick(Resource::Wood));
    assert_eq!(
        dialog.view,
        DialogView::MonopolyTaken {
            resource: Resource::Wood,
            count: others,
        }
    );
    assert_eq!(
        state.player(player).hand.get(Resource::Wood),
        before + others
    );
    dialog.handle(&mut state, CLOSE);
    assert!(!dialog.is_open());
}

#[test]
fn only_one_card_is_played_a_turn() {
    let mut state = holding(DevelopmentCard::Monopoly);
    let player = state.active_player();
    state.deal_development_card(player, DevelopmentCard::RoadBuilding, 0);
    let mut dialog = played(&mut state, DevelopmentCard::Monopoly);
    dialog.handle(&mut state, DevelopmentClick::Pick(Resource::Brick));
    dialog.handle(&mut state, CLOSE);
    assert!(!can_play(&state, in_hand(DevelopmentCard::RoadBuilding, 0)));
    assert!(!dialog.play(&mut state, DevelopmentCard::RoadBuilding));
}

#[test]
fn victory_points_are_never_played() {
    let mut state = holding(DevelopmentCard::VictoryPoint);
    let player = state.active_player();
    assert!(!can_play(&state, in_hand(DevelopmentCard::VictoryPoint, 0)));
    let mut dialog = DevelopmentDialog::default();
    assert!(!dialog.play(&mut state, DevelopmentCard::VictoryPoint));
    assert_eq!(state.development_cards(player).len(), 1);
}

#[test]
fn the_dialog_closes_when_the_turn_ends_so_the_next_player_never_sees_it() {
    let mut state = holding(DevelopmentCard::Monopoly);
    let player = state.active_player();
    let mut dialog = played(&mut state, DevelopmentCard::Monopoly);
    state.apply(&Action::end_turn(player)).expect("main phase");
    assert_eq!(state.phase(), Phase::Roll);
    dialog.follow(&state);
    assert!(!dialog.is_open());
}
