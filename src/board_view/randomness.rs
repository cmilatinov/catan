//! Where a new game's randomness comes from: the seed it is drawn from. The dice are
//! thrown in the physics from the state's throw seed (see [`crate::dice`]).

use std::time::{SystemTime, UNIX_EPOCH};

use crate::rules::Seed;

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
    fixed.unwrap_or_else(fresh_seed)
}

/// The seed `value` names, if it is a whole number that fits in 64 bits.
fn seed_from(value: Option<&str>) -> Option<Seed> {
    value?.trim().parse().ok().map(Seed)
}

/// A seed from the clock.
pub(super) fn fresh_seed() -> Seed {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    Seed(nanos as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{GameState, PlayerColor};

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
    fn a_fixed_seed_gives_the_same_board() {
        let colors = [PlayerColor::Red, PlayerColor::Blue, PlayerColor::Green];
        let first = GameState::new(&colors, seed_from(Some("11")).unwrap()).unwrap();
        let second = GameState::new(&colors, seed_from(Some("11")).unwrap()).unwrap();
        assert_eq!(first.board(), second.board());
    }
}
