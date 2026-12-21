//! Games played through the rules to the states the view tests need.

use crate::rules::{
    Action, Dice, GameState, Phase, PlayerColour, PlayerId, Resource, ResourceCounts, Rng,
    RobberStep, Seed, HIGHEST_FACE, LOWEST_FACE,
};

/// A three-player game on `seed` with setup done on the first legal spots, waiting for
/// the first roll.
pub(super) fn after_setup(seed: u64) -> GameState {
    let colours = [PlayerColour::Red, PlayerColour::Blue, PlayerColour::Green];
    let mut state = GameState::new(&colours, Seed(seed)).expect("three distinct colours");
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
