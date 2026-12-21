//! The match module stays free of the engine, so it builds and tests without it and a
//! transport adapter alone ties it to the engine's network.

const SOURCES: &[(&str, &str)] = &[
    ("online.rs", include_str!("../../online.rs")),
    ("online/client.rs", include_str!("../client.rs")),
    ("online/host.rs", include_str!("../host.rs")),
    ("online/lobby.rs", include_str!("../lobby.rs")),
    ("online/match_state.rs", include_str!("../match_state.rs")),
    ("online/memory.rs", include_str!("../memory.rs")),
    ("online/message.rs", include_str!("../message.rs")),
    ("online/transport.rs", include_str!("../transport.rs")),
    ("online/tests.rs", include_str!("../tests.rs")),
    ("online/tests/lobby.rs", include_str!("lobby.rs")),
    ("online/tests/play.rs", include_str!("play.rs")),
    ("online/tests/rejoin.rs", include_str!("rejoin.rs")),
    (
        "online/tests/trade_and_discard.rs",
        include_str!("trade_and_discard.rs"),
    ),
];

#[test]
fn online_uses_no_engine_crate_and_only_the_rules() {
    for (path, source) in SOURCES {
        for forbidden in ["calyx_engine", "eframe", "egui"] {
            assert!(
                !source.contains(forbidden),
                "{path} refers to `{forbidden}`"
            );
        }
        for (offset, _) in source.match_indices("crate::") {
            assert!(
                source[offset..].starts_with("crate::rules"),
                "{path} refers to a crate module other than the rules"
            );
        }
    }
}
