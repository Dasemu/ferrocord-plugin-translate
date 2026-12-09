# Contributing

- Logic goes in the pure modules (`src/api.rs`, `src/text.rs`, `src/cache.rs`) with unit
  tests; `src/lib.rs` is only glue to the host calls.
- Before a PR: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo clippy --target wasm32-unknown-unknown --release -- -D warnings`, then `./build.sh`
  and `FERROCORD_EXPECT_WASM=1 cargo test` (the smoke test loads the built wasm in wasmi).
- Declare exact hosts in `plugin.toml` (a test checks the default server is listed). Request the minimum permissions; Ferrocord shows them to the user on enable.
- Conventional Commits (`feat:`, `fix:`, `docs:`, `test:`, `chore:`). Branch from `development` as `feat/*` or `fix/*` and open the PR against `development`.
  The version is bumped automatically (see the Git workflow section in `CLAUDE.md`), never by hand.
- Never add automatic sending: the plugin only acts on an explicit menu click or `/tr`.
