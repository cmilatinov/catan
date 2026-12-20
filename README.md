# Catan

A board game built on the [Calyx](https://github.com/cmilatinov/calyx-rust) engine.

## Setup

Clone this repo next to `calyx-rust` (the engine is a path dependency on
`../calyx-rust`):

```
dev/git/
  calyx-rust/
  catan/
```

## Build

```
cargo build
```

## Run

In the editor (from `calyx-rust`):

```
calyx_ctl launch --release --project ../catan
```

Standalone player:

```
cargo build --release --bin catan-game
```

The player loads the engine's shaders from `assets` in its working directory, so
give it `calyx-rust` as its working directory, and put the toolchain's `std` DLL
on `PATH`, since the crate links it dynamically. From this directory, in
PowerShell:

```
$env:PATH = "$(rustc --print target-libdir);$env:PATH"
Start-Process target\release\catan-game.exe -WorkingDirectory ..\calyx-rust
```

It opens the project's `startup_scene`. Right-drag orbits the camera around the
table, and the scroll wheel zooms.
