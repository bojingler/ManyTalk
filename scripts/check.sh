#!/usr/bin/env bash
# All repository gates. Run before declaring any change complete (CONTRIBUTING.md).
#
# Since slice WS-K22 (the review of the checks, C1 to C5) the same checks run in phases, side by
# side where nothing shares what another uses, each check with the flags it had; since slice WS-K85
# (the profiling round's A1 and A3, D187: no coverage trade) the tail too:
#   1. serial, failing fast: rustfmt; the workspace's build; the test binaries compiled once
#      (cargo test --no-run), and export.rs's on the release binary; the release binary; a fresh
#      image, the legs' and the suites', which the default build's test binaries copy where they
#      would build the same one (MT_TEST_KERNEL_IMAGE; slice WS-K85);
#   2. five lanes side by side, each into a log of its own printed whole when it ends —
#      T, the test binaries through tools/test_binaries.py, as many at once as three quarters of
#      the memory allow (tools/machine.py), then the doc tests; L, every clippy run and rustdoc,
#      under nice; P, the Python checks, the tools' tests eight modules at once
#      (tools/tool_tests.py); I, `lint corpus`, since slice WS-CC1 the Claude Code plugin's check
#      (tools/plugin_check.py, which needs the binary; ADR-035 H.5), the examples of the pages for
#      readers through the same runner (tools/page_examples.py, D268), the
#      plugin tessera's (tessera/tools/plugin_check.py, T36) and the TESSERA tools' tests, and
#      Conformance-LevelZero under the reference executor, deterministic per seed whatever runs
#      beside them, then the
#      verifying binary built under nice into target/barrier-verify (slice WS-Z0's barrier-verify),
#      since slice WS-RC1 with heap-verify as well (ADR-034 E.4), since slice WS-FC4 with the
#      frozen code region's verifier, frozen-verify (ADR-033 G.8, H.3), since slice WS-DV with the
#      debug assertions of the release's own code on; since slice WS-K85 F, the
#      measuring and test builds' tests, built under nice, in a target directory of their own
#      (target/check-features), the region's seeded defects among them (frozen-verify), so that
#      nothing relinks target/debug/manytalk while the other lanes run it;
#   3. the tail —
#      a. the test binaries whose tests time themselves, each alone, then lane F's runs of such a
#         binary (the heap's), each alone;
#      b. the image suite under the reference executor alone, the JIT's oracle;
#      c. side by side, each suite running its tests one at a time (WS-PF2's hold C: 127.6 s for
#         what took 674 s one after another): the legs under the parallel executor, the image suite
#         under the parallel executor, the image suite under the verifying binary with the frozen
#         region formed — the reference executor and 15 workers (barrier-verify, ADR-033 B.8), and
#         since slice WS-RC1 --gc-compact always with the heap verifier after every compaction
#         (ADR-034 E.4), the region verifier after every collection in all three (slice WS-FC4) —
#         and one run without the region (`--gc-frozen-code off`), since slice WS-DV the classes
#         whose objects cross a boundary with a collection at every 100th allocation, since slice
#         WS-Y2 the image suite
#         with the process-local young space engaged (`--low-latency`) under the reference
#         executor and the parallel one interpreted — since slice WS-Y3 with the local space's
#         checks on, the interpreter's leg under the verifying binary, since slice WS-Y4 a
#         second one with --gc-compact always; since slice WS-Y3b a stress leg with the recycled
#         words poisoned —, and the JIT's gates: the
#         exit stress in two shards, the verifying binary with the JIT on, the differential (its
#         level0_diff runs eight at once), since slice WS-Y2 the suite with the JIT on and
#         `--low-latency`; TESSERA's suite over an image of its project, under the reference
#         executor, two workers and the parallel executor, and its two peers; then the
#         `--low-latency` legs' pairing, their local spaces' counts and the JIT's pairing;
#   4. the verdict: every lane's and run's outcome; `all gates passed` only when every one passed.
# An interrupt (SIGINT, SIGHUP, SIGTERM) stops every process the check started, and only those
# (below).
# Each step opens with its start time and closes with its wall time (C5).
#
# Since slice WS-J5a the JIT is on by default under the parallel executor (ADR-036 F, D164 (2)):
# every run whose subject is the interpreter under the parallel executor states `--jit off` — the
# whole suite and the verifying binary's three runs at 15 workers —, the JIT's gates state `--jit
# on`, and the rest take the default: the Rust tests, which test what ships, and the Level 0 legs,
# which run interpreted whatever the setting (D.4 (b)). No JIT setting of the caller's shell
# reaches a run, so the default is the binary's.
#
# Parts (decision D269), for a machine that is too small for the whole at once: `--part NAME` runs
# one part — its builds, its lanes and its runs of the tail, with the commands and the flags they
# have in the whole —, `--parts` lists the names. The parts together are the whole; what several of
# them need (the builds, the fresh image, the reference executor's run that others are paired with)
# each makes for itself. MT_TAIL_JOBS=N lets at most N runs of the tail go at once (all without it).
#
# What the tests write goes into a temporary directory of the run's own (scripts/own-tmp.sh): removed when
# it has passed; when it has not, or was interrupted, it stays and the last lines name it.
#
# What this system cannot run — the JIT's gates where the JIT does not compile, the Windows targets
# where Linux has them not installed — is named where it would have run and again at the end, under
# `not run on this system`, whether the check passed or not.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() {
    cat << 'END'
usage: scripts/check.sh [--part NAME]
       scripts/check.sh --parts

Without an option every check of the repository. The parts, which together are the whole:
  lint      rustfmt, every clippy run, rustdoc
  tools     the documents, the conformance matrix and the other Python checks; the tools' tests
  tests     the workspace's Rust tests, several binaries at once, and the doc tests
  solo      the Rust tests that time themselves, one binary after another
  features  the tests of the measuring and test builds
  level0    lint of the corpus, both plugins, the TESSERA tools' tests, Level 0
  suite     the image suite: the reference executor, the parallel one interpreted, --low-latency;
            the programs of examples/are-we-fast-yet
  verify    the image suite under the verifying binary, interpreted
  tessera   TESSERA's suite and its two peers
  jit       the JIT's gates (macOS on arm64, Windows and Linux on x86-64)
END
}
parts=(lint tools tests solo features level0 suite verify tessera jit)
part=all
while [[ $# -gt 0 ]]; do
    case $1 in
        --part)
            part=
            for name in "${parts[@]}"; do
                [[ $name != "${2-}" ]] || part=$name
            done
            if [[ -z $part ]]; then
                echo "check.sh: --part takes one of: ${parts[*]}" >&2
                exit 2
            fi
            shift 2 ;;
        --parts)
            printf '%s\n' "${parts[@]}"
            exit 0 ;;
        -h | --help)
            usage
            exit 0 ;;
        *)
            echo "check.sh: unknown argument $1 (see --help)" >&2
            exit 2 ;;
    esac
done
if [[ ! ${MT_TAIL_JOBS:-1} =~ ^[1-9][0-9]*$ ]]; then
    echo "check.sh: MT_TAIL_JOBS takes a positive count, not '$MT_TAIL_JOBS'" >&2
    exit 2
fi
# on PART...: whether this run holds one of the parts named; the whole holds every one.
on() {
    local name
    [[ $part != all ]] || return 0
    for name in "$@"; do
        [[ $name != "$part" ]] || return 0
    done
    return 1
}
unset MANYTALK_JIT MANYTALK_JIT_STRESS MANYTALK_JIT_CODE_BUDGET MANYTALK_JIT_CODE_LIMIT MANYTALK_JIT_STATS \
    MANYTALK_JIT_CENSUS MANYTALK_METHOD_CACHE_SETS MT_TEST_KERNEL_IMAGE

# A temporary directory of this run's own for everything it starts, removed when it has passed.
. scripts/own-tmp.sh
own_tmp check.sh

# No core dumps on Linux: the tests of seeded defects abort on purpose, dozens of times, and where the
# system pipes a dump to a crash reporter (Ubuntu's apport) each abort first sends it the process's
# whole memory: 8 to 15 s of a test that takes 2, and past its limit of a minute on a machine with four
# processors. A pipe takes a dump at a limit of 0 too; 1 byte is the kernel's own word for none. The
# soft limit alone, so that a run may ask for dumps again.
if [[ $(uname -s) == Linux ]] && command -v prlimit > /dev/null; then
    prlimit --core=1: --pid $$ || true
fi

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

# An interrupt stops what the check started, and only that (slice WS-K85's review; slice WS-K88).
# The runs side by side are asynchronous commands, which a script's shell starts with SIGINT ignored
# where job control is off: Ctrl-C would end this shell and leave them running, holding cargo's
# locks and writing target/check while a wrapper's trap released the measuring lock. The process
# group is not the check's to signal (it may hold the wrapper that started it). So, on POSIX, each
# run side by side starts in a process group of its own (job control on for its start alone,
# `set -m`): a signal to this shell's group — a terminal's Ctrl-C, its hangup, a TERM to the group,
# the release gate's limiter — reaches this shell and not the runs, and a run's processes stay in
# its group when their parent ends — a TERM to a lane's subshell ended it at once (a subshell's
# traps are reset) and its cargo, test binary and manytalk passed to init, where a walk by parent
# ids no longer finds them (slice WS-K88, the administrator's Linux machine). So this shell traps
# SIGINT, SIGHUP and SIGTERM alike: the trap takes the check's processes — this shell's descendants
# by their parent ids, and every member of the runs' groups —, all of them before any ends, sends
# each SIGTERM, gives them at most two seconds in all by the shell's clock and sends SIGKILL to any
# left, well below the five the release gate's limiter (its step runner's `limit_pl`) waits
# between its TERM and its KILL to the step's group, which holds this shell and not the runs (a
# count of looks took 3.5 s on an idle machine, more under load); then it raises the
# signal again, with its default action, so that a caller sees the check ended by it. A SIGKILL to
# the group with no signal before it reaches no run. On Windows (Git Bash) the Cygwin view holds
# only a few of the check's processes (6 of 68 on the administrator's machine: native programs'
# children are not Cygwin processes) and its ps reads no parent ids by `-o`, so the trap stops the
# Windows process tree instead, by its parent ids, from this shell and from each run's own shell,
# whose children keep its id when it has ended, from the run's start on (tools/proctree.py
# --stop-below; the start recorded as the run starts, --created); the gate's step there is a Job
# Object, whose end ends every process in it.
side_groups=()
side_winpids=()
side_ends=()
windows_tree=0
trap_python=python3
if [[ -r /proc/$$/winpid ]]; then
    windows_tree=1
    # The interpreter by its own path, as a gate's Windows branch takes it: python3 is an app
    # execution alias on the administrator's machine, which failed to start now and then under load.
    trap_python=$(python3 -c 'import sys; print(sys.executable)' 2> /dev/null) \
        || trap_python=python3
fi
# The check's processes (POSIX): this shell's descendants by their parent ids and every member of
# the runs' process groups with theirs, zombies and this shell apart, and the command substitution
# that runs this function apart with its pipeline (its own pid read as its child's parent).
descendants() {
    local self
    self=$(exec sh -c 'echo $PPID')
    ps -A -o pid= -o ppid= -o pgid= -o stat= 2> /dev/null \
        | awk -v root="$$" -v self="$self" -v groups=" ${side_groups[*]-} " '
        $4 !~ /^Z/ { parent[$1] = $2; group[$1] = $3 }
        END {
            own[self] = 1
            do {
                more = 0
                for (p in parent) if (!(p in own) && (parent[p] in own)) { own[p] = 1; more = 1 }
            } while (more)
            mark[root] = 1
            for (p in group) if (!(p in own) && index(groups, " " group[p] " ") > 0) mark[p] = 1
            do {
                more = 0
                for (p in parent)
                    if (!(p in mark) && !(p in own) && (parent[p] in mark)) { mark[p] = 1; more = 1 }
            } while (more)
            for (p in mark) if (p != root) print p
        }' || true
}
# live PID...: those of the processes given still running (a zombie, ended, not yet reaped, is not).
live() {
    [[ $# -gt 0 ]] || return 0
    ps -o pid= -o stat= -p "$(IFS=,; echo "$*")" 2> /dev/null | awk '$2 !~ /^Z/ { print $1 }' || true
}
# The Windows process tree below this shell and the runs' shells, stopped (tools/proctree.py
# --stop-below: one snapshot of the parent ids a round, nothing created before this shell, a run's
# id held to the times that tie it to its holder); started again where the interpreter did not
# start (bash's 126 or 127).
# run_ended FILE (Windows): the time now as Windows counts a process's creation (100 ns since 1601,
# UTC), into FILE: a run's end, which closes the window in which the trap takes children by its id.
run_ended() {
    echo $(($(date +%s%N) / 100 + 116444736000000000)) > "$1" 2> /dev/null || true
}
stop_windows_tree() {
    local roots=() try status=0 i end
    roots=("$(cat "/proc/$$/winpid" 2> /dev/null || true)")
    # Each run as PID:START, or PID:START:END once it has ended (side_by_side).
    for i in ${side_winpids[@]+"${!side_winpids[@]}"}; do
        end=$(cat "${side_ends[$i]}" 2> /dev/null) || end=
        roots+=("${side_winpids[$i]}${end:+:$end}")
    done
    for try in 1 2 3; do
        status=0
        "$trap_python" -B tools/proctree.py --stop-below "${roots[@]}" || status=$?
        [[ $status -eq 126 || $status -eq 127 ]] || break
    done
    if [[ $status -ne 0 ]]; then
        echo "check.sh: tools/proctree.py --stop-below answered $status;" \
            "the check's processes may run on" >&2 || true
    fi
}
interrupted() {
    local signal=$1 round pids alive start=$SECONDS
    trap '' INT HUP TERM
    # A write that fails (a hung-up terminal's) ends nothing here: set -e holds in the trap.
    printf '\ncheck.sh: SIG%s: stopping every process the check started\n' "$signal" >&2 || true
    if [[ $windows_tree -eq 1 ]]; then
        stop_windows_tree
    else
        # SIGTERM to every process the check started, again to what started meanwhile, until the
        # shell's clock has moved on two seconds (SECONDS counts whole seconds: one to two seconds
        # of wall time, whatever the machine's load makes of the looks between); then SIGKILL to
        # whatever runs, as often.
        for round in 1 2 3; do
            pids=$(descendants)
            # shellcheck disable=SC2086 # one word a pid
            pids=$(live $pids)
            [[ -n $pids ]] || break
            # shellcheck disable=SC2086
            kill -TERM $pids 2> /dev/null || true
            while [[ $((SECONDS - start)) -lt 2 ]]; do
                # shellcheck disable=SC2086
                alive=$(live $pids)
                [[ -n $alive ]] || break
                sleep 0.2
            done
            [[ $((SECONDS - start)) -lt 2 ]] || break
        done
        for round in 1 2 3; do
            pids=$(descendants)
            # shellcheck disable=SC2086
            pids=$(live $pids)
            [[ -n $pids ]] || break
            printf 'check.sh: still running 2 s after SIGTERM, killed: %s\n' "$(echo $pids)" \
                >&2 || true
            # shellcheck disable=SC2086
            kill -KILL $pids 2> /dev/null || true
            sleep 0.2
        done
    fi
    if [[ -n ${own_tmp_dir:-} ]]; then own_tmp_end 1; fi
    trap - "$signal"
    kill -"$signal" $$
}
trap 'interrupted INT' INT
trap 'interrupted HUP' HUP
trap 'interrupted TERM' TERM

# side_by_side KIND LOG_PREFIX FUNCTION_PREFIX NAME...: the functions FUNCTION_PREFIX$NAME (the name
# in lower case) side by side, each in a subshell of its own failing at its first failing command
# (set -e), each into the log LOG_PREFIX$NAME.log, printed whole in the order given as each ends,
# its verdict after it; the names that failed in `side_failed`. Each starts in a process group of
# its own on POSIX (`set -m` for its start alone; the subshell runs without job control, so its
# commands stay in its group), its standard input /dev/null, a background group's; on Windows its
# shell's Windows process id is kept with its creation time (the interrupt's trap, above).
side_by_side() {
    local kind=$1 prefix=$2 functions=$3
    shift 3
    local names=("$@") pids=() i status name winpid batch=() ends=() held=
    # The runs started and recorded — their groups, their Windows ids and start times — before an
    # interrupt is taken: a signal meanwhile is held until they are (slice WS-K88: on Windows a TERM
    # during the start times' query found no run recorded, and a run's orphans were left).
    trap 'held=INT' INT
    trap 'held=HUP' HUP
    trap 'held=TERM' TERM
    for name in "${names[@]}"; do
        if [[ $windows_tree -eq 0 ]]; then
            set -m
        fi
        # Windows: a run marks its end as it exits (its EXIT trap), so that its window closes then
        # and not when side_by_side collects it, in the order given.
        rm -f "$prefix$name.end"
        (
            if [[ $windows_tree -eq 1 ]]; then
                # shellcheck disable=SC2064 # the file now
                trap "run_ended '$prefix$name.end'" EXIT
            fi
            set -e
            step_name=
            "$functions$(echo "$name" | tr '[:upper:]' '[:lower:]')"
        ) < /dev/null > "$prefix$name.log" 2>&1 &
        pids+=("$!")
        set +m
        if [[ $windows_tree -eq 1 ]]; then
            if winpid=$(cat "/proc/$!/winpid" 2> /dev/null); then
                batch+=("$winpid")
                ends+=("$prefix$name.end")
            fi
        else
            side_groups+=("$!")
        fi
    done
    # Windows: each run's creation time as it started, one query for them all, so that the trap
    # takes a run's orphans from its own start on and never an unrelated process's that held its id
    # before (tools/proctree.py --created; PID:? where unread, which takes nothing by that id), nor
    # after its end (its EXIT trap's mark; a run killed by a signal is marked as it is collected,
    # so for a run the trap meets ended and not yet collected the window stays open to its id's
    # holder now: the seconds between a run's kill and the trap's snapshot).
    if [[ ${#batch[@]} -gt 0 ]]; then
        local started
        if ! started=$("$trap_python" -B tools/proctree.py --created "$(cat "/proc/$$/winpid")" \
            "${batch[@]}"); then
            echo "check.sh: the runs' start times were not read; an interrupt takes no orphan of" \
                "a run that has ended" >&2
            started=$(printf '%s:? ' "${batch[@]}")
        fi
        # shellcheck disable=SC2206 # one word a run
        side_winpids+=($started)
        side_ends+=("${ends[@]}")
    fi
    trap 'interrupted INT' INT
    trap 'interrupted HUP' HUP
    trap 'interrupted TERM' TERM
    if [[ -n $held ]]; then
        interrupted "$held"
    fi
    side_failed=()
    for i in "${!names[@]}"; do
        status=0
        wait "${pids[$i]}" || status=$?
        # A run that ended without its EXIT trap (a signal) marks its end as it is collected.
        if [[ $windows_tree -eq 1 && ! -e $prefix${names[$i]}.end ]]; then
            run_ended "$prefix${names[$i]}.end"
        fi
        printf '\n---- %s %s (%s) ----\n' "$kind" "${names[$i]}" "$prefix${names[$i]}.log"
        cat "$prefix${names[$i]}.log"
        if [[ $status -ne 0 ]]; then
            printf 'check.sh: %s %s FAILED (exit %d)\n' "$kind" "${names[$i]}" "$status"
            side_failed+=("${names[$i]}")
        else
            printf 'check.sh: %s %s passed\n' "$kind" "${names[$i]}"
        fi
    done
}

# Under nice where the system has it: a cold tree's builds would otherwise take every core beside
# the tests' timing assertions (the review's C4).
low=()
if command -v nice > /dev/null 2>&1; then
    low=(nice)
fi

check_dir=target/check
mkdir -p "$check_dir"

# not_run WHAT WHY: a check that this system cannot run, said here and kept for the end's list. In a
# file, since the lanes and the tail's runs are subshells. The Rust tests say what they leave out on
# a small machine in a line of the same form, which tools/test_binaries.py --not-run adds to it.
not_run_list=$check_dir/not-run.txt
: > "$not_run_list"
not_run() {
    printf 'check.sh: not run on this system: %s: %s\n' "$1" "$2"
    printf '%s: %s\n' "$1" "$2" >> "$not_run_list"
}
# skips WHAT COMMAND...: the command, whose line with `: skipped, WHY` says that it checked nothing.
skips() {
    local what=$1 text status=0
    shift
    text=$("$@" 2>&1) || status=$?
    printf '%s\n' "$text"
    if [[ $status -eq 0 && $text == *": skipped, "* ]]; then
        not_run "$what" "${text#*: skipped, }"
    fi
    return $status
}
# The end's list, before the verdict.
name_not_run() {
    if [[ -s $not_run_list ]]; then
        step "not run on this system"
        sed 's/^/  /' "$not_run_list"
    fi
}

# Where the JIT runs is the system's, not the binary's word (the review of ee8c30a9, finding 2): on
# macOS on arm64, since slice WS-J2a on Windows on x86-64 and since slice WS-JL on Linux on x86-64 the
# gates never skip, and C.1's notice there fails the step; elsewhere they skip. Since slice WS-J2b
# (the review of b404578b, note 5) rustc's host triple decides, the target the gates' binaries are built for: x64 Git
# emulated on Windows on arm64 says MINGW64_NT-… x86_64 over an arm64 toolchain.
jit_system=$(rustc -vV | sed -n 's/^host: //p' | tr -d '\r')
case $jit_system in
    aarch64-apple-darwin | x86_64-pc-windows-msvc | x86_64-unknown-linux-gnu) jit_compiles=1 ;;
    *) jit_compiles=0 ;;
esac
# The systems that a release archive is made for, which are those of the third-party notice's list
# (D154).
case $jit_system in
    aarch64-apple-darwin | x86_64-pc-windows-msvc | x86_64-unknown-linux-gnu) released=1 ;;
    *) released=0 ;;
esac
if [[ $part == jit && $jit_compiles -eq 0 ]]; then
    echo "check.sh: nothing of the part jit runs on $jit_system: the JIT compiles for macOS on arm64, Windows and Linux on x86-64" >&2
    exit 1
fi
image=target/check-level0/kernel.mtimage
# The measuring and test builds' tests, in a target directory of their own (slice WS-K85).
features=target/check-features

# --- 1. Serial, failing fast ---------------------------------------------------------------------

if on lint; then
    step "cargo fmt --check"
    cargo fmt --all --check
fi

if on tests solo level0; then
    step "cargo build"
    cargo build --workspace --quiet
fi

if on tests solo; then
    step "cargo test --no-run (every test binary of the workspace, compiled once; WS-K22, C1)"
    cargo test --workspace --no-run --message-format=json-render-diagnostics > "$check_dir/test-messages.json"
fi

if on tests suite verify tessera jit; then
    step "cargo build --release -p manytalk (the image suite's binary, WS-K14), export.rs's test in release (C2)"
    cargo build --release -p manytalk
fi
if on tests; then
    # export.rs's export of ToolSession takes about 460 s on the debug binary and seconds on this
    # one: its test, ignored under debug assertions, is compiled here in --release with the file's
    # other tests and runs in lane T beside the debug binaries.
    cargo test --release -p manytalk --test export --no-run --message-format=json-render-diagnostics \
        >> "$check_dir/test-messages.json"
fi

# The image is the same whichever binary builds it: the debug one, as ever, where the part has it.
if on tests solo level0; then
    step "a fresh image for the legs (ADR-022 K.5)"
    ./target/debug/manytalk build corpus -o "$image"
elif on suite verify jit; then
    step "a fresh image for the suite (ADR-022 K.5), by the release binary"
    ./target/release/manytalk build corpus -o "$image"
fi
# Slice WS-K85: one image per check. The default build's test binaries copy it where they would
# build the same one (MT_TEST_KERNEL_IMAGE: an absolute path, since each binary runs in its
# package's directory; crates/manytalk/tests/common/mod.rs, kernel_from_check), and no step writes
# it: its digest is compared at the verdict.
kernel_image=$(python3 -B -c 'import os, sys; print(os.path.abspath(sys.argv[1]))' "$image")
image_digest() {
    python3 -B -c 'import hashlib, sys; print(hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest())' "$image"
}
kernel_digest=
if on tests solo level0 suite verify jit; then
    kernel_digest=$(image_digest)
fi

# --- 2. Five lanes side by side ------------------------------------------------------------------

lane_t() {
    step "cargo test: the test binaries side by side (tools/test_binaries.py; WS-K22, C1)"
    MT_TEST_KERNEL_IMAGE=$kernel_image python3 -B tools/test_binaries.py run --messages "$check_dir/test-messages.json" \
        --select shared --record target/test-binaries.json --logs "$check_dir/test-binaries" --not-run "$not_run_list"
    step "cargo test --doc"
    cargo test --workspace --doc
    step "lane T done"
}

lane_l() {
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

    step "cargo clippy --features idle-events-only (ADR-011's test build of the idle wait, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-sched -p mt-interp -p manytalk --all-targets \
        --features mt-sched/idle-events-only,manytalk/idle-events-only --quiet -- -D warnings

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

    step "cargo clippy --features reshape-stress (the layout stress of §28.3, a test build, never shipped)"
    ${low[@]+"${low[@]}"} cargo clippy -p mt-interp -p manytalk --all-targets \
        --features mt-interp/reshape-stress,manytalk/reshape-stress --quiet -- -D warnings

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
    windows_missing=()
    sysroot="$(rustc --print sysroot)"
    for target in "${windows_targets[@]}"; do
        [[ -d "$sysroot/lib/rustlib/$target" ]] || windows_missing+=("$target")
    done
    if [[ ${#windows_missing[@]} -gt 0 && $jit_system == *-linux-* ]]; then
        # Linux is no system that a release is made for, so its contributors may lack the targets;
        # the push to main is checked where both are installed.
        not_run "clippy and rustdoc for Windows (ADR-024 A.5)" \
            "not installed: ${windows_missing[*]} (rustup target add ${windows_targets[*]})"
    elif [[ ${#windows_missing[@]} -gt 0 ]]; then
        echo "check.sh: the target ${windows_missing[0]} is not installed; contributors install both with" >&2
        echo "    rustup target add ${windows_targets[*]}" >&2
        exit 1
    else
        for target in "${windows_targets[@]}"; do
            # Default features and all features: an arm under `cfg(not(feature = …))` compiles only
            # without the feature.
            ${low[@]+"${low[@]}"} cargo clippy --workspace --all-targets --target "$target" --quiet -- -D warnings
            ${low[@]+"${low[@]}"} cargo clippy --workspace --all-targets --all-features --target "$target" --quiet -- -D warnings
        done
        RUSTDOCFLAGS="-D warnings" ${low[@]+"${low[@]}"} cargo doc --workspace --no-deps --target "${windows_targets[0]}" --quiet
    fi

    step "cargo doc (warnings are errors)"
    RUSTDOCFLAGS="-D warnings" ${low[@]+"${low[@]}"} cargo doc --workspace --no-deps --quiet
    step "lane L done"
}

lane_p() {
    step "conformance matrix check (with the staged-conformance statement's rows, ADR-021 A.2)"
    python3 tools/spec_matrix.py --check

    step "documentation (every relative link in *.md resolves, no line begins with >>; ADR-021 H)"
    python3 tools/docs_check.py

    step "the command line's page names every command, option, variable and feature (docs/use/cli.md)"
    python3 -I tools/cli_doc_check.py

    # D194 (slice WS-D4): every tracked file in a part's map or an exemption, every part's entry
    # naming a file, and each commit since origin/main's merge-base that descends from D194's
    # commit or was committed after it and changes a part's module changing that part or saying
    # `Architecture: unchanged (reason)`; the commits are skipped, with the reason printed, where
    # no such range exists (no origin/main, a shallow checkout).
    step "the architecture's parts follow the modules (tools/architecture_check.py; D194)"
    python3 -I tools/architecture_check.py

    # §1.3, §19.4: every function that asks an object's class for a Symbol, a String, a ByteArray or a
    # large integer has a line that says what becomes of the object, for the class says nothing about
    # its completion.
    step "what the runtime keeps is completed (tools/kept_values_check.py against tools/kept_values.txt)"
    python3 -I tools/kept_values_check.py

    # ADR-036 A.2 (slice WS-J1a): the JIT's encoder's golden encodings against the system's
    # assembler for arm64, where one is installed (a skip line where none is).
    step "the JIT's golden encodings against the system's assembler (tools/a64_golden_check.py)"
    skips "the JIT's arm64 golden encodings" python3 -I tools/a64_golden_check.py

    # ADR-036 J2 (slice WS-J2a): the x86-64 encoder's golden encodings and the templates' golden
    # listing against the system's assembler for x86-64, where one is installed (a skip line
    # where none is).
    step "the JIT's x86-64 goldens and listing against the system's assembler (tools/x64_golden_check.py)"
    skips "the JIT's x86-64 golden encodings and listing" python3 -I tools/x64_golden_check.py

    # D161 (slice WS-K52): the tracked THIRD-PARTY-NOTICES.txt is what the generator writes for the
    # toolchain, the list and the records, a failure otherwise; for a toolchain the list is not
    # for, a warning naming the refresh (D154).
    step "the tracked third-party notice is the generator's (THIRD-PARTY-NOTICES.txt; D161)"
    python3 -B tools/third_party_notices.py combined --check

    step "embedded web assets up to date (web/embed.py --check, ADR-021 J.2)"
    python3 web/embed.py --check

    # Slice WS-K85: the modules `unittest discover -s tools/tests` loads, each in a process of its
    # own, eight at once (WS-PF1: 148 s one after another, 24 s so).
    step "conformance tools tests (tools/tool_tests.py: tools/tests module by module, eight at once)"
    python3 -B tools/tool_tests.py --jobs 8

    step "lane P done"
}

lane_i_checks() {
    step "manytalk lint corpus (capture plans and boundary captures)"
    ./target/debug/manytalk lint corpus

    # Slice WS-CC1 (ADR-035 H.5): the Claude Code plugin against this build — its manifests at the
    # workspace's version, every tool its skills and the pages docs/use/claude-code* name in the image's table
    # (manytalk mcp --list-tools over the fresh image), references/tools.md that table's
    # rendering, every example a skill marks evaluated, the server's instructions within E.9's
    # bound. claude plugin validate runs only under MT_PLUGIN_VALIDATE=1, the administrator's
    # opt-in, and is reported skipped otherwise.
    step "the Claude Code plugin (tools/plugin_check.py, ADR-035 H.5)"
    python3 -B tools/plugin_check.py --manytalk ./target/debug/manytalk --image "$image"

    # D264, D268: every example of the steps (docs/learn/) and of the references of the language and
    # the library (docs/use/) shows what this build does, through the same runner.
    step "the examples of the pages for readers (tools/page_examples.py, D268)"
    python3 -B tools/page_examples.py --manytalk ./target/debug/manytalk --image "$image"

    # TESSERA's decision T36: the plugin `tessera` against the TESSERA project — its
    # manifests at the workspace's version, its references the renderings of tessera/docs/'s
    # pages, every class it names a class of the project, every example a skill marks evaluated
    # in the project's image (built over this binary into a scratch directory).
    step "the TESSERA plugin (tessera/tools/plugin_check.py, T36)"
    python3 -B tessera/tools/plugin_check.py --manytalk ./target/debug/manytalk

    # Its tools' tests (tessera/tools/tests), the plugin check's among them: here, beside the check
    # they test, since lane P runs only tools/tests, module by module (WS-K85's test_tool_tests).
    step "the TESSERA tools' tests (tessera/tools/tests)"
    python3 -B -m unittest discover -s tessera/tools/tests

    step "Conformance-LevelZero under --level0, the reference executor (ADR-022 K.5)"
    ./target/debug/manytalk test --image "$image" --level0 --filter Conformance-LevelZero

    # Since slice WS-K50 with Example 20 (E-33.6-20), broader Level 0's suffix recovery, which only
    # the release gate's stage-8 step ran under the flag until a change elsewhere broke it there.
    step "Conformance-LevelZero and Example 20 under --level0=broad, the reference executor (ADR-028 N.5; slices WS-D9.1, WS-K50)"
    ./target/debug/manytalk test --image "$image" --level0=broad \
        --filter Conformance-LevelZero --filter Example20Level0SuffixRecovery
}
lane_i_verifying_binary() {
    # The tail's verifying binary, in a target directory of its own (no lock shared with the
    # lanes' cargo runs), under nice as lane L's builds are. Since slice WS-RC1 with heap-verify as
    # well (ADR-034 E.4): the heap verifier after every collection, and the roots' third visit of
    # every compaction, in the tail's runs. Since slice WS-FC4 with frozen-verify (ADR-033 G.8,
    # H.3): the frozen region's write guard in every physical store, and after every collection the
    # region against its load's snapshot, the outward list's exactness and the symbol table's region
    # Symbols. Since slice WS-DV with the debug assertions, which the release's code has and the
    # shipped binary leaves out: an object of a discarded attempt in a value, a tag that no region
    # has. They cost the suite 8 % of its time.
    step "cargo build --release --features barrier-verify,heap-verify,frozen-verify, debug assertions on, into target/barrier-verify (ADR-033 B.8's and G.8's and ADR-034 E.4's test builds, never shipped)"
    CARGO_TARGET_DIR=target/barrier-verify ${low[@]+"${low[@]}"} cargo build --release -p manytalk \
        --config profile.release.debug-assertions=true \
        --features manytalk/barrier-verify,manytalk/heap-verify,manytalk/frozen-verify --quiet
}
# The verifying binary is the verify part's and, with the JIT on, the jit part's.
lane_i() {
    if on level0; then
        lane_i_checks
    fi
    if on verify jit; then
        lane_i_verifying_binary
    fi
    step "lane I done"
}

# Lane F (slice WS-K85): the measuring and test builds' tests, compiled and run in target/check-features,
# so that their builds relink no binary the other lanes run (cargo links the manytalk binary an
# integration test runs into the target directory, with the feature) and they run beside the
# lanes, not after them. Those of the heap's library and property tests — binaries that time
# themselves, tools/test_binaries.py's SOLO — are compiled here and run alone in the tail (3a).
features_cargo() {
    CARGO_TARGET_DIR=$features cargo "$@"
}
# features_build CARGO_TEST_ARGUMENTS...: the tests compiled, not run, under nice as the other
# lanes' builds are (the review's C4: lane F builds about ten configurations beside lane T's tests
# that time themselves; WS-K85's review).
features_build() {
    CARGO_TARGET_DIR=$features ${low[@]+"${low[@]}"} cargo test "$@" --no-run --quiet
}
# features_test CARGO_TEST_ARGUMENTS... [-- TEST_ARGUMENTS...]: the tests built so, then run at the
# default priority, as lane T's are.
features_test() {
    local build=() argument
    for argument in "$@"; do
        [[ $argument != -- ]] || break
        build+=("$argument")
    done
    features_build "${build[@]}"
    features_cargo test "$@"
}

lane_f() {
    # ADR-033 G.8, H.3 (slice WS-FC4): the region's test build end to end — the region verifier
    # under GC stress, the report's garbage mark, and each of the four seeded defects
    # (MANYTALK_FROZEN_DEFECT) caught by the verifier that names it. First: the lane's longest.
    step "cargo test --features frozen-verify (the frozen region's verifier and its seeded defects; ADR-033 G.8)"
    features_test -p manytalk --test frozen --features manytalk/frozen-verify

    step "cargo test --features level0-bound (the census: its unit tests and the fresh test end to end)"
    features_test -p mt-interp --lib --features mt-interp/level0-bound -- level0_bound
    features_test -p manytalk --test level0_bound --features manytalk/level0-bound

    # ADR-011, "An idle worker sleeps until it is woken": no look every 2 ms and no backstop, so that a
    # wake that is lost is a test that hangs.
    step "cargo test --features idle-events-only (the idle wait: every wake has its event)"
    features_test -p mt-sched --lib --features mt-sched/idle-events-only
    features_test -p mt-interp --test executor --test transactions --features mt-sched/idle-events-only

    step "cargo test --features interp-stats (J0's measuring build's unit tests; slice WS-J0A), mt-interp's"
    features_test -p mt-interp --lib --features mt-interp/interp-stats -- interp_stats

    step "cargo test --features gc-census (J.3's test against the hand counts)"
    features_test -p manytalk --test gc_census --features manytalk/gc-census

    step "cargo test --no-run: the heap's feature tests the tail runs alone (3a)"
    features_build -p mt-heap --lib --features mt-heap/gc-log
    features_build -p mt-heap --lib --features mt-heap/interp-stats
    features_build -p mt-heap --lib --features mt-heap/gc-census
    features_build -p mt-heap --lib --features mt-heap/count-up-knobs,mt-heap/gc-log
    features_build -p mt-heap --lib --features mt-heap/barrier-verify
    features_build -p mt-heap --test properties --features mt-heap/heap-verify
    step "lane F done"
}

side_failed=()
if [[ $part == all ]]; then
    step "five lanes side by side: T the test binaries, L clippy and rustdoc, P the Python checks, I the reference legs, F the feature tests"
    side_by_side lane "$check_dir/lane-" lane_ T L P I F
else
    lanes=()
    if on tests; then lanes+=(T); fi
    if on lint; then lanes+=(L); fi
    if on tools; then lanes+=(P); fi
    if on level0 verify jit; then lanes+=(I); fi
    if on features; then lanes+=(F); fi
    if [[ ${#lanes[@]} -gt 0 ]]; then
        step "the part $part's lane: ${lanes[*]}"
        side_by_side lane "$check_dir/lane-" lane_ "${lanes[@]}"
    fi
fi
if [[ ${#side_failed[@]} -gt 0 ]]; then
    name_not_run
    step "FAILED: lane(s) ${side_failed[*]}; the tail does not run"
    exit 1
fi

# --- 3. The tail ---------------------------------------------------------------------------------

# a. The test binaries whose tests time themselves against an upper bound, one at a time with
# nothing beside them (tools/test_binaries.py's SOLO; slice WS-K22's second check read the
# count-up's budget spent beside the others), then lane F's runs of the heap's such binaries.
if on solo; then
    step "cargo test: the test binaries that time themselves, each alone (tools/test_binaries.py --select solo)"
    MT_TEST_KERNEL_IMAGE=$kernel_image python3 -B tools/test_binaries.py run --messages "$check_dir/test-messages.json" \
        --select solo --record target/test-binaries.json --logs "$check_dir/test-binaries" --not-run "$not_run_list"
fi

if on features; then
    step "cargo test --features gc-log (the per-collection record's unit test; since WS-Z1 the knob's)"
    features_cargo test -p mt-heap --lib --features mt-heap/gc-log -- gc_log nursery

    step "cargo test --features interp-stats (J0's measuring build's unit tests; slice WS-J0A), mt-heap's"
    features_cargo test -p mt-heap --lib --features mt-heap/interp-stats -- interp_stats

    step "cargo test --features gc-census (its unit test)"
    features_cargo test -p mt-heap --lib --features mt-heap/gc-census -- gc_census

    step "cargo test --features count-up-knobs (the count-up's knobs and the probe, D108)"
    features_cargo test -p mt-heap --lib --features mt-heap/count-up-knobs,mt-heap/gc-log -- count_up gc_log

    step "cargo test --features barrier-verify (B.8's seeded defects, the overflow, B.4's thread test)"
    features_cargo test -p mt-heap --lib --features mt-heap/barrier-verify -- barrier_verify

    step "cargo test --features heap-verify (the heap's property tests, the verifier after every collection; ADR-034 E.4)"
    features_cargo test -p mt-heap --test properties --features mt-heap/heap-verify
fi

# ADR-032 E.11.8 (slice WS-LS1): a guard on E.11.2's margin. The image suite enters no low-space
# episode — the reporter writes no line on standard error — at the default ceiling and at a small
# one: the image file's size and 28 MiB for the work (48 MiB were both together when E.11.6 counted
# x at most 0.157 there, low space at 3/4; the kernel grows, and the work's room stays). Runs its arguments with
# their standard error copied into the file $1 and fails on a reporter's line.
without_low_space() {
    local log=$1 status=0
    shift
    { "$@" 2>&1 1>&3 3>&- | tee "$log" >&2; } 3>&1 || status=$?
    if grep -Eq '^manytalk: (low space|critical): ' "$log"; then
        printf 'error: the suite entered low space (ADR-032 E.11.2): %s\n' \
            "$(grep -Em1 '^manytalk: (low space|critical): ' "$log")" >&2
        return 1
    fi
    return "$status"
}

# b. The whole image suite under the reference executor, alone: its two tests that time
# themselves and two classes that serve in real time. Since slice WS-J1c with its results file, the
# oracle of the JIT's differential below. Since slice WS-LS1 under the low-space guard.
if on suite verify jit; then
    step "the whole image suite, the reference executor, on the release binary (WS-K14; the suite's per-test limits need it)"
    without_low_space "$check_dir/reference.stderr" \
        ./target/release/manytalk test --image "$image" --coverage -o "$check_dir/reference.json"
fi

# c. Side by side (slice WS-K85), each run as it ran alone, into a log of its own printed whole as
# it ends; every run goes whatever another answered.

tail_legs() {
    # The two Level 0 legs under the parallel executor take the JIT's default (slice WS-J5a):
    # Level 0 runs interpreted beside it (ADR-036 D.4 (b)), so they also show the default beside
    # either form.
    step "Conformance-LevelZero under --level0, the parallel executor (ADR-022 K.5)"
    ./target/debug/manytalk test --image "$image" --level0 --parallel --filter Conformance-LevelZero

    step "Conformance-LevelZero and Example 20 under --level0=broad, the parallel executor (ADR-028 N.5; slices WS-D9.1, WS-K50)"
    ./target/debug/manytalk test --image "$image" --level0=broad --parallel \
        --filter Conformance-LevelZero --filter Example20Level0SuffixRecovery
    step "the legs done"
}

tail_parallel() {
    # Since slice WS-J5a the interpreter's run, `--jit off` stated (the JIT's differential below
    # runs the same suite with the JIT on). Since slice WS-LS1 under a small ceiling and the
    # low-space guard (ADR-032 E.11.8: no episode; E.11.6 counted the suite passing there).
    local bytes ceiling
    bytes=$(wc -c < "$image")
    ceiling=$(((bytes + 1048575) / 1048576 + 28))M
    step "the whole image suite, the parallel executor, the interpreter (--jit off), --heap-limit $ceiling, on the release binary (WS-K14; slices WS-J5a, WS-LS1)"
    without_low_space "$check_dir/parallel.stderr" \
        ./target/release/manytalk test --image "$image" --parallel --jit off --heap-limit "$ceiling" --timeout 60
    step "done"
}

# ADR-033 B.8 (slice WS-Z0; the owner's decisions D101, D102 question 12): no store bypasses the
# store site. Every collection compares the oop slots the last one left with its snapshot and
# aborts on a change the site did not record; the binary reports what it verified as it returns.
# ADR-033 G.8, H.3 (slice WS-FC4): the frozen code region formed (`--gc-frozen-code on`, the
# setting stated so that the default does not decide it), the region verifier's write guard in
# every physical store and its checks after every collection, the heap verifier's too. Since slice
# WS-J5a the three runs at 15 workers state `--jit off`, the interpreter's runs (the JIT's verify
# lane below runs the verifying binary with the JIT on). They take 60 s for a test as the other
# slow runs do: the parallel executor's 10 s are for a released binary, and a test that parses a
# sixteenth of the corpus passed them here beside another program's load.
tail_verify_reference() {
    step "the image suite under the verifying binary, the region formed, the reference executor, MANYTALK_GC_STRESS=10000 (ADR-033 B.8, G.8)"
    MANYTALK_GC_STRESS=10000 ./target/barrier-verify/release/manytalk test \
        --image "$image" --gc-frozen-code on
    step "done"
}

tail_verify_workers() {
    step "the image suite under the verifying binary, the region formed, 15 workers, --jit off, MANYTALK_GC_STRESS=10000 (ADR-033 B.8, G.8)"
    MANYTALK_GC_STRESS=10000 ./target/barrier-verify/release/manytalk test \
        --image "$image" --workers 15 --gc-frozen-code on --jit off --timeout 60
    step "done"
}

# Slice WS-DV: the classes of scripts/often-collected.txt, whose objects cross the boundary of a
# transaction, a scope or a process or are named by a program, under the verifying binary with a
# collection at every 100th allocation, on the reference executor and on eight workers. What keeps an
# oop across an allocation, or hands an object of a discarded attempt on, goes well for most of 10,000
# allocations.
often_collected() {
    local name file filters=()
    while IFS= read -r name; do
        name=${name%$'\r'}
        [[ -z $name || $name == \#* ]] && continue
        for file in corpus/*/"$name.class.st"; do
            [[ -f $file ]] || { echo "check.sh: scripts/often-collected.txt names $name, which corpus/ does not have"; return 1; }
        done
        filters+=(--filter ".$name>>")
    done < scripts/often-collected.txt
    MANYTALK_GC_STRESS=100 ./target/barrier-verify/release/manytalk test \
        --image "$image" --gc-frozen-code on "$@" "${filters[@]}"
}
tail_often_reference() {
    step "the classes at the boundaries under the verifying binary, the reference executor, MANYTALK_GC_STRESS=100 (slice WS-DV)"
    often_collected
    step "done"
}
tail_often_workers() {
    step "the classes at the boundaries under the verifying binary, 8 workers, --jit off, MANYTALK_GC_STRESS=100 (slice WS-DV)"
    often_collected --workers 8 --jit off --timeout 60
    step "done"
}

# ADR-034 E.4 (slice WS-RC1): the sliding compaction under stress, every collection compacting at
# 15 workers, whose stopped workers take its seats: the check before each slide, the roots'
# records and third visit, the heap verifier after each compaction, and barrier-verify's
# comparison across it; since slice WS-FC4 with the region formed and its verifier, and once
# without it, the opt-out's leg (ADR-033 H.3).
tail_compact_region() {
    step "the image suite under --gc-compact always, the region formed, 15 workers, --jit off, MANYTALK_GC_STRESS=10000, the verifiers after every compaction (ADR-034 E.4, ADR-033 G.8)"
    MANYTALK_GC_STRESS=10000 ./target/barrier-verify/release/manytalk test \
        --image "$image" --workers 15 --gc-compact always --gc-frozen-code on --jit off --timeout 60
    step "done"
}

tail_compact_noregion() {
    step "the image suite under --gc-compact always, without the region (--gc-frozen-code off), 15 workers, --jit off, MANYTALK_GC_STRESS=10000 (ADR-034 E.4, ADR-033 H.3)"
    MANYTALK_GC_STRESS=10000 ./target/barrier-verify/release/manytalk test \
        --image "$image" --workers 15 --gc-compact always --gc-frozen-code off --jit off --timeout 60
    step "done"
}

# ADR-037 F.3 (the administrator's decision D195 (2): "one gate leg runs with the switch on";
# slice WS-Y2): the whole image suite with the process-local young space engaged, `--low-latency`,
# under the reference executor and under the parallel one interpreted (`--jit off`): the
# interpreter's on twin and the stores that test the switch. The JIT's leg is among the JIT's
# gates below. Each run's results are paired with the reference executor's run above after the
# tail (`tools/level0_diff.py results`): every test run, every outcome and message the oracle's;
# and each run's counts (`MANYTALK_JIT_STATS`) show the switch took effect: the quanta the
# interpreter's on twin ran (`low_latency_quanta`), which a run without it counts at 0 (the
# review RV-Y2's finding 4: no suite value falls in space 3, so the outcomes alone would agree
# with the switch dropped). Since slice WS-Y3 the legs run the space with its checks on
# (`MANYTALK_LOCAL_VERIFY=1`: I1 over the Rust holders outside a local collection's roots before
# each, the escaped objects' referents, the hole check, and since slice WS-Y3b H's main clause —
# no global, escaped or foreign object names a plain local one; the review RV-Y3's F5 (a)), each
# writing its counters (`MANYTALK_LOCAL_REPORT`), which the check reads after the tail: objects
# allocated locally, no violation, no walk of a domain another worker runs (`foreign=0`, F5 (b));
# the interpreter's leg runs the verifying binary, whose `heap-verify` asserts that no `Unengaged`
# store stores a plain local object with the switch on (the review RV-Y2's condition (d)). The
# checks' cost grows with the world at each local collection, so the legs give a test 60 s
# (F5 (e): `ActorReclamationTest>>testATableFullOfBusyActorsRefusesASpawn`, 0.09 s plain, 19 s
# under them). Since slice WS-Y3b a fourth leg runs the reference executor with a local
# collection at every seventh local allocation and the recycled words poisoned
# (`MANYTALK_LOCAL_STRESS=7`, `MANYTALK_LOCAL_POISON=1`; F5 (c)), paired and counted as the
# others: a reference into a recycled word reads poison, which the pairing sees (124 s untimed
# on the Mac). Its checks are off: H's scan of the active space at each of its 2.7 M local
# collections took the suite to 823 s. Since slice WS-Y4 a fifth leg runs the interpreter's form
# on the verifying binary compacting every full and requested collection (`--gc-compact always`;
# ADR-037 H, ADR-034's amendment of the slice): space 3 marked in place and evacuated to the
# semispace's tail, the A.2 check before every slide and the heap verifier after every compaction,
# paired and counted as the others; the interpreter's copying leg stays (the review RV-Y4's S1).
# MANYTALK_LOCAL_VERIFY looks through all that is global at each local collection, so that a test which has many of them takes
# two or three times as long as without, and the longest, with a large live heap, some seconds. Until 2027-01-01 the garbage of the
# tests before it was read as well, for up to minutes: the checks ask for a global stop now where they read mostly that
# (ADR-037's note). The limit, which is there for a test that hangs, is 240 s in these legs. The reference executor's leg, the tail's longest on 2026-12-31 (403 to 426 s, and 724 s with
# the tests of waiting evaluations), runs in two shards since, a process each and each with a smaller heap to look through,
# together the whole suite (tools/suite_shards.py, planned below).
shard_filters=()
# read_shard FILE: the shard's --filter arguments, one a line, into shard_filters.
read_shard() {
    local line
    shard_filters=()
    while IFS= read -r line; do
        shard_filters+=("${line%$'\r'}")
    done < "$1"
}
# low_latency_reference SHARD
low_latency_reference() {
    local name=low-latency-reference-$1
    read_shard "$check_dir/low-latency-plan/shard-$1.args"
    step "the image suite with --low-latency, the reference executor, shard $1 of 2 (ADR-037 F.3; D195 (2))"
    rm -f "$check_dir/$name.stats" "$check_dir/$name.local"
    MANYTALK_JIT_STATS="$check_dir/$name.stats" MANYTALK_LOCAL_VERIFY=1 \
        MANYTALK_LOCAL_REPORT="$check_dir/$name.local" \
        ./target/release/manytalk test --image "$image" --low-latency --timeout 240 \
        --coverage -o "$check_dir/$name.json" "${shard_filters[@]}"
    step "done"
}
tail_low_latency_reference_1() {
    low_latency_reference 1
}
tail_low_latency_reference_2() {
    low_latency_reference 2
}

tail_low_latency_interp() {
    step "the image suite with --low-latency, --parallel --jit off, the verifying binary" \
        "(ADR-037 F.3, H; D195 (2))"
    rm -f "$check_dir/low-latency-interp.stats" "$check_dir/low-latency-interp.local"
    MANYTALK_JIT_STATS="$check_dir/low-latency-interp.stats" MANYTALK_LOCAL_VERIFY=1 \
        MANYTALK_LOCAL_REPORT="$check_dir/low-latency-interp.local" \
        ./target/barrier-verify/release/manytalk test \
        --image "$image" --parallel --jit off --low-latency --timeout 240 \
        --coverage -o "$check_dir/low-latency-interp.json"
    step "done"
}

tail_low_latency_compact() {
    step "the image suite with --low-latency, --parallel --jit off, --gc-compact always, the" \
        "verifying binary (ADR-037 H; ADR-034's amendment of slice WS-Y4)"
    rm -f "$check_dir/low-latency-compact.stats" "$check_dir/low-latency-compact.local"
    MANYTALK_JIT_STATS="$check_dir/low-latency-compact.stats" MANYTALK_LOCAL_VERIFY=1 \
        MANYTALK_LOCAL_REPORT="$check_dir/low-latency-compact.local" \
        ./target/barrier-verify/release/manytalk test \
        --image "$image" --parallel --jit off --low-latency --gc-compact always --timeout 240 \
        --coverage -o "$check_dir/low-latency-compact.json"
    step "done"
}

tail_low_latency_stress() {
    step "the image suite with --low-latency, the reference executor, a local collection at" \
        "every seventh local allocation, the recycled words poisoned (ADR-037 H; RV-Y3's F5 (c))"
    rm -f "$check_dir/low-latency-stress.local"
    MANYTALK_LOCAL_STRESS=7 MANYTALK_LOCAL_POISON=1 \
        MANYTALK_LOCAL_REPORT="$check_dir/low-latency-stress.local" \
        ./target/release/manytalk test --image "$image" --low-latency --timeout 60 \
        --coverage -o "$check_dir/low-latency-stress.json"
    step "done"
}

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
# methods (the frozen code region off, MANYTALK_GC_STRESS) in one run of the release binary — since
# slice WS-K85 in two shards side by side, a process each, planned from the oracle's results by
# class (tools/suite_shards.py), together the whole suite —; and
# the verifying binary with the JIT on — B.5's bypass test (barrier-verify: compiled code's stores
# exit to the interpreter's set_slot there, ADR-033's amendment, so that any other store shows) and
# the region's write guard (frozen-verify), B.2's GC stress, --gc-compact always and the heap
# verifier after every collection. Each suite runs its tests one at a time, a core or two, so they
# run side by side with the tail's other runs. Where the system gives no executable
# memory — anything but macOS on arm64, Windows and Linux on x86-64 — `--jit on` runs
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
    --filter SharedStorageLocalLoanTest
    --filter FamilyDiagnosticsTest
    --filter 'ToolSessionTest>>testShowsAFamilyAsATreeAndItsLocalGrantOnlyAsDiagnostics'
    --filter 'ToolSessionTest>>testOrdersTheAttemptsAsTheirFamiliesTree'
    --filter SharedCacheTest --filter WriteOnceTest --filter PackageManagerTest
    --filter CleanupCancellationTest --filter AuthorityReturnTest
)
jit_dir=$check_dir/jit
jit_release=./target/release/manytalk
rm -rf "$jit_dir"
mkdir -p "$jit_dir"
# The settings no run of the JIT's gates inherits: each run sets its own alone.
jit_clean=(env -u MANYTALK_JIT -u MANYTALK_JIT_STRESS -u MANYTALK_JIT_CODE_BUDGET -u MANYTALK_JIT_STATS
    -u MANYTALK_JIT_CODE_LIMIT -u MANYTALK_JIT_CENSUS -u MANYTALK_GC_STRESS -u MANYTALK_GC_FROZEN_CODE
    -u MANYTALK_METHOD_CACHE_SETS)
# Whether the JIT runs here is decided above, by the system (jit_compiles); its notice is asked for,
# since on a system where it compiles C.1's notice fails the step.
jit_off=
if on jit; then
    jit_off=$("${jit_clean[@]}" "$jit_release" run --image "$image" --parallel --jit on --eval nil 2>&1 > /dev/null \
        | grep 'the JIT is off' || true)
    if [[ $jit_compiles -eq 0 ]]; then
        not_run "the JIT's gates (ADR-036 B.8, B.11)" \
            "on $jit_system --jit on runs interpreted (the JIT compiles for macOS on arm64, Windows and Linux on x86-64): ${jit_off:-no notice}"
    elif [[ -n $jit_off ]]; then
        echo "check.sh: the JIT's gates FAILED: on $jit_system the JIT must run, and --jit on said: $jit_off"
        exit 1
    else
        # The exit stress's two shards: the oracle's classes by their durations, longest first.
        python3 -B tools/suite_shards.py plan --tests "$check_dir/reference.json" --shards 2 --out "$jit_dir/stress-plan"
    fi
fi
if on suite; then
    # The --low-latency reference leg's two shards, planned as the exit stress's.
    python3 -B tools/suite_shards.py plan --tests "$check_dir/reference.json" --shards 2 --out "$check_dir/low-latency-plan"

    # The programs of examples/are-we-fast-yet, each with a small size (D269; slice WS-BK), a few
    # seconds together: right results from the reference executor, the parallel one interpreted, and
    # the parallel one with the JIT's default. No time is judged.
    step "the well-known benchmarks give the right results (examples/are-we-fast-yet, D269)"
    benchmarks_image=$check_dir/benchmarks.mtimage
    ./target/release/manytalk lint --project examples/are-we-fast-yet --kernel corpus
    ./target/release/manytalk build --project examples/are-we-fast-yet --kernel corpus -o "$benchmarks_image"
    ./target/release/manytalk test --image "$benchmarks_image" --filter AWFY-Tests
    ./target/release/manytalk test --image "$benchmarks_image" --filter AWFY-Tests --parallel --jit off
    ./target/release/manytalk test --image "$benchmarks_image" --filter AWFY-Tests --parallel
fi
# The tail's runs in the order they are printed, each with the part it belongs to.
tail_runs=()
for run in legs:level0 parallel:suite verify_reference:verify verify_workers:verify \
    often_reference:verify often_workers:verify compact_region:verify compact_noregion:verify \
    low_latency_reference_1:suite low_latency_reference_2:suite \
    low_latency_interp:verify low_latency_compact:verify low_latency_stress:suite \
    tessera_reference:tessera tessera_workers:tessera tessera_parallel:tessera tessera_peers:tessera \
    jit_stress_1:jit jit_stress_2:jit jit_verify:jit jit_differential:jit jit_low_latency:jit; do
    if on "${run#*:}" && [[ $run != *:jit || $jit_compiles -eq 1 ]]; then
        tail_runs+=("${run%%:*}")
    fi
done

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
        "$binary" test --image "$image" --jit on "$@" --coverage -o "$jit_dir/$name.json" \
        2> "$jit_dir/$name.err" || status=$?
    cat "$jit_dir/$name.err"
    if grep -E '^manytalk: MANYTALK_[A-Z0-9_]+ ignored' "$jit_dir/$name.err"; then
        echo "check.sh: $name: the binary ignored a setting the run claims"
        status=1
    fi
    return $status
}
# jit_stress SHARD: the exit stress's run over the shard's classes (tools/suite_shards.py's
# --filter arguments, one a line).
# testKernelObjectsReachesTheFixpoint, 0.1 s otherwise, takes 21 s here alone and went past 60 s on a
# machine under load (2027-01-01): the limit, which is there for a test that hangs, is 240 s.
jit_stress() {
    read_shard "$jit_dir/stress-plan/shard-$1.args"
    step "the JIT's exit stress, shard $1 of 2 (ADR-036 B.1, A.4, B.2)"
    jit_suite "stress-$1" "$jit_release" MANYTALK_JIT_STRESS=exit MANYTALK_JIT_CODE_BUDGET=1M \
        MANYTALK_GC_STRESS=10000 -- --parallel --gc-frozen-code off --timeout 240 "${shard_filters[@]}"
    step "done"
}
tail_jit_stress_1() {
    jit_stress 1
}
tail_jit_stress_2() {
    jit_stress 2
}
tail_jit_verify() {
    step "the JIT's verify lane: the verifying binary with the JIT on (ADR-036 B.5, B.2)"
    jit_suite verify ./target/barrier-verify/release/manytalk MANYTALK_GC_STRESS=10000 -- --parallel \
        --gc-compact always --gc-frozen-code on --timeout 60
    step "done"
}
# ADR-037 F.3 (D195 (2); slices WS-Y2, WS-Y5): the JIT's leg with `--low-latency` — `Plain` code
# compiled with C.3's predicate before every reference store (inline on arm64 and, since slice
# WS-Y5, on x86-64), its misses run by the interpreter's on twin; paired below, its counts
# showing compiled stores under the switch (`local_stores`) and the twin's quanta.
tail_jit_low_latency() {
    step "the JIT's leg with --low-latency: the image suite, --parallel --jit on" \
        "(ADR-037 F.3; D195 (2))"
    rm -f "$jit_dir/low-latency.local"
    jit_suite low-latency "$jit_release" MANYTALK_LOCAL_VERIFY=1 \
        MANYTALK_LOCAL_REPORT="$jit_dir/low-latency.local" -- --parallel --low-latency --timeout 240
    step "done"
}
# Each of the lane's runs whatever another answered; the lane fails when one did. The workloads'
# and the rows' runs eight at once (slice WS-K85; tools/level0_diff.py --jobs: the report as at
# one, each run with its own stats file).
tail_jit_differential() {
    local failed=0
    step "the JIT's differential (ADR-036 B.8)"
    jit_suite parallel "$jit_release" -- --parallel --timeout 60 || failed=1
    jit_suite soak "$jit_release" -- --parallel --seeds 1..20 --test-budget 100 "${jit_soak_filters[@]}" \
        || failed=1
    python3 -B tools/level0_diff.py workloads --manytalk "$jit_release" --image "$image" \
        --seeds 1..50 --form jit --jobs 8 || failed=1
    python3 -B tools/level0_diff.py workloads --manytalk "$jit_release" --image "$image" \
        --seeds 1..50 --form jit --jobs 8 \
        --expression '(Level0Workload seed: {seed} kinds: #(#stores #shared #recovered)) digest' || failed=1
    python3 -B tools/level0_diff.py rows --manytalk "$jit_release" --image "$image" --jobs 8 || failed=1
    step "done"
    return $failed
}

# TESSERA (tessera/, an application project over the kernel; T36, T60): its suite under the reference
# executor, under two workers and under the parallel executor with the JIT's default, each in a few
# sessions side by side, over one image of the project; and the run of two peers that share no code
# (TESSERA §7.10), the project's processes against the test peer in Python. Together about as long as
# the JIT's legs beside them. The kernel's own classes are not asked again: some of their tests hold
# for an image of the kernel alone.
tessera_image=$check_dir/tessera.mtimage
tessera_suite() {
    ./target/release/manytalk test --image "$tessera_image" --filter Tessera- "$@"
}
tail_tessera_reference() {
    step "TESSERA's suite, the reference executor"
    tessera_suite --jobs 4
    step "done"
}
tail_tessera_workers() {
    step "TESSERA's suite, two workers"
    tessera_suite --workers 2 --timeout 60 --jobs 3
    step "done"
}
tail_tessera_parallel() {
    step "TESSERA's suite, the parallel executor"
    tessera_suite --parallel --timeout 60 --jobs 2
    step "done"
}
tail_tessera_peers() {
    # The second peer calls the OpenSSL of Python's own ssl module, 3.5 or later with the
    # post-quantum algorithms, by its functions' names: Python for Windows does not export them.
    if [[ $windows_tree -eq 1 ]]; then
        not_run "TESSERA's two peers (TESSERA §7.10)" "Python for Windows gives no access to its OpenSSL"
        return 0
    fi
    step "TESSERA's two peers (tessera/tools/two_peer_run.py; TESSERA §7.10)"
    python3 -B tessera/tools/two_peer_run.py --manytalk ./target/release/manytalk \
        --image "$tessera_image" --jobs 4
    step "done"
}
if on tessera; then
    step "the image of the project TESSERA, for its suite and its two peers"
    ./target/release/manytalk build --project tessera --kernel corpus -o "$tessera_image"
fi

# All at once, or MT_TAIL_JOBS at once where a machine is too small for that: one group after
# another in the order above.
tail_failed=()
if [[ ${#tail_runs[@]} -gt 0 ]]; then
    step "the tail side by side: ${tail_runs[*]} (slice WS-K85; each suite runs its tests one at a time)"
    mkdir -p "$check_dir/tail"
    tail_jobs=${MT_TAIL_JOBS:-${#tail_runs[@]}}
    for ((next = 0; next < ${#tail_runs[@]}; next += tail_jobs)); do
        side_by_side "the tail's run" "$check_dir/tail/" tail_ "${tail_runs[@]:next:tail_jobs}"
        tail_failed+=(${side_failed[@]+"${side_failed[@]}"})
    done
fi

# ADR-037 F.3 (slice WS-Y2): the `--low-latency` legs against the reference executor's run, the
# oracle, whatever a run answered: every test run, every outcome and message equal.
low_latency_legs=()
low_latency_pairs=()
if on suite; then
    low_latency_legs+=(reference-1 reference-2 stress)
    # The two shards together ran the whole suite.
    low_latency_pairs+=(--complete-pair "$check_dir/reference.json"
        "$check_dir/low-latency-reference-1.json,$check_dir/low-latency-reference-2.json")
fi
if on verify; then
    low_latency_legs+=(interp compact)
fi
for leg in ${low_latency_legs[@]+"${low_latency_legs[@]}"}; do
    if [[ $leg != reference-* ]]; then
        low_latency_pairs+=(--complete-pair "$check_dir/reference.json" "$check_dir/low-latency-$leg.json")
    fi
    # The stress leg writes no such counts.
    if [[ $leg != stress ]]; then
        low_latency_pairs+=(--jit-count "$check_dir/low-latency-$leg.stats" low_latency_quanta 1)
    fi
done
if [[ ${#low_latency_pairs[@]} -gt 0 ]]; then
    step "the --low-latency legs' pairing against the reference executor's run" \
        "(ADR-037 F.3; tools/level0_diff.py results)"
    if ! python3 -B tools/level0_diff.py results "${low_latency_pairs[@]}"; then
        echo "check.sh: the --low-latency legs' pairing FAILED"
        tail_failed+=(low-latency-pairing)
    fi
fi
# ADR-037 H (slice WS-Y3): each leg's local space ran — objects allocated locally — and its
# checks found no violation (`violations=0` in its counters' line) and no walk of a domain another
# worker runs (`foreign=0`; the review RV-Y3's F5 (b)).
local_reports=()
for leg in ${low_latency_legs[@]+"${low_latency_legs[@]}"}; do
    local_reports+=("$check_dir/low-latency-$leg.local")
done
if on jit && [[ $jit_compiles -eq 1 ]]; then
    local_reports+=("$jit_dir/low-latency.local")
fi
if [[ ${#local_reports[@]} -gt 0 ]]; then
    step "the --low-latency legs' local spaces: objects allocated locally, no violation (ADR-037 H)"
fi
for report in ${local_reports[@]+"${local_reports[@]}"}; do
    if ! line=$(cat "$report" 2>/dev/null) || [[ ! $line =~ \ violations=0(\ |$) ]] \
        || [[ ! $line =~ \ foreign=0(\ |$) ]] \
        || [[ $line =~ \ objects=0(\ |$) ]] || [[ ! $line =~ \ objects= ]]; then
        echo "check.sh: the local space's counts FAILED in $report: ${line:-no counters}"
        tail_failed+=(low-latency-local)
    fi
done
# Since slice WS-Y4 (the review RV-Y4's delta) the compacting leg shows that it compacted with
# the local space (a compaction counted under the switch, live words of space 3 taken at the
# stops), so that a dropped flag or a fall back to copying does not pass as a second copying leg.
if on verify; then
    if ! line=$(cat "$check_dir/low-latency-compact.local" 2> /dev/null) \
        || [[ ! $line =~ \ compactions=[1-9][0-9]*(\ |$) ]] \
        || [[ ! $line =~ \ stop_words=[1-9][0-9]*(\ |$) ]]; then
        echo "check.sh: the compacting leg did not compact with the local space: ${line:-no counters}"
        tail_failed+=(low-latency-compact-count)
    fi
fi

if on jit && [[ $jit_compiles -eq 1 ]]; then
    # The pairing, whatever a run answered, so that a failure names every disagreement.
    # Each run compiled and entered compiled code; the stress's settings moved their counts —
    # at 1M its flushes number in the tens of thousands, at the 64M default one or two, so 1 000
    # tells a lost budget (the review of ee8c30a9, finding 1), the exit stress exits at 0.999 of
    # the entries, so 0.9 tells it reached them (the re-review of ae6551b6), and GC stress in both
    # runs that claim it forced collections; the soak ran its whole selection. Each of these counts
    # is a process's, so since slice WS-K85 each shard of the exit stress is asked for it, and the
    # two shards together for the whole suite (--complete-pair). Since slice WS-J3b3 each of the
    # four suites' runs entered code compiled for attempts (ADR-036 D.3: `attempt_entries`): their
    # transaction suites run `InAttempt` code, so a count of 0 tells attempts run interpreted — the
    # mode's arm of `run_for` lost, its compilation refused —, whose agreement with the oracle would
    # say nothing of that code; the exit stress's shards summed (--jit-sum), since a shard without a
    # transaction suite enters none.
    step "the JIT's pairing against the reference executor's run (ADR-036 B.8; tools/level0_diff.py results)"
    status=0
    python3 -B tools/level0_diff.py results \
        --complete-pair "$check_dir/reference.json" "$jit_dir/parallel.json" \
        --complete-pair "$check_dir/reference.json" "$jit_dir/stress-1.json,$jit_dir/stress-2.json" \
        --complete-pair "$check_dir/reference.json" "$jit_dir/verify.json" \
        --complete-pair "$check_dir/reference.json" "$jit_dir/low-latency.json" \
        --selected-pair "$check_dir/reference.json" "$jit_dir/soak.json" "${jit_soak_filters[@]/#--filter/--selection}" \
        --jit-stats "$jit_dir/parallel.stats,$jit_dir/stress-1.stats,$jit_dir/stress-2.stats,$jit_dir/verify.stats,$jit_dir/soak.stats,$jit_dir/low-latency.stats" \
        --jit-count "$jit_dir/stress-1.stats" flushes 1000 --jit-count "$jit_dir/stress-2.stats" flushes 1000 \
        --jit-count "$jit_dir/stress-1.stats" exit_stress 1 --jit-count "$jit_dir/stress-2.stats" exit_stress 1 \
        --jit-ratio "$jit_dir/stress-1.stats" exit_stress entries 0.9 \
        --jit-ratio "$jit_dir/stress-2.stats" exit_stress entries 0.9 \
        --jit-count "$jit_dir/stress-1.stats" gc_stress 1 --jit-count "$jit_dir/stress-2.stats" gc_stress 1 \
        --jit-count "$jit_dir/verify.stats" gc_stress 1 \
        --jit-count "$jit_dir/parallel.stats" attempt_entries 1 \
        --jit-sum "$jit_dir/stress-1.stats,$jit_dir/stress-2.stats" attempt_entries 1 \
        --jit-count "$jit_dir/verify.stats" attempt_entries 1 \
        --jit-count "$jit_dir/soak.stats" attempt_entries 1 \
        --jit-count "$jit_dir/low-latency.stats" attempt_entries 1 \
        --jit-count "$jit_dir/low-latency.stats" local_stores 1 \
        --jit-count "$jit_dir/low-latency.stats" low_latency_quanta 1 \
        || status=$?
    if [[ $status -ne 0 ]]; then
        echo "check.sh: the JIT's pairing FAILED"
        tail_failed+=(pairing)
    fi
fi
# --- The end of the JIT's gates ------------------------------------------------------------------

# --- 4. The verdict ------------------------------------------------------------------------------

# Slice WS-K85: the image the check shares is the one it built.
if [[ -n $kernel_digest && $(image_digest) != "$kernel_digest" ]]; then
    echo "check.sh: $image changed during the check: a step wrote the image the check shares"
    tail_failed+=(image)
fi
if [[ ${#tail_failed[@]} -gt 0 ]]; then
    name_not_run
    step "FAILED: ${tail_failed[*]}"
    exit 1
fi

# D154 (slice WS-K48): the third-party notice's list against the toolchain, one warning line and
# never a failure: rust-toolchain.toml follows stable, and scripts/package.sh refuses a binary of
# another toolchain until the list is refreshed (tools/third_party_notices.toml's header).
if on tools; then
    if [[ $released -eq 1 ]]; then
        step "the third-party notice's list against the toolchain (a warning, never a failure; D154)"
        python3 -B tools/third_party_notices.py check --warn
    else
        not_run "the third-party notice's list against the toolchain (D154)" "no release is made for $jit_system"
    fi
fi

name_not_run
own_tmp_end 0
if [[ $part == all ]]; then
    step "all gates passed"
else
    step "the part $part passed (one of: ${parts[*]})"
fi
