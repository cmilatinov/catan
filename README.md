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

```
cargo run -p catan-editor -- .
```

To drive the editor with `calyx_ctl`, start it from a calyx-rust source tree at the commit
`Cargo.lock` pins, with `calyx_ctl` from that tree. This builds `catan-editor` in this
workspace and starts it with remote control on:

```
calyx_ctl launch --project ../catan
```

### Standalone player

```
cargo run --release --bin catan-game
```

It opens the project's `startup_scene` on the main menu, where Local game leads to the
setup of a game on one screen and Quit closes the player. Right-drag orbits the camera around the
table, dragging with the wheel pressed moves it over the table, and the scroll wheel zooms. Enter
or T opens the chat, and Escape opens a menu to leave the game or quit. A controller
works in the menus, and its Start button opens that one.

Each new game draws a fresh map, which lies on the table before the game starts. The local setup
and the host's lobby draw another one with New map, and choose how it is laid out: Balanced
spreads land, numbers and resources over the map, and Random leaves them as shuffled. To replay a board, for tests or
screenshots, set `CATAN_SEED` to a whole number before starting the player, such
as `$env:CATAN_SEED = "7"`.

#### A copy for another PC

In the editor, open File > Package Game and click Package. It builds the game into
`dist/Catan-release`, a folder that runs on a Windows PC without the repository or Rust.
"Create zip" also writes `dist/Catan-release.zip` to send. The title, the executable's name
and its icon come from `project.toml`, and Edit > Project Settings changes them.

With an editor that `calyx_ctl` started, this does the same without the zip:

```
calyx_ctl --project ../catan package
```

Start the copy once before sending it. Its logs are in `logs` beside the executable. Everyone
in an online game needs the same build.

#### Playing with Steam friends

Play with Steam friends on the main menu opens a lobby for up to four, without a form. Invite
friends opens Steam's invite dialog. A friend who accepts, or uses Join Game in their Steam
friends list, joins the lobby at once from the main menu, its forms or the local setup. In a lobby
or a game, Catan first asks whether to leave it. They must have Catan open first, and need no
address or open port. Everyone plays under their Steam name.

A player who drops pauses the game for everyone, and Join Game on a friend in it takes their seat
back. A friend without a seat cannot join a started game. When the host leaves, the game ends for
everyone.

Steam must run before Catan starts, and without it the entry is greyed out. `steam_app_id` in
`project.toml` is 480, Valve's test ID, so Steam shows its name and not Catan's. Remove
the line in an uncommitted edit to run the game without connecting to Steam. The editor never
starts Steam.

#### Online game over an address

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
keep the maps as JPEGs too. The bakes run on the processor, since two bakes on a
graphics card differ in a few pixels. The table takes about ten minutes. Keep the names
of the meshes and materials: `table.cxscene` finds them by name.

The table's top is the sea, which `sea` in `materials.py` draws. Its shallows and foam follow
the island's coast, so `TILE_RADIUS` in `coast.py` must match the one in `src/board_view.rs`.
The noise and the bakes are seeded, so a rerun gives the same file.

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

Blender builds the settlement, city, road, robber, dice, number token and tile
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
token, since their pictures are drawn for them.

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
