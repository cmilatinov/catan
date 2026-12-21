# Catan

A board game built on the [Calyx](https://github.com/cmilatinov/calyx-rust) engine.

## Engine dependency

`calyx_engine` comes from the `main` branch of
`https://github.com/cmilatinov/calyx-rust`, and `Cargo.lock` pins the commit. A
plain clone of this repository builds; it doesn't need a calyx-rust checkout
next to it.

To move to the latest engine commit:

```
cargo update -p calyx_engine
```

`rust-toolchain.toml`, `.cargo/config.toml` and the other versions in
`Cargo.lock` follow calyx-rust at the pinned commit. When the engine moves its
toolchain or dependencies, copy them over in the same change.

### Building against a local calyx-rust checkout

To try engine changes before they reach `main`, override the git source with a
path for one command. Override `calyx_engine` and `calyx_editor` together, so
the editor builds against the same engine:

```
cargo build --config 'patch."https://github.com/cmilatinov/calyx-rust".calyx_engine.path="../calyx-rust/crates/calyx_engine"' --config 'patch."https://github.com/cmilatinov/calyx-rust".calyx_editor.path="../calyx-rust/crates/calyx_editor"'
```

The paths are relative to the current directory. The engine's other crates
(`calyx_engine_derive`, `calyx_shader` and so on) follow from the local
checkout's path dependencies. Cargo rewrites `Cargo.lock` to point at the
checkout while the override is active, so don't commit the override or that
lockfile; restore the lockfile with `git checkout Cargo.lock`.

### Editor and project assembly

The editor is the `catan-editor` package in `editor/`, a member of this
workspace. It takes `calyx_editor` from the same git source as `calyx_engine`,
so the editor and the project assembly are built in one workspace and link
one engine build (see calyx-rust `docs/design/project/project-assembly.md`,
"A project outside the workspace"). A `cargo update -p calyx_engine` moves
both, since they come from one git source.

## Build

```
cargo build
```

## Run

### Editor

The editor finds the engine's assets in its working directory, so start it
from a calyx-rust source tree at the commit `Cargo.lock` pins. With
`calyx_ctl` from that tree:

```
calyx_ctl launch --project ../catan
```

`launch` builds `catan-editor` in this workspace, then starts it with the
calyx-rust tree as its working directory. Without `calyx_ctl`, run the editor
with Cargo from that tree:

```
cargo run --manifest-path ../catan/Cargo.toml -p catan-editor -- ../catan
```

Cargo reads `rust-toolchain.toml` and `.cargo/config.toml` from the current
directory, which match this repository's at the pinned commit. `cargo run -p
catan-editor` from this directory builds the editor, but it stops with
`scene renderer asset shaders/mesh/pbr failed to load`, since this directory
has no engine `assets`. The source Cargo fetched for the git dependency is a
calyx-rust tree too; the player section below shows how to find it.

### Standalone player

```
cargo build --release --bin catan-game
```

The player loads the engine's shaders from `assets` in its working directory, so
its working directory must be the root of a calyx-rust source tree. It doesn't
need a separate checkout: the source Cargo fetched for the git dependency has
`assets` too. The crate also links the toolchain's `std` DLL dynamically, so put
it on `PATH`. From this directory, in PowerShell:

```
$env:PATH = "$(rustc --print target-libdir);$env:PATH"
$engine = (cargo metadata --format-version 1 | ConvertFrom-Json).packages |
  Where-Object name -eq calyx_engine
$engineRoot = Split-Path (Split-Path (Split-Path $engine.manifest_path))
Start-Process target\release\catan-game.exe -WorkingDirectory $engineRoot
```

With the `[patch]` override, `$engineRoot` is the local checkout instead.

It opens the project's `startup_scene`. Right-drag orbits the camera around the
table, and the scroll wheel zooms.

Each new game draws a fresh random board. To replay a board, for tests or
screenshots, set `CATAN_SEED` to a whole number before starting the player, such
as `$env:CATAN_SEED = "7"`.

## Table and lamp models

`assets/models/table.glb` and `assets/models/lamp.glb` are generated, not modelled
by hand. To change them, edit `examples/table_model/` and run:

```
cargo run --example table_model
```

The table's materials read the textures in `assets/textures` by relative path, so
keep the model and the textures where they are. The glTF import keeps the
textures' repeat wrapping, which a texture loaded on its own does not.

## Room sky

`assets/sky/winter_lodge_4k.hdr` is converted from the developer's 8000 x 4000
panorama `examples/sky_hdr/winter_lodge_8k.jpg`. To change it, edit the grade in
`examples/sky_hdr/main.rs` and run:

```
cargo run --release --example sky_hdr
```

The converter linearizes the JPG, scales it to 4096 x 2048 (the most the engine's
1024-pixel sky cube map can show), turns it so the fireplace is off to the side of
the table and the room shows behind it, dims the room a little so the lamp-lit board
stands out, and lifts the fire and lamp highlights up to three times so they light
the board.

## Asset credits

The winter lodge panorama (`examples/sky_hdr/winter_lodge_8k.jpg`, converted to
`assets/sky/winter_lodge_4k.hdr`) was supplied by the developer and is the room's sky
light and background.

These assets come from [Poly Haven](https://polyhaven.com) under
[CC0](https://polyhaven.com/license):

| Asset | Used for | Source |
| --- | --- | --- |
| Dark Wood texture, 2k (`assets/textures/dark_wood_*`) | The table's wood | https://polyhaven.com/a/dark_wood |
| Stretch Poplin texture, 2k (`assets/textures/stretch_poplin_*`) | The table's felt, tinted green | https://polyhaven.com/a/stretch_poplin |
