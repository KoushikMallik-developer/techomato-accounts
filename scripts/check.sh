#!/usr/bin/env sh
# Full verification: run from the repository root.
set -e
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd apps/desktop
npx tsc --noEmit
npx vitest run
npx vite build
