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
path for one command:

```
cargo build --config 'patch."https://github.com/cmilatinov/calyx-rust".calyx_engine.path="../calyx-rust/crates/calyx_engine"'
```

The path is relative to the current directory. The engine's other crates
(`calyx_engine_derive`, `calyx_shader` and so on) follow from the local
checkout's path dependencies. Cargo rewrites `Cargo.lock` to point at the
checkout while the override is active, so don't commit the override or that
lockfile; restore the lockfile with `git checkout Cargo.lock`.

### Editor and project assembly

The editor must build the same engine source as this crate, or the project
assembly links a different engine build than the editor (see calyx-rust
`docs/design/project/project-assembly.md`). Today the editor is built from a
calyx-rust checkout, so that checkout has to be at the commit `Cargo.lock`
pins, or catan has to build with the `[patch]` override above pointing at it.
cmilatinov/calyx-rust#711, in progress, builds the editor from this workspace
so both use whatever engine source this crate uses.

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
