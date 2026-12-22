# Repository Guidance

Catan is a board game built as a [Calyx](https://github.com/cmilatinov/calyx-rust)
project. The engine is a git dependency on the `main` branch of
`https://github.com/cmilatinov/calyx-rust`, pinned to a commit by `Cargo.lock`; move
it with `cargo update -p calyx_engine`. To build against a local calyx-rust checkout,
use the `[patch]` override in `README.md` for the command at hand, for both
`calyx_engine` and `calyx_editor`, and never commit it or the lockfile it rewrites.
Engine and editor guidance lives in that repository's `AGENTS.md` and `docs/`, in
particular:

- `docs/design/project/project-assembly.md` - why this crate must build against the
  same engine checkout, toolchain and lockfile versions as the editor.
- `docs/design/project/standalone-player.md` - the `catan-game` player binary.
- `docs/design/scene/components.md` - component traits and lifecycle hooks.
- `docs/process/agent-loop.md` - driving the editor with `calyx_ctl` to verify changes.

`rust-toolchain.toml`, `.cargo/config.toml` and `Cargo.lock` are copied from
`calyx-rust`. When the engine moves its toolchain or dependencies, move them here too,
or the project assembly links a different engine build than the editor.

The editor is the `catan-editor` workspace member in `editor/`, built from this
workspace with `calyx_editor` from the same git source as `calyx_engine`. It needs the
engine's assets in its working directory, so start it from a calyx-rust tree at the
pinned commit (Cargo's git checkout of it will do):

- `calyx_ctl launch --project <catan>`, with `calyx_ctl` from that tree, builds and
  starts it with remote control on; drive it as `docs/process/agent-loop.md` says.
- `cargo run --manifest-path <catan>/Cargo.toml -p catan-editor -- <catan>` runs it
  with Cargo.

`cargo run -p catan-editor` from this directory fails to load the engine's shaders.

## Docs

When you need to understand an area, or doubt how or why it works, look for its doc here
first. Update a doc your change contradicts in the same change.

- [`docs/UI.md`](docs/UI.md): the UI design system. Follow it in every change to a screen,
  dialog, button, colour or control hint.

## Checks and commits

Checks are declared in `agentic.toml`; run them with `agentic local validate`.

Never add AI attribution: no `Co-Authored-By` trailers, generated-with footers or agent
tags in commits, PR titles, PR bodies or comments.
