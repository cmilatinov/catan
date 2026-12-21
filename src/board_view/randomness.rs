//! Where a local game's randomness comes from: the seed it is drawn from, and the dice
//! until the physics throw decides them.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::rules::{Dice, GameState, Rng, Seed, HIGHEST_FACE, LOWEST_FACE};

/// The environment variable that fixes a game's seed, for tests and screenshots.
pub(super) const SEED_VARIABLE: &str = "CATAN_SEED";

/// The seed a new game is drawn from: `CATAN_SEED` when it holds a number, otherwise a
/// fresh one from the clock.
pub(super) fn game_seed() -> Seed {
    let variable = std::env::var(SEED_VARIABLE).ok();
    let fixed = seed_from(variable.as_deref());
    if variable.is_some() && fixed.is_none() {
        eprintln!("Catan ignored {SEED_VARIABLE}: it is not a whole number");
    }
    fixed.unwrap_or_else(clock_seed)
}

/// The seed `value` names, if it is a whole number that fits in 64 bits.
fn seed_from(value: Option<&str>) -> Option<Seed> {
    value?.trim().parse().ok().map(Seed)
}

fn clock_seed() -> Seed {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    Seed(nanos as u64)
}

/// The dice the Roll button takes until the physics dice land: drawn from the state's
/// throw seed, so a seed still replays the same game.
pub(super) fn stand_in_dice(state: &GameState) -> Dice {
    let mut rng = Rng::new(Seed(state.throw_seed().value));
    let faces = HIGHEST_FACE - LOWEST_FACE + 1;
    Dice {
        first: rng.below(faces) + LOWEST_FACE,
        second: rng.below(faces) + LOWEST_FACE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Action, PlayerColour};

    #[test]
    fn the_seed_variable_takes_whole_numbers_only() {
        assert_eq!(seed_from(Some("42")), Some(Seed(42)));
        assert_eq!(seed_from(Some(" 7 ")), Some(Seed(7)));
        assert_eq!(seed_from(Some("0")), Some(Seed(0)));
        assert_eq!(seed_from(Some("seven")), None);
        assert_eq!(seed_from(Some("-1")), None);
        assert_eq!(seed_from(Some("18446744073709551616")), None);
        assert_eq!(seed_from(None), None);
    }

    #[test]
    fn stand_in_dice_are_faces_that_change_from_roll_to_roll() {
        let mut state = crate::board_view::test_games::after_setup(3);
        let mut totals = Vec::new();
        for _ in 0..40 {
            let player = state.active_player();
            let dice = stand_in_dice(&state);
            assert!(dice.is_valid(), "{dice:?}");
            assert_eq!(
                stand_in_dice(&state),
                dice,
                "the same state throws the same"
            );
            state.apply(&Action::roll(player, dice)).unwrap();
            totals.push(dice.total());
            crate::board_view::test_games::play_out_robber(&mut state);
            state.apply(&Action::end_turn(player)).unwrap();
        }
        totals.sort_unstable();
        totals.dedup();
        assert!(totals.len() > 5, "the totals vary: {totals:?}");
    }

    #[test]
    fn a_fixed_seed_gives_the_same_board() {
        let colours = [PlayerColour::Red, PlayerColour::Blue, PlayerColour::Green];
        let first = GameState::new(&colours, seed_from(Some("11")).unwrap()).unwrap();
        let second = GameState::new(&colours, seed_from(Some("11")).unwrap()).unwrap();
        assert_eq!(first.board(), second.board());
    }
}
