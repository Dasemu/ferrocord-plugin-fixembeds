# Contributing

- Pure logic lives in `src/rewrite.rs` with unit tests (`cargo test`); keep the
  wasm glue in `src/lib.rs` thin.
- Adding a site: extend `Site` (hosts, mirrors, path rules), add its settings to
  `plugin.toml` (`<key>` bool and `<key>_service` choice, choices must match
  `Site::services`) and add tests, including a "post vs non-post path" case.
- Run `cargo fmt`, `cargo clippy --all-targets --target wasm32-unknown-unknown -- -D warnings`
  and `cargo test` before opening a PR. Conventional Commits.
- Request the minimum permissions; the manifest parser rejects unknown keys.
- Do not add features that send messages without an explicit user action.
- Branch from `development` as `feat/*` or `fix/*` and open the PR against `development`.
  The version is bumped automatically (see the Git workflow section in `CLAUDE.md`), never by hand.
