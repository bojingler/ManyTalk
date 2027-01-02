#!/usr/bin/env bash
# The stage-6 gate of milestone M6 (ADR-020 R.6; docs/maintain/conformance.md "The stage-6 gate") as one
# command, derived from scripts/stage5-gate.sh:
#
#   scripts/stage6-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build] [--test-threads N]
#                          [--part all|runs|judge] [--memory-token DIR]
#
#   --seeds N         the soaks' seeds, 1..N (default 1000, the gate and M6's exit; WS-D6.2 ran 100)
#   --out DIR         where the image, the results files and one log per step go
#                     (default build/stage6-gate; an earlier run's results files there are removed)
#   --dry-run         step 4 reports without writing conformance/matrix.toml and docs/maintain/coverage.md
#   --no-build        use the binaries in target/release and target/fi/release as they are
#   --test-threads N  the test threads of the Rust rows and the exit tests, which take about 4 GB
#                     each (cargo test -- --test-threads N; ADR-024 G.3, the owner's decision D52):
#                     by default cargo's own, unless they would ask more than three quarters of the
#                     machine's memory (tools/machine.py test-threads: 47 on the owner's Windows
#                     machine, whose 64 hardware threads a process sees would ask 256 of its 255 GB)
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
# The steps in the order they run, numbered as ADR-020 R.6 numbers them, each under a wall-clock
# limit so that a hang ends as a failure, with its wall time and peak resident size in the summary:
#   0. the release binaries, plain and with the cargo feature fault-injection (target/fi), and a
#      fresh image built from corpus/ into DIR — never a stale build/kernel.mtimage;
#   1. the reference runs: the whole suite in the plain build (the fault-injection tests skip) and
#      the fault-injection rows in the fault-injection build;
#   2. the Rust rows and companions through the cargo test adapter (F-34.3-059's companion
#      members_never_see_mixed_versions in tx_rows beside stage 5's row);
#   3. the soaks under the parallel executor over seeds 1..N — stage 5's selection with M6's
#      runtime suites and M7's SharedCacheTest, WriteOnceTest and PackageManagerTest —, the
#      fault-injection build's over every suite that injects and
#      TransactionalCollectionTest, and the Rust rows with MT_SOAK_SEEDS=N merged into the soak's
#      file;
#   5. the exit tests that are not rows in a release build — tx_stress, shared_cells, tx_grants
#      and tx_families —, then the model check of closed children at its full bound
#      (family_model -- --include-ignored, ADR-020 C.8);
#   the interleaving rows over reference seeds 1..300 (stages 5 and 6: their packages and the M6b
#   examples 24 and 25); the stage plans and the matrix against the corpus; and last
#   4. both executors, every row of stages 1 to 6 over N seeds (277 rows at M6's close, 286 with
#      M7's hand-selected stage-1 rows R-1-01 and R-21.1-01..08, ADR-021 F.7 and A.2; the stage-5
#      count, 227 then 236, checked first as a dry run), which records the rows in
#      conformance/matrix.toml and docs/maintain/coverage.md only when every earlier step passed.
# Every step runs whatever an earlier one answered; the exit status is 1 when any step failed.
# Every run takes the default speculation window (16, ADR-020 J.2): the M6b rows' tests skip under
# a window too small for their orders, and a skipped test never turns a row passing.
# The JIT (since slice WS-J5a; ADR-036 F, D164 (2)): the soaks of step 3 — the soak and the
# fault-injection soak, whose results step 4 reads as the rows' parallel mode — run the parallel
# executor, the JIT on by default there, so they run compiled code where the JIT compiles, as the
# release ships; the release gate runs their selections with --jit off beside them. The gate unsets the JIT's
# settings and the method cache's (MANYTALK_METHOD_CACHE_SETS, ADR-039 I) at its start, as the
# release gate does, so that no setting of the caller's shell
# decides a run, whether it runs alone or inside the stage-7 or the release gate.
set -uo pipefail
cd "$(dirname "$0")/.."
unset MANYTALK_JIT MANYTALK_JIT_STRESS MANYTALK_JIT_CODE_BUDGET MANYTALK_JIT_CODE_LIMIT MANYTALK_JIT_STATS \
    MANYTALK_JIT_CENSUS MANYTALK_METHOD_CACHE_SETS

seeds=1000
out=build/stage6-gate
dry_run=
build=1
test_threads=
part=all
memory_token=
while [[ $# -gt 0 ]]; do
    case $1 in
        --seeds) seeds=${2:?--seeds needs a count}; shift 2 ;;
        --out) out=${2:?--out needs a directory}; shift 2 ;;
        --dry-run) dry_run=--dry-run; shift ;;
        --no-build) build=; shift ;;
        --test-threads) test_threads=${2:?--test-threads needs a count}; shift 2 ;;
        --part) part=${2:?--part needs all, runs or judge}; shift 2 ;;
        --memory-token) memory_token=${2:?--memory-token needs a directory}; shift 2 ;;
        -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
        *) echo "stage6-gate: unknown argument $1 (see --help)" >&2; exit 2 ;;
    esac
done
if ! [[ $seeds =~ ^[1-9][0-9]*$ ]]; then
    echo "stage6-gate: --seeds needs a positive count, not $seeds" >&2
    exit 2
fi
if [[ -n $test_threads ]] && ! [[ $test_threads =~ ^[1-9][0-9]*$ ]]; then
    echo "stage6-gate: --test-threads needs a positive count, not $test_threads" >&2
    exit 2
fi
case $part in
    all|runs|judge) ;;
    *) echo "stage6-gate: --part takes all, runs or judge, not $part" >&2
       exit 2 ;;
esac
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
threads_shown="cargo's default"
if [[ -n $test_threads ]]; then
    threads_shown=$test_threads
    rust_threads=(-- --test-threads "$test_threads")
fi
mkdir -p "$out"
# What the steps write goes into a temporary directory of the gate's own.
. scripts/own-tmp.sh
own_tmp stage6-gate || exit 1
# The files of an earlier run: the Rust adapter merges into an existing results file. The judge
# reads the runs' files and clears none.
if [[ $part != judge ]]; then
    for name in results results-fi rust results-soak results-fi-soak results-interleavings; do
        rm -f "$out/$name.json"
    done
    rm -f "$out/runs.status"
fi
image=$out/kernel.mtimage
release=./target/release/manytalk
fi_release=./target/fi/release/manytalk

# Stage 5's soak selection (scripts/stage5-gate.sh: ADR-018 M.5's, ADR-019 Q.4's runtime suites
# and WS-D5's round 2 additions) — Conformance- selects the stage-6 packages too, and M7's
# Conformance-Statement — and M6's runtime suites (ADR-020 R.4): NestedTransactionTest (WS-T3.1),
# TransactionalCollectionTest (WS-F4.1, F4.2), FamilyLitmusTest (R.4's family opacity, written by
# WS-D6.2), ChildFailureExportTest (WS-X2.1), TransactionLocalGrantTest (WS-A10.2),
# FamilyDiagnosticsTest and the two family legs WS-E7.1 added to ToolSessionTest (N.1, N.2; the
# class's other 47 tests, the web tools' session, stay outside, as in stage 5's soak: they would
# cost about 30 s more per 100 seeds); and M7's shared facilities and its one writer (ADR-021 C.1,
# F.2; WS-C8.1, added by WS-D7.2): SharedCacheTest (9 tests), WriteOnceTest (10) and
# PackageManagerTest (12), each passing 100 parallel seeds when C8.1 merged.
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
# The fault-injection build's reference run: the classes of the rows' injection tests.
reference_fi_filters=(
    --filter Conformance-Exhaustion --filter Example29 --filter TaskScopeTest
    --filter 'ActorTest>>testEnvelopesAreAllOrNone'
)
# The fault-injection build's soak: the rows' injection tests and every runtime suite that injects
# (stage 5's selection, with M6's NestedTransactionTest, whose reservation legs inject,
# ChildFailureExportTest, whose reservation leg injects, and ProjectionAtFurtherBoundariesTest,
# whose report meets a shortage at a second boundary, and FailedChildrenTest), and TransactionalCollectionTest, which
# R.6 adds although it injects nothing: its members run with the build's governor hooks.
fi_soak_filters=(
    --filter Conformance-Exhaustion --filter ExportProjectionTest --filter ActorTest
    --filter Example29 --filter TransactionFailureTest --filter TaskScopeTest
    --filter ParallelCollectionTest --filter StructuredPlanTest --filter NestedTransactionTest
    --filter ChildFailureExportTest --filter FailedChildrenTest --filter TransactionalCollectionTest
    --filter ProjectionAtFurtherBoundariesTest
)
# The interleaving rows of stages 5 and 6 over reference seeds 1..300: their packages and the
# examples whose rows are interleavings (E-33.6-24 and E-33.6-25, M6b).
interleaving_filters=(
    --filter Conformance-Transactions --filter Conformance-SharedAccess
    --filter Conformance-SafeCallables --filter Conformance-ClosedChildren
    --filter Conformance-TransactionLocal --filter Conformance-Allocation
    --filter Example24 --filter Example25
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
    print STDERR "stage6-gate: the limit of $limit s passed; stopping the step\n";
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
    line=$(printf '%-22s %-28s %6d s  %s' "$1" "$2" "$3" "$4")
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
                "${python:-python3}" -B tools/proctree.py --name stage6-gate --limit "$limit" --log "$log" -- "$@"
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
    grep -E '^[0-9]+ tests: |^leftover turns: |test result: |stage gate|soak gate|mode gate|plan entries match|matrix and corpus agree' "$log" \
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

# 1. The reference runs: the plain build (fault-injection tests skip) and the fault-injection build.
run_step reference 1800 "$release" test --image "$image" --coverage -o "$out/results.json"
run_step reference-fi 1800 "$fi_release" test --image "$image" "${reference_fi_filters[@]}" \
    --coverage -o "$out/results-fi.json"

# 2. The Rust rows and companions (on --test-threads' threads where given or needed).
run_step rust-rows 3600 env MT_RESULTS="$out/rust.json" cargo test -p mt-conformance "${rust_rows[@]}" \
    ${rust_threads[@]+"${rust_threads[@]}"}

# 3. The soaks (parallel executor). Each soak line names the test's wall time, and a test whose
# seeds spend the per-test budget is stopped and fails (ADR-022 J row 8, slice WS-D8.1). The main
# soak's budget is 100 times the 10 s limit, not manytalk test's default of 20: two tests of
# PackageManagerTest walk every class the soak's earlier seeds linked — WS-K8 recorded them, about
# five minutes each over 1000 seeds, some 20 000 to 29 000 classes —, and both spent the default
# 200 s, at seeds 617 and 731 (WS-D8.1's run of the class-defining tests and PackageManagerTest over
# seeds 1..1000). A runaway test still stops within 1000 s instead of running into the step's limit.
# The fault-injection soak has the same budget: ProjectionAtFurtherBoundariesTest fills two payloads to
# their limit in every seed, 0.2 to 0.4 s, and spent the default at seeds 555 to 969.
run_step soak $((1800 + 24 * seeds)) "$release" test --image "$image" --parallel --seeds "1..$seeds" \
    --test-budget 100 ${soak_jobs[@]+"${soak_jobs[@]}"} "${soak_filters[@]}" --coverage -o "$out/results-soak.json"
run_step soak-fi $((1800 + 3 * seeds)) "$fi_release" test --image "$image" --parallel --seeds "1..$seeds" \
    --test-budget 100 ${soak_jobs[@]+"${soak_jobs[@]}"} "${fi_soak_filters[@]}" --coverage -o "$out/results-fi-soak.json"
run_step soak-rust $((1800 + 6 * seeds)) env MT_RESULTS="$out/results-soak.json" MT_SOAK_SEEDS="$seeds" \
    cargo test -p mt-conformance "${rust_rows[@]}" ${rust_threads[@]+"${rust_threads[@]}"}

# 5. The exit tests that are not rows, release build, and the model check at its full bound, which
#    takes about 17 GB whatever the threads and so keeps cargo's own.
run_step exit-tests 3600 cargo test --release -p mt-conformance --test tx_stress --test shared_cells \
    --test tx_grants --test tx_families ${rust_threads[@]+"${rust_threads[@]}"}
run_step model-check 3600 cargo test --release -p mt-conformance --test family_model -- --include-ignored

# The interleaving rows over reference seeds 1..300 (F-34.3-155's in Conformance-SafeCallables,
# E-33.6-24's and E-33.6-25's in Examples-ProgrammingModel).
run_step interleavings 3600 "$release" test --image "$image" --seeds 1..300 \
    "${interleaving_filters[@]}" --coverage -o "$out/results-interleavings.json"

# The stage plans and the matrix against the corpus.
for stage in 6 5 4 3 2; do
    run_step "plan-stage$stage" 600 python3 tools/stage_plan.py --stage "$stage" --check
done
run_step conformance-sync 600 python3 tools/conformance_sync.py --check

# 4. Both executors, every row of stages 1 to 6 (277 at M6's close; 286 with M7's stage-1 rows
#    R-1-01 and R-21.1-01..08), every test over N seeds: the stage-5 count (227, then 236) as a
#    dry run, then the stage-6 gate, which records the rows' statuses only when every step before
#    it passed (a dry run otherwise, or with --dry-run).
results=("$out/results.json" "$out/results-fi.json" "$out/rust.json" "$out/results-soak.json"
         "$out/results-fi-soak.json")
run_step gate-stage5 600 python3 tools/conformance_results.py "${results[@]}" --stage 5 \
    --require-mode reference,parallel --require-soak "$seeds" --dry-run
if [[ $failed -ne 0 && -z $dry_run ]]; then
    echo "    (an earlier step failed: the stage-6 gate runs as a dry run and writes no matrix)"
    dry_run=--dry-run
fi
run_step gate-stage6 600 python3 tools/conformance_results.py "${results[@]}" --stage 6 \
    --require-mode reference,parallel --require-soak "$seeds" $dry_run

# The part's name in the summary and its verdict; the runs leave their status for the judge.
what=
verdict_of=
case $part in
    runs) what=" (the runs, --part runs)"; verdict_of="'s runs"
          echo "$failed" > "$out/runs.status" ;;
    judge) what=" (the judging, --part judge)" ;;
esac
printf '\nstage-6 gate over %s seed(s)%s, results and logs in %s:\n' "$seeds" "$what" "$out"
printf '  %s\n' "${summary[@]}"
# The toolchain the steps built with (ADR-024 C.2, item 7) and the Rust rows' test threads.
printf '  toolchain: %s; test threads of the Rust rows and the exit tests: %s\n' \
    "$(rustc --version 2> /dev/null || echo 'rustc --version failed')" "$threads_shown"
if [[ $failed -ne 0 ]]; then
    echo "stage-6 gate$verdict_of FAILED"
    exit 1
fi
own_tmp_end 0
echo "stage-6 gate$verdict_of passed"
