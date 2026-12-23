//! Games played through the rules to the states the view tests need.

use crate::rules::{
    Action, DevelopmentCard, Dice, GameState, Phase, PlayerColor, PlayerId, Resource,
    ResourceCounts, Rng, RobberStep, Seat, Seed, HIGHEST_FACE, LOWEST_FACE,
};

/// A three-player game on `seed` with setup done on the first legal spots, waiting for
/// the first roll.
pub(super) fn after_setup(seed: u64) -> GameState {
    let colors = [PlayerColor::Red, PlayerColor::Blue, PlayerColor::Green];
    play_setup(GameState::new(&colors, Seed(seed)).expect("three distinct colors"))
}

/// [`after_setup`] with players whose names are as long as a player can type.
pub(super) fn after_setup_with_long_names(seed: u64) -> GameState {
    let seats = [
        ("Alexandra ", PlayerColor::Red),
        ("Bartholom ", PlayerColor::Blue),
        ("Cleopatra ", PlayerColor::Green),
    ]
    .map(|(part, color)| Seat {
        name: part.repeat(5).trim_end().to_owned(),
        color,
    });
    play_setup(GameState::with_seats(&seats, Seed(seed)).expect("three distinct colors"))
}

fn play_setup(mut state: GameState) -> GameState {
    while state.phase().setup_step().is_some() {
        let player = state.active_player();
        let action = match state.legal_corners().first() {
            Some(&corner) => Action::place_settlement(player, corner),
            None => Action::place_road(player, state.legal_edges()[0]),
        };
        state.apply(&action).expect("a legal setup placement");
    }
    state
}

/// A game whose active player just won it with victory point cards.
pub(super) fn won_game() -> GameState {
    let mut state = after_setup(7);
    let winner = state.active_player();
    for _ in 0..10 {
        state.deal_development_card(winner, DevelopmentCard::VictoryPoint, 0);
    }
    let dice = seeded_dice(&state);
    let roll = Action::roll(winner, dice);
    state.apply(&roll).expect("a legal roll");
    assert_eq!(state.phase(), Phase::GameOver { winner });
    state
}

/// Rolls and ends turns, building nothing, until `reached` holds after a roll. A 7 is
/// played out on the first legal choices. Returns `None` if `reached` never holds.
pub(super) fn play_until(
    mut state: GameState,
    reached: impl Fn(&GameState) -> bool,
) -> Option<GameState> {
    for _ in 0..500 {
        let player = state.active_player();
        let dice = seeded_dice(&state);
        state.apply(&Action::roll(player, dice)).ok()?;
        if reached(&state) {
            return Some(state);
        }
        play_out_robber(&mut state);
        if reached(&state) {
            return Some(state);
        }
        state.apply(&Action::end_turn(player)).ok()?;
    }
    None
}

/// Plays a robber phase through on the first legal choices.
pub(super) fn play_out_robber(state: &mut GameState) {
    while let Phase::Robber(step) = state.phase() {
        let active = state.active_player();
        let action = match step {
            RobberStep::Discard => {
                let player = state.discarding_players()[0];
                Action::discard(player, first_cards(state, player))
            }
            RobberStep::Move => Action::move_robber(active, state.legal_robber_tiles()[0]),
            RobberStep::Steal { .. } => Action::steal(active, state.legal_steal_targets()[0]),
        };
        state.apply(&action).expect("a legal robber choice");
    }
}

/// The discard `player` owes, taken resource by resource.
fn first_cards(state: &GameState, player: PlayerId) -> ResourceCounts {
    let hand = state.player(player).hand;
    let mut owed = state.cards_to_discard(player);
    let mut cards = ResourceCounts::default();
    for resource in Resource::ALL {
        let count = hand.get(resource).min(owed);
        cards.add(resource, count);
        owed -= count;
    }
    cards
}

/// Dice drawn straight from the state's throw seed, standing in for the physics throw so
/// view tests play many turns quickly. The same state always gives the same dice.
pub(super) fn seeded_dice(state: &GameState) -> Dice {
    let mut rng = Rng::new(Seed(state.throw_seed().value));
    let faces = HIGHEST_FACE - LOWEST_FACE + 1;
    Dice {
        first: rng.below(faces) + LOWEST_FACE,
        second: rng.below(faces) + LOWEST_FACE,
    }
}
