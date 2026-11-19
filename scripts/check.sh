#!/usr/bin/env bash
# All repository gates. Run before declaring any change complete (CONTRIBUTING.md).
#
# Since slice WS-K22 (the review of the checks, C1 to C5) the same checks run in four phases, side
# by side where nothing shares what another uses, each check with the flags it had:
#   1. serial, failing fast: rustfmt; the workspace's build; the test binaries compiled once
#      (cargo test --no-run), and export.rs's on the release binary; the release binary; a fresh
#      image for the image suite's legs;
#   2. four lanes side by side, each into a log of its own printed whole when it ends —
#      T, the test binaries through tools/test_binaries.py, as many at once as three quarters of
#      the memory allow (tools/machine.py), then the doc tests; L, every clippy run and rustdoc,
#      under nice; P, the Python checks; I, `lint corpus` and Conformance-LevelZero under the
#      reference executor, deterministic per seed whatever runs beside them, then the barrier-verify
#      binary built under nice into target/barrier-verify (slice WS-Z0), since slice WS-RC1 with
#      heap-verify as well (ADR-034 E.4);
#   3. the quiet tail, one after another: the test binaries whose tests time themselves, each
#      alone, the image suite and the legs under the parallel executor, the image suite under
#      barrier-verify (ADR-033 B.8) and, since slice WS-RC1, under --gc-compact always with the
#      heap verifier after every compaction (ADR-034 E.4), then the measuring builds' tests, which
#      relink target/debug/manytalk (the lanes' integration tests and legs run that binary, so
#      nothing relinks it before they end), and the default build again;
#   4. the verdict: every lane's and step's outcome; `all gates passed` only when every one passed.
# Each step opens with its start time and closes with its wall time (C5).
set -euo pipefail
cd "$(dirname "$0")/.."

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

check_dir=target/check
mkdir -p "$check_dir"

# --- 1. Serial, failing fast ---------------------------------------------------------------------

step "cargo fmt --check"
cargo fmt --all --check

step "cargo build"
cargo build --workspace --quiet

step "cargo test --no-run (every test binary of the workspace, compiled once; WS-K22, C1)"
cargo test --workspace --no-run --message-format=json-render-diagnostics > "$check_dir/test-messages.json"

step "cargo build --release -p manytalk (the image suite's binary, WS-K14), export.rs's test in release (C2)"
cargo build --release -p manytalk
# export.rs's export of ToolSession takes about 460 s on the debug binary and seconds on this one:
# its test, ignored under debug assertions, is compiled here in --release with the file's other
# tests and runs in lane T beside the debug binaries.
cargo test --release -p manytalk --test export --no-run --message-format=json-render-diagnostics \
    >> "$check_dir/test-messages.json"

step "a fresh image for the legs (ADR-022 K.5)"
./target/debug/manytalk build corpus -o target/check-level0/kernel.mtimage

# --- 2. Four lanes side by side ------------------------------------------------------------------

lane_t() {
    step "cargo test: the test binaries side by side (tools/test_binaries.py; WS-K22, C1)"
    python3 -B tools/test_binaries.py run --messages "$check_dir/test-messages.json" --select shared \
        --record target/test-binaries.json --logs "$check_dir/test-binaries"
    step "cargo test --doc"
    cargo test --workspace --doc
    step "lane T done"
}

lane_l() {
    # Under nice where the system has it: a cold tree's clippy runs would otherwise take every
    # core beside the tests' timing assertions (the review's C4).
    local low=()
    if command -v nice > /dev/null 2>&1; then
        low=(nice)
    fi
    step "cargo clippy (warnings are errors)"
    ${low[@]+"${low[@]}"} cargo clippy --workspace --all-targets --quiet -- -D warnings

    step "cargo clippy --features barrier-stats (ADR-021 E.4 a's measuring build, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-authority -p manytalk --all-targets \
        --features mt-authority/barrier-stats,manytalk/barrier-stats --quiet -- -D warnings

    step "cargo clippy --features level0-stats (slice WS-L1.5's measuring build, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-interp -p manytalk --all-targets \
        --features mt-interp/level0-stats,manytalk/level0-stats --quiet -- -D warnings

    step "cargo clippy --features level0-trace (ADR-028 K.2's measuring build, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-interp -p mt-facilities -p manytalk --all-targets \
        --features mt-interp/level0-trace,mt-facilities/level0-trace,manytalk/level0-trace \
        --quiet -- -D warnings

    step "cargo clippy --features level0-bound (ADR-029 A.2's measuring build, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p mt-authority -p mt-interp -p manytalk --all-targets \
        --features mt-heap/level0-bound,mt-authority/level0-bound,mt-interp/level0-bound,manytalk/level0-bound \
        --quiet -- -D warnings

    # Since slice WS-RC2 with compact-budget (ADR-034 B.3's measuring build), which WS-P10.1 builds
    # beside gc-log.
    step "cargo clippy --features gc-log,compact-budget (ADR-031 I.1, ADR-034 B.3; never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p manytalk --all-targets \
        --features mt-heap/gc-log,mt-heap/compact-budget,manytalk/gc-log,manytalk/compact-budget \
        --quiet -- -D warnings

    step "cargo clippy --features gc-census (ADR-031 I.2's measuring build, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p mt-authority -p mt-interp -p manytalk --all-targets \
        --features mt-heap/gc-census,mt-authority/gc-census,mt-interp/gc-census,manytalk/gc-census \
        --quiet -- -D warnings

    step "cargo clippy --features placement (ADR-025 H.4, H.5's measuring build, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p mt-interp -p manytalk --all-targets \
        --features mt-heap/placement,mt-interp/placement,manytalk/placement --quiet -- -D warnings

    step "cargo clippy --features count-up-knobs (ADR-032 D.4's measuring build, D105, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p mt-interp -p manytalk -p mt-conformance --all-targets \
        --features mt-heap/count-up-knobs,mt-interp/count-up-knobs,manytalk/count-up-knobs,mt-conformance/count-up-knobs \
        --quiet -- -D warnings

    step "cargo clippy --features barrier-verify (ADR-033 B.8's test build, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p manytalk --all-targets \
        --features mt-heap/barrier-verify,manytalk/barrier-verify --quiet -- -D warnings

    step "cargo clippy --features heap-verify (ADR-034 E.4's test build, never shipped; slice WS-RC0)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p manytalk --all-targets \
        --features mt-heap/heap-verify,manytalk/heap-verify --quiet -- -D warnings

    step "cargo clippy --features barrier-verify,heap-verify (both verifiers in one build)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p manytalk --all-targets \
        --features mt-heap/barrier-verify,mt-heap/heap-verify,manytalk/barrier-verify,manytalk/heap-verify \
        --quiet -- -D warnings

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
        ${low[@]+"${low[@]}"} cargo clippy --workspace --all-targets --target "$target" --quiet -- -D warnings
        ${low[@]+"${low[@]}"} cargo clippy --workspace --all-targets --all-features --target "$target" --quiet -- -D warnings
    done
    RUSTDOCFLAGS="-D warnings" ${low[@]+"${low[@]}"} cargo doc --workspace --no-deps --target "${windows_targets[0]}" --quiet

    step "cargo doc (warnings are errors)"
    RUSTDOCFLAGS="-D warnings" ${low[@]+"${low[@]}"} cargo doc --workspace --no-deps --quiet
    step "lane L done"
}

lane_p() {
    step "conformance matrix check (with the staged-conformance statement's rows, ADR-021 A.2)"
    python3 tools/spec_matrix.py --check

    step "documentation (every relative link in *.md resolves, no line begins with >>; ADR-021 H)"
    python3 tools/docs_check.py

    step "the command line's page names every command, option, variable and feature (docs/cli.md)"
    python3 -I tools/cli_doc_check.py

    step "embedded web assets up to date (web/embed.py --check, ADR-021 J.2)"
    python3 web/embed.py --check

    step "conformance tools tests"
    python3 -B -m unittest discover -s tools/tests
    step "lane P done"
}

lane_i() {
    step "manytalk lint corpus (capture plans and boundary captures)"
    ./target/debug/manytalk lint corpus

    step "Conformance-LevelZero under --level0, the reference executor (ADR-022 K.5)"
    ./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0 \
        --filter Conformance-LevelZero

    step "Conformance-LevelZero under --level0=broad, the reference executor (ADR-028 N.5; slice WS-D9.1)"
    ./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0=broad \
        --filter Conformance-LevelZero

    # The quiet tail's barrier-verify binary, in a target directory of its own (no lock shared
    # with the lanes' cargo runs), under nice as lane L's builds are.
    local low=()
    if command -v nice > /dev/null 2>&1; then
        low=(nice)
    fi
    # Since slice WS-RC1 with heap-verify as well (ADR-034 E.4): the heap verifier after every
    # collection, and the roots' third visit of every compaction, in the quiet tail's runs.
    step "cargo build --release --features barrier-verify,heap-verify into target/barrier-verify (ADR-033 B.8's and ADR-034 E.4's test builds, never shipped)"
    CARGO_TARGET_DIR=target/barrier-verify ${low[@]+"${low[@]}"} cargo build --release -p manytalk \
        --features manytalk/barrier-verify,manytalk/heap-verify --quiet

    step "lane I done"
}

lanes=(T L P I)
pids=()
for lane in "${lanes[@]}"; do
    log=$check_dir/lane-$lane.log
    # Each lane in a subshell of its own, failing at its first failing command (set -e).
    ( set -e; step_name=; "lane_$(echo "$lane" | tr 'TLPI' 'tlpi')" ) > "$log" 2>&1 &
    pids+=("$!")
done
step "four lanes side by side: T the test binaries, L clippy and rustdoc, P the Python checks, I the reference legs"
lane_failed=()
for i in "${!lanes[@]}"; do
    status=0
    wait "${pids[$i]}" || status=$?
    printf '\n---- lane %s (%s) ----\n' "${lanes[$i]}" "$check_dir/lane-${lanes[$i]}.log"
    cat "$check_dir/lane-${lanes[$i]}.log"
    if [[ $status -ne 0 ]]; then
        printf 'check.sh: lane %s FAILED (exit %d)\n' "${lanes[$i]}" "$status"
        lane_failed+=("${lanes[$i]}")
    else
        printf 'check.sh: lane %s passed\n' "${lanes[$i]}"
    fi
done
if [[ ${#lane_failed[@]} -gt 0 ]]; then
    step "FAILED: lane(s) ${lane_failed[*]}; the quiet tail does not run"
    exit 1
fi

# --- 3. The quiet tail ---------------------------------------------------------------------------

# The test binaries whose tests time themselves against an upper bound, one at a time with nothing
# beside them (tools/test_binaries.py's SOLO; this slice's second check read the count-up's
# budget spent beside the others), and the image suite under the reference executor, whose three
# tests that time themselves and two classes that serve in real time want the machine as alone.
step "cargo test: the test binaries that time themselves, each alone (tools/test_binaries.py --select solo)"
python3 -B tools/test_binaries.py run --messages "$check_dir/test-messages.json" --select solo \
    --record target/test-binaries.json --logs "$check_dir/test-binaries"

step "the whole image suite, the reference executor, on the release binary (WS-K14; the suite's per-test limits need it)"
./target/release/manytalk test --image target/check-level0/kernel.mtimage

step "Conformance-LevelZero under --level0, the parallel executor (ADR-022 K.5)"
./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0 --parallel \
    --filter Conformance-LevelZero

step "Conformance-LevelZero under --level0=broad, the parallel executor (ADR-028 N.5; slice WS-D9.1)"
./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0=broad --parallel \
    --filter Conformance-LevelZero

step "the whole image suite, the parallel executor, on the release binary (WS-K14)"
./target/release/manytalk test --image target/check-level0/kernel.mtimage --parallel

# ADR-033 B.8 (slice WS-Z0; the owner's decisions D101, D102 question 12): no store bypasses the
# store site. Every collection compares the oop slots the last one left with its snapshot and
# aborts on a change the site did not record; the binary reports what it verified as it returns.
step "the image suite under barrier-verify, the reference executor, MANYTALK_GC_STRESS=10000 (ADR-033 B.8)"
MANYTALK_GC_STRESS=10000 ./target/barrier-verify/release/manytalk test \
    --image target/check-level0/kernel.mtimage

step "the image suite under barrier-verify, 15 workers, MANYTALK_GC_STRESS=10000 (ADR-033 B.8)"
MANYTALK_GC_STRESS=10000 ./target/barrier-verify/release/manytalk test \
    --image target/check-level0/kernel.mtimage --workers 15

# ADR-034 E.4 (slice WS-RC1): the sliding compaction under stress, every collection compacting at
# 15 workers, whose stopped workers take its seats: the check before each slide, the roots'
# records and third visit, the heap verifier after each compaction, and barrier-verify's
# comparison across it.
step "the image suite under --gc-compact always, 15 workers, MANYTALK_GC_STRESS=10000, the heap verifier after every compaction (ADR-034 E.4)"
MANYTALK_GC_STRESS=10000 ./target/barrier-verify/release/manytalk test \
    --image target/check-level0/kernel.mtimage --workers 15 --gc-compact always

step "cargo test --features level0-bound (the census: its unit tests and the fresh test end to end)"
cargo test -p mt-interp --lib --features mt-interp/level0-bound -- level0_bound
cargo test -p manytalk --test level0_bound --features manytalk/level0-bound

step "cargo test --features gc-log,compact-budget (the record's, the knob's, budget's unit tests)"
cargo test -p mt-heap --lib --features mt-heap/gc-log,mt-heap/compact-budget \
    -- gc_log nursery budget

# Since slice WS-RC2 with compact-budget, whose cli branch the same build runs (the review's n7:
# about a second more).
step "cargo test --features gc-census (its unit test, J.3's test; with compact-budget the cli's)"
cargo test -p mt-heap --lib --features mt-heap/gc-census -- gc_census
cargo test -p manytalk --test gc_census --features manytalk/gc-census,manytalk/compact-budget
cargo test -p manytalk --bin manytalk --features manytalk/gc-census,manytalk/compact-budget \
    -- gc_compact

step "cargo test --features count-up-knobs (the count-up's knobs and the probe, D108)"
cargo test -p mt-heap --lib --features mt-heap/count-up-knobs,mt-heap/gc-log -- count_up gc_log

step "cargo test --features barrier-verify (B.8's seeded defects, the overflow, B.4's thread test)"
cargo test -p mt-heap --lib --features mt-heap/barrier-verify -- barrier_verify

step "cargo test --features heap-verify (the heap's property tests, the verifier after every collection; ADR-034 E.4)"
cargo test -p mt-heap --test properties --features mt-heap/heap-verify

# The integration tests above leave target/debug/manytalk built with their measuring feature (cargo
# links the binary each test runs there); the default build again, never a census.
step "cargo build -p manytalk (the default build again)"
cargo build -p manytalk --quiet

step "all gates passed"
