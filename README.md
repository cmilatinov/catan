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
cargo run --release --bin catan-game
```
