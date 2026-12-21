#!/usr/bin/env bash
# Local checks mirroring CI: format, clippy, tests, UI syntax.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
node --check ui/app.js
echo "All checks passed."
