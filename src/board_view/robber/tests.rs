use super::*;
use calyx_engine::ui::{UiPoint, UiSize};

use crate::board_view::hand::{self, CardFace, HandLayout};
use crate::board_view::test_games::{after_setup, play_out_robber, play_until};
use crate::rules::ResourceCounts;

const HOT_SEAT: LocalSeat = LocalSeat::HotSeat;

impl RobberDialog {
    /// The only hand the dialog shows, if any.
    fn shown_hand(&self, state: &GameState, seat: LocalSeat) -> Option<PlayerId> {
        let viewport = viewport();
        match self.hand(state, seat, viewport) {
            Some(DialogHand::Shown(shown)) => Some(shown.player),
            Some(DialogHand::Covered) | None => None,
        }
    }

    /// Clicks at a shared screen and applies the action the click asks for, as the session
    /// does.
    fn handle(&mut self, state: &mut GameState, click: RobberClick) {
        self.handle_at(state, HOT_SEAT, click);
    }

    fn handle_at(&mut self, state: &mut GameState, seat: LocalSeat, click: RobberClick) {
        let Some(action) = self.clicked(state, seat, click) else {
            return;
        };
        if let Ok(events) = state.apply(&action) {
            self.applied(state, seat, &events);
        }
    }
}

/// A game just after a 7, waiting on a discard from a player other than the roller.
fn discarding_game() -> GameState {
    (0..)
        .find_map(|seed| {
            play_until(after_setup(seed), |state| {
                discarding_player(state).is_some_and(|player| player != state.active_player())
            })
        })
        .expect("some seed rolls a 7 against a full hand")
}

/// A game just after a 7 that two or more players must discard on.
fn two_discarders_game() -> GameState {
    (0..)
        .find_map(|seed| {
            play_until(after_setup(seed), |state| {
                state.phase() == Phase::Robber(RobberStep::Discard)
                    && state.discarding_players().len() >= 2
            })
        })
        .expect("some seed rolls a 7 against two full hands")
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
        let dice = crate::board_view::test_games::seeded_dice(&state);
        state.apply(&Action::roll(player, dice)).ok()?;
        play_out_robber(&mut state);
        if state.check(&Action::buy_development_card(player)).is_ok() {
            state.apply(&Action::buy_development_card(player)).ok()?;
        }
        state.apply(&Action::end_turn(player)).ok()?;
    }
    None
}

/// The player the hot-seat dialog hands the screen to next during the discards.
fn discarding_player(state: &GameState) -> Option<PlayerId> {
    state.discarding_players().first().copied()
}

/// A 1920x1080 viewport, as the player opens.
fn viewport() -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1920.0, 1080.0))
}

/// The discarding hand as the dialog lays it out, with no card under the pointer.
fn discard_layout(dialog: &RobberDialog, state: &GameState) -> HandLayout {
    match dialog.followed(state, HOT_SEAT) {
        RobberDialog::Discarding(hand) => hand.layout(state, viewport()),
        other => panic!("expected the discard dialog, found {other:?}"),
    }
}

/// Clicks the card at `index` in the discarding hand, near its left edge where no other
/// card covers it, the way a player's click reaches the dialog.
fn click_card(dialog: &mut RobberDialog, state: &mut GameState, index: usize) -> CardId {
    let card = discard_layout(dialog, state).cards[index];
    let middle = (card.rect.min.y + card.rect.max.y) * 0.5;
    let pointer = HudPointer {
        viewport: viewport(),
        at: UiPoint::new(card.rect.min.x + 6.0, middle),
    };
    let click = dialog.card_click(state, &pointer);
    assert_eq!(click, Some(RobberClick::Card(card.id)));
    dialog.handle(state, click.unwrap());
    card.id
}

/// The resources on `cards`, counted.
fn faces(cards: &[CardId]) -> ResourceCounts {
    let mut counts = ResourceCounts::default();
    for card in cards {
        if let CardFace::Resource(resource) = card.face {
            counts.add(resource, 1);
        }
    }
    counts
}

/// Whether the discard dialog's confirm button takes clicks.
fn confirm_enabled(dialog: &RobberDialog, state: &GameState) -> bool {
    match dialog.followed(state, HOT_SEAT) {
        RobberDialog::Discarding(hand) => hand.can_confirm(state),
        other => panic!("expected the discard dialog, found {other:?}"),
    }
}

/// Plays every discard through the dialog by clicking the first cards owed, checking each
/// hand-over on the way.
fn discard_all(state: &mut GameState, dialog: &mut RobberDialog) {
    while let Some(player) = discarding_player(state) {
        if player != state.active_player() {
            assert_eq!(
                dialog.followed(state, HOT_SEAT),
                RobberDialog::PassTo { player }
            );
            assert_eq!(dialog.shown_hand(state, HOT_SEAT), None);
            dialog.handle(state, RobberClick::Reveal);
        }
        assert_eq!(dialog.shown_hand(state, HOT_SEAT), Some(player));
        for index in 0..state.cards_to_discard(player) as usize {
            click_card(dialog, state, index);
        }
        dialog.handle(state, RobberClick::Confirm);
    }
}

/// A discarding game with the dialog revealed to the discarding player.
fn revealed() -> (GameState, RobberDialog, PlayerId) {
    let mut state = discarding_game();
    let player = discarding_player(&state).unwrap();
    let mut dialog = RobberDialog::Closed;
    dialog.handle(&mut state, RobberClick::Reveal);
    (state, dialog, player)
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
    assert!(dialog.holds_screen(&state, HOT_SEAT));
}

#[test]
fn a_discard_made_elsewhere_drops_that_player_from_the_hand_overs() {
    let mut state = two_discarders_game();
    let mut dialog = RobberDialog::Closed;
    dialog.follow(&state, HOT_SEAT);
    let players = state.discarding_players();
    let first = players[0];
    let last = *players.last().unwrap();
    assert_eq!(dialog.discarder(), Some(first));
    // The last player discards first, as another machine may in an online game.
    let mut owed = state.cards_to_discard(last);
    let mut cards = ResourceCounts::default();
    for resource in Resource::ALL {
        let take = state.player(last).hand.get(resource).min(owed);
        cards.add(resource, take);
        owed -= take;
    }
    state.apply(&Action::discard(last, cards)).unwrap();
    dialog.follow(&state, HOT_SEAT);
    assert_eq!(dialog.discarder(), Some(first));
    assert!(!state.discarding_players().contains(&last));
    discard_all(&mut state, &mut dialog);
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
}

#[test]
fn clicking_cards_discards_exactly_the_clicked_cards() {
    let (mut state, mut dialog, player) = revealed();
    let owed = state.cards_to_discard(player);
    let before = state.player(player).hand;
    let last = owed as usize;
    let mut clicked = Vec::new();
    // Pick one card too many, then drop the first: the discard is the rest.
    let first = click_card(&mut dialog, &mut state, 0);
    for index in 1..=last {
        let card = click_card(&mut dialog, &mut state, index);
        if (index as u32) < owed {
            clicked.push(card);
        }
    }
    let raised = discard_layout(&dialog, &state);
    assert!(
        raised.cards[last].lift == 0.0,
        "a full pick takes no more cards"
    );
    assert!(raised.cards[0].selected && raised.cards[0].lift > 0.0);
    assert_eq!(click_card(&mut dialog, &mut state, 0), first);
    assert!(!discard_layout(&dialog, &state).cards[0].selected);
    assert!(!confirm_enabled(&dialog, &state));
    clicked.push(click_card(&mut dialog, &mut state, last));
    assert!(confirm_enabled(&dialog, &state));
    dialog.handle(&mut state, RobberClick::Confirm);
    let mut expected = before;
    for resource in Resource::ALL {
        expected.remove(resource, faces(&clicked).get(resource));
    }
    assert_eq!(state.player(player).hand, expected);
    assert_ne!(discarding_player(&state), Some(player));
}

#[test]
fn a_short_discard_keeps_confirm_disabled_and_is_refused() {
    let (mut state, mut dialog, player) = revealed();
    assert!(!confirm_enabled(&dialog, &state));
    click_card(&mut dialog, &mut state, 0);
    assert!(!confirm_enabled(&dialog, &state));
    let before = state.player(player).hand;
    dialog.handle(&mut state, RobberClick::Confirm);
    assert_eq!(discarding_player(&state), Some(player));
    assert_eq!(state.player(player).hand, before);
    assert!(matches!(dialog, RobberDialog::Discarding(_)));
}

#[test]
fn the_picked_row_picks_held_cards_up_to_the_count_owed() {
    let (mut state, mut dialog, player) = revealed();
    let owed = state.cards_to_discard(player);
    let resource = Resource::ALL
        .into_iter()
        .max_by_key(|&resource| state.player(player).hand.get(resource))
        .unwrap();
    let held = state.player(player).hand.get(resource);
    for _ in 0..held + 2 {
        dialog.handle(&mut state, RobberClick::Pick(resource));
    }
    let picked: Vec<CardId> = discard_layout(&dialog, &state)
        .cards
        .iter()
        .filter(|card| card.selected)
        .map(|card| card.id)
        .collect();
    assert_eq!(faces(&picked).get(resource), held.min(owed));
    assert_eq!(picked.len() as u32, held.min(owed));
}

#[test]
fn the_discarding_hand_starts_with_none_raised_and_dims_development_cards() {
    let (mut state, dialog, player) = revealed();
    state.deal_development_card(player, crate::rules::DevelopmentCard::Knight, 0);
    let hand = discard_layout(&dialog, &state);
    let resources = state.player(player).hand.total();
    assert_eq!(hand.cards.len() as u32, resources + 1);
    assert!(hand
        .cards
        .iter()
        .all(|card| !card.selected && card.lift == 0.0));
    assert!(hand
        .cards
        .iter()
        .all(|card| card.dimmed != card.id.is_resource()));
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
    assert!(dialog.holds_screen(&state, HOT_SEAT));
    dialog.handle(&mut state, RobberClick::Continue);
    assert!(!dialog.holds_screen(&state, HOT_SEAT));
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
    assert_eq!(dialog.followed(&state, HOT_SEAT), RobberDialog::Closed);
    assert!(dialog.holds_screen(&state, HOT_SEAT));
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

#[test]
fn the_discard_dialog_sits_between_the_scoreboard_and_the_hand() {
    let (state, _, _) = revealed();
    // The HUD at 1920x1080 is 1536x864 points on a 125% display.
    for size in [UiSize::new(1920.0, 1080.0), UiSize::new(1536.0, 864.0)] {
        let viewport = UiRect::from_min_size(UiPoint::ZERO, size);
        let area = screens::above_hand(viewport, &state);
        let centre = (area.min.x + area.max.x) * 0.5;
        assert_eq!(
            centre,
            size.width * 0.5,
            "centred over the hand at {size:?}"
        );
    }
    for size in [
        UiSize::new(1920.0, 1080.0),
        UiSize::new(1536.0, 864.0),
        UiSize::new(1280.0, 720.0),
    ] {
        let viewport = UiRect::from_min_size(UiPoint::ZERO, size);
        let area = screens::above_hand(viewport, &state);
        let scoreboard = screens::scoreboard_rect(viewport, &state);
        let clear_of_scoreboard = area.min.y >= scoreboard.max.y || area.min.x >= scoreboard.max.x;
        assert!(clear_of_scoreboard, "{area:?} overlaps {scoreboard:?}");
        assert!(area.max.y <= hand::reach(viewport));
        let scale = Screen::fit_scale(viewport, area, 312.0, 206.0);
        let full = size.height / 1080.0;
        assert!(
            scale >= 0.9 * full,
            "the dialog shrinks to {scale} at {size:?}"
        );
    }
}

#[test]
fn every_own_screen_discards_at_once_without_a_hand_over() {
    let mut state = two_discarders_game();
    let discarders = state.discarding_players();
    let mut screens: Vec<RobberDialog> = vec![RobberDialog::Closed; state.players().len()];
    for (index, dialog) in screens.iter_mut().enumerate() {
        let player = PlayerId::from_index(index);
        let shown = discarders.contains(&player).then_some(player);
        let seat = LocalSeat::Fixed(player);
        assert_eq!(dialog.shown_hand(&state, seat), shown);
        assert!(dialog.holds_screen(&state, seat));
    }
    // The last player discards first, while the others still pick.
    for &player in discarders.iter().rev() {
        let seat = LocalSeat::Fixed(player);
        let dialog = &mut screens[player.index()];
        for card in hand::hand_cards(&state.player(player).hand, &[]) {
            dialog.handle_at(&mut state, seat, RobberClick::Card(card));
        }
        dialog.handle_at(&mut state, seat, RobberClick::Confirm);
        assert_eq!(*dialog, RobberDialog::Closed);
    }
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
}

#[test]
fn only_the_active_players_own_screen_moves_the_robber_and_sees_the_steal() {
    let mut state = stealing_game();
    let thief = state.active_player();
    let victim = state.legal_steal_targets()[0];
    let watching = LocalSeat::Fixed(victim);
    let mut watcher = RobberDialog::Closed;
    let click = RobberClick::Victim(victim);
    assert_eq!(watcher.clicked(&state, watching, click), None);

    let acting = LocalSeat::Fixed(thief);
    let mut dialog = RobberDialog::Closed;
    let steal = dialog.clicked(&state, acting, click);
    assert_eq!(steal, Some(Action::steal(thief, victim)));
    let events = state.apply(&steal.unwrap()).unwrap();
    dialog.applied(&state, acting, &events);
    watcher.applied(&state, watching, &events);
    assert!(matches!(
        dialog,
        RobberDialog::Outcome(RobberOutcome::Stole { .. })
    ));
    assert_eq!(watcher, RobberDialog::Closed);
}
