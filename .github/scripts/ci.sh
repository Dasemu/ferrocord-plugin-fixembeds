#!/usr/bin/env bash
# Same checks as the `ci` job in .github/workflows/ci.yml; used by Claude Code hooks.
# Usage: ci.sh [install|quick|full]
set -euo pipefail
MODE="${1:-full}"
cd "$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
case "$MODE" in
  install)
    rustup target add wasm32-unknown-unknown
    rustup component add rustfmt clippy
    cargo fetch
    ;;
  quick)
    cargo fmt --check
    cargo clippy --target wasm32-unknown-unknown -- -D warnings
    cargo clippy --all-targets -- -D warnings
    ;;
  full)
    cargo fmt --check
    cargo clippy --target wasm32-unknown-unknown -- -D warnings
    cargo clippy --all-targets -- -D warnings
    ./build.sh
    FIXEMBEDS_EXPECT_WASM=1 cargo test
    ;;
  *) echo "usage: $0 [install|quick|full]" >&2; exit 2 ;;
esac
echo "ci.sh $MODE: ok"
