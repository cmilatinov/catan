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

It opens the project's `startup_scene` on the main menu, where Local game leads to the
setup of a game on one screen and Quit closes the player. Right-drag orbits the camera around the
table, dragging with the wheel pressed moves it over the table, and the scroll wheel zooms. Enter
or T opens the chat.

Each new game draws a fresh map, which lies on the table before the game starts. The local setup
and the host's lobby draw another one with New map, and choose how it is laid out: Balanced
spreads land, numbers and resources over the map, and Random leaves them as shuffled. To replay a board, for tests or
screenshots, set `CATAN_SEED` to a whole number before starting the player, such
as `$env:CATAN_SEED = "7"`.

#### A copy for another PC

The player uses the files beside its executable when it finds `project.toml` and
`engine-assets` there. Such a folder runs on a PC without the repository or Rust. Build the
player with the C runtime and `std` linked in, and without a console window:

```
$env:RUSTFLAGS = "-Ctarget-feature=+crt-static -Cdebug-assertions=n"
cargo rustc --release --locked --target x86_64-pc-windows-msvc --bin catan-game -- "-Clink-arg=/SUBSYSTEM:WINDOWS" "-Clink-arg=/ENTRY:mainCRTStartup"
```

Then put these in one folder and zip it:

- `target\x86_64-pc-windows-msvc\release\catan-game.exe`
- `project.toml` and `assets` from this directory
- `assets` from `$engineRoot`, renamed to `engine-assets`

Start the copy once before sending it. Its logs are in `logs` beside the executable. Everyone
in an online game needs the same build.

#### Online game

Host online on the main menu opens a lobby on UDP port 7878 and shows the address the
others type under Join online. The host starts the game once 2 to 4 players are in, one
per machine. These variables do the same without clicks:

| Variable | Meaning |
| --- | --- |
| `CATAN_HOST` | `1` hosts on port 7878, a number on that port, and an address such as `127.0.0.1:7878` on that one interface |
| `CATAN_JOIN` | The host's address, `ip` or `ip:port` |
| `CATAN_NAME` | The player's name, which must differ from everyone else's |
| `CATAN_START` | On the host, starts the game once this many players are in: 2 to 4 |

A game of three on one machine takes three players, each started from its own terminal:

```
$env:CATAN_HOST = "127.0.0.1:7878"; $env:CATAN_START = "3"; $env:CATAN_NAME = "Ann"   # first
$env:CATAN_JOIN = "127.0.0.1:7878"; $env:CATAN_NAME = "Bob"                          # second
$env:CATAN_JOIN = "127.0.0.1:7878"; $env:CATAN_NAME = "Cleo"                         # third
```

A player who drops pauses the game for everyone. Starting their player again with the same
`CATAN_JOIN` and `CATAN_NAME` takes their seat back. After a crash the host needs up to 15
seconds to notice, and refuses the name until then. When the host leaves, the game ends for
everyone.

## Table and lamp models

`assets/models/table.glb` and `assets/models/lamp.glb` are built by
[Blender](https://www.blender.org) 5.2, not modelled by hand. The scripts in
`tools/art/table/` model detailed parts, bake their color, relief, roughness and
occlusion onto the game's meshes, and pack the maps into the models. To change
them, edit the scripts and run:

```
blender --background --factory-startup --python-exit-code 1 --python tools/art/table/build.py
```

Add `-- table` or `-- lamp` to build one of them, and `--maps <folder>` after it to
keep the maps as JPEGs too. The bakes use an NVIDIA GPU when there is one. Keep the
names of the meshes and materials: `table.cxscene` finds them by name.

## Token and port art

The pictures in `assets/tokens` and `assets/ports`, their normal and roughness maps and
`assets/models/port.obj` are rendered from 3D scenes that `tools/art/board` builds in
Blender 5.2. To change them, edit the scripts and run, from this directory:

```
blender --background --factory-startup --python-exit-code 1 --python tools/art/board/render.py
```

`-- --only tokens/06,ports` renders some of them, and `-- --scale 0.5 --samples 16
--out <directory>` makes quick previews elsewhere. The scenes use fixed seeds, so a rerun
draws the same pictures.

## Piece models

Blender builds the settlement, city, road, robber, dice, number token, tile and sea
models in `assets/models`, and bakes the maps of the pieces and the dice in
`assets/textures` (`pieces_*`, `robber_*` and `die_*`). To change them, edit
`tools/art/pieces` and run Blender 5.2 or later from this directory:

```
blender --background --factory-startup --python-exit-code 1 --python tools/art/pieces/build.py
```

It needs no add-ons and takes a few minutes. The bakes are seeded, so a rerun gives
the same files. `-- --samples 16` after the command bakes faster for a trial, and
`-- --output <dir>` writes to the `models` and `textures` folders of another
directory.

The settlement, city and road share one set of maps without a hue, which the game
tints with the player's color. The robber has its own colors: its shape is
`assets/models/robber.obj` itself, and `robber.py` gives it a UV layout and paints
each part by where it lies. `board_shapes.py` keeps the UV layouts of the tile and the
token, since their pictures are drawn for them. `sea.py` shapes the ring of water to the
supplied picture `assets/board.png`: it holds where the drawn coast's corners lie in the
picture, so change those if the picture changes.

## Mouse icons

The mouse icons of the control hints are drawn by a script. To change them, edit it and
run, from this directory:

```
blender --background --factory-startup --python-exit-code 1 --python tools/art/icons/mouse.py
```

## Development card faces

The monopoly and victory point faces are rendered from the Blender
scenes in `tools/art/cards`. The other card faces are supplied pictures. With Blender
5.2 on the `PATH`, run from this directory:

```
blender --background --factory-startup --python-exit-code 1 --python tools/art/cards/cards.py
```

It writes `assets/card_<name>.png` for each card. Name cards after a `--` to render only
those, and add `--samples 16 --out <folder>` for a quick look in another folder.

The game only reads the pictures. To use a picture of your own for one of these cards,
save it over the card's file, 1024 pixels square and framed like `assets/card_knight.png`,
and remove the card from `cards.py` and its scene from `scenes.py`.

## Fireplace room sky

`assets/sky/fireplace_room.hdr`, the room round the table, is rendered from a scene that
`tools/art/room/room.py` models from scratch. It needs Blender 5.2 and downloads nothing.
To change the room, edit the script and run, from this directory:

```
blender --background --factory-startup --python-exit-code 1 --python tools/art/room/room.py
```

A rerun gives the same room: two runs at 4096 x 2048 differed in fewer than 1 of 1,000
pixels, by one step of the file format. The 8192 x 4096 picture takes about 30 minutes on
an RTX 2070. It is the widest texture Calyx loads, and GitHub refuses files over 100 MB.
For a quick look, write a small one somewhere else:

```
blender --background --factory-startup --python-exit-code 1 --python tools/art/room/room.py -- --width 1024 --samples 48 --out preview.hdr
```

The room is in metres. One unit of the table scene is 4 cm, so the table measures 1.0 m by
0.84 m there. The picture is taken over the table's centre, 1.9 m above the floor.
