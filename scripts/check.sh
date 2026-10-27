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

step "cargo clippy --features barrier-stats (ADR-021 E.4 a's measuring build, never shipped)"
cargo clippy -p mt-authority -p manytalk --all-targets \
    --features mt-authority/barrier-stats,manytalk/barrier-stats --quiet -- -D warnings

step "cargo doc (warnings are errors)"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --quiet

step "manytalk lint corpus (capture plans and boundary captures)"
./target/debug/manytalk lint corpus

step "conformance matrix check (with the staged-conformance statement's rows, ADR-021 A.2)"
python3 tools/spec_matrix.py --check

step "documentation (every relative link in *.md resolves, no line begins with >>; ADR-021 H)"
python3 tools/docs_check.py

step "embedded web assets up to date (web/embed.py --check, ADR-021 J.2)"
python3 web/embed.py --check

step "conformance tools tests"
python3 -B -m unittest discover -s tools/tests

step "all gates passed"
