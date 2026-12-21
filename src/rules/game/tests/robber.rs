// The robber after a 7: discards, the move and the steal.

use super::*;

fn cards(brick: u32, wood: u32, sheep: u32, wheat: u32, stone: u32) -> ResourceCounts {
    ResourceCounts {
        brick,
        wood,
        sheep,
        wheat,
        stone,
    }
}

/// A game where `active` has just rolled a 7, after each player was dealt the hand of the
/// same seat in `hands`. The robber stands on a corner tile, away from the centre.
fn seven_rolled(seed: u64, active: PlayerId, hands: &[ResourceCounts]) -> GameState {
    let mut state = game(&THREE, seed);
    state.phase = Phase::Roll;
    state.active = active;
    state.board.robber = state.grid().tile_at(Axial::new(2, -2)).unwrap();
    for (seat, hand) in hands.iter().enumerate() {
        give(&mut state, PlayerId::from_index(seat), hand);
    }
    state
        .apply(&Action::roll(active, dice_totalling(7)))
        .unwrap();
    state
}

/// A game where player 0 has rolled a 7 with no hand over 7 cards and moved the robber
/// to the centre, after `setup` placed buildings and hands.
fn robber_on_centre(seed: u64, setup: impl FnOnce(&mut GameState, TileId)) -> GameState {
    let mut state = seven_rolled(seed, PlayerId(0), &[]);
    let centre = centre(&state);
    setup(&mut state, centre);
    state
        .apply(&Action::move_robber(PlayerId(0), centre))
        .unwrap();
    state
}

/// The first `count` cards of `hand` in [`Resource::ALL`] order.
fn first_cards(hand: &ResourceCounts, count: u32) -> ResourceCounts {
    let mut chosen = ResourceCounts::default();
    let mut left = count;
    for resource in Resource::ALL {
        let take = hand.get(resource).min(left);
        chosen.add(resource, take);
        left -= take;
    }
    chosen
}

/// Plays the current robber step with random legal choices: random cards to discard,
/// a random tile and a random victim.
pub(super) fn play_robber_step(state: &mut GameState, picks: &mut Rng) -> Vec<Event> {
    let action = match state.phase() {
        Phase::Robber(RobberStep::Discard) => {
            let player = pick(&state.discarding_players(), picks);
            let mut hand = state.player(player).hand;
            let mut chosen = ResourceCounts::default();
            for _ in 0..state.cards_to_discard(player) {
                let held: Vec<Resource> = Resource::ALL
                    .into_iter()
                    .filter(|&r| hand.get(r) > 0)
                    .collect();
                let resource = pick(&held, picks);
                hand.remove(resource, 1);
                chosen.add(resource, 1);
            }
            Action::discard(player, chosen)
        }
        Phase::Robber(RobberStep::Move) => Action::move_robber(
            state.active_player(),
            pick(&state.legal_robber_tiles(), picks),
        ),
        Phase::Robber(RobberStep::Steal { .. }) => Action::steal(
            state.active_player(),
            pick(&state.legal_steal_targets(), picks),
        ),
        phase => panic!("not a robber step: {phase:?}"),
    };
    state
        .apply(&action)
        .expect("a legal robber action is accepted")
}

#[test]
fn a_seven_with_no_hand_over_seven_cards_goes_straight_to_the_move() {
    let mut state = seven_rolled(
        30,
        PlayerId(1),
        &[cards(7, 0, 0, 0, 0), cards(1, 2, 1, 2, 1)],
    );
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    assert_eq!(state.cards_to_discard(PlayerId(0)), 0);
    assert_rejected(
        &mut state,
        Action::discard(PlayerId(1), ResourceCounts::default()),
        Rejection::WrongPhase {
            phase: Phase::Robber(RobberStep::Move),
        },
    );
}

#[test]
fn one_discard_step_holds_every_player_over_seven_who_discard_half_rounded_down() {
    let hands = [
        cards(9, 0, 0, 0, 0),
        cards(2, 2, 2, 2, 0),
        cards(1, 1, 1, 2, 2),
    ];
    let mut state = seven_rolled(31, PlayerId(1), &hands);
    let bank = state.bank().total();

    // Player 2 holds exactly 7 and owes nothing; the others are listed from the roller.
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Discard));
    assert_eq!(state.discarding_players(), vec![PlayerId(1), PlayerId(0)]);
    assert_eq!(state.cards_to_discard(PlayerId(0)), 4);
    assert_eq!(state.cards_to_discard(PlayerId(1)), 4);
    assert_eq!(state.cards_to_discard(PlayerId(2)), 0);

    // Player 0 discards first, out of turn order.
    let discard = cards(4, 0, 0, 0, 0);
    let events = state.apply(&Action::discard(PlayerId(0), discard)).unwrap();
    assert_eq!(
        events,
        vec![Event::CardsDiscarded {
            player: PlayerId(0),
            cards: discard
        }]
    );
    assert_eq!(state.player(PlayerId(0)).hand, cards(5, 0, 0, 0, 0));
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Discard));
    assert_eq!(state.discarding_players(), vec![PlayerId(1)]);
    assert_eq!(state.cards_to_discard(PlayerId(0)), 0);

    state
        .apply(&Action::discard(PlayerId(1), cards(2, 2, 0, 0, 0)))
        .unwrap();
    assert_eq!(state.player(PlayerId(1)).hand, cards(0, 0, 2, 2, 0));
    assert_eq!(state.player(PlayerId(2)).hand, hands[2]);
    assert_eq!(state.bank().total(), bank + 8, "discards go to the bank");

    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    assert_eq!(state.discarding_players(), Vec::new());
    assert_eq!(state.active_player(), PlayerId(1));
}

#[test]
fn the_discard_step_serializes_with_who_is_still_to_discard() {
    let hands = [cards(9, 0, 0, 0, 0), cards(0, 8, 0, 0, 0)];
    let mut state = seven_rolled(35, PlayerId(0), &hands);
    state
        .apply(&Action::discard(PlayerId(1), cards(0, 4, 0, 0, 0)))
        .unwrap();
    let saved = serde_json::to_string(&state).unwrap();
    let restored: GameState = serde_json::from_str(&saved).unwrap();
    assert_eq!(restored, state);
    assert_eq!(restored.discarding_players(), vec![PlayerId(0)]);
}

#[test]
fn a_discard_must_be_exactly_half_rounded_down_of_cards_the_player_holds() {
    let mut state = seven_rolled(32, PlayerId(0), &[cards(3, 3, 3, 0, 0)]);
    let required = Rejection::WrongDiscardCount { required: 4 };
    assert_rejected(
        &mut state,
        Action::discard(PlayerId(0), cards(3, 0, 0, 0, 0)),
        required,
    );
    assert_rejected(
        &mut state,
        Action::discard(PlayerId(0), cards(3, 2, 0, 0, 0)),
        required,
    );
    assert_rejected(
        &mut state,
        Action::discard(PlayerId(0), cards(0, 0, 0, 4, 0)),
        Rejection::DiscardNotInHand,
    );
    assert_rejected(
        &mut state,
        Action::discard(PlayerId(0), cards(4, 0, 0, 0, 0)),
        Rejection::DiscardNotInHand,
    );
    state
        .apply(&Action::discard(PlayerId(0), cards(1, 1, 2, 0, 0)))
        .unwrap();
    assert_eq!(state.player(PlayerId(0)).hand, cards(2, 2, 1, 0, 0));
}

#[test]
fn only_players_owing_a_discard_act_and_the_robber_waits_for_every_discard() {
    let mut state = seven_rolled(
        33,
        PlayerId(0),
        &[cards(8, 0, 0, 0, 0), cards(0, 10, 0, 0, 0)],
    );
    let tile = centre(&state);
    let discarding = Phase::Robber(RobberStep::Discard);
    assert_rejected(
        &mut state,
        Action::move_robber(PlayerId(0), tile),
        Rejection::WrongPhase { phase: discarding },
    );
    assert_rejected(
        &mut state,
        Action::end_turn(PlayerId(0)),
        Rejection::WrongPhase { phase: discarding },
    );
    assert_rejected(
        &mut state,
        Action::discard(PlayerId(2), ResourceCounts::default()),
        Rejection::NoDiscardOwed,
    );
    assert_eq!(state.legal_robber_tiles(), Vec::new());

    state
        .apply(&Action::discard(PlayerId(0), cards(4, 0, 0, 0, 0)))
        .unwrap();
    // Player 0 has discarded; the robber still waits on player 1.
    assert_rejected(
        &mut state,
        Action::discard(PlayerId(0), cards(4, 0, 0, 0, 0)),
        Rejection::NoDiscardOwed,
    );
    assert_rejected(
        &mut state,
        Action::move_robber(PlayerId(0), tile),
        Rejection::WrongPhase { phase: discarding },
    );
    state
        .apply(&Action::discard(PlayerId(1), cards(0, 5, 0, 0, 0)))
        .unwrap();
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    assert_rejected(
        &mut state,
        Action::discard(PlayerId(1), ResourceCounts::default()),
        Rejection::NotYourTurn {
            active: PlayerId(0),
        },
    );
}

#[test]
fn the_robber_must_move_to_another_tile_on_the_board() {
    let mut state = seven_rolled(34, PlayerId(2), &[]);
    let from = state.board().robber;
    let tile = centre(&state);
    assert_rejected(
        &mut state,
        Action::move_robber(PlayerId(2), from),
        Rejection::RobberMustMove,
    );
    assert_rejected(
        &mut state,
        Action::move_robber(PlayerId(2), TileId(19)),
        Rejection::UnknownTile,
    );
    assert_rejected(
        &mut state,
        Action::move_robber(PlayerId(0), tile),
        Rejection::NotYourTurn {
            active: PlayerId(2),
        },
    );
    let tiles = state.legal_robber_tiles();
    assert_eq!(tiles.len(), 18);
    assert!(!tiles.contains(&from));

    let to = centre(&state);
    let events = state.apply(&Action::move_robber(PlayerId(2), to)).unwrap();
    assert_eq!(state.board().robber, to);
    assert_eq!(
        events,
        vec![
            Event::RobberMoved {
                player: PlayerId(2),
                tile: to
            },
            Event::NothingToSteal { tile: to },
        ]
    );
}

#[test]
fn the_robber_moves_only_after_a_seven() {
    let mut state = main_phase(35);
    let tile = centre(&state);
    assert_rejected(
        &mut state,
        Action::move_robber(PlayerId(0), tile),
        Rejection::WrongPhase { phase: Phase::Main },
    );
    assert_rejected(
        &mut state,
        Action::steal(PlayerId(0), PlayerId(1)),
        Rejection::WrongPhase { phase: Phase::Main },
    );
    assert_eq!(state.legal_robber_tiles(), Vec::new());
    assert_eq!(state.legal_steal_targets(), Vec::new());
}

#[test]
fn the_steal_takes_a_card_drawn_by_the_seeded_generator_from_a_chosen_neighbour() {
    for seed in 0..SEEDS {
        let mut state = robber_on_centre(seed, |state, centre| {
            let corners = state.grid().tile_corners(centre);
            put_settlement(state, PlayerId(1), corners[0]);
            put_city(state, PlayerId(2), corners[3]);
            give(state, PlayerId(1), &cards(1, 0, 2, 0, 3));
            give(state, PlayerId(2), &cards(0, 4, 0, 0, 0));
        });
        let tile = centre(&state);
        assert_eq!(state.phase(), Phase::Robber(RobberStep::Steal { tile }));
        assert_eq!(state.legal_steal_targets(), vec![PlayerId(1), PlayerId(2)]);

        // The card is the generator's next draw over the hand in resource order.
        let hand = state.player(PlayerId(1)).hand;
        let mut rng = state.rng().clone();
        let index = rng.below(hand.total());
        let laid_out: Vec<Resource> = Resource::ALL
            .into_iter()
            .flat_map(|r| std::iter::repeat_n(r, hand.get(r) as usize))
            .collect();
        let expected = laid_out[index as usize];

        let events = state
            .apply(&Action::steal(PlayerId(0), PlayerId(1)))
            .unwrap();
        assert_eq!(
            events,
            vec![Event::CardStolen {
                thief: PlayerId(0),
                victim: PlayerId(1),
                resource: expected
            }]
        );
        assert_eq!(*state.rng(), rng);
        let mut left = hand;
        left.remove(expected, 1);
        assert_eq!(state.player(PlayerId(1)).hand, left);
        assert_eq!(state.player(PlayerId(0)).hand.get(expected), 1);
        assert_eq!(state.player(PlayerId(0)).hand.total(), 1);
        assert_eq!(state.phase(), Phase::Main);
    }
}

#[test]
fn a_steal_target_must_be_another_player_with_a_building_on_the_tile_and_a_card() {
    let mut state = robber_on_centre(36, |state, centre| {
        let corners = state.grid().tile_corners(centre);
        put_settlement(state, PlayerId(0), corners[0]);
        put_settlement(state, PlayerId(1), corners[2]);
        put_settlement(state, PlayerId(2), corners[4]);
        give(state, PlayerId(0), &cards(1, 0, 0, 0, 0));
        give(state, PlayerId(1), &cards(0, 1, 0, 0, 0));
        // Player 2 has a building on the tile but no cards.
    });
    assert_eq!(state.legal_steal_targets(), vec![PlayerId(1)]);
    let stealing = state.phase();
    assert_rejected(
        &mut state,
        Action::steal(PlayerId(0), PlayerId(0)),
        Rejection::CannotStealFromYourself,
    );
    assert_rejected(
        &mut state,
        Action::steal(PlayerId(0), PlayerId(2)),
        Rejection::VictimHasNoCards,
    );
    assert_rejected(
        &mut state,
        Action::steal(PlayerId(0), PlayerId(7)),
        Rejection::UnknownPlayer,
    );
    assert_rejected(
        &mut state,
        Action::steal(PlayerId(1), PlayerId(0)),
        Rejection::NotYourTurn {
            active: PlayerId(0),
        },
    );
    assert_rejected(
        &mut state,
        Action::end_turn(PlayerId(0)),
        Rejection::WrongPhase { phase: stealing },
    );

    let mut away = robber_on_centre(37, |state, centre| {
        let corners = state.grid().tile_corners(centre);
        put_settlement(state, PlayerId(1), corners[0]);
        // Player 2 has cards but builds away from the centre.
        let far = state.grid().tile_at(Axial::new(-2, 2)).unwrap();
        put_settlement(state, PlayerId(2), state.grid().tile_corners(far)[0]);
        give(state, PlayerId(1), &cards(0, 0, 1, 0, 0));
        give(state, PlayerId(2), &cards(0, 0, 1, 0, 0));
    });
    assert_eq!(away.legal_steal_targets(), vec![PlayerId(1)]);
    assert_rejected(
        &mut away,
        Action::steal(PlayerId(0), PlayerId(2)),
        Rejection::VictimNotOnRobberTile,
    );
}

#[test]
fn with_nobody_to_rob_the_steal_is_skipped_and_the_player_builds() {
    let mut state = robber_on_centre(38, |state, centre| {
        let corners = state.grid().tile_corners(centre);
        // Only the thief, and a player with no cards, stand on the tile.
        put_settlement(state, PlayerId(0), corners[0]);
        put_settlement(state, PlayerId(1), corners[3]);
        give(state, PlayerId(0), &cards(1, 1, 1, 1, 1));
        give(state, PlayerId(2), &cards(1, 1, 1, 1, 1));
    });
    assert_eq!(state.phase(), Phase::Main);
    assert_eq!(state.legal_steal_targets(), Vec::new());
    assert_eq!(state.player(PlayerId(0)).hand.total(), 5);
    assert_eq!(state.player(PlayerId(2)).hand.total(), 5);
    state.apply(&Action::end_turn(PlayerId(0))).unwrap();
}

#[test]
fn the_robbed_tile_stops_producing_after_the_move() {
    let mut state = robber_on_centre(39, |state, centre| {
        only_numbered_tile(state, centre, Terrain::Wheat, 9);
        let corners = state.grid().tile_corners(centre);
        put_settlement(state, PlayerId(1), corners[0]);
    });
    state.apply(&Action::end_turn(PlayerId(0))).unwrap();
    let events = state
        .apply(&Action::roll(PlayerId(1), dice_totalling(9)))
        .unwrap();
    assert_eq!(granted(&events), Vec::new());
}

#[test]
fn four_players_over_seven_all_discard_listed_in_turn_order_from_the_active_seat() {
    let mut state = game(&FOUR, 40);
    state.phase = Phase::Roll;
    state.active = PlayerId(2);
    for seat in 0..4 {
        give(
            &mut state,
            PlayerId::from_index(seat),
            &cards(2, 2, 2, 2, seat as u32),
        );
    }
    state
        .apply(&Action::roll(PlayerId(2), dice_totalling(7)))
        .unwrap();
    let mut order = Vec::new();
    while state.phase() == Phase::Robber(RobberStep::Discard) {
        let player = state.discarding_players()[0];
        order.push(player.0);
        let count = state.cards_to_discard(player);
        let chosen = first_cards(&state.player(player).hand, count);
        state.apply(&Action::discard(player, chosen)).unwrap();
    }
    assert_eq!(order, vec![2, 3, 0, 1]);
    let totals: Vec<u32> = state.players().iter().map(|p| p.hand.total()).collect();
    assert_eq!(
        totals,
        vec![4, 5, 5, 6],
        "8, 9, 10 and 11 cards halved down"
    );
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
}

/// Checks that the robber queries list exactly the moves and steals `apply` accepts.
fn assert_robber_queries_match_apply(state: &GameState) {
    let player = state.active_player();
    let tiles: HashSet<_> = state.legal_robber_tiles().into_iter().collect();
    for tile in state.grid().tiles() {
        let action = Action::move_robber(player, tile);
        assert_eq!(state.clone().apply(&action).is_ok(), tiles.contains(&tile));
    }
    let victims: HashSet<_> = state.legal_steal_targets().into_iter().collect();
    for seat in 0..state.players().len() {
        let victim = PlayerId::from_index(seat);
        let action = Action::steal(player, victim);
        assert_eq!(
            state.clone().apply(&action).is_ok(),
            victims.contains(&victim)
        );
    }
}

#[test]
fn random_robber_steps_keep_the_queries_honest_and_replay_from_the_seed() {
    for seed in 0..SEEDS {
        let mut state = after_setup(seed);
        // Deal everyone a large hand so discards happen.
        for seat in 0..3 {
            give(
                &mut state,
                PlayerId::from_index(seat),
                &cards(2, 2, 2, 1, 1 + seat as u32),
            );
        }
        state
            .apply(&Action::roll(PlayerId(0), dice_totalling(7)))
            .unwrap();
        let start = state.clone();
        let mut picks = Rng::new(Seed(seed ^ 0x0bbe));
        let mut actions = Vec::new();
        while matches!(state.phase(), Phase::Robber(_)) {
            assert_robber_queries_match_apply(&state);
            let before = state.clone();
            play_robber_step(&mut state, &mut picks);
            actions.push(recover_robber_action(&before, &state));
            let held: u32 = state.players().iter().map(|p| p.hand.total()).sum();
            assert_eq!(held + state.bank().total(), 5 * 19, "seed {seed}");
        }
        assert_eq!(state.phase(), Phase::Main);

        let json = serde_json::to_string(&actions).unwrap();
        let mut replay: GameState =
            serde_json::from_str(&serde_json::to_string(&start).unwrap()).unwrap();
        for action in serde_json::from_str::<Vec<Action>>(&json).unwrap() {
            replay.apply(&action).unwrap();
        }
        assert_eq!(replay, state, "seed {seed}");
    }
}

/// The robber action that took `before` to `after`.
fn recover_robber_action(before: &GameState, after: &GameState) -> Action {
    let active = before.active_player();
    match before.phase() {
        Phase::Robber(RobberStep::Discard) => {
            let player = before
                .discarding_players()
                .into_iter()
                .find(|&p| after.player(p).hand != before.player(p).hand)
                .unwrap();
            let mut cards = before.player(player).hand;
            cards.remove_counts(&after.player(player).hand);
            Action::discard(player, cards)
        }
        Phase::Robber(RobberStep::Move) => Action::move_robber(active, after.board().robber),
        Phase::Robber(RobberStep::Steal { .. }) => {
            let victim = (0..before.players().len())
                .map(PlayerId::from_index)
                .find(|&p| {
                    p != active && after.player(p).hand.total() < before.player(p).hand.total()
                })
                .unwrap();
            Action::steal(active, victim)
        }
        phase => panic!("not a robber step: {phase:?}"),
    }
}
