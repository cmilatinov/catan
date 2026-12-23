use super::*;
use calyx_engine::ui::UiSize;

use crate::board_view::hand::{self, CardFace, HandLayout};
use crate::board_view::screens::{self, hand_area};
use crate::board_view::trade_tabs::dialog_place;
use crate::rules::{PlayerColor, Seed, SetupStep};

const HOT_SEAT: LocalSeat = LocalSeat::HotSeat;

impl TradeDialog {
    /// The only hand the dialog shows, if any.
    fn shown_hand(&self, state: &GameState) -> Option<PlayerId> {
        match self.hand(state, HOT_SEAT) {
            Some(DialogHand::Shown(shown)) => Some(shown.player),
            Some(DialogHand::Covered) | None => None,
        }
    }

    /// Clicks at a shared screen and applies the action the click asks for, as the session
    /// does.
    fn handle(&mut self, state: &mut GameState, click: TradeClick) {
        let Some(action) = self.clicked(state, HOT_SEAT, click) else {
            return;
        };
        if state.apply(&action).is_ok() {
            self.follow(state, HOT_SEAT);
        }
    }
}

const PROPOSER: PlayerId = PlayerId(0);
const FIRST: PlayerId = PlayerId(1);
const SECOND: PlayerId = PlayerId(2);

/// A three-player game played through setup with the first legal spots, then rolled into
/// the main phase, or `None` when the roll is a 7.
fn rolled_game(seed: u64) -> Option<GameState> {
    let colors = [PlayerColor::Red, PlayerColor::Blue, PlayerColor::Green];
    let mut state = GameState::new(&colors, Seed(seed)).expect("three distinct colors");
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
            crate::board_view::test_games::seeded_dice(&state),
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

/// A main-phase game with a resource the proposer can give and a different one both
/// other players can give back.
fn tradeable_game() -> (GameState, Resource, Resource) {
    (0..)
        .filter_map(rolled_game)
        .find_map(|state| {
            let give = *held(&state, PROPOSER).first()?;
            let want = held(&state, FIRST)
                .into_iter()
                .find(|&resource| resource != give && held(&state, SECOND).contains(&resource))?;
            Some((state, give, want))
        })
        .expect("some seed deals tradeable hands")
}

/// `count` cards of `resource`.
fn single(resource: Resource, count: u32) -> ResourceCounts {
    let mut counts = ResourceCounts::default();
    counts.add(resource, count);
    counts
}

fn draft(dialog: &TradeDialog) -> &OfferDraft {
    match dialog {
        TradeDialog::Building(draft) => draft,
        other => panic!("expected the offer dialog, found {other:?}"),
    }
}

/// A 1920x1080 viewport, as the player opens.
fn viewport() -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1920.0, 1080.0))
}

/// Clicks the first card of `resource` in the proposer's hand that is not given yet, near
/// its left edge where no other card covers it, the way a player's click reaches the
/// dialog. Returns the card clicked.
fn click_card(dialog: &mut TradeDialog, state: &mut GameState, resource: Resource) -> CardId {
    let layout = hand_of(dialog, state);
    let card = layout
        .cards
        .iter()
        .find(|card| card.id.face == CardFace::Resource(resource) && !card.selected)
        .copied()
        .expect("a card of the resource not given yet");
    click_at(
        dialog,
        state,
        card.rect.min.x + 6.0,
        (card.rect.min.y + card.rect.max.y) * 0.5,
    );
    card.id
}

/// Clicks the given card `card` of the proposer's hand again, where it is raised.
fn click_given(dialog: &mut TradeDialog, state: &mut GameState, card: CardId) {
    let layout = hand_of(dialog, state);
    let placed = layout
        .cards
        .iter()
        .find(|placed| placed.id == card)
        .unwrap();
    assert!(placed.selected);
    click_at(
        dialog,
        state,
        placed.rect.min.x + 6.0,
        placed.rect.min.y + 6.0,
    );
}

fn click_at(dialog: &mut TradeDialog, state: &mut GameState, x: f32, y: f32) {
    let card = hand_of(dialog, state)
        .card_at(UiPoint::new(x, y))
        .expect("the click lands on a card");
    let click = dialog.card_click(card);
    assert_eq!(click, Some(TradeClick::Card(card)));
    dialog.handle(state, TradeClick::Card(card));
}

/// The hand the dialog shows, with the cards given raised.
fn hand_of(dialog: &TradeDialog, state: &GameState) -> HandLayout {
    let Some(DialogHand::Shown(picked)) = dialog.hand(state, HOT_SEAT) else {
        panic!("the dialog shows a hand");
    };
    let cards = hand::cards_of(state, picked.player);
    picked.mark(hand::layout(&cards, hand_area(viewport()), None))
}

/// Right clicks the middle of `resource`'s card in the row at `at`.
fn lower(dialog: &mut TradeDialog, at: UiPoint, resource: Resource) {
    let card = ResourceRow::card_rect(at, CARD_WIDTH, resource);
    let TradeDialog::Building(draft) = dialog else {
        panic!("expected the offer dialog, found {dialog:?}");
    };
    draft.lower_at(crate::board_view::hand::centre(card));
}

/// Opens the dialog and offers one `give`, clicked in the hand, for one `want`, clicked in
/// the want row, to every other player.
fn offer(state: &mut GameState, give: Resource, want: Resource) -> TradeDialog {
    let mut dialog = TradeDialog::Closed;
    dialog.handle(state, TradeClick::Open);
    click_card(&mut dialog, state, give);
    dialog.handle(state, TradeClick::Want(want));
    dialog.handle(state, TradeClick::Send);
    dialog
}

#[test]
fn an_empty_offer_cannot_be_sent() {
    let (mut state, give, _) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    dialog.handle(&mut state, TradeClick::Open);
    assert_eq!(draft(&dialog).check(&state), Err(Rejection::EmptyTradeSide));
    click_card(&mut dialog, &mut state, give);
    dialog.handle(&mut state, TradeClick::Send);
    assert!(matches!(dialog, TradeDialog::Building(_)));
    assert_eq!(state.phase(), Phase::Main);
}

#[test]
fn clicking_cards_builds_the_offer_and_a_second_click_takes_one_back() {
    let (mut state, give, want) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    dialog.handle(&mut state, TradeClick::Open);
    let card = click_card(&mut dialog, &mut state, give);
    assert_eq!(draft(&dialog).give(), single(give, 1));
    click_given(&mut dialog, &mut state, card);
    assert_eq!(draft(&dialog).give(), ResourceCounts::default());
    click_card(&mut dialog, &mut state, give);
    for click in [
        TradeClick::Want(want),
        TradeClick::Want(want),
        TradeClick::Want(want),
    ] {
        dialog.handle(&mut state, click);
    }
    lower(&mut dialog, WANT_AT, want);
    lower(&mut dialog, WANT_AT, want);
    let expected = Action::offer_trade(PROPOSER, single(give, 1), single(want, 1));
    assert_eq!(draft(&dialog).action(&state), expected);
    dialog.handle(&mut state, TradeClick::Send);
    assert_eq!(dialog, TradeDialog::PassTo { player: FIRST });
    let offer = TradeOffer {
        proposer: PROPOSER,
        give: single(give, 1),
        want: single(want, 1),
    };
    assert_eq!(state.pending_trade(), Some(offer));
}

#[test]
fn the_give_row_gives_only_held_cards_and_a_count_never_goes_below_zero() {
    let (mut state, give, want) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    dialog.handle(&mut state, TradeClick::Open);
    let held = state.player(PROPOSER).hand.get(give);
    for _ in 0..held + 2 {
        dialog.handle(&mut state, TradeClick::Give(give));
    }
    assert_eq!(draft(&dialog).give(), single(give, held));
    lower(&mut dialog, WANT_AT, want);
    assert_eq!(draft(&dialog).want, ResourceCounts::default());
}

#[test]
fn a_right_click_takes_back_one_given_card_and_beside_the_cards_nothing() {
    let (mut state, give, want) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    dialog.handle(&mut state, TradeClick::Open);
    dialog.handle(&mut state, TradeClick::Give(give));
    dialog.handle(&mut state, TradeClick::Want(want));
    lower(&mut dialog, GIVE_AT, give);
    assert_eq!(draft(&dialog).give(), ResourceCounts::default());
    assert_eq!(draft(&dialog).want, single(want, 1));
    let TradeDialog::Building(draft) = &mut dialog else {
        panic!("the offer stays open");
    };
    draft.lower_at(UiPoint::new(1.0, 1.0));
    assert_eq!(draft.want, single(want, 1));
}

#[test]
fn a_player_may_ask_for_cards_nobody_holds_and_the_others_can_only_decline() {
    let (mut state, give, want) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    dialog.handle(&mut state, TradeClick::Open);
    dialog.handle(&mut state, TradeClick::Give(give));
    for _ in 0..BANK_PER_RESOURCE {
        dialog.handle(&mut state, TradeClick::Want(want));
    }
    dialog.handle(&mut state, TradeClick::Send);
    assert!(state.pending_trade().is_some(), "the offer is open");
    dialog.handle(&mut state, TradeClick::Reveal);
    assert!(state.check_accept(FIRST).is_err());
    dialog.handle(&mut state, TradeClick::Accept);
    assert_eq!(dialog, TradeDialog::Responding { player: FIRST });
    dialog.handle(&mut state, TradeClick::Decline);
    assert_eq!(dialog, TradeDialog::PassTo { player: SECOND });
}

#[test]
fn one_resource_both_ways_is_refused_with_its_reason() {
    let (mut state, give, _) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    dialog.handle(&mut state, TradeClick::Open);
    click_card(&mut dialog, &mut state, give);
    dialog.handle(&mut state, TradeClick::Want(give));
    let rejection = Rejection::SameResourceTrade;
    assert_eq!(draft(&dialog).check(&state), Err(rejection));
    dialog.handle(&mut state, TradeClick::Send);
    assert!(matches!(dialog, TradeDialog::Building(_)));
    assert_eq!(
        rejection_message(&state, rejection, PROPOSER),
        "Give and ask for different resources."
    );
}

#[test]
fn the_dialog_opens_only_in_the_main_phase() {
    let (mut state, _, _) = tradeable_game();
    state.apply(&Action::end_turn(PROPOSER)).unwrap();
    let mut dialog = TradeDialog::Closed;
    dialog.handle(&mut state, TradeClick::Open);
    assert_eq!(dialog, TradeDialog::Closed);
}

/// Hands the screen to `player` and gives their answer.
fn respond(dialog: &mut TradeDialog, state: &mut GameState, player: PlayerId, click: TradeClick) {
    assert_eq!(*dialog, TradeDialog::PassTo { player });
    assert_eq!(dialog.shown_hand(state), None);
    dialog.handle(state, TradeClick::Reveal);
    assert_eq!(dialog.shown_hand(state), Some(player));
    dialog.handle(state, click);
}

#[test]
fn the_offer_passes_to_each_other_player_then_back_to_the_proposer_who_picks_one() {
    let (mut state, give, want) = tradeable_game();
    let before = state.clone();
    let mut dialog = offer(&mut state, give, want);
    dialog.handle(&mut state, TradeClick::Accept);
    assert_eq!(
        dialog,
        TradeDialog::PassTo { player: FIRST },
        "not yet revealed"
    );
    respond(&mut dialog, &mut state, FIRST, TradeClick::Accept);
    respond(&mut dialog, &mut state, SECOND, TradeClick::Accept);
    assert_eq!(dialog, TradeDialog::PassBack);
    assert_eq!(dialog.shown_hand(&state), None);
    assert_eq!(state.players(), before.players(), "answers move no cards");

    dialog.handle(&mut state, TradeClick::Continue);
    assert_eq!(dialog, TradeDialog::Choosing);
    assert_eq!(dialog.shown_hand(&state), Some(PROPOSER));
    dialog.handle(&mut state, TradeClick::Partner(SECOND));
    assert_eq!(dialog, TradeDialog::Closed);
    assert_eq!(state.phase(), Phase::Main);

    let hand = |state: &GameState, player| state.player(player).hand;
    assert_eq!(
        hand(&state, PROPOSER).get(give) + 1,
        hand(&before, PROPOSER).get(give)
    );
    assert_eq!(
        hand(&state, PROPOSER).get(want),
        hand(&before, PROPOSER).get(want) + 1
    );
    assert_eq!(
        hand(&state, SECOND).get(give),
        hand(&before, SECOND).get(give) + 1
    );
    assert_eq!(
        hand(&state, SECOND).get(want) + 1,
        hand(&before, SECOND).get(want)
    );
    assert_eq!(hand(&state, FIRST), hand(&before, FIRST));
}

#[test]
fn the_proposer_picks_only_an_acceptor_and_may_withdraw() {
    let (mut state, give, want) = tradeable_game();
    let before = state.clone();
    let mut dialog = offer(&mut state, give, want);
    respond(&mut dialog, &mut state, FIRST, TradeClick::Decline);
    respond(&mut dialog, &mut state, SECOND, TradeClick::Decline);
    dialog.handle(&mut state, TradeClick::Continue);
    dialog.handle(&mut state, TradeClick::Partner(FIRST));
    assert_eq!(dialog, TradeDialog::Choosing);
    assert!(state.pending_trade().is_some());
    dialog.handle(&mut state, TradeClick::Withdraw);
    assert_eq!(dialog, TradeDialog::Closed);
    assert_eq!(state.phase(), Phase::Main);
    assert_eq!(state.players(), before.players());
}

#[test]
fn answers_applied_outside_the_dialog_move_it_on() {
    let (mut state, give, want) = tradeable_game();
    let mut dialog = offer(&mut state, give, want);
    state.apply(&Action::decline_trade(FIRST)).unwrap();
    dialog.follow(&state, HOT_SEAT);
    assert_eq!(dialog, TradeDialog::PassTo { player: SECOND });
    state.apply(&Action::accept_trade(SECOND)).unwrap();
    dialog.follow(&state, HOT_SEAT);
    assert_eq!(dialog, TradeDialog::PassBack);
    state.apply(&Action::cancel_trade(PROPOSER)).unwrap();
    dialog.follow(&state, HOT_SEAT);
    assert_eq!(dialog, TradeDialog::Closed);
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

#[test]
fn the_dialogs_sit_between_the_scoreboard_and_the_hand_at_nearly_full_size() {
    let (state, _, _) = tradeable_game();
    for size in [
        UiSize::new(1920.0, 1080.0),
        UiSize::new(1536.0, 864.0),
        UiSize::new(1280.0, 720.0),
    ] {
        let viewport = UiRect::from_min_size(UiPoint::ZERO, size);
        let area = screens::above_hand(viewport, &state);
        let scoreboard = screens::scoreboard_rect(viewport, &state);
        assert!(area.min.y >= scoreboard.max.y || area.min.x >= scoreboard.max.x);
        assert!(area.max.y <= crate::board_view::hand::reach(viewport));
        let place = dialog_place(viewport, &state, HEIGHT);
        let unit = place.units(UiPoint::new(1.0, 0.0)).x - place.units(UiPoint::ZERO).x;
        let scale = 1.0 / unit;
        let full = 1.3 * size.height / 1080.0;
        assert!(
            scale >= 0.9 * full,
            "the dialog shrinks to {scale} at {size:?}"
        );
    }
}

#[test]
fn the_hand_back_names_every_player_who_accepted() {
    let (mut state, give, want) = tradeable_game();
    let mut dialog = offer(&mut state, give, want);
    assert_eq!(accepted_note(&state), "Nobody has accepted yet.");
    let mut declined = state.clone();
    for player in [FIRST, SECOND] {
        declined.apply(&Action::decline_trade(player)).unwrap();
    }
    assert_eq!(accepted_note(&declined), "Nobody accepted.");
    respond(&mut dialog, &mut state, FIRST, TradeClick::Accept);
    assert_eq!(accepted_note(&state), "Player 2 accepted.");
    respond(&mut dialog, &mut state, SECOND, TradeClick::Accept);
    assert_eq!(accepted_note(&state), "Player 2 and Player 3 accepted.");
}

#[test]
fn the_bank_tab_leaves_the_offer_for_the_bank_trade() {
    let (state, _, _) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    dialog.clicked(&state, LocalSeat::HotSeat, TradeClick::Open);
    dialog.clicked(&state, LocalSeat::HotSeat, TradeClick::Bank);
    assert_eq!(dialog, TradeDialog::Closed);
    assert_eq!(TradeClick::Bank.id(), BANK_OPEN);
}

#[test]
fn an_offer_opens_on_every_own_screen_at_once() {
    let (mut state, give, want) = tradeable_game();
    let offer = Action::offer_trade(PROPOSER, single(give, 1), single(want, 1));
    let seats = [PROPOSER, FIRST, SECOND].map(LocalSeat::Fixed);
    let mut dialogs = [PROPOSER, FIRST, SECOND].map(|_| TradeDialog::Closed);
    let mut follow = |state: &GameState| {
        for (dialog, seat) in dialogs.iter_mut().zip(seats) {
            dialog.follow(state, seat);
        }
        dialogs.clone()
    };
    let responding = |player| TradeDialog::Responding { player };

    state.apply(&offer).unwrap();
    let [proposer, first, second] = follow(&state);
    assert_eq!(proposer, TradeDialog::Choosing);
    assert_eq!(first, responding(FIRST));
    assert_eq!(second, responding(SECOND));

    // The second player answers first; the first still has the offer open.
    let accept = second.clone().clicked(&state, seats[2], TradeClick::Accept);
    assert_eq!(accept, Some(Action::accept_trade(SECOND)));
    state.apply(&accept.unwrap()).unwrap();
    let [proposer, first, second] = follow(&state);
    assert_eq!(first, responding(FIRST));
    assert_eq!(second, TradeDialog::Closed);

    let pick = TradeClick::Partner(SECOND);
    let trade = proposer.clone().clicked(&state, seats[0], pick);
    assert_eq!(trade, Some(Action::confirm_trade(PROPOSER, SECOND)));
    state.apply(&trade.unwrap()).unwrap();
    assert_eq!(follow(&state), [(); 3].map(|()| TradeDialog::Closed));
}

#[test]
fn only_the_active_players_own_screen_builds_an_offer() {
    let (state, _, _) = tradeable_game();
    let mut dialog = TradeDialog::Closed;
    dialog.clicked(&state, LocalSeat::Fixed(FIRST), TradeClick::Open);
    assert_eq!(dialog, TradeDialog::Closed);
    dialog.clicked(&state, LocalSeat::Fixed(PROPOSER), TradeClick::Open);
    assert!(matches!(dialog, TradeDialog::Building(_)));
}

#[test]
fn the_players_keep_their_places_in_the_pick_as_answers_come_in() {
    let (mut state, give, want) = tradeable_game();
    offer(&mut state, give, want);
    let offer = state.pending_trade().expect("the offer is open");
    let waiting = partners(&state, &offer);
    let players: Vec<PlayerId> = waiting.iter().map(|partner| partner.player).collect();
    assert_eq!(players, [FIRST, SECOND]);
    assert_eq!(pick_id(&state, FIRST), None);

    // The proposer is about to click the second player when the first accepts too.
    for player in [SECOND, FIRST] {
        state.apply(&Action::accept_trade(player)).unwrap();
        assert_eq!(partners(&state, &offer), waiting);
        let id = TradeClick::Partner(player).id();
        assert_eq!(pick_id(&state, player), Some(id));
    }
}

#[test]
fn only_a_player_who_accepted_can_be_picked() {
    let (mut state, give, want) = tradeable_game();
    offer(&mut state, give, want);
    assert_eq!(answer_note(&state, FIRST), "Waiting");
    state.apply(&Action::accept_trade(FIRST)).unwrap();
    state.apply(&Action::decline_trade(SECOND)).unwrap();
    assert_eq!(answer_note(&state, FIRST), "Accepted");
    assert_eq!(answer_note(&state, SECOND), "Declined");
    assert_eq!(pick_id(&state, SECOND), None);
}
