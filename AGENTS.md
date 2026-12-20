# Repository Guidance

Catan is a board game built as a [Calyx](https://github.com/cmilatinov/calyx-rust)
project. The engine is a git dependency on the `main` branch of
`https://github.com/cmilatinov/calyx-rust`, pinned to a commit by `Cargo.lock`; move
it with `cargo update -p calyx_engine`. To build against a local calyx-rust checkout,
use the `[patch]` override in `README.md` for the command at hand and never commit it
or the lockfile it rewrites. Engine and editor guidance lives in that repository's
`AGENTS.md` and `docs/`, in particular:

- `docs/design/project/project-assembly.md` - why this crate must build against the
  same engine checkout, toolchain and lockfile versions as the editor.
- `docs/design/project/standalone-player.md` - the `catan-game` player binary.
- `docs/design/scene/components.md` - component traits and lifecycle hooks.
- `docs/process/agent-loop.md` - driving the editor with `calyx_ctl` to verify changes.

`rust-toolchain.toml`, `.cargo/config.toml` and `Cargo.lock` are copied from
`calyx-rust`. When the engine moves its toolchain or dependencies, move them here too,
or the project assembly links a different engine build than the editor. The editor
must build the same engine source as this crate: today that means a calyx-rust
checkout at the pinned commit, until cmilatinov/calyx-rust#711 builds the editor from
this workspace.

Checks are declared in `agentic.toml`; run them with `agentic local validate`.

Never add AI attribution: no `Co-Authored-By` trailers, generated-with footers or agent
tags in commits, PR titles, PR bodies or comments.
