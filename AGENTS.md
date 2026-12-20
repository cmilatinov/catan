# Repository Guidance

Catan is a board game built as a [Calyx](https://github.com/cmilatinov/calyx-rust)
project. The engine is a path dependency on `../calyx-rust`; engine and editor
guidance lives in that repository's `AGENTS.md` and `docs/`, in particular:

- `docs/design/project/project-assembly.md` - why this crate must build against the
  same engine checkout, toolchain and lockfile versions as the editor.
- `docs/design/project/standalone-player.md` - the `catan-game` player binary.
- `docs/design/scene/components.md` - component traits and lifecycle hooks.
- `docs/process/agent-loop.md` - driving the editor with `calyx_ctl` to verify changes.

`rust-toolchain.toml`, `.cargo/config.toml` and `Cargo.lock` are copied from
`calyx-rust`. When the engine moves its toolchain or dependencies, move them here too,
or the project assembly links a different engine build than the editor.

Checks are declared in `agentic.toml`; run them with `agentic local validate`.

Never add AI attribution: no `Co-Authored-By` trailers, generated-with footers or agent
tags in commits, PR titles, PR bodies or comments.
