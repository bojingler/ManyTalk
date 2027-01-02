#!/usr/bin/env bash
# The stage-7 gate of milestone M8 (ADR-022 K.4; docs/maintain/conformance.md "The stage-7 gate") as one
# command, derived from scripts/stage6-gate.sh: restricted Level 0 behind --level0, its two rows
# and the checks beside the matrix, against the flag off as the oracle.
#
#   scripts/stage7-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build] [--skip-stage6] [--stage6-out DIR]
#                          [--test-threads N] [--part all|runs|judge] [--memory-token DIR]
#
#   --seeds N         the soaks' seeds, 1..N (default 1000, the gate; WS-D8.2's rehearsal ran 100)
#   --out DIR         where the image, the results files and one log per step go (default
#                     build/stage7-gate; an earlier run's results files there are removed)
#   --dry-run         step 6 reports without writing conformance/matrix.toml and docs/maintain/coverage.md,
#                     as it does anyway below 1000 seeds (K.4) and after a failed step
#   --no-build        use the binaries in target/release and target/fi/release as they are
#   --skip-stage6     run no step 1: the release gate passes it, its own step 1 having run the
#                     stage-6 gate; steps 4 and 6 read that gate's results files from --stage6-out
#   --stage6-out DIR  the stage-6 gate's directory (default DIR/stage6): where step 1 writes, or,
#                     with --skip-stage6, where the stage-6 gate that ran wrote (the release gate
#                     passes its DIR/stage6)
#   --test-threads N  the test threads of the exit tests (Level 0's Rust rows among them) and of the
#                     stage-6 gate's Rust rows, which take about 4 GB each (cargo test --
#                     --test-threads N; ADR-024 G.3, the owner's decision D52): by default cargo's
#                     own, unless they would ask more than three quarters of the machine's memory
#                     (tools/machine.py test-threads: 47 on the owner's Windows machine); the
#                     release gate passes its choice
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
# The steps in the order they run, numbered as ADR-022 K.4 numbers them, each in a process group of
# its own under a wall-clock limit so that a hang ends as a failure, with its wall time and peak
# resident size in the summary:
#   0. the release binaries, plain and with the cargo feature fault-injection (target/fi), and a
#      fresh image built from corpus/ into DIR — never a stale build/kernel.mtimage;
#   1. the flag off: scripts/stage6-gate.sh --seeds N --out DIR/stage6 --no-build (every row of
#      stages 1 to 6 under both executors; --dry-run below 1000 seeds), unless --skip-stage6;
#   2. the flag on, reference — the deterministic form (A.2, F.4): the whole suite under
#      --reference --level0 and the fault-injection build's reference selection, both at seed 1;
#      Conformance-LevelZero over reference seeds 1..300; and Conformance-LevelZero under
#      MANYTALK_GC_STRESS over reference seeds;
#   3. the flag on, parallel: the stage-6 soak's selection — Conformance- selects
#      Conformance-LevelZero — under --parallel --level0 --seeds 1..N at --test-budget 100 (D8.1's
#      line: PackageManagerTest's two walks), the fault-injection build's soak selection,
#      Conformance-LevelZero on one worker (--workers 1: every attempt helped, F.6) and under
#      MANYTALK_GC_STRESS over parallel seeds;
#   4. the differential check: tools/level0_diff.py results — every test's outcome and failure
#      message under the flag against the oracle's, the stage-6 gate's reference runs without the
#      flag (a test that runs only under the flag skips there), every Level0WorkloadTest passing,
#      and the pass traces of the scripted tests whose scripts fix every arrival, flag on against
#      off at seed 1, the level0 names left out (conformance/level0-trace-tests.toml; F.2); then
#      tools/level0_diff.py
#      workloads — Level0Workload's digest under manytalk run, the oracle against --level0 under
#      --reference, --workers 1 and --parallel, over seeds 1..min(N, 100);
#   5. the exit tests under MANYTALK_GC_STRESS in a release build — level0_rows, level0_model and
#      tx_grants (on reissued tags once WS-A12.3 merged) —, then the model check of H10's slot
#      protocol at its full bound (level0_model -- --include-ignored, K.3);
#   6. the stage plans 7 to 2 and the matrix against the corpus (stage_plan.py, conformance_sync.py,
#      spec_matrix.py --check with the statement's two lists), then
#      conformance_results.py --stage 7 --require-mode reference,parallel --require-soak N over the
#      files of steps 1 to 3 (the stage-6 count first as a dry run), which records the rows in
#      conformance/matrix.toml and docs/maintain/coverage.md only over 1000 seeds or more and when every
#      earlier step passed.
# Every step runs whatever an earlier one answered; the exit status is 1 when any step failed.
# Should ADR-022 G.5's rule remove the flag, this gate and the release gate's step 1b go with it
# (A.4; slice WS-L1.3).
set -uo pipefail
cd "$(dirname "$0")/.."

seeds=1000
out=build/stage7-gate
dry_run=
build=1
stage6=1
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
        --skip-stage6) stage6=; shift ;;
        --stage6-out) stage6_out=${2:?--stage6-out needs a directory}; shift 2 ;;
        --test-threads) test_threads=${2:?--test-threads needs a count}; shift 2 ;;
        --part) part=${2:?--part needs all, runs or judge}; shift 2 ;;
        --memory-token) memory_token=${2:?--memory-token needs a directory}; shift 2 ;;
        -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
        *) echo "stage7-gate: unknown argument $1 (see --help)" >&2; exit 2 ;;
    esac
done
if ! [[ $seeds =~ ^[1-9][0-9]*$ ]]; then
    echo "stage7-gate: --seeds needs a positive count, not $seeds" >&2
    exit 2
fi
if [[ -n $test_threads ]] && ! [[ $test_threads =~ ^[1-9][0-9]*$ ]]; then
    echo "stage7-gate: --test-threads needs a positive count, not $test_threads" >&2
    exit 2
fi
case $part in
    all|runs|judge) ;;
    *) echo "stage7-gate: --part takes all, runs or judge, not $part" >&2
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
            if [[ -n $stage6_out ]]; then stage6_out=$(cygpath -m "$stage6_out"); fi
        fi ;;
esac
# The exit tests' test threads, and the stage-6 gate's: --test-threads, else the machine's bound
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
stage6_threads=()
threads_shown="cargo's default"
if [[ -n $test_threads ]]; then
    threads_shown=$test_threads
    rust_threads=(-- --test-threads "$test_threads")
    stage6_threads=(--test-threads "$test_threads")
fi
# The gate's count (K.4): below it the gate is a rehearsal whose ingestion writes no matrix.
gate_seeds=1000
rehearsal=
if (( seeds < gate_seeds )); then
    rehearsal=--dry-run
fi
stage6_out=${stage6_out:-$out/stage6}
mkdir -p "$out"
# What the steps write goes into a temporary directory of the gate's own.
. scripts/own-tmp.sh
own_tmp stage7-gate || exit 1
# The files of an earlier run (the stage-6 gate's directory is the stage-6 gate's to clear; the
# judge reads the runs' files and clears none).
if [[ $part != judge ]]; then
    for name in results-level0 results-level0-fi results-level0-interleavings results-level0-gc \
        results-level0-soak results-level0-fi-soak results-level0-one-worker results-level0-gc-parallel; do
        rm -f "$out/$name.json"
    done
    rm -f "$out/runs.status"
fi
image=$out/kernel.mtimage
release=./target/release/manytalk
fi_release=./target/fi/release/manytalk
# The parallel soak's seeds for the one-worker and GC-stress runs and the workloads' seeds.
few=$(( seeds < 100 ? seeds : 100 ))
stress_seeds=$(( seeds < 10 ? seeds : 10 ))

# Stage 6's soak selection, verbatim (scripts/stage6-gate.sh; tools/tests/test_stage7_gate.py keeps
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
# The fault-injection build's reference run and soak, stage 6's selections verbatim.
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
# Restricted Level 0's package: the two rows' tests and the checks beside the matrix (K.3).
level0_filters=(--filter Conformance-LevelZero)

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
    print STDERR "stage7-gate: the limit of $limit s passed; stopping the step\n";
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
                "${python:-python3}" -B tools/proctree.py --name stage7-gate --limit "$limit" --log "$log" -- "$@"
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
    grep -E '^[0-9]+ tests: |^leftover turns: |test result: |stage gate|soak gate|mode gate|plan entries match|matrix and corpus agree|^stage-6 gate (passed|FAILED)|^level0_diff: (differential check|DISAGREEMENT|workloads )|^spec_matrix: ' "$log" \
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
fi
run_step image 600 "$release" build corpus -o "$image"

# 1. The flag off: the stage-6 gate as it is, with the binaries built above (a dry run below the
#    gate's count, as the release gate runs it).
if [[ -n $stage6 ]]; then
    stage6_dry_run=${dry_run:-$rehearsal}
    run_step stage6-gate $((3600 + 24 * seeds)) scripts/stage6-gate.sh --seeds "$seeds" --out "$stage6_out" \
        --no-build ${stage6_threads[@]+"${stage6_threads[@]}"} $stage6_dry_run
elif [[ $part != runs ]]; then
    printf '==> stage6-gate: skipped (--skip-stage6); its results files are read from %s\n' "$stage6_out"
    record stage6-gate "skipped (--skip-stage6)" 0 ""
    for name in results results-fi rust results-soak results-fi-soak; do
        if [[ ! -f $stage6_out/$name.json ]]; then
            printf '    stage7-gate: %s/%s.json is missing: run the stage-6 gate first (--stage6-out)\n' \
                "$stage6_out" "$name"
            record "stage6-$name" "FAILED (missing)" 0 ""
            failed=1
        fi
    done
fi

# 2. The flag on, reference (the deterministic form): the whole suite and the fault-injection
#    build's selection at seed 1, the package over seeds 1..300, the package under GC stress.
run_step reference-level0 1800 "$release" test --image "$image" --level0 --coverage -o "$out/results-level0.json"
run_step reference-fi-level0 1800 "$fi_release" test --image "$image" --level0 "${reference_fi_filters[@]}" \
    --coverage -o "$out/results-level0-fi.json"
run_step interleavings-level0 3600 "$release" test --image "$image" --level0 --seeds 1..300 "${level0_filters[@]}" \
    --coverage -o "$out/results-level0-interleavings.json"
run_step gc-stress-level0 1800 env MANYTALK_GC_STRESS=97 "$release" test --image "$image" --level0 \
    --seeds "1..$stress_seeds" "${level0_filters[@]}" --coverage -o "$out/results-level0-gc.json"

# 3. The flag on, parallel: the stage-6 soak's selection over N seeds (its budget 100 times the 10 s
#    limit, as the stage-6 soak's: PackageManagerTest's two walks over every linked class), the
#    fault-injection build's soak, the package on one worker and under GC stress.
run_step soak-level0 $((1800 + 28 * seeds)) "$release" test --image "$image" --parallel --level0 \
    --seeds "1..$seeds" --test-budget 100 ${soak_jobs[@]+"${soak_jobs[@]}"} \
    "${soak_filters[@]}" --coverage -o "$out/results-level0-soak.json"
run_step soak-fi-level0 $((1800 + 4 * seeds)) "$fi_release" test --image "$image" --parallel --level0 \
    --seeds "1..$seeds" --test-budget 100 ${soak_jobs[@]+"${soak_jobs[@]}"} \
    "${fi_soak_filters[@]}" --coverage -o "$out/results-level0-fi-soak.json"
run_step one-worker-level0 1800 "$release" test --image "$image" --workers 1 --level0 --seeds "1..$few" \
    "${level0_filters[@]}" --coverage -o "$out/results-level0-one-worker.json"
run_step gc-stress-parallel-level0 1800 env MANYTALK_GC_STRESS=97 "$release" test --image "$image" --parallel \
    --level0 --seeds "1..$stress_seeds" "${level0_filters[@]}" --coverage -o "$out/results-level0-gc-parallel.json"

# 4. The differential check: every flagged run against the oracle — the stage-6 gate's reference
#    runs without the flag, the plain build's and the fault-injection build's —, the workload tests
#    passing, the single-process scripted tests' traces at seed 1; then the workloads' digests.
oracle="$stage6_out/results.json"
oracle_fi="$stage6_out/results.json,$stage6_out/results-fi.json"
run_step differential 600 python3 tools/level0_diff.py results --traces --require-passing Level0WorkloadTest \
    --pair "$oracle" "$out/results-level0.json" \
    --pair "$oracle_fi" "$out/results-level0-fi.json" \
    --pair "$oracle" "$out/results-level0-interleavings.json" \
    --pair "$oracle" "$out/results-level0-gc.json" \
    --pair "$oracle" "$out/results-level0-soak.json" \
    --pair "$oracle_fi" "$out/results-level0-fi-soak.json" \
    --pair "$oracle" "$out/results-level0-one-worker.json" \
    --pair "$oracle" "$out/results-level0-gc-parallel.json"
run_step workloads 1800 python3 tools/level0_diff.py workloads --manytalk "$release" --image "$image" \
    --seeds "1..$few"

# 5. The exit tests that are not rows, release build, under GC stress; the model check at its full
#    bound.
run_step exit-tests 3600 env MANYTALK_GC_STRESS=61 cargo test --release -p mt-conformance --test level0_rows \
    --test level0_model --test tx_grants ${rust_threads[@]+"${rust_threads[@]}"}
run_step model-check 3600 cargo test --release -p mt-conformance --test level0_model -- --include-ignored

# 6. The stage plans and the matrix against the corpus, then the rows over steps 1 to 3's files: the
#    stage-6 count as a dry run, then the stage-7 gate, which records the rows' statuses only over
#    the gate's seeds and when every step before it passed (a dry run otherwise, or with --dry-run).
for stage in 7 6 5 4 3 2; do
    run_step "plan-stage$stage" 600 python3 tools/stage_plan.py --stage "$stage" --check
done
run_step conformance-sync 600 python3 tools/conformance_sync.py --check
run_step statement-matrix 600 python3 tools/spec_matrix.py --check
results=("$stage6_out/results.json" "$stage6_out/results-fi.json" "$stage6_out/rust.json"
         "$stage6_out/results-soak.json" "$stage6_out/results-fi-soak.json"
         "$out/results-level0.json" "$out/results-level0-fi.json" "$out/results-level0-interleavings.json"
         "$out/results-level0-gc.json" "$out/results-level0-soak.json" "$out/results-level0-fi-soak.json"
         "$out/results-level0-one-worker.json" "$out/results-level0-gc-parallel.json")
run_step gate-stage6 600 python3 tools/conformance_results.py "${results[@]}" --stage 6 \
    --require-mode reference,parallel --require-soak "$seeds" --dry-run
gate_dry_run=${dry_run:-$rehearsal}
if [[ $failed -ne 0 && -z $gate_dry_run ]]; then
    echo "    (an earlier step failed: the stage-7 gate runs as a dry run and writes no matrix)"
    gate_dry_run=--dry-run
fi
run_step gate-stage7 600 python3 tools/conformance_results.py "${results[@]}" --stage 7 \
    --require-mode reference,parallel --require-soak "$seeds" $gate_dry_run

# The part's name in the summary and its verdict; the runs leave their status for the judge.
what=
verdict_of=
case $part in
    runs) what=" (the runs, --part runs)"; verdict_of="'s runs"
          echo "$failed" > "$out/runs.status" ;;
    judge) what=" (the judging, --part judge)" ;;
esac
printf '\nstage-7 gate over %s seed(s)%s, results and logs in %s:\n' "$seeds" "$what" "$out"
printf '  %s\n' "${summary[@]}"
# The toolchain the steps built with (ADR-024 C.2, item 7) and the exit tests' test threads.
printf '  toolchain: %s; test threads of the Rust rows and the exit tests: %s\n' \
    "$(rustc --version 2> /dev/null || echo 'rustc --version failed')" "$threads_shown"
if [[ $failed -ne 0 ]]; then
    echo "stage-7 gate$verdict_of FAILED"
    exit 1
fi
own_tmp_end 0
echo "stage-7 gate$verdict_of passed"
