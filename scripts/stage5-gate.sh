#!/usr/bin/env bash
# The stage-5 gate of milestone M5 (ADR-019 Q.6; docs/maintain/conformance.md "The stage-5 gate") as one
# command:
#
#   scripts/stage5-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build] [--test-threads N]
#
#   --seeds N         the soaks' seeds, 1..N (default 1000, the gate; WS-D5's round 2 ran 100)
#   --out DIR         where the image, the results files and one log per step go
#                     (default build/stage5-gate; an earlier run's results files there are removed)
#   --dry-run         step 4 reports without writing conformance/matrix.toml and docs/maintain/coverage.md
#   --no-build        use the binaries in target/release and target/fi/release as they are
#   --test-threads N  the test threads of the Rust rows and the exit tests, which take about 4 GB
#                     each (cargo test -- --test-threads N; ADR-024 G.3, the owner's decision D52):
#                     by default cargo's own, unless they would ask more than three quarters of the
#                     machine's memory (tools/machine.py test-threads: 47 on the owner's Windows
#                     machine, whose 64 hardware threads a process sees would ask 256 of its 255 GB)
#
# The steps in the order they run, numbered as ADR-019 Q.6 numbers them, each under a wall-clock
# limit so that a hang ends as a failure, with its wall time and peak resident size in the summary:
#   0. the release binaries, plain and with the cargo feature fault-injection (target/fi), and a
#      fresh image built from corpus/ into DIR — never a stale build/kernel.mtimage;
#   1. the reference runs: the whole suite in the plain build (the fault-injection tests skip) and
#      the fault-injection rows in the fault-injection build;
#   2. the Rust rows and companions through the cargo test adapter;
#   3. the soaks under the parallel executor over seeds 1..N — stage 4's selection with M5's
#      runtime suites, and TransactionFailureTest, SharedDictionaryTest and SharedQueueTest
#      (WS-D5 round 2) —, the fault-injection build's over every suite that injects, and the Rust
#      rows with MT_SOAK_SEEDS=N merged into the soak's file;
#   5. the exit tests that are not rows (tx_stress, shared_cells, tx_grants) in a release build;
#   the interleaving packages over reference seeds 1..300; the stage plans and the matrix against
#   the corpus; and last
#   4. both executors, every row of stages 1 to 5 over N seeds (227 rows; the stage-4 count, 188,
#      checked first as a dry run), which records the rows in conformance/matrix.toml and
#      docs/maintain/coverage.md only when every earlier step passed.
# Every step runs whatever an earlier one answered; the exit status is 1 when any step failed.
# The soak's region table grows with every seed, since shared regions never retire in M5
# (ADR-019 notes "WS-A9.4"); docs/maintain/conformance.md records what that costs at 100, 300 and 1000
# seeds.
# The JIT (since slice WS-J5a; ADR-036 F, D164 (2)): the soaks of step 3 run the parallel executor,
# the JIT on by default there, so they run compiled code where the JIT compiles, as the release
# ships; the gate unsets the JIT's settings and the method cache's
# (MANYTALK_METHOD_CACHE_SETS, ADR-039 I) at its start, as the release gate does, so that no
# setting of the caller's shell decides a run.
set -uo pipefail
cd "$(dirname "$0")/.."
unset MANYTALK_JIT MANYTALK_JIT_STRESS MANYTALK_JIT_CODE_BUDGET MANYTALK_JIT_CODE_LIMIT MANYTALK_JIT_STATS \
    MANYTALK_JIT_CENSUS MANYTALK_METHOD_CACHE_SETS

seeds=1000
out=build/stage5-gate
dry_run=
build=1
test_threads=
while [[ $# -gt 0 ]]; do
    case $1 in
        --seeds) seeds=${2:?--seeds needs a count}; shift 2 ;;
        --out) out=${2:?--out needs a directory}; shift 2 ;;
        --dry-run) dry_run=--dry-run; shift ;;
        --no-build) build=; shift ;;
        --test-threads) test_threads=${2:?--test-threads needs a count}; shift 2 ;;
        -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
        *) echo "stage5-gate: unknown argument $1 (see --help)" >&2; exit 2 ;;
    esac
done
if ! [[ $seeds =~ ^[1-9][0-9]*$ ]]; then
    echo "stage5-gate: --seeds needs a positive count, not $seeds" >&2
    exit 2
fi
if [[ -n $test_threads ]] && ! [[ $test_threads =~ ^[1-9][0-9]*$ ]]; then
    echo "stage5-gate: --test-threads needs a positive count, not $test_threads" >&2
    exit 2
fi
# The platform's branches (ADR-024 C.2): uname -s, or MT_PLATFORM=windows to take the Windows
# branch anywhere (tools/tests check its command lines on the Mac). On Windows an absolute DIR is
# written C:/…, which MSYS hands to a native program unchanged (it rewrites /c/… only at an
# argument's start; ADR-024 C.1).
platform=${MT_PLATFORM:-$(uname -s)}
case $platform in
    MINGW*|MSYS*|CYGWIN*|windows)
        # The step runner's interpreter by its own path: python3 may be an app execution alias
        # there, whose interpreter Windows starts outside the job of the step (ADR-024 C.2).
        python=$(python3 -c 'import sys; print(sys.executable)' 2> /dev/null) || python=python3
        if command -v cygpath > /dev/null 2>&1; then out=$(cygpath -m "$out"); fi ;;
esac
# The Rust rows' and the exit tests' test threads: --test-threads, else the machine's bound where
# cargo's default would not fit in its memory (tools/machine.py prints nothing where it fits).
if [[ -z $test_threads ]]; then
    test_threads=$(python3 -B tools/machine.py test-threads 2> /dev/null) || test_threads=
fi
rust_threads=()
threads_shown="cargo's default"
if [[ -n $test_threads ]]; then
    threads_shown=$test_threads
    rust_threads=(-- --test-threads "$test_threads")
fi
mkdir -p "$out"
# What the steps write goes into a temporary directory of the gate's own.
. scripts/own-tmp.sh
own_tmp stage5-gate || exit 1
# The files of an earlier run: the Rust adapter merges into an existing results file.
for name in results results-fi rust results-soak results-fi-soak results-interleavings; do
    rm -f "$out/$name.json"
done
image=$out/kernel.mtimage
release=./target/release/manytalk
fi_release=./target/fi/release/manytalk

# Stage 4's soak selection (ADR-018 M.5), M5's runtime suites (ADR-019 Q.4) and the M5 suites
# WS-D5's round 2 added: TransactionFailureTest (WS-X1's failure export, which WS-X1.2 extends),
# SharedDictionaryTest and SharedQueueTest (WS-C6.1's compound updates inside transactions). Since the
# Foundation revision of 2026-12-24 M7's WriteOnceTest, beside the rows of write-once bindings in
# Conformance-Transactions, and CleanupCancellationTest, which shows stage-1 rows of §34.3.
soak_filters=(
    --filter Conformance- --filter Examples-ProgrammingModel --filter SchedulerTest
    --filter ConcurrencyFacilitiesTest --filter HandOverTest --filter SharedCellLitmusTest
    --filter TaskSchedulingTest --filter RuntimeTablesTest --filter ReferenceFreeValueTest
    --filter ExportProjectionTest --filter ActorTest --filter PrimitiveBarrierTest
    --filter TranscriptServiceTest --filter SystemChangeNotifierTest --filter BorrowTest
    --filter AllocationLeaseTest --filter TaskScopeTest --filter ParallelCollectionTest
    --filter ReductionTest --filter StructuredPlanTest --filter StructuredTurnTest
    --filter CapturePlanTest --filter TransactionTest --filter TransactionLitmusTest
    --filter WriteOnceTest --filter CleanupCancellationTest --filter AuthorityReturnTest
    --filter SharedRegionTest --filter AwaitAccessTest --filter TransactionFailureTest
    --filter SharedDictionaryTest --filter SharedQueueTest
)
# The fault-injection build's soak: the rows' injection tests and every runtime suite that injects
# (stage 4's selection with TransactionFailureTest, and M4's TaskScopeTest, ParallelCollectionTest
# and StructuredPlanTest, whose injection tests no earlier soak ran in that build; since WS-T3.1
# M6's NestedTransactionTest, whose reservation legs inject, and since WS-X2.1 ChildFailureExportTest,
# whose reservation leg injects, ADR-020 R.6; and ProjectionAtFurtherBoundariesTest, whose report
# meets a shortage at a second abort boundary, ADR-016 §3; and FailedChildrenTest, whose child loses its
# description to a shortage, D245).
fi_soak_filters=(
    --filter Conformance-Exhaustion --filter ExportProjectionTest --filter ActorTest
    --filter Example29 --filter TransactionFailureTest --filter TaskScopeTest
    --filter ParallelCollectionTest --filter StructuredPlanTest --filter NestedTransactionTest
    --filter ChildFailureExportTest --filter FailedChildrenTest --filter ProjectionAtFurtherBoundariesTest
)
rust_rows=(--test ledger_rows --test lease_rows --test tx_rows)

summary=()
failed=0

# A wall-clock limit for one step: the command runs in a process group of its own, which is stopped
# whole (TERM, then KILL) when the limit passes — a cargo test's binary with cargo —, and the step
# then exits 124; otherwise with the command's status.
limit_pl='
my $limit = shift @ARGV;
my $pid = fork;
die "fork: $!\n" unless defined $pid;
if ($pid == 0) { setpgrp(0, 0); exec @ARGV or die "exec $ARGV[0]: $!\n"; }
setpgrp($pid, $pid);
my $timed_out = 0;
$SIG{ALRM} = sub {
    $timed_out = 1;
    print STDERR "stage5-gate: the limit of $limit s passed; stopping the step\n";
    kill "TERM", -$pid; sleep 5; kill "KILL", -$pid;
};
alarm $limit;
my $done;
do { $done = waitpid($pid, 0) } until $done == $pid || ($done == -1 && !$!{EINTR});
my $status = $?;
alarm 0;
exit 124 if $timed_out;
exit($status & 127 ? 128 + ($status & 127) : $status >> 8);
'

# run_step NAME LIMIT COMMAND...: COMMAND's output into $out/NAME.log, stopped after LIMIT seconds;
# its wall time and, where /usr/bin/time reports it, its peak resident size go to the summary. On
# Windows (Git Bash) tools/proctree.py runs the step as a Job Object, which holds every descendant —
# Git Bash's process groups do not reach a native program's children —, and its log's last line
# gives the tree's peak committed memory (ADR-024 C.2, item 1); macOS keeps its perl runner.
run_step() {
    local name=$1 limit=$2
    shift 2
    local log=$out/$name.log
    local started=$SECONDS status rss=""
    printf '==> %s: %s\n' "$name" "$*"
    case $platform in
        Darwin) /usr/bin/time -l perl -e "$limit_pl" "$limit" "$@" > "$log" 2>&1
                status=$?
                rss=$(awk '/maximum resident set size/ { printf "%d MB", $1 / 1048576 }' "$log") ;;
        MINGW*|MSYS*|CYGWIN*|windows)
                "${python:-python3}" -B tools/proctree.py --name stage5-gate --limit "$limit" --log "$log" -- "$@"
                status=$?
                rss=$(awk '/^proctree: peak memory [0-9]+ MB/ { print $4 " MB" }' "$log") ;;
        Linux)  if [[ -x /usr/bin/time ]]; then
                    /usr/bin/time -v perl -e "$limit_pl" "$limit" "$@" > "$log" 2>&1
                    status=$?
                    rss=$(awk -F': ' '/Maximum resident set size/ { printf "%d MB", $2 / 1024 }' "$log")
                else
                    perl -e "$limit_pl" "$limit" "$@" > "$log" 2>&1
                    status=$?
                fi ;;
        *)      perl -e "$limit_pl" "$limit" "$@" > "$log" 2>&1
                status=$? ;;
    esac
    local verdict=passed
    if [[ $status -ne 0 ]]; then
        verdict="FAILED (exit $status$([[ $status -eq 124 ]] && echo ', time limit'))"
        failed=1
    fi
    local line
    line=$(printf '%-22s %-28s %6d s  %s' "$name" "$verdict" $((SECONDS - started)) "$rss")
    summary+=("$line")
    printf '    %s\n' "$line"
    grep -E '^[0-9]+ tests: |test result: |stage gate|soak gate|mode gate|plan entries match|matrix and corpus agree' "$log" \
        | sed 's/^/    /'
    return 0
}

if [[ -n $build ]]; then
    run_step build-release 3600 cargo build --release -p manytalk
    run_step build-fi 3600 cargo build --release --features fault-injection -p manytalk --target-dir target/fi
fi
run_step image 600 "$release" build corpus -o "$image"

# 1. The reference runs: the plain build (fault-injection tests skip) and the fault-injection build.
run_step reference 1800 "$release" test --image "$image" --coverage -o "$out/results.json"
run_step reference-fi 1800 "$fi_release" test --image "$image" --filter Conformance-Exhaustion \
    --filter Example29 --coverage -o "$out/results-fi.json"

# 2. The Rust rows and companions (on --test-threads' threads where given or needed).
run_step rust-rows 3600 env MT_RESULTS="$out/rust.json" cargo test -p mt-conformance "${rust_rows[@]}" \
    ${rust_threads[@]+"${rust_threads[@]}"}

# 3. The soaks (parallel executor).
run_step soak $((1800 + 8 * seeds)) "$release" test --image "$image" --parallel --seeds "1..$seeds" \
    "${soak_filters[@]}" --coverage -o "$out/results-soak.json"
run_step soak-fi $((1800 + 2 * seeds)) "$fi_release" test --image "$image" --parallel --seeds "1..$seeds" \
    "${fi_soak_filters[@]}" --coverage -o "$out/results-fi-soak.json"
run_step soak-rust $((1800 + 4 * seeds)) env MT_RESULTS="$out/results-soak.json" MT_SOAK_SEEDS="$seeds" \
    cargo test -p mt-conformance "${rust_rows[@]}" ${rust_threads[@]+"${rust_threads[@]}"}

# 5. The exit tests that are not rows, release build.
run_step exit-tests 3600 cargo test --release -p mt-conformance --test tx_stress --test shared_cells \
    --test tx_grants ${rust_threads[@]+"${rust_threads[@]}"}

# The interleaving rows over reference seeds 1..300 (F-34.3-155's in Conformance-SafeCallables).
run_step interleavings 3600 "$release" test --image "$image" --seeds 1..300 \
    --filter Conformance-Transactions --filter Conformance-SharedAccess \
    --filter Conformance-SafeCallables --coverage -o "$out/results-interleavings.json"

# The stage plans and the matrix against the corpus.
for stage in 5 4 3 2; do
    run_step "plan-stage$stage" 600 python3 tools/stage_plan.py --stage "$stage" --check
done
run_step conformance-sync 600 python3 tools/conformance_sync.py --check

# 4. Both executors, every row of stages 1 to 5 (227), every test over N seeds: the stage-4 count
#    (188) as a dry run, then the stage-5 gate, which records the rows' statuses only when every
#    step before it passed (a dry run otherwise, or with --dry-run).
results=("$out/results.json" "$out/results-fi.json" "$out/rust.json" "$out/results-soak.json"
         "$out/results-fi-soak.json")
run_step gate-stage4 600 python3 tools/conformance_results.py "${results[@]}" --stage 4 \
    --require-mode reference,parallel --require-soak "$seeds" --dry-run
if [[ $failed -ne 0 && -z $dry_run ]]; then
    echo "    (an earlier step failed: the stage-5 gate runs as a dry run and writes no matrix)"
    dry_run=--dry-run
fi
run_step gate-stage5 600 python3 tools/conformance_results.py "${results[@]}" --stage 5 \
    --require-mode reference,parallel --require-soak "$seeds" $dry_run

printf '\nstage-5 gate over %s seed(s), results and logs in %s:\n' "$seeds" "$out"
printf '  %s\n' "${summary[@]}"
# The toolchain the steps built with (ADR-024 C.2, item 7) and the Rust rows' test threads.
printf '  toolchain: %s; test threads of the Rust rows and the exit tests: %s\n' \
    "$(rustc --version 2> /dev/null || echo 'rustc --version failed')" "$threads_shown"
if [[ $failed -ne 0 ]]; then
    echo "stage-5 gate FAILED"
    exit 1
fi
own_tmp_end 0
echo "stage-5 gate passed"
