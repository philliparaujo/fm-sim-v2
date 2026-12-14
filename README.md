# FM Sim v2

A browser football management roguelike: build a team from a random base roster and a draft, train it through a 14-game season, and watch (or coach) 11-on-11 games simulated play by play. The successor to [FM Sim](https://github.com/philliparaujo/fm-sim), rebuilt from scratch in Rust compiled to WebAssembly.

**Status:** Phase 5 (game flow and play calling) done. The page plays full simulated games: clock, downs, kicks, overtime and AI play calling, with an optional coach mode. See [plan.md](plan.md) for the design and roadmap.

## Layout

| Path | What |
|---|---|
| `crates/sim` | Deterministic play and game simulation: physics, 3D ball, agents |
| `crates/league` | League layer: config, schedule (rosters, draft and training to come) |
| `crates/wasm` | Thin `wasm-bindgen` API for the browser |
| `crates/harness` | Native CLI: benchmarks, determinism checks, metrics |
| `web` | Vite + Svelte 5 + TypeScript + Three.js front end |

## Prerequisites

- Rust (stable, via rustup) with the `wasm32-unknown-unknown` target. `rust-toolchain.toml` requests it automatically.
- On Windows: Visual Studio Build Tools with the C++ workload (for the native linker).
- `wasm-pack`: `cargo install wasm-pack --locked`
- Node.js 24+

## Commands

```sh
# Rust
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run --release -p harness -- determinism
cargo run --release -p harness -- bench
cargo run --release -p harness -- plays 20000   # metrics over random plays
cargo run --release -p harness -- games 200     # metrics over full games
cargo run --release -p harness -- game 1        # one game's play-by-play
cargo run --release -p harness -- ep 2000       # regenerate the expected-points table
cargo run --release -p harness -- play 1 4      # one play's calls and event log
cargo run --release -p harness -- trace 1 4     # that play every 0.1 s: ball, target, nearest defenders
cargo run --release -p harness -- field 1 4 3   # all 22 players' spots, jobs and blocks every 0.3 s

# Web (from web/)
npm install
npm run dev      # builds the WASM module (debug) and starts Vite
npm run build    # release WASM + production bundle in web/dist
npm run check    # svelte-check type checking
```

## Determinism

The sim must produce identical results natively and in the browser. All randomness comes from seeded PCG streams, time advances in fixed 30 Hz ticks, and transcendental math goes through `libm`. CI checks this by comparing the native harness's state hash with the WASM build's hash for the same seed.

## License

MIT
