#!/usr/bin/env bash
# All repository gates. Run before declaring any change complete (CONTRIBUTING.md).
set -euo pipefail
cd "$(dirname "$0")/.."

# Each step opens with its start time and closes with its wall time (WS-K22, C5), so that a log
# says where a check spends its minutes.
step_name=
step_started=$SECONDS
step() {
    if [[ -n $step_name ]]; then
        printf '<== %s: %d s\n' "$step_name" $((SECONDS - step_started))
    fi
    step_name=$*
    step_started=$SECONDS
    printf '\n==> %s (%s)\n' "$*" "$(date +%H:%M:%S)"
}

step "cargo fmt --check"
cargo fmt --all --check

step "cargo build"
cargo build --workspace --quiet

step "cargo test"
# Not --quiet: cargo names each test binary (its Running line) and libtest each test (WS-K22, C5).
cargo test --workspace

step "cargo clippy (warnings are errors)"
cargo clippy --workspace --all-targets --quiet -- -D warnings

step "cargo clippy --features barrier-stats (ADR-021 E.4 a's measuring build, never shipped)"
cargo clippy -p mt-authority -p manytalk --all-targets \
    --features mt-authority/barrier-stats,manytalk/barrier-stats --quiet -- -D warnings

step "cargo clippy --features level0-stats (slice WS-L1.5's measuring build, never shipped)"
cargo clippy -p mt-interp -p manytalk --all-targets \
    --features mt-interp/level0-stats,manytalk/level0-stats --quiet -- -D warnings

step "cargo clippy --features level0-trace (ADR-028 K.2's measuring build, never shipped)"
cargo clippy -p mt-interp -p mt-facilities -p manytalk --all-targets \
    --features mt-interp/level0-trace,mt-facilities/level0-trace,manytalk/level0-trace \
    --quiet -- -D warnings

step "cargo clippy --features level0-bound (ADR-029 A.2's measuring build, never shipped)"
cargo clippy -p mt-heap -p mt-authority -p mt-interp -p manytalk --all-targets \
    --features mt-heap/level0-bound,mt-authority/level0-bound,mt-interp/level0-bound,manytalk/level0-bound \
    --quiet -- -D warnings

step "cargo test --features level0-bound (the census: its unit tests and the fresh test end to end)"
cargo test -p mt-interp --lib --features mt-interp/level0-bound -- level0_bound
cargo test -p manytalk --test level0_bound --features manytalk/level0-bound

step "cargo clippy --features gc-log (ADR-031 I.1's measuring build, never shipped)"
cargo clippy -p mt-heap -p manytalk --all-targets \
    --features mt-heap/gc-log,manytalk/gc-log --quiet -- -D warnings

step "cargo test --features gc-log (the per-collection record's unit test)"
cargo test -p mt-heap --lib --features mt-heap/gc-log -- gc_log

step "cargo clippy --features gc-census (ADR-031 I.2's measuring build, never shipped)"
cargo clippy -p mt-heap -p mt-authority -p mt-interp -p manytalk --all-targets \
    --features mt-heap/gc-census,mt-authority/gc-census,mt-interp/gc-census,manytalk/gc-census \
    --quiet -- -D warnings

step "cargo test --features gc-census (its unit test and J.3's test against the hand counts)"
cargo test -p mt-heap --lib --features mt-heap/gc-census -- gc_census
cargo test -p manytalk --test gc_census --features manytalk/gc-census
# The integration tests above leave target/debug/manytalk built with their measuring feature (cargo
# links the binary each test runs there); the steps below run the default build, never a census.
cargo build -p manytalk --quiet

step "cargo clippy --features placement (ADR-025 H.4, H.5's measuring build, never shipped)"
cargo clippy -p mt-heap -p mt-interp -p manytalk --all-targets \
    --features mt-heap/placement,mt-interp/placement,manytalk/placement --quiet -- -D warnings

step "cargo clippy --features count-up-knobs (ADR-032 D.4's measuring build, D105, never shipped)"
cargo clippy -p mt-heap -p mt-interp -p manytalk -p mt-conformance --all-targets \
    --features mt-heap/count-up-knobs,mt-interp/count-up-knobs,manytalk/count-up-knobs,mt-conformance/count-up-knobs \
    --quiet -- -D warnings

step "cargo test --features count-up-knobs (the count-up's knobs and the probe, D108)"
cargo test -p mt-heap --lib --features mt-heap/count-up-knobs,mt-heap/gc-log -- count_up gc_log

step "cargo clippy and cargo doc for Windows, x86_64 and ARM64 (ADR-024 A.5)"
windows_targets=(x86_64-pc-windows-msvc aarch64-pc-windows-msvc)
sysroot="$(rustc --print sysroot)"
for target in "${windows_targets[@]}"; do
    if [[ ! -d "$sysroot/lib/rustlib/$target" ]]; then
        echo "check.sh: the target $target is not installed; contributors install both with" >&2
        echo "    rustup target add ${windows_targets[*]}" >&2
        exit 1
    fi
done
for target in "${windows_targets[@]}"; do
    # Default features and all features: an arm under `cfg(not(feature = …))` compiles only
    # without the feature.
    cargo clippy --workspace --all-targets --target "$target" --quiet -- -D warnings
    cargo clippy --workspace --all-targets --all-features --target "$target" --quiet -- -D warnings
done
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --target "${windows_targets[0]}" --quiet

step "cargo doc (warnings are errors)"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --quiet

step "manytalk lint corpus (capture plans and boundary captures)"
./target/debug/manytalk lint corpus

step "Conformance-LevelZero under --level0, both executors (ADR-022 K.5; a fresh image)"
./target/debug/manytalk build corpus -o target/check-level0/kernel.mtimage
./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0 \
    --filter Conformance-LevelZero
./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0 --parallel \
    --filter Conformance-LevelZero

step "Conformance-LevelZero under --level0=broad, both executors (ADR-028 N.5; slice WS-D9.1)"
./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0=broad \
    --filter Conformance-LevelZero
./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0=broad --parallel \
    --filter Conformance-LevelZero

step "the whole image suite, both executors, on the release binary (WS-K14; the suite's per-test limits need it)"
cargo build --release -p manytalk
./target/release/manytalk test --image target/check-level0/kernel.mtimage
./target/release/manytalk test --image target/check-level0/kernel.mtimage --parallel

step "conformance matrix check (with the staged-conformance statement's rows, ADR-021 A.2)"
python3 tools/spec_matrix.py --check

step "documentation (every relative link in *.md resolves, no line begins with >>; ADR-021 H)"
python3 tools/docs_check.py

step "embedded web assets up to date (web/embed.py --check, ADR-021 J.2)"
python3 web/embed.py --check

step "conformance tools tests"
python3 -B -m unittest discover -s tools/tests

step "all gates passed"
