#!/usr/bin/env bash
# All repository gates. Run before declaring any change complete (CONTRIBUTING.md).
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n==> %s\n' "$*"; }

step "cargo fmt --check"
cargo fmt --all --check

step "cargo build"
cargo build --workspace --quiet

step "cargo test"
cargo test --workspace --quiet

step "cargo clippy (warnings are errors)"
cargo clippy --workspace --all-targets --quiet -- -D warnings

step "cargo doc (warnings are errors)"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --quiet

step "manytalk lint corpus (capture plans and boundary captures)"
./target/debug/manytalk lint corpus

step "conformance matrix check"
python3 tools/spec_matrix.py --check

step "conformance tools tests"
python3 -B -m unittest discover -s tools/tests

step "all gates passed"
