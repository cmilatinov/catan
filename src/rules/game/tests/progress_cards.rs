// Road building, year of plenty and monopoly.

use super::development_cards::hold;
use super::*;

const ACTIVE: PlayerId = PlayerId(0);
const OTHER: PlayerId = PlayerId(1);
const THIRD: PlayerId = PlayerId(2);

/// Player 0's second turn, in `phase`, holding `card` bought on the first.
fn holding(card: DevelopmentCard, phase: Phase) -> GameState {
    let mut state = main_phase(17);
    state.turn_number = 1;
    state.phase = phase;
    hold(&mut state, ACTIVE, card, 0);
    state
}

/// The rim edges of the centre tile, in order around it, so consecutive edges meet.
fn centre_rim(state: &GameState) -> [EdgeId; 6] {
    state.grid().tile_edges(centre(state))
}

fn cards(brick: u32, wood: u32, sheep: u32, wheat: u32, stone: u32) -> ResourceCounts {
    ResourceCounts {
        brick,
        wood,
        sheep,
        wheat,
        stone,
    }
}

/// Checks that `legal_edges` lists exactly the roads `apply` accepts now.
fn assert_edges_match_apply(state: &GameState) {
    let player = state.active_player();
    let edges: HashSet<_> = state.legal_edges().into_iter().collect();
    for edge in state.grid().edges() {
        let road = Action::place_road(player, edge);
        assert_eq!(state.clone().apply(&road).is_ok(), edges.contains(&edge));
    }
}

#[test]
fn road_building_places_two_free_roads_then_returns_to_the_main_phase() {
    let mut state = holding(DevelopmentCard::RoadBuilding, Phase::Main);
    let rim = centre_rim(&state);
    put_road(&mut state, ACTIVE, rim[0]);
    let bank = *state.bank();

    assert_eq!(
        state.apply(&Action::play_road_building(ACTIVE)),
        Ok(vec![Event::RoadBuildingPlayed { player: ACTIVE }])
    );
    assert_eq!(state.phase(), Phase::RoadBuilding { roads_left: 2 });
    assert!(state.development_cards(ACTIVE).is_empty());
    assert_edges_match_apply(&state);
    assert!(state.legal_edges().contains(&rim[1]));
    for blocked in [
        Action::build_road(ACTIVE, rim[1]),
        Action::end_turn(ACTIVE),
        Action::roll(ACTIVE, dice_totalling(8)),
    ] {
        assert_rejected(
            &mut state,
            blocked,
            Rejection::WrongPhase {
                phase: Phase::RoadBuilding { roads_left: 2 },
            },
        );
    }
    assert_rejected(
        &mut state,
        Action::place_road(ACTIVE, rim[3]),
        Rejection::RoadNotConnected,
    );

    let first = state.apply(&Action::place_road(ACTIVE, rim[1])).unwrap();
    assert_eq!(
        first,
        vec![Event::RoadPlaced {
            player: ACTIVE,
            edge: rim[1]
        }]
    );
    assert_eq!(state.phase(), Phase::RoadBuilding { roads_left: 1 });
    assert_edges_match_apply(&state);
    state.apply(&Action::place_road(ACTIVE, rim[2])).unwrap();
    assert_eq!(state.phase(), Phase::Main);
    assert_eq!(state.road(rim[2]), Some(ACTIVE));
    assert_eq!(state.player(ACTIVE).pieces.roads, ROADS_PER_PLAYER - 3);
    assert_eq!(state.player(ACTIVE).hand, ResourceCounts::default());
    assert_eq!(*state.bank(), bank);
}

#[test]
fn road_building_before_rolling_returns_to_the_roll() {
    let mut state = holding(DevelopmentCard::RoadBuilding, Phase::Roll);
    let rim = centre_rim(&state);
    put_road(&mut state, ACTIVE, rim[0]);
    state.apply(&Action::play_road_building(ACTIVE)).unwrap();
    state.apply(&Action::place_road(ACTIVE, rim[1])).unwrap();
    state.apply(&Action::place_road(ACTIVE, rim[2])).unwrap();
    assert_eq!(state.phase(), Phase::Roll);
    state
        .apply(&Action::roll(ACTIVE, dice_totalling(8)))
        .unwrap();
}

#[test]
fn road_building_places_only_the_roads_the_player_has_left() {
    let mut state = holding(DevelopmentCard::RoadBuilding, Phase::Main);
    let rim = centre_rim(&state);
    put_road(&mut state, ACTIVE, rim[0]);
    state.players[ACTIVE.index()].pieces.roads = 1;
    state.apply(&Action::play_road_building(ACTIVE)).unwrap();
    assert_eq!(state.phase(), Phase::RoadBuilding { roads_left: 1 });
    state.apply(&Action::place_road(ACTIVE, rim[1])).unwrap();
    assert_eq!(state.phase(), Phase::Main);
    assert_eq!(state.player(ACTIVE).pieces.roads, 0);
}

#[test]
fn road_building_ends_early_when_no_edge_is_legal() {
    let mut state = holding(DevelopmentCard::RoadBuilding, Phase::Roll);
    let events = state.apply(&Action::play_road_building(ACTIVE)).unwrap();
    assert_eq!(events, vec![Event::RoadBuildingPlayed { player: ACTIVE }]);
    assert_eq!(state.phase(), Phase::Roll);
    assert!(state.development_cards(ACTIVE).is_empty());

    // A road hemmed in by other players' settlements and roads after the first free road.
    let mut state = holding(DevelopmentCard::RoadBuilding, Phase::Main);
    let rim = centre_rim(&state);
    let corners = state.grid().tile_corners(centre(&state));
    put_road(&mut state, ACTIVE, rim[0]);
    // rim[0] joins corners 0 and 1 and rim[1] corners 1 and 2. Another player's
    // settlement closes corner 0 and their roads every other edge at corners 1 and 2.
    put_settlement(&mut state, OTHER, corners[0]);
    for corner in [corners[1], corners[2]] {
        let edges = state.grid().corner_edges(corner).to_vec();
        for edge in edges {
            if state.road(edge).is_none() && edge != rim[1] {
                put_road(&mut state, OTHER, edge);
            }
        }
    }
    state.apply(&Action::play_road_building(ACTIVE)).unwrap();
    assert_eq!(state.legal_edges(), vec![rim[1]]);
    state.apply(&Action::place_road(ACTIVE, rim[1])).unwrap();
    assert_eq!(state.phase(), Phase::Main);
}

#[test]
fn free_roads_can_take_longest_road() {
    let mut state = holding(DevelopmentCard::RoadBuilding, Phase::Main);
    let rim = centre_rim(&state);
    for &edge in &rim[..3] {
        put_road(&mut state, ACTIVE, edge);
    }
    state.apply(&Action::play_road_building(ACTIVE)).unwrap();
    state.apply(&Action::place_road(ACTIVE, rim[3])).unwrap();
    let events = state.apply(&Action::place_road(ACTIVE, rim[4])).unwrap();
    assert!(events.contains(&Event::LongestRoadChanged {
        holder: Some(ACTIVE)
    }));
    assert_eq!(state.longest_road_holder(), Some(ACTIVE));
    assert_eq!(state.road_length(ACTIVE), 5);
}

#[test]
fn year_of_plenty_takes_any_two_cards_from_the_bank() {
    let mut state = holding(DevelopmentCard::YearOfPlenty, Phase::Roll);
    let mut bank = *state.bank();
    assert_eq!(state.year_of_plenty_count(), 2);
    for (wrong, required) in [(cards(1, 0, 0, 0, 0), 2), (cards(1, 1, 1, 0, 0), 2)] {
        assert_rejected(
            &mut state,
            Action::play_year_of_plenty(ACTIVE, wrong),
            Rejection::WrongYearOfPlentyCount { required },
        );
    }
    let pick = cards(0, 0, 0, 2, 0);
    assert_eq!(
        state.apply(&Action::play_year_of_plenty(ACTIVE, pick)),
        Ok(vec![Event::YearOfPlentyPlayed {
            player: ACTIVE,
            cards: pick
        }])
    );
    bank.remove_counts(&pick);
    assert_eq!(*state.bank(), bank);
    assert_eq!(state.player(ACTIVE).hand, pick);
    assert_eq!(state.phase(), Phase::Roll);
}

#[test]
fn year_of_plenty_respects_the_banks_stock() {
    let mut state = holding(DevelopmentCard::YearOfPlenty, Phase::Main);
    give(&mut state, OTHER, &cards(19, 19, 19, 18, 19));
    assert_eq!(state.year_of_plenty_count(), 1);
    assert_rejected(
        &mut state,
        Action::play_year_of_plenty(ACTIVE, cards(0, 0, 0, 2, 0)),
        Rejection::WrongYearOfPlentyCount { required: 1 },
    );
    assert_rejected(
        &mut state,
        Action::play_year_of_plenty(ACTIVE, cards(1, 0, 0, 0, 0)),
        Rejection::BankOut {
            resource: Resource::Brick,
        },
    );
    state
        .apply(&Action::play_year_of_plenty(ACTIVE, cards(0, 0, 0, 1, 0)))
        .unwrap();
    assert_eq!(state.bank().total(), 0);
    assert_eq!(state.player(ACTIVE).hand.wheat, 1);
}

#[test]
fn monopoly_takes_every_card_of_the_named_resource_from_all_other_players() {
    let mut state = holding(DevelopmentCard::Monopoly, Phase::Main);
    give(&mut state, ACTIVE, &cards(0, 1, 0, 0, 0));
    give(&mut state, OTHER, &cards(2, 3, 0, 0, 0));
    give(&mut state, THIRD, &cards(1, 0, 4, 0, 0));
    let bank = *state.bank();

    let events = state
        .apply(&Action::play_monopoly(ACTIVE, Resource::Wood))
        .unwrap();
    assert_eq!(
        events,
        vec![
            Event::MonopolyPlayed {
                player: ACTIVE,
                resource: Resource::Wood
            },
            Event::MonopolyCardsTaken {
                player: ACTIVE,
                victim: OTHER,
                resource: Resource::Wood,
                count: 3
            },
        ]
    );
    assert_eq!(state.player(ACTIVE).hand, cards(0, 4, 0, 0, 0));
    assert_eq!(state.player(OTHER).hand, cards(2, 0, 0, 0, 0));
    assert_eq!(state.player(THIRD).hand, cards(1, 0, 4, 0, 0));
    assert_eq!(*state.bank(), bank);
    assert!(state.development_cards(ACTIVE).is_empty());
}

#[test]
fn progress_cards_follow_the_timing_rules() {
    let progress = [
        (
            DevelopmentCard::RoadBuilding,
            Action::play_road_building(ACTIVE),
        ),
        (
            DevelopmentCard::YearOfPlenty,
            Action::play_year_of_plenty(ACTIVE, cards(1, 1, 0, 0, 0)),
        ),
        (
            DevelopmentCard::Monopoly,
            Action::play_monopoly(ACTIVE, Resource::Stone),
        ),
    ];
    for (card, play) in progress {
        let mut state = holding(card, Phase::Main);
        assert_eq!(state.playable_development_cards(), vec![card]);
        state.players[ACTIVE.index()].development_cards[0].bought_on_turn = 1;
        assert!(state.playable_development_cards().is_empty());
        assert_rejected(
            &mut state,
            play,
            Rejection::DevelopmentCardBoughtThisTurn { card },
        );
        state.players[ACTIVE.index()].development_cards.clear();
        assert_rejected(
            &mut state,
            play,
            Rejection::DevelopmentCardNotInHand { card },
        );

        let mut state = holding(card, Phase::Robber(RobberStep::Move));
        assert_rejected(
            &mut state,
            play,
            Rejection::WrongPhase {
                phase: Phase::Robber(RobberStep::Move),
            },
        );
        assert_rejected(
            &mut state,
            Action {
                player: OTHER,
                ..play
            },
            Rejection::NotYourTurn { active: ACTIVE },
        );
    }

    let mut state = holding(DevelopmentCard::Monopoly, Phase::Roll);
    hold(&mut state, ACTIVE, DevelopmentCard::YearOfPlenty, 0);
    hold(
        &mut state,
        ACTIVE,
        DevelopmentCard::Knight(Knight::Officer),
        0,
    );
    assert_eq!(
        state.playable_development_cards(),
        vec![
            DevelopmentCard::Knight(Knight::Officer),
            DevelopmentCard::YearOfPlenty,
            DevelopmentCard::Monopoly
        ]
    );
    state
        .apply(&Action::play_monopoly(ACTIVE, Resource::Stone))
        .unwrap();
    assert!(state.playable_development_cards().is_empty());
    assert_rejected(
        &mut state,
        Action::play_year_of_plenty(ACTIVE, cards(1, 1, 0, 0, 0)),
        Rejection::DevelopmentCardAlreadyPlayed,
    );
}

#[test]
fn year_of_plenty_with_an_empty_bank_takes_nothing() {
    let mut state = holding(DevelopmentCard::YearOfPlenty, Phase::Main);
    give(
        &mut state,
        OTHER,
        &ResourceCounts::uniform(BANK_PER_RESOURCE),
    );
    assert_eq!(state.year_of_plenty_count(), 0);
    assert_eq!(
        state.playable_development_cards(),
        vec![DevelopmentCard::YearOfPlenty]
    );
    state
        .apply(&Action::play_year_of_plenty(
            ACTIVE,
            ResourceCounts::default(),
        ))
        .unwrap();
    assert_eq!(state.player(ACTIVE).hand, ResourceCounts::default());
}

#[test]
fn road_building_state_round_trips_through_serde() {
    let mut state = holding(DevelopmentCard::RoadBuilding, Phase::Roll);
    let rim = centre_rim(&state);
    put_road(&mut state, ACTIVE, rim[0]);
    state.apply(&Action::play_road_building(ACTIVE)).unwrap();
    let json = serde_json::to_string(&state).unwrap();
    let mut restored: GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, state);
    for edge in [rim[1], rim[2]] {
        let road = Action::place_road(ACTIVE, edge);
        assert_eq!(restored.apply(&road), state.apply(&road));
    }
    assert_eq!(restored.phase(), Phase::Roll);
    assert_eq!(restored, state);
}

/// Every year of plenty pick of up to two cards.
fn year_of_plenty_picks() -> Vec<ResourceCounts> {
    let mut picks = vec![ResourceCounts::default()];
    for (index, &first) in Resource::ALL.iter().enumerate() {
        let mut single = ResourceCounts::default();
        single.add(first, 1);
        picks.push(single);
        for &second in &Resource::ALL[index..] {
            let mut pair = single;
            pair.add(second, 1);
            picks.push(pair);
        }
    }
    picks
}

/// Checks that `playable_development_cards` lists a card exactly when `apply` accepts
/// some play of it.
fn assert_playable_matches_apply(state: &GameState) {
    let player = state.active_player();
    let playable = state.playable_development_cards();
    let accepts = |actions: Vec<Action>| {
        actions
            .iter()
            .any(|action| state.clone().apply(action).is_ok())
    };
    let plays = [
        (
            DevelopmentCard::Knight(Knight::Officer),
            vec![Action::play_knight(player, Knight::Officer)],
        ),
        (
            DevelopmentCard::RoadBuilding,
            vec![Action::play_road_building(player)],
        ),
        (
            DevelopmentCard::YearOfPlenty,
            year_of_plenty_picks()
                .into_iter()
                .map(|cards| Action::play_year_of_plenty(player, cards))
                .collect(),
        ),
        (
            DevelopmentCard::Monopoly,
            Resource::ALL
                .into_iter()
                .map(|resource| Action::play_monopoly(player, resource))
                .collect(),
        ),
    ];
    for (card, actions) in plays {
        assert_eq!(accepts(actions), playable.contains(&card), "{card:?}");
    }
}

/// `count` random cards the bank holds.
fn random_bank_cards(state: &GameState, count: u32, picks: &mut Rng) -> ResourceCounts {
    let mut bank = *state.bank();
    let mut chosen = ResourceCounts::default();
    for _ in 0..count {
        let held: Vec<Resource> = Resource::ALL
            .into_iter()
            .filter(|&r| bank.get(r) > 0)
            .collect();
        let resource = pick(&held, picks);
        bank.remove(resource, 1);
        chosen.add(resource, 1);
    }
    chosen
}

/// A random play of `card` by the active player.
fn random_play(state: &GameState, card: DevelopmentCard, picks: &mut Rng) -> Action {
    let player = state.active_player();
    match card {
        DevelopmentCard::Knight(knight) => Action::play_knight(player, knight),
        DevelopmentCard::RoadBuilding => Action::play_road_building(player),
        DevelopmentCard::YearOfPlenty => Action::play_year_of_plenty(
            player,
            random_bank_cards(state, state.year_of_plenty_count(), picks),
        ),
        DevelopmentCard::Monopoly => Action::play_monopoly(player, pick(&Resource::ALL, picks)),
        DevelopmentCard::VictoryPoint => panic!("victory points are not played"),
    }
}

/// Plays one random legal step: a card half the time one is playable, otherwise the roll,
/// the robber, a free road, or in the main phase a purchase when affordable, else a build.
fn play_random_step(state: &mut GameState, picks: &mut Rng) -> Vec<Event> {
    let player = state.active_player();
    let playable = state.playable_development_cards();
    if !playable.is_empty() && picks.below(2) == 0 {
        let action = random_play(state, pick(&playable, picks), picks);
        return state.apply(&action).expect("a playable card is accepted");
    }
    let buy = Action::buy_development_card(player);
    let action = match state.phase() {
        Phase::Roll => Action::roll(player, thrown_dice(state)),
        Phase::Robber(_) => return robber::play_robber_step(state, picks),
        Phase::RoadBuilding { .. } => Action::place_road(player, pick(&state.legal_edges(), picks)),
        Phase::Main if state.clone().apply(&buy).is_ok() => buy,
        Phase::Main => return play_main_action(state, picks),
        phase => panic!("unexpected phase {phase:?}"),
    };
    state.apply(&action).expect("a legal action is accepted")
}

/// Cards played so far, by kind, counted from events.
#[derive(Default)]
struct Plays {
    knights: u32,
    road_building: u32,
    year_of_plenty: u32,
    monopoly: u32,
}

impl Plays {
    fn record(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::KnightPlayed { .. } => self.knights += 1,
                Event::RoadBuildingPlayed { .. } => self.road_building += 1,
                Event::YearOfPlentyPlayed { .. } => self.year_of_plenty += 1,
                Event::MonopolyPlayed { .. } => self.monopoly += 1,
                _ => {}
            }
        }
    }

    fn total(&self) -> u32 {
        self.knights + self.road_building + self.year_of_plenty + self.monopoly
    }
}

/// Every resource card, development card and road is in a hand, the bank, the deck, on
/// the board, or was played.
fn assert_accounted_for(state: &GameState, plays: &Plays, seed: u64) {
    let held: u32 = state.players().iter().map(|p| p.hand.total()).sum();
    assert_eq!(
        held + state.bank().total(),
        5 * BANK_PER_RESOURCE,
        "seed {seed}"
    );
    let in_hands: usize = state
        .players()
        .iter()
        .map(|p| p.development_cards.len())
        .sum();
    let in_hands = u32::try_from(in_hands + state.development_cards_remaining()).unwrap();
    assert_eq!(in_hands + plays.total(), 25, "seed {seed}");
    let knights: u32 = state.players().iter().map(|p| p.knights_played).sum();
    assert_eq!(knights, plays.knights, "seed {seed}");
    for (seat, player) in state.players().iter().enumerate() {
        let id = PlayerId::from_index(seat);
        let placed = state.grid().edges().filter(|&e| state.road(e) == Some(id));
        let placed = u32::try_from(placed.count()).unwrap();
        assert_eq!(
            player.pieces.roads + placed,
            ROADS_PER_PLAYER,
            "seed {seed}"
        );
    }
}

#[test]
fn random_games_with_every_card_keep_the_queries_honest_and_every_card_accounted_for() {
    let mut all = Plays::default();
    for seed in 0..20 {
        let mut state = after_setup(seed);
        let mut picks = Rng::new(Seed(seed ^ 0xdec4));
        let mut plays = Plays::default();
        for _ in 0..300 {
            if matches!(state.phase(), Phase::GameOver { .. }) {
                break;
            }
            assert_playable_matches_apply(&state);
            match state.phase() {
                Phase::Main => assert_queries_match_apply(&state),
                Phase::RoadBuilding { .. } => assert_edges_match_apply(&state),
                _ => {}
            }
            let events = play_random_step(&mut state, &mut picks);
            plays.record(&events);
            assert_accounted_for(&state, &plays, seed);
        }
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(serde_json::from_str::<GameState>(&json).unwrap(), state);
        all.knights += plays.knights;
        all.road_building += plays.road_building;
        all.year_of_plenty += plays.year_of_plenty;
        all.monopoly += plays.monopoly;
    }
    assert!(all.knights > 0);
    assert!(all.road_building > 0);
    assert!(all.year_of_plenty > 0);
    assert!(all.monopoly > 0);
}

/// A random trade the bank accepts from the active player for a resource they hold none of.
fn random_bank_trade(state: &GameState, picks: &mut Rng) -> Option<Action> {
    let player = state.active_player();
    let hand = state.players()[player.index()].hand;
    let missing = Resource::ALL.into_iter().filter(|&r| hand.get(r) == 0);
    let trades: Vec<Action> = missing
        .flat_map(|receive| {
            Resource::ALL.map(|give| {
                let count = state.trade_ratios(player).get(give);
                Action::trade_with_bank(player, give, count, receive)
            })
        })
        .filter(|trade| state.clone().apply(trade).is_ok())
        .collect();
    let index = picks.below(u32::try_from(trades.len()).unwrap().max(1)) as usize;
    trades.into_iter().nth(index)
}

#[test]
fn random_two_player_games_play_to_a_winner() {
    for seed in 0..20 {
        let mut state = after_setup_of(&THREE[..2], seed);
        let mut picks = Rng::new(Seed(seed ^ 0x2222));
        let mut plays = Plays::default();
        let mut steps = 0;
        while !matches!(state.phase(), Phase::GameOver { .. }) {
            // Without the bank, a player who never produces a resource stays stuck.
            let trade = random_bank_trade(&state, &mut picks);
            let events = match trade {
                Some(trade) => state.apply(&trade).expect("checked above"),
                None => play_random_step(&mut state, &mut picks),
            };
            plays.record(&events);
            steps += 1;
            assert!(steps < 20_000, "seed {seed} never ends");
        }
        assert_accounted_for(&state, &plays, seed);
        let Phase::GameOver { winner } = state.phase() else {
            unreachable!("the loop ends when the game does");
        };
        assert!(state.total_victory_points(winner) >= 10, "seed {seed}");
    }
}
