//! The rules stay free of the engine, so they build and test without it.

const SOURCES: &[(&str, &str)] = &[
    ("rules.rs", include_str!("../rules.rs")),
    ("rules/board.rs", include_str!("board.rs")),
    ("rules/board/tests.rs", include_str!("board/tests.rs")),
    ("rules/game.rs", include_str!("game.rs")),
    (
        "rules/game/development.rs",
        include_str!("game/development.rs"),
    ),
    (
        "rules/game/tests/development_cards.rs",
        include_str!("game/tests/development_cards.rs"),
    ),
    ("rules/game/progress.rs", include_str!("game/progress.rs")),
    (
        "rules/game/tests/progress_cards.rs",
        include_str!("game/tests/progress_cards.rs"),
    ),
    (
        "rules/game/longest_road.rs",
        include_str!("game/longest_road.rs"),
    ),
    (
        "rules/game/longest_road/tests.rs",
        include_str!("game/longest_road/tests.rs"),
    ),
    (
        "rules/game/player_trade.rs",
        include_str!("game/player_trade.rs"),
    ),
    (
        "rules/game/tests/player_trade.rs",
        include_str!("game/tests/player_trade.rs"),
    ),
    ("rules/game/robber.rs", include_str!("game/robber.rs")),
    (
        "rules/game/tests/robber.rs",
        include_str!("game/tests/robber.rs"),
    ),
    (
        "rules/game/test_support.rs",
        include_str!("game/test_support.rs"),
    ),
    ("rules/game/tests.rs", include_str!("game/tests.rs")),
    ("rules/game/trade.rs", include_str!("game/trade.rs")),
    (
        "rules/game/tests/trade.rs",
        include_str!("game/tests/trade.rs"),
    ),
    ("rules/game/turn.rs", include_str!("game/turn.rs")),
    ("rules/hex.rs", include_str!("hex.rs")),
    ("rules/hex/tests.rs", include_str!("hex/tests.rs")),
    ("rules/rng.rs", include_str!("rng.rs")),
    ("rules/rng/tests.rs", include_str!("rng/tests.rs")),
];

#[test]
fn rules_use_no_engine_crate() {
    for (path, source) in SOURCES {
        for forbidden in ["calyx_engine", "eframe", "egui", "crate::"] {
            assert!(
                !source.contains(forbidden),
                "{path} refers to `{forbidden}`"
            );
        }
    }
}
