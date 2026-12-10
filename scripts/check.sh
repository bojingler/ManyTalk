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
#      under nice; P, the Python checks; I, `lint corpus`, since slice WS-CC1 the Claude Code
#      plugin's check (tools/plugin_check.py, which needs the binary; ADR-035 H.5), on the branch
#      TESSERA the plugin tessera's (tessera/tools/plugin_check.py, T36), and
#      Conformance-LevelZero under the reference executor, deterministic per seed whatever runs
#      beside them, then the verifying binary built under nice into target/barrier-verify (slice
#      WS-Z0's barrier-verify), since slice WS-RC1 with heap-verify as well (ADR-034 E.4), since
#      slice WS-FC4 with the frozen code region's verifier, frozen-verify (ADR-033 G.8, H.3);
#   3. the quiet tail, one after another: the test binaries whose tests time themselves, each
#      alone, the image suite and the legs under the parallel executor, the image suite under the
#      verifying binary with the frozen region formed — the reference executor and 15 workers
#      (barrier-verify, ADR-033 B.8), and since slice WS-RC1 --gc-compact always with the heap
#      verifier after every compaction (ADR-034 E.4), the region verifier after every collection
#      in all three (slice WS-FC4) — and one leg without the region (`--gc-frozen-code off`), then
#      the measuring builds' tests, which relink target/debug/manytalk (the lanes' integration
#      tests and legs run that binary, so nothing relinks it before they end), the region's seeded
#      defects among them (frozen-verify), and the default build again;
#   4. the verdict: every lane's and step's outcome; `all gates passed` only when every one passed.
# Each step opens with its start time and closes with its wall time (C5).
#
# Since slice WS-J5a the JIT is on by default under the parallel executor (ADR-036 F, D164 (2)):
# every run whose subject is the interpreter under the parallel executor states `--jit off` — the
# whole suite and the verifying binary's three runs at 15 workers —, the JIT's gates state `--jit
# on`, and the rest take the default: the Rust tests, which test what ships, and the Level 0 legs,
# which run interpreted whatever the setting (D.4 (b)). No JIT setting of the caller's shell
# reaches a run, so the default is the binary's.
set -euo pipefail
cd "$(dirname "$0")/.."
unset MANYTALK_JIT MANYTALK_JIT_STRESS MANYTALK_JIT_CODE_BUDGET MANYTALK_JIT_CODE_LIMIT MANYTALK_JIT_STATS \
    MANYTALK_JIT_CENSUS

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

    # Slice WS-RC2d: compact-budget retired (ADR-034 B.3, D116: `auto` took its meaning).
    step "cargo clippy --features gc-log (ADR-031 I.1's measuring build, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p manytalk --all-targets \
        --features mt-heap/gc-log,manytalk/gc-log --quiet -- -D warnings

    step "cargo clippy --features gc-census (ADR-031 I.2's measuring build, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p mt-authority -p mt-interp -p manytalk --all-targets \
        --features mt-heap/gc-census,mt-authority/gc-census,mt-interp/gc-census,manytalk/gc-census \
        --quiet -- -D warnings

    step "cargo clippy --features interp-stats (J0's measuring build, D163, never shipped; WS-J0A)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p mt-interp -p manytalk --all-targets \
        --features mt-heap/interp-stats,mt-interp/interp-stats,manytalk/interp-stats \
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

    # ADR-033 stage C (slice WS-FC4; WS-FC1's review, n3): the frozen code region's measuring and
    # test builds, never shipped. Each also compiles on Linux, where this script lints the host;
    # the Windows targets below lint them under --all-features, which takes the measuring arm
    # `zeroed-semispaces` (the reservation's arm with the region is linted at the default
    # features; slice WS-FC2 linted these builds on it by hand).
    step "cargo clippy --features frozen-knobs (ADR-033 H.2's measuring build, never shipped; slice WS-FC1)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p manytalk --all-targets \
        --features mt-heap/frozen-knobs,manytalk/frozen-knobs --quiet -- -D warnings

    step "cargo clippy --features frozen-verify (ADR-033 G.8's test build, never shipped; slice WS-FC1)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p manytalk --all-targets \
        --features mt-heap/frozen-verify,manytalk/frozen-verify --quiet -- -D warnings

    step "cargo clippy --features frozen-census (ADR-033 stage C's census, never shipped; slice WS-Z5)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p manytalk --all-targets \
        --features mt-heap/frozen-census,manytalk/frozen-census --quiet -- -D warnings

    step "cargo clippy --features barrier-verify,heap-verify,frozen-verify (the verifying binary's three verifiers in one build)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-heap -p manytalk --all-targets \
        --features mt-heap/barrier-verify,mt-heap/heap-verify,mt-heap/frozen-verify,manytalk/barrier-verify,manytalk/heap-verify,manytalk/frozen-verify \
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

    # ADR-036 A.2 (slice WS-J1a): the JIT's encoder's golden encodings against the system's
    # assembler for arm64, where one is installed (a skip line where none is).
    step "the JIT's golden encodings against the system's assembler (tools/a64_golden_check.py)"
    python3 -I tools/a64_golden_check.py

    # ADR-036 J2 (slice WS-J2a): the x86-64 encoder's golden encodings and the templates' golden
    # listing against the system's assembler for x86-64, where one is installed (a skip line
    # where none is).
    step "the JIT's x86-64 goldens and listing against the system's assembler (tools/x64_golden_check.py)"
    python3 -I tools/x64_golden_check.py

    # D161 (slice WS-K52): the tracked THIRD-PARTY-NOTICES.txt is what the generator writes for the
    # toolchain, the list and the records, a failure otherwise; for a toolchain the list is not
    # for, a warning naming the refresh (D154).
    step "the tracked third-party notice is the generator's (THIRD-PARTY-NOTICES.txt; D161)"
    python3 -B tools/third_party_notices.py combined --check

    step "embedded web assets up to date (web/embed.py --check, ADR-021 J.2)"
    python3 web/embed.py --check

    step "conformance tools tests"
    python3 -B -m unittest discover -s tools/tests

    # The branch TESSERA: its tools' tests (tessera/tools/tests), the plugin check's among them.
    step "the TESSERA tools' tests (tessera/tools/tests)"
    python3 -B -m unittest discover -s tessera/tools/tests
    step "lane P done"
}

lane_i() {
    step "manytalk lint corpus (capture plans and boundary captures)"
    ./target/debug/manytalk lint corpus

    # Slice WS-CC1 (ADR-035 H.5): the Claude Code plugin against this build — its manifests at the
    # workspace's version, every tool its skills and docs/claude-code.md name in the image's table
    # (manytalk mcp --list-tools over the fresh image), references/tools.md that table's
    # rendering, every example a skill marks evaluated, the server's instructions within E.9's
    # bound. claude plugin validate runs only under MT_PLUGIN_VALIDATE=1, the administrator's
    # opt-in, and is reported skipped otherwise.
    step "the Claude Code plugin (tools/plugin_check.py, ADR-035 H.5)"
    python3 -B tools/plugin_check.py --manytalk ./target/debug/manytalk \
        --image target/check-level0/kernel.mtimage

    # The branch TESSERA's decision T36: the plugin `tessera` against the TESSERA project — its
    # manifests at the workspace's version, its references the renderings of tessera/docs/'s
    # pages, every class it names a class of the project, every example a skill marks evaluated
    # in the project's image (built over this binary into a scratch directory).
    step "the TESSERA plugin (tessera/tools/plugin_check.py, T36)"
    python3 -B tessera/tools/plugin_check.py --manytalk ./target/debug/manytalk

    step "Conformance-LevelZero under --level0, the reference executor (ADR-022 K.5)"
    ./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0 \
        --filter Conformance-LevelZero

    # Since slice WS-K50 with Example 20 (E-33.6-20), broader Level 0's suffix recovery, which only
    # the release gate's stage-8 step ran under the flag until a change elsewhere broke it there.
    step "Conformance-LevelZero and Example 20 under --level0=broad, the reference executor (ADR-028 N.5; slices WS-D9.1, WS-K50)"
    ./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0=broad \
        --filter Conformance-LevelZero --filter Example20Level0SuffixRecovery

    # The quiet tail's verifying binary, in a target directory of its own (no lock shared with the
    # lanes' cargo runs), under nice as lane L's builds are.
    local low=()
    if command -v nice > /dev/null 2>&1; then
        low=(nice)
    fi
    # Since slice WS-RC1 with heap-verify as well (ADR-034 E.4): the heap verifier after every
    # collection, and the roots' third visit of every compaction, in the quiet tail's runs. Since
    # slice WS-FC4 with frozen-verify (ADR-033 G.8, H.3): the frozen region's write guard in every
    # physical store, and after every collection the region against its load's snapshot, the
    # outward list's exactness and the symbol table's region Symbols.
    step "cargo build --release --features barrier-verify,heap-verify,frozen-verify into target/barrier-verify (ADR-033 B.8's and G.8's and ADR-034 E.4's test builds, never shipped)"
    CARGO_TARGET_DIR=target/barrier-verify ${low[@]+"${low[@]}"} cargo build --release -p manytalk \
        --features manytalk/barrier-verify,manytalk/heap-verify,manytalk/frozen-verify --quiet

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
# Since slice WS-J1c with its results file, the oracle of the JIT's differential below.
./target/release/manytalk test --image target/check-level0/kernel.mtimage --coverage -o "$check_dir/reference.json"

# The two Level 0 legs under the parallel executor take the JIT's default (slice WS-J5a): Level 0
# runs interpreted beside it (ADR-036 D.4 (b)), so they also show the default beside either form.
step "Conformance-LevelZero under --level0, the parallel executor (ADR-022 K.5)"
./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0 --parallel \
    --filter Conformance-LevelZero

step "Conformance-LevelZero and Example 20 under --level0=broad, the parallel executor (ADR-028 N.5; slices WS-D9.1, WS-K50)"
./target/debug/manytalk test --image target/check-level0/kernel.mtimage --level0=broad --parallel \
    --filter Conformance-LevelZero --filter Example20Level0SuffixRecovery

# Since slice WS-J5a the interpreter's run, `--jit off` stated (the JIT's differential below runs the
# same suite with the JIT on).
step "the whole image suite, the parallel executor, the interpreter (--jit off), on the release binary (WS-K14; slice WS-J5a)"
./target/release/manytalk test --image target/check-level0/kernel.mtimage --parallel --jit off

# ADR-033 B.8 (slice WS-Z0; the owner's decisions D101, D102 question 12): no store bypasses the
# store site. Every collection compares the oop slots the last one left with its snapshot and
# aborts on a change the site did not record; the binary reports what it verified as it returns.
# ADR-033 G.8, H.3 (slice WS-FC4): the frozen code region formed (`--gc-frozen-code on`, the
# setting stated so that the default does not decide it), the region verifier's write guard in
# every physical store and its checks after every collection, the heap verifier's too. Since slice
# WS-J5a the three runs at 15 workers state `--jit off`, the interpreter's runs (the JIT's verify
# lane below runs the verifying binary with the JIT on).
step "the image suite under the verifying binary, the region formed, the reference executor, MANYTALK_GC_STRESS=10000 (ADR-033 B.8, G.8)"
MANYTALK_GC_STRESS=10000 ./target/barrier-verify/release/manytalk test \
    --image target/check-level0/kernel.mtimage --gc-frozen-code on

step "the image suite under the verifying binary, the region formed, 15 workers, --jit off, MANYTALK_GC_STRESS=10000 (ADR-033 B.8, G.8)"
MANYTALK_GC_STRESS=10000 ./target/barrier-verify/release/manytalk test \
    --image target/check-level0/kernel.mtimage --workers 15 --gc-frozen-code on --jit off

# ADR-034 E.4 (slice WS-RC1): the sliding compaction under stress, every collection compacting at
# 15 workers, whose stopped workers take its seats: the check before each slide, the roots'
# records and third visit, the heap verifier after each compaction, and barrier-verify's
# comparison across it; since slice WS-FC4 with the region formed and its verifier, and once
# without it, the opt-out's leg (ADR-033 H.3).
step "the image suite under --gc-compact always, the region formed, 15 workers, --jit off, MANYTALK_GC_STRESS=10000, the verifiers after every compaction (ADR-034 E.4, ADR-033 G.8)"
MANYTALK_GC_STRESS=10000 ./target/barrier-verify/release/manytalk test \
    --image target/check-level0/kernel.mtimage --workers 15 --gc-compact always --gc-frozen-code on --jit off

step "the image suite under --gc-compact always, without the region (--gc-frozen-code off), 15 workers, --jit off, MANYTALK_GC_STRESS=10000 (ADR-034 E.4, ADR-033 H.3)"
MANYTALK_GC_STRESS=10000 ./target/barrier-verify/release/manytalk test \
    --image target/check-level0/kernel.mtimage --workers 15 --gc-compact always --gc-frozen-code off --jit off

# --- The JIT's gates (ADR-036 B.8, B.11; slice WS-J1c) --------------------------------------------
# The differential: the image suite, the stage-6 soak's selection over seeds 1..20 and
# tools/level0_diff.py's workloads (the stage-7 and stage-8 gates' kinds over seeds 1..50) and rows
# (E.5's rows' final states, Plain's whole state among them, and since slice WS-J3b3 five rows
# inside an attempt, D.3's mode: three loops in WS-J0A's form, stores into older objects and an
# aborted attempt's restored state) under --parallel --jit on against the
# reference executor's run above, the oracle (B.8), through tools/level0_diff.py's pairing: every
# outcome and message equal once the seed prefix is dropped (ADR-022 F.2), every test of the whole
# suite and of the soak's selection run, each run's JIT counting methods compiled and entries into
# compiled code (MANYTALK_JIT_STATS) — since slice WS-J3b3 code compiled for attempts too
# (`attempt_entries`) —, and each environment setting a run claims moving the count it
# moves: the code budget its flushes, the exit stress its exits at nine in ten entries or more, GC
# stress the collections it forced (`gc_stress`); a setting the binary reports ignored fails the
# run, and a malformed option is the command line's usage error. Beside it each mechanism once, not every
# product: B.1's exit stress with A.4's flush under a 1M code budget and B.2's collections moving
# methods (the frozen code region off, MANYTALK_GC_STRESS) in one run of the release binary; and
# the verifying binary with the JIT on — B.5's bypass test (barrier-verify: compiled code's stores
# exit to the interpreter's set_slot there, ADR-033's amendment, so that any other store shows) and
# the region's write guard (frozen-verify), B.2's GC stress, --gc-compact always and the heap
# verifier after every collection. Each suite runs its tests one at a time, a core or two, so the
# three lanes run side by side with nothing else beside them. Where the system gives no executable
# memory — anything but macOS on arm64 and Windows on x86-64 (slice WS-J2a) — `--jit on` runs
# interpreted with one notice
# (C.1): the step prints it and skips, its runs being the parallel executor's again. The soak's
# selection is the stage-6 gate's verbatim (tools/tests/test_level0_diff.py keeps the two equal).
jit_soak_filters=(
    --filter Conformance- --filter Examples-ProgrammingModel --filter SchedulerTest
    --filter ConcurrencyFacilitiesTest --filter HandOverTest --filter SharedCellLitmusTest
    --filter TaskSchedulingTest --filter RuntimeTablesTest --filter ReferenceFreeValueTest
    --filter ExportProjectionTest --filter ActorTest --filter PrimitiveBarrierTest
    --filter TranscriptServiceTest --filter SystemChangeNotifierTest --filter BorrowTest
    --filter AllocationLeaseTest --filter TaskScopeTest --filter ParallelCollectionTest
    --filter ReductionTest --filter StructuredPlanTest --filter StructuredTurnTest
    --filter CapturePlanTest --filter TransactionTest --filter TransactionLitmusTest
    --filter SharedRegionTest --filter AwaitAccessTest --filter TransactionFailureTest
    --filter SharedDictionaryTest --filter SharedQueueTest
    --filter NestedTransactionTest --filter TransactionalCollectionTest --filter FamilyLitmusTest
    --filter ChildFailureExportTest --filter TransactionLocalGrantTest
    --filter FamilyDiagnosticsTest
    --filter 'ToolSessionTest>>testShowsAFamilyAsATreeAndItsLocalGrantOnlyAsDiagnostics'
    --filter 'ToolSessionTest>>testOrdersTheAttemptsAsTheirFamiliesTree'
    --filter SharedCacheTest --filter WriteOnceTest --filter PackageManagerTest
)
step "the JIT's differential and stresses, --jit on against the reference executor, three lanes side by side (ADR-036 B.8, B.1, A.4, B.2, B.5; slice WS-J1c)"
jit_dir=$check_dir/jit
jit_image=target/check-level0/kernel.mtimage
jit_release=./target/release/manytalk
rm -rf "$jit_dir"
mkdir -p "$jit_dir"
# The settings no run of the JIT's gates inherits: each run sets its own alone.
jit_clean=(env -u MANYTALK_JIT -u MANYTALK_JIT_STRESS -u MANYTALK_JIT_CODE_BUDGET -u MANYTALK_JIT_STATS
    -u MANYTALK_JIT_CODE_LIMIT -u MANYTALK_JIT_CENSUS -u MANYTALK_GC_STRESS -u MANYTALK_GC_FROZEN_CODE)
# Where the JIT runs is the system's, not the binary's word (the review of ee8c30a9, finding 2): on
# macOS on arm64 and, since slice WS-J2a, on Windows on x86-64 the gates never skip, and C.1's
# notice there fails the step; elsewhere they skip. Since slice WS-J2b (the review of b404578b,
# note 5) rustc's host triple decides, the target the gates' binaries are built for: x64 Git
# emulated on Windows on arm64 says MINGW64_NT-… x86_64 over an arm64 toolchain.
jit_system=$(rustc -vV | sed -n 's/^host: //p' | tr -d '\r')
case $jit_system in
    aarch64-apple-darwin | x86_64-pc-windows-msvc) jit_compiles=1 ;;
    *) jit_compiles=0 ;;
esac
jit_off=$("${jit_clean[@]}" "$jit_release" run --image "$jit_image" --parallel --jit on --eval nil 2>&1 > /dev/null \
    | grep 'the JIT is off' || true)
if [[ $jit_compiles -eq 0 ]]; then
    echo "check.sh: the JIT's gates skip on this system ($jit_system), where --jit on runs interpreted (the JIT compiles for macOS on arm64 and Windows on x86-64): ${jit_off:-no notice}"
elif [[ -n $jit_off ]]; then
    echo "check.sh: the JIT's gates FAILED: on $jit_system the JIT must run, and --jit on said: $jit_off"
    exit 1
else
    # jit_suite NAME BINARY [VARIABLE=VALUE...] -- OPTIONS...: the image suite with the JIT on, its
    # results file, its JIT counts and its standard error in $jit_dir, no setting of the JIT or the
    # collector inherited; a setting the binary reports and ignores fails the run.
    jit_suite() {
        local name=$1 binary=$2 settings=()
        shift 2
        while [[ $1 != -- ]]; do
            settings+=("$1")
            shift
        done
        shift
        printf '%s %s: %s %s test --jit on %s\n' "$(date +%H:%M:%S)" "$name" "${settings[*]-}" "$binary" "$*"
        local status=0
        "${jit_clean[@]}" MANYTALK_JIT_STATS="$jit_dir/$name.stats" ${settings[@]+"${settings[@]}"} \
            "$binary" test --image "$jit_image" --jit on "$@" --coverage -o "$jit_dir/$name.json" \
            2> "$jit_dir/$name.err" || status=$?
        cat "$jit_dir/$name.err"
        if grep -E '^manytalk: MANYTALK_[A-Z0-9_]+ ignored' "$jit_dir/$name.err"; then
            echo "check.sh: $name: the binary ignored a setting the run claims"
            status=1
        fi
        return $status
    }
    jit_lane_stress() {
        jit_suite stress "$jit_release" MANYTALK_JIT_STRESS=exit MANYTALK_JIT_CODE_BUDGET=1M \
            MANYTALK_GC_STRESS=10000 -- --parallel --gc-frozen-code off --timeout 60
    }
    jit_lane_verify() {
        jit_suite verify ./target/barrier-verify/release/manytalk MANYTALK_GC_STRESS=10000 -- --parallel \
            --gc-compact always --gc-frozen-code on --timeout 60
    }
    # Each of the lane's runs whatever another answered; the lane fails when one did.
    jit_lane_differential() {
        local failed=0
        jit_suite parallel "$jit_release" -- --parallel || failed=1
        jit_suite soak "$jit_release" -- --parallel --seeds 1..20 --test-budget 100 "${jit_soak_filters[@]}" \
            || failed=1
        python3 -B tools/level0_diff.py workloads --manytalk "$jit_release" --image "$jit_image" \
            --seeds 1..50 --form jit || failed=1
        python3 -B tools/level0_diff.py workloads --manytalk "$jit_release" --image "$jit_image" \
            --seeds 1..50 --form jit --expression '(Level0Workload seed: {seed} kinds: #(#stores #shared #recovered)) digest' \
            || failed=1
        python3 -B tools/level0_diff.py rows --manytalk "$jit_release" --image "$jit_image" || failed=1
        return $failed
    }
    jit_lanes=(stress verify differential)
    jit_pids=()
    for lane in "${jit_lanes[@]}"; do
        ( "jit_lane_$lane" ) > "$jit_dir/lane-$lane.log" 2>&1 &
        jit_pids+=("$!")
    done
    jit_failed=()
    for i in "${!jit_lanes[@]}"; do
        status=0
        wait "${jit_pids[$i]}" || status=$?
        printf '\n---- the JIT'"'"'s lane %s (%s) ----\n' "${jit_lanes[$i]}" "$jit_dir/lane-${jit_lanes[$i]}.log"
        cat "$jit_dir/lane-${jit_lanes[$i]}.log"
        if [[ $status -ne 0 ]]; then
            printf 'check.sh: the JIT'"'"'s lane %s FAILED (exit %d)\n' "${jit_lanes[$i]}" "$status"
            jit_failed+=("${jit_lanes[$i]}")
        fi
    done
    # The pairing, whatever a lane answered, so that a failure names every disagreement.
    # Each run compiled and entered compiled code; the stress lane's settings moved their counts —
    # at 1M its flushes number in the tens of thousands, at the 64M default one or two, so 1 000
    # tells a lost budget (the review of ee8c30a9, finding 1), the exit stress exits at 0.999 of
    # the entries, so 0.9 tells it reached them (the re-review of ae6551b6), and GC stress in both
    # lanes that claim it forced collections; the soak ran its whole selection. Since slice
    # WS-J3b3 each of the four suites' runs entered code compiled for attempts (ADR-036 D.3:
    # `attempt_entries`): their transaction suites run `InAttempt` code, so a count of 0 tells
    # attempts run interpreted — the mode's arm of `run_for` lost, its compilation refused —,
    # whose agreement with the oracle would say nothing of that code.
    status=0
    python3 -B tools/level0_diff.py results \
        --complete-pair "$check_dir/reference.json" "$jit_dir/parallel.json" \
        --complete-pair "$check_dir/reference.json" "$jit_dir/stress.json" \
        --complete-pair "$check_dir/reference.json" "$jit_dir/verify.json" \
        --selected-pair "$check_dir/reference.json" "$jit_dir/soak.json" "${jit_soak_filters[@]/#--filter/--selection}" \
        --jit-stats "$jit_dir/parallel.stats,$jit_dir/stress.stats,$jit_dir/verify.stats,$jit_dir/soak.stats" \
        --jit-count "$jit_dir/stress.stats" flushes 1000 --jit-count "$jit_dir/stress.stats" exit_stress 1 \
        --jit-ratio "$jit_dir/stress.stats" exit_stress entries 0.9 \
        --jit-count "$jit_dir/stress.stats" gc_stress 1 --jit-count "$jit_dir/verify.stats" gc_stress 1 \
        --jit-count "$jit_dir/parallel.stats" attempt_entries 1 \
        --jit-count "$jit_dir/stress.stats" attempt_entries 1 \
        --jit-count "$jit_dir/verify.stats" attempt_entries 1 \
        --jit-count "$jit_dir/soak.stats" attempt_entries 1 \
        || status=$?
    if [[ $status -ne 0 ]]; then
        jit_failed+=(pairing)
    fi
    if [[ ${#jit_failed[@]} -gt 0 ]]; then
        echo "check.sh: the JIT's gates FAILED: ${jit_failed[*]}"
        exit 1
    fi
fi
# --- The end of the JIT's gates ------------------------------------------------------------------

step "cargo test --features level0-bound (the census: its unit tests and the fresh test end to end)"
cargo test -p mt-interp --lib --features mt-interp/level0-bound -- level0_bound
cargo test -p manytalk --test level0_bound --features manytalk/level0-bound

step "cargo test --features gc-log (the per-collection record's unit test; since WS-Z1 the knob's)"
cargo test -p mt-heap --lib --features mt-heap/gc-log -- gc_log nursery

step "cargo test --features interp-stats (J0's measuring build's unit tests; slice WS-J0A)"
cargo test -p mt-heap --lib --features mt-heap/interp-stats -- interp_stats
cargo test -p mt-interp --lib --features mt-interp/interp-stats -- interp_stats

step "cargo test --features gc-census (its unit test and J.3's test against the hand counts)"
cargo test -p mt-heap --lib --features mt-heap/gc-census -- gc_census
cargo test -p manytalk --test gc_census --features manytalk/gc-census

step "cargo test --features count-up-knobs (the count-up's knobs and the probe, D108)"
cargo test -p mt-heap --lib --features mt-heap/count-up-knobs,mt-heap/gc-log -- count_up gc_log

step "cargo test --features barrier-verify (B.8's seeded defects, the overflow, B.4's thread test)"
cargo test -p mt-heap --lib --features mt-heap/barrier-verify -- barrier_verify

step "cargo test --features heap-verify (the heap's property tests, the verifier after every collection; ADR-034 E.4)"
cargo test -p mt-heap --test properties --features mt-heap/heap-verify

# ADR-033 G.8, H.3 (slice WS-FC4): the region's test build end to end — the region verifier under
# GC stress, the report's garbage mark, and each of the four seeded defects
# (MANYTALK_FROZEN_DEFECT) caught by the verifier that names it.
step "cargo test --features frozen-verify (the frozen region's verifier and its seeded defects; ADR-033 G.8)"
cargo test -p manytalk --test frozen --features manytalk/frozen-verify

# The integration tests above leave target/debug/manytalk built with their measuring feature (cargo
# links the binary each test runs there); the default build again, never a census.
step "cargo build -p manytalk (the default build again)"
cargo build -p manytalk --quiet

# D154 (slice WS-K48): the third-party notice's list against the toolchain, one warning line and
# never a failure: rust-toolchain.toml follows stable, and scripts/package.sh refuses a binary of
# another toolchain until the list is refreshed (tools/third_party_notices.toml's header).
step "the third-party notice's list against the toolchain (a warning, never a failure; D154)"
python3 -B tools/third_party_notices.py check --warn

step "all gates passed"
