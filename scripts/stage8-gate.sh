#!/usr/bin/env bash
# The stage-8 gate of milestone M9 (ADR-028 N.4; docs/maintain/conformance.md "The stage-8 gate") as one
# command, derived from scripts/stage7-gate.sh: broader Level 0 behind --level0=broad, its eight
# rows and the checks beside the matrix, against the flag off as the oracle.
#
#   scripts/stage8-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build] [--test-threads N]
#                          [--part all|runs|judge] [--memory-token DIR]
#                          [--skip-stage7] [--stage7-out DIR] [--stage6-out DIR]
#
#   --seeds N         the soaks' seeds, 1..N (default 1000, the gate; WS-D9.3's rehearsal ran 100)
#   --out DIR         where the image, the results files and one log per step go (default
#                     build/stage8-gate; an earlier run's results files there are removed)
#   --dry-run         step 6 reports without writing conformance/matrix.toml and docs/maintain/coverage.md,
#                     as it does anyway below 1000 seeds (N.4) and after a failed step
#   --no-build        use the binaries in target/release, target/fi/release and target/l0t/release
#                     as they are
#   --skip-stage7     run no step 1: the release gate passes it, its steps 1 and 1b having run the
#                     stage-6 and the stage-7 gate; steps 4 and 6 read those gates' results files
#                     from --stage6-out and --stage7-out
#   --stage7-out DIR  the stage-7 gate's directory (default DIR/stage7): where step 1 writes, or,
#                     with --skip-stage7, where the stage-7 gate that ran wrote (the release gate
#                     passes its DIR/stage7)
#   --stage6-out DIR  the stage-6 gate's directory, the oracle's (default: the stage-7 gate's own
#                     default, --stage7-out's stage6): where step 1's stage-7 gate has the stage-6
#                     gate write, or, with --skip-stage7, where it wrote (the release gate passes
#                     its DIR/stage6)
#   --test-threads N  the test threads of the exit tests (Level 0's Rust rows among them) and of the
#                     stage-6 gate's Rust rows, which take about 4 GB each (cargo test --
#                     --test-threads N; ADR-024 G.3, the owner's decision D52): by default cargo's
#                     own, unless they would ask more than three quarters of the machine's memory
#                     (tools/machine.py test-threads: 47 on the owner's Windows machine); passed to
#                     the stage-7 gate inside, which passes it to the stage-6 gate; the release gate
#                     passes its choice
#   --part P          all (the default): every step in the order below; runs: every step that writes
#                     a results file or a log of its own — the builds, the image, the runs, soaks,
#                     the Rust rows, the exit tests, the model check —; judge: the steps that read
#                     them — the differential check, the stage plans, the matrix's sync and check,
#                     the ingestion —, after the runs. The release gate runs the three stage gates'
#                     runs side by side and their judging after, in order (slice WS-K22, R1); a
#                     judge whose runs failed, or whose runs left no status (DIR/runs.status),
#                     counts it as an earlier failed step: it fails and writes no matrix
#   --memory-token D  a directory every step that runs cargo — the Rust rows, the exit tests, the
#                     model check, 16 to 64 GiB resident each on the release machine — makes before
#                     it starts and removes when it ends, waiting while another holds it (polled
#                     every second, at most the step's limit), so that the release gate's lanes run
#                     one such step at a time (slice WS-K22, R1)
#
# The steps in the order they run, numbered as ADR-028 N.4 numbers them, each in a process group of
# its own under a wall-clock limit so that a hang ends as a failure, with its wall time and peak
# resident size in the summary:
#   0. the release binaries — plain, with the cargo feature fault-injection (target/fi) and with
#      the never-shipped recorder level0-trace (target/l0t, ADR-028 K.2) — and a fresh image built
#      from corpus/ into DIR, never a stale build/kernel.mtimage;
#   1. the flag off and restricted: scripts/stage7-gate.sh --seeds N --out DIR/stage7 --no-build
#      (stages 1 to 7, the stage-6 gate inside it; --dry-run below 1000 seeds), unless --skip-stage7
#      (the release gate's step 1c, after its steps 1 and 1b);
#   2. broad, reference — the deterministic form (A.2, K.4): the whole suite under --reference
#      --level0=broad and the fault-injection build's reference selection, both at seed 1;
#      Conformance-LevelZero's interleaving tests and E-33.6-20's example over reference seeds
#      1..300; and the same under MANYTALK_GC_STRESS over reference seeds;
#   3. broad, parallel: the stage-6 soak's selection verbatim — Conformance- selects
#      Conformance-LevelZero, the stage-8 rows' tests among it — under --parallel --level0=broad
#      --seeds 1..N at --test-budget 100, the fault-injection build's soak selection
#      (ConformanceLevel0ExhaustionTest among it, X-27.6.10-06's), the package and the example on
#      one worker (--workers 1: every attempt helped) and under MANYTALK_GC_STRESS over parallel
#      seeds;
#   4. the differential and trace checks (K.2, K.3): tools/level0_diff.py results — every test's
#      outcome and failure message under --level0=broad against the oracle's, the stage-6 gate's
#      reference runs without the flag, every Level0WorkloadTest passing (the interfering
#      workloads' invariants under --parallel --level0=broad over seeds 1..N among them, K.3), and
#      the pass traces of the scripted tests whose scripts fix every arrival, flag on against off
#      at seed 1, the level0 names left out (conformance/level0-trace-tests.toml) —; then
#      tools/level0_diff.py workloads --form broad — Level0Workload's digest under manytalk run,
#      the stage-7 kinds and K.3's chain kinds (stores, shared, recovered), the oracle against
#      broad under --reference, --workers 1 and --parallel, over seeds 1..min(N, 100); the stage-7
#      gate compares restricted —; and tools/level0_diff.py trace — the level0-trace binary's
#      logs of the interfering workloads, the prefix rows and the example under --reference
#      --level0=broad over seeds 1..300, each read value the latest earlier write's, every
#      process's sequence in program order, no value written twice, every final value the last
#      write's;
#   5. the exit tests under MANYTALK_GC_STRESS in a release build — level0_rows, level0_model,
#      level0_chain_model and tx_grants —, then the model check of the chain's protocol at its
#      full bound (level0_chain_model -- --include-ignored, N.3);
#   6. the stage plans 8 to 2 and the matrix against the corpus (stage_plan.py,
#      conformance_sync.py, spec_matrix.py --check with the statement's lists), then
#      conformance_results.py --stage 8 --require-mode reference,parallel --require-soak N over
#      the files of steps 1 to 3 (the stage-7 count first as a dry run), which records the rows in
#      conformance/matrix.toml and docs/maintain/coverage.md only over 1000 seeds or more and when every
#      earlier step passed.
# Every step runs whatever an earlier one answered; the exit status is 1 when any step failed.
# Should ADR-028 L.5's rule remove broad, this gate and the release gate's step 1c go with it
# (A.5; slice WS-L2.6).
set -uo pipefail
cd "$(dirname "$0")/.."

seeds=1000
out=build/stage8-gate
dry_run=
build=1
stage7=1
stage7_out=
stage6_out=
test_threads=
part=all
memory_token=
while [[ $# -gt 0 ]]; do
    case $1 in
        --seeds) seeds=${2:?--seeds needs a count}; shift 2 ;;
        --out) out=${2:?--out needs a directory}; shift 2 ;;
        --dry-run) dry_run=--dry-run; shift ;;
        --no-build) build=; shift ;;
        --skip-stage7) stage7=; shift ;;
        --stage7-out) stage7_out=${2:?--stage7-out needs a directory}; shift 2 ;;
        --stage6-out) stage6_out=${2:?--stage6-out needs a directory}; shift 2 ;;
        --test-threads) test_threads=${2:?--test-threads needs a count}; shift 2 ;;
        --part) part=${2:?--part needs all, runs or judge}; shift 2 ;;
        --memory-token) memory_token=${2:?--memory-token needs a directory}; shift 2 ;;
        -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
        *) echo "stage8-gate: unknown argument $1 (see --help)" >&2; exit 2 ;;
    esac
done
if ! [[ $seeds =~ ^[1-9][0-9]*$ ]]; then
    echo "stage8-gate: --seeds needs a positive count, not $seeds" >&2
    exit 2
fi
if [[ -n $test_threads ]] && ! [[ $test_threads =~ ^[1-9][0-9]*$ ]]; then
    echo "stage8-gate: --test-threads needs a positive count, not $test_threads" >&2
    exit 2
fi
stage7_out=${stage7_out:-$out/stage7}
stage6_out=${stage6_out:-$stage7_out/stage6}
case $part in
    all|runs|judge) ;;
    *) echo "stage8-gate: --part takes all, runs or judge, not $part" >&2
       exit 2 ;;
esac
# The platform's branches (ADR-024 C.2): uname -s, or MT_PLATFORM=windows to take the Windows
# branch anywhere (tools/tests check its command lines on the Mac). On Windows an absolute DIR is
# written C:/…, which MSYS hands to a native program unchanged: it rewrites /c/… only at an
# argument's start, so step 4's comma-joined oracle would keep its second /c/… path (ADR-024 C.1).
platform=${MT_PLATFORM:-$(uname -s)}
case $platform in
    MINGW*|MSYS*|CYGWIN*|windows)
        # The step runner's interpreter by its own path: python3 may be an app execution alias
        # there, whose interpreter Windows starts outside the job of the step (ADR-024 C.2).
        python=$(python3 -c 'import sys; print(sys.executable)' 2> /dev/null) || python=python3
        if command -v cygpath > /dev/null 2>&1; then
            out=$(cygpath -m "$out")
            stage7_out=$(cygpath -m "$stage7_out")
            stage6_out=$(cygpath -m "$stage6_out")
        fi ;;
esac
# The exit tests' test threads, and the stage gates': --test-threads, else the machine's bound
# where cargo's default would not fit in its memory (tools/machine.py prints nothing where it fits).
if [[ -z $test_threads ]]; then
    test_threads=$(python3 -B tools/machine.py test-threads 2> /dev/null) || test_threads=
fi
# The sessions side by side of the parallel soaks' tests (manytalk test --jobs; tools/machine.py soak-jobs):
# every test over every seed, several tests at a time where the machine has the processors.
soak_jobs=()
jobs=$(python3 -B tools/machine.py soak-jobs 2> /dev/null) || jobs=
jobs=${jobs//$'\r'/}
if [[ $jobs =~ ^[1-9][0-9]*$ ]] && (( jobs > 1 )); then
    # A test that waits, or that starts many processes, takes two to three times as long beside the others: the budget of
    # its seeds, which is there for a test that hangs, is three times the fuller one (the last --test-budget counts).
    soak_jobs=(--jobs "$jobs" --test-budget 300)
fi
rust_threads=()
stage7_threads=()
threads_shown="cargo's default"
if [[ -n $test_threads ]]; then
    threads_shown=$test_threads
    rust_threads=(-- --test-threads "$test_threads")
    stage7_threads=(--test-threads "$test_threads")
fi
# The gate's count (N.4): below it the gate is a rehearsal whose ingestion writes no matrix.
gate_seeds=1000
rehearsal=
if (( seeds < gate_seeds )); then
    rehearsal=--dry-run
fi
mkdir -p "$out"
# What the steps write goes into a temporary directory of the gate's own.
. scripts/own-tmp.sh
own_tmp stage8-gate || exit 1
# The files of an earlier run (the stage-7 and stage-6 gates' directories are theirs to clear; the
# judge reads the runs' files and clears none).
if [[ $part != judge ]]; then
    for name in results-broad results-broad-fi results-broad-interleavings results-broad-gc \
        results-broad-soak results-broad-fi-soak results-broad-one-worker results-broad-gc-parallel; do
        rm -f "$out/$name.json"
    done
    rm -rf "$out/trace"
    rm -f "$out/runs.status"
fi
image=$out/kernel.mtimage
release=./target/release/manytalk
fi_release=./target/fi/release/manytalk
trace_release=./target/l0t/release/manytalk
# The parallel soak's seeds for the one-worker and GC-stress runs and the workloads' seeds; the
# deterministic form's seeds for the interleavings and the trace check (stage 7's 300).
few=$(( seeds < 100 ? seeds : 100 ))
stress_seeds=$(( seeds < 10 ? seeds : 10 ))
interleaving_seeds=300

# Stage 6's soak selection, verbatim (scripts/stage6-gate.sh; tools/tests/test_stage8_gate.py keeps
# the two equal): Conformance- selects Conformance-LevelZero and Conformance-Statement as well.
soak_filters=(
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
    --filter SharedStorageLocalLoanTest
    --filter FamilyDiagnosticsTest
    --filter 'ToolSessionTest>>testShowsAFamilyAsATreeAndItsLocalGrantOnlyAsDiagnostics'
    --filter 'ToolSessionTest>>testOrdersTheAttemptsAsTheirFamiliesTree'
    --filter SharedCacheTest --filter WriteOnceTest --filter PackageManagerTest
    --filter CleanupCancellationTest --filter AuthorityReturnTest
)
# The fault-injection build's reference run and soak, stage 6's selections verbatim:
# Conformance-Exhaustion holds ConformanceLevel0ExhaustionTest (X-27.6.10-06, F-34.3-142's row 6).
reference_fi_filters=(
    --filter Conformance-Exhaustion --filter Example29 --filter TaskScopeTest
    --filter 'ActorTest>>testEnvelopesAreAllOrNone'
)
fi_soak_filters=(
    --filter Conformance-Exhaustion --filter ExportProjectionTest --filter ActorTest
    --filter Example29 --filter TransactionFailureTest --filter TaskScopeTest
    --filter ParallelCollectionTest --filter StructuredPlanTest --filter NestedTransactionTest
    --filter ChildFailureExportTest --filter FailedChildrenTest --filter TransactionalCollectionTest
    --filter ProjectionAtFurtherBoundariesTest
)
# Broader Level 0's package and E-33.6-20's example: the interleaving rows' tests and the checks
# beside the matrix (N.2, N.3, K.5).
broad_filters=(--filter Conformance-LevelZero --filter Example20Level0SuffixRecovery)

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
    print STDERR "stage8-gate: the limit of $limit s passed; stopping the step\n";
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

# record NAME VERDICT SECONDS RSS: one summary line, printed and kept.
record() {
    local line
    line=$(printf '%-26s %-28s %6d s  %s' "$1" "$2" "$3" "$4")
    summary+=("$line")
    printf '    %s\n' "$line"
}

# The parts (--part): the judge's steps read the runs' files; every other step is the runs'.
part_of() {
    case $1 in
        differential|plan-stage*|conformance-sync|statement-matrix|gate-stage*) echo judge ;;
        *) echo runs ;;
    esac
}

# The memory token (--memory-token): every step that runs cargo takes it (slice WS-K22, R1).
token_held=
uses_token() {
    case $1 in
        build-*|rust-rows|soak-rust|exit-tests|model-check) return 0 ;;
        *) return 1 ;;
    esac
}
take_token() {
    local name=$1 limit=$2 since=$SECONDS
    until mkdir "$memory_token" 2> /dev/null; do
        if (( SECONDS - since > limit )); then
            return 1
        fi
        sleep 1
    done
    token_held=$memory_token
    if (( SECONDS - since > 0 )); then
        printf '    (%s waited %d s for the memory token)\n' "$name" $((SECONDS - since))
    fi
}
release_token() {
    if [[ -n $token_held ]]; then
        rmdir "$token_held" 2> /dev/null || rm -rf "$token_held"
        token_held=
    fi
}

# run_step NAME LIMIT COMMAND...: COMMAND's output into $out/NAME.log, stopped after LIMIT seconds;
# its wall time and, where /usr/bin/time reports it, its peak resident size go to the summary. On
# Windows (Git Bash) tools/proctree.py runs the step as a Job Object, which holds every descendant —
# Git Bash's process groups do not reach a native program's children —, and its log's last line
# gives the tree's peak committed memory (ADR-024 C.2, item 1); macOS keeps its perl runner.
run_step() {
    local name=$1 limit=$2
    shift 2
    # Another part's step runs in that part (--part); a step that runs cargo takes the memory token
    # first, where one is given (slice WS-K22, R1).
    if [[ ${part:-all} != all && $(part_of "$name") != "${part:-all}" ]]; then
        return 0
    fi
    if [[ -n ${memory_token:-} ]] && uses_token "$name"; then
        if ! take_token "$name" "$limit"; then
            record "$name" "FAILED (no memory token)" 0 ""
            failed=1
            return 0
        fi
    fi
    local log=$out/$name.log
    local started=$SECONDS status rss=""
    printf '==> %s: %s\n' "$name" "$*"
    case $platform in
        Darwin) /usr/bin/time -l perl -e "$limit_pl" "$limit" "$@" > "$log" 2>&1
                status=$?
                rss=$(awk '/maximum resident set size/ { printf "%d MB", $1 / 1048576 }' "$log") ;;
        MINGW*|MSYS*|CYGWIN*|windows)
                "${python:-python3}" -B tools/proctree.py --name stage8-gate --limit "$limit" --log "$log" -- "$@"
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
    record "$name" "$verdict" $((SECONDS - started)) "$rss"
    if [[ -n ${token_held:-} ]]; then release_token; fi
    grep -E '^[0-9]+ tests: |^leftover turns: |test result: |stage gate|soak gate|mode gate|plan entries match|matrix and corpus agree|^stage-[67] gate (passed|FAILED)|^level0_diff: (differential check|DISAGREEMENT|workloads |trace)|^spec_matrix: ' "$log" \
        | sed 's/^/    /'
    return 0
}

# A part's memory token is released on every exit; the judge after the runs (--part judge) counts
# runs that failed, or that left no status, as an earlier failed step, as a whole run would (slice
# WS-K22, R1).
if [[ -n $memory_token ]]; then
    trap 'if [[ -n $token_held ]]; then release_token; fi; own_tmp_end 1' EXIT
    trap 'exit 143' TERM INT
fi
if [[ $part == judge ]]; then
    runs_status=$(cat "$out/runs.status" 2> /dev/null) || runs_status=
    if [[ $runs_status != 0 ]]; then
        printf '    (the runs failed, or left no status in %s: an earlier step failed)\n' "$out/runs.status"
        failed=1
    fi
fi

if [[ -n $build ]]; then
    run_step build-release 3600 cargo build --release -p manytalk
    run_step build-fi 3600 cargo build --release --features fault-injection -p manytalk --target-dir target/fi
    run_step build-trace 3600 cargo build --release --features level0-trace -p manytalk --target-dir target/l0t
fi
run_step image 600 "$release" build corpus -o "$image"

# 1. The flag off and restricted: the stage-7 gate as it is, the stage-6 gate inside it, with the
#    binaries built above (a dry run below the gate's count, as the release gate runs them).
if [[ -n $stage7 ]]; then
    stage7_dry_run=${dry_run:-$rehearsal}
    run_step stage7-gate $((7200 + 60 * seeds)) scripts/stage7-gate.sh --seeds "$seeds" --out "$stage7_out" \
        --stage6-out "$stage6_out" --no-build ${stage7_threads[@]+"${stage7_threads[@]}"} $stage7_dry_run
elif [[ $part != runs ]]; then
    printf '==> stage7-gate: skipped (--skip-stage7); its results files are read from %s and %s\n' \
        "$stage7_out" "$stage6_out"
    record stage7-gate "skipped (--skip-stage7)" 0 ""
    for name in results results-fi rust results-soak results-fi-soak; do
        if [[ ! -f $stage6_out/$name.json ]]; then
            printf '    stage8-gate: %s/%s.json is missing: run the stage-6 gate first (--stage6-out)\n' \
                "$stage6_out" "$name"
            record "stage6-$name" "FAILED (missing)" 0 ""
            failed=1
        fi
    done
    for name in results-level0 results-level0-fi results-level0-interleavings results-level0-gc \
        results-level0-soak results-level0-fi-soak results-level0-one-worker results-level0-gc-parallel; do
        if [[ ! -f $stage7_out/$name.json ]]; then
            printf '    stage8-gate: %s/%s.json is missing: run the stage-7 gate first (--stage7-out)\n' \
                "$stage7_out" "$name"
            record "stage7-$name" "FAILED (missing)" 0 ""
            failed=1
        fi
    done
fi

# 2. Broad, reference (the deterministic form): the whole suite and the fault-injection build's
#    selection at seed 1, the package and the example over seeds 1..300, the same under GC stress.
run_step reference-broad 1800 "$release" test --image "$image" --level0=broad --coverage -o "$out/results-broad.json"
run_step reference-fi-broad 1800 "$fi_release" test --image "$image" --level0=broad "${reference_fi_filters[@]}" \
    --coverage -o "$out/results-broad-fi.json"
run_step interleavings-broad 3600 "$release" test --image "$image" --level0=broad --seeds "1..$interleaving_seeds" \
    "${broad_filters[@]}" --coverage -o "$out/results-broad-interleavings.json"
run_step gc-stress-broad 1800 env MANYTALK_GC_STRESS=97 "$release" test --image "$image" --level0=broad \
    --seeds "1..$stress_seeds" "${broad_filters[@]}" --coverage -o "$out/results-broad-gc.json"

# 3. Broad, parallel: the stage-6 soak's selection over N seeds (its budget 100 times the 10 s
#    limit, as the stage-6 soak's: PackageManagerTest's two walks over every linked class), the
#    fault-injection build's soak, the package and the example on one worker and under GC stress.
run_step soak-broad $((1800 + 28 * seeds)) "$release" test --image "$image" --parallel --level0=broad \
    --seeds "1..$seeds" --test-budget 100 ${soak_jobs[@]+"${soak_jobs[@]}"} \
    "${soak_filters[@]}" --coverage -o "$out/results-broad-soak.json"
run_step soak-fi-broad $((1800 + 4 * seeds)) "$fi_release" test --image "$image" --parallel --level0=broad \
    --seeds "1..$seeds" --test-budget 100 ${soak_jobs[@]+"${soak_jobs[@]}"} \
    "${fi_soak_filters[@]}" --coverage -o "$out/results-broad-fi-soak.json"
run_step one-worker-broad 1800 "$release" test --image "$image" --workers 1 --level0=broad --seeds "1..$few" \
    "${broad_filters[@]}" --coverage -o "$out/results-broad-one-worker.json"
run_step gc-stress-parallel-broad 1800 env MANYTALK_GC_STRESS=97 "$release" test --image "$image" --parallel \
    --level0=broad --seeds "1..$stress_seeds" "${broad_filters[@]}" --coverage \
    -o "$out/results-broad-gc-parallel.json"

# 4. The differential check: every broad run against the oracle — the stage-6 gate's reference
#    runs without the flag, the plain build's and the fault-injection build's —, the workload tests
#    passing, the single-process scripted tests' traces at seed 1; the workloads' digests under
#    broad, the stage-7 kinds and the chain's; then the recorder's logs of the deterministic form
#    over seeds (K.2): tools/level0_diff.py trace runs manytalk test --reference --level0=broad
#    with MANYTALK_LEVEL0_TRACE set over the prefix rows, the example and the interfering
#    workload, then checks every log.
oracle="$stage6_out/results.json"
# K.3's three kinds of the chain (stores, shared, recovered), whose segments open and release.
chain_workload='(Level0Workload seed: {seed} kinds: #(#stores #shared #recovered)) digest'
oracle_fi="$stage6_out/results.json,$stage6_out/results-fi.json"
run_step differential 600 python3 tools/level0_diff.py results --traces --require-passing Level0WorkloadTest \
    --pair "$oracle" "$out/results-broad.json" \
    --pair "$oracle_fi" "$out/results-broad-fi.json" \
    --pair "$oracle" "$out/results-broad-interleavings.json" \
    --pair "$oracle" "$out/results-broad-gc.json" \
    --pair "$oracle" "$out/results-broad-soak.json" \
    --pair "$oracle_fi" "$out/results-broad-fi-soak.json" \
    --pair "$oracle" "$out/results-broad-one-worker.json" \
    --pair "$oracle" "$out/results-broad-gc-parallel.json"
run_step workloads 1800 python3 tools/level0_diff.py workloads --manytalk "$release" --image "$image" \
    --seeds "1..$few" --form broad
run_step workloads-chain 1800 python3 tools/level0_diff.py workloads --manytalk "$release" --image "$image" \
    --seeds "1..$few" --form broad --expression "$chain_workload"
run_step trace 3600 python3 tools/level0_diff.py trace --manytalk "$trace_release" --image "$image" \
    --seeds "1..$interleaving_seeds" --out "$out/trace"

# 5. The exit tests that are not rows, release build, under GC stress; the model check of the
#    chain's protocol at its full bound.
run_step exit-tests 3600 env MANYTALK_GC_STRESS=61 cargo test --release -p mt-conformance --test level0_rows \
    --test level0_model --test level0_chain_model --test tx_grants ${rust_threads[@]+"${rust_threads[@]}"}
run_step model-check 3600 cargo test --release -p mt-conformance --test level0_chain_model -- --include-ignored

# 6. The stage plans and the matrix against the corpus, then the rows over steps 1 to 3's files: the
#    stage-7 count as a dry run, then the stage-8 gate, which records the rows' statuses only over
#    the gate's seeds and when every step before it passed (a dry run otherwise, or with --dry-run).
for stage in 8 7 6 5 4 3 2; do
    run_step "plan-stage$stage" 600 python3 tools/stage_plan.py --stage "$stage" --check
done
run_step conformance-sync 600 python3 tools/conformance_sync.py --check
run_step statement-matrix 600 python3 tools/spec_matrix.py --check
results=("$stage6_out/results.json" "$stage6_out/results-fi.json" "$stage6_out/rust.json"
         "$stage6_out/results-soak.json" "$stage6_out/results-fi-soak.json"
         "$stage7_out/results-level0.json" "$stage7_out/results-level0-fi.json"
         "$stage7_out/results-level0-interleavings.json" "$stage7_out/results-level0-gc.json"
         "$stage7_out/results-level0-soak.json" "$stage7_out/results-level0-fi-soak.json"
         "$stage7_out/results-level0-one-worker.json" "$stage7_out/results-level0-gc-parallel.json"
         "$out/results-broad.json" "$out/results-broad-fi.json" "$out/results-broad-interleavings.json"
         "$out/results-broad-gc.json" "$out/results-broad-soak.json" "$out/results-broad-fi-soak.json"
         "$out/results-broad-one-worker.json" "$out/results-broad-gc-parallel.json")
run_step gate-stage7 600 python3 tools/conformance_results.py "${results[@]}" --stage 7 \
    --require-mode reference,parallel --require-soak "$seeds" --dry-run
gate_dry_run=${dry_run:-$rehearsal}
if [[ $failed -ne 0 && -z $gate_dry_run ]]; then
    echo "    (an earlier step failed: the stage-8 gate runs as a dry run and writes no matrix)"
    gate_dry_run=--dry-run
fi
run_step gate-stage8 600 python3 tools/conformance_results.py "${results[@]}" --stage 8 \
    --require-mode reference,parallel --require-soak "$seeds" $gate_dry_run

# The part's name in the summary and its verdict; the runs leave their status for the judge.
what=
verdict_of=
case $part in
    runs) what=" (the runs, --part runs)"; verdict_of="'s runs"
          echo "$failed" > "$out/runs.status" ;;
    judge) what=" (the judging, --part judge)" ;;
esac
printf '\nstage-8 gate over %s seed(s)%s, results and logs in %s:\n' "$seeds" "$what" "$out"
printf '  %s\n' "${summary[@]}"
# The toolchain the steps built with (ADR-024 C.2, item 7) and the exit tests' test threads.
printf '  toolchain: %s; test threads of the Rust rows and the exit tests: %s\n' \
    "$(rustc --version 2> /dev/null || echo 'rustc --version failed')" "$threads_shown"
if [[ $failed -ne 0 ]]; then
    echo "stage-8 gate$verdict_of FAILED"
    exit 1
fi
own_tmp_end 0
echo "stage-8 gate$verdict_of passed"
