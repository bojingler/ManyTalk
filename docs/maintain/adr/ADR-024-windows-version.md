# ADR-024: The Windows version — x86_64 shipped and verified, ARM64 kept compiling

Status: Accepted (2026-11-02) as built, with the departures in its implementation notes (D53),
verified on the administrator's x86_64 machine by a `git clone` and the release gate over 1000
seeds, its browser step rerun alone after one console error ("Verification on the administrator's
machine" at the end), and closed with M8 on 2026-11-02 (ADR-022, "Verification at M8's close");
Proposed on 2026-10-31 (revised the same day after the independent review, its four major findings
and every minor one accepted — "Review and revision" at the end); its five questions decided by the
administrator on 2026-11-01 (D52): a platform crate for the foreign calls, the archive unsigned, a
clone and the full release gate on the administrator's machine, the administrator's own access, the
baseline as information ("The administrator's decisions (D52, 2026-11-01)" at the end). Written in a
design round of milestone M8's round 3 by the administrator's decision D48, beside slices WS-C9.1
(the corpus review) and WS-L1.5, neither of which touches the platform code; nothing of it is built
before the administrator decides its five questions ("Open questions"). It decides the targets and
the toolchain, the platform layer — every difference between macOS and Windows that the code meets,
each answered by the smallest change that keeps macOS as it is —, how the scripts and gates run on
Windows, what the administrator's machine must provide and when, what "verified" means for 0.2.0 and
what "ensure as much as possible (without having tested)" means for ARM64, the release's second
archive, and the slices. Date: 2026-10-31. Spec: §30.4 (external entropy is an external-effect
interface), §30.1 (effect categories), §27.1 (blocking native service on a separately bounded
facility), §29 (one heap, one tracing domain), §34 and §34.4 (the stages; performance validation);
ADR-007 (dependencies and `unsafe`), ADR-008 (loopback, the session token), ADR-011 A.2 (the shared
heap's reservation, the workers), ADR-021 G and J.1 (the archive, `--open`, the quickstart, the
release gate), ADR-022 L.6, L.7 and M (round 3, the shared files, the release); roadmap decisions
D37 (question 15, the unsigned archive), D39 (the checks bind the release machine), D45, D48 and
D49.

## Context

**The administrator's decision (D48, 2026-10-31).** After round 2's report: "Please earmark still
for version 0.2.0: 1. a code review of the corpus with regard to a Level 0 optimization and 2. a
Windows version/port." And the same day: "Regarding the windows port: I will provide access to a
x86_64 machine. Just tell me when the time comes. For the time beeing, we do not provide binaries
for Win11 ARM64, but should ensure as much as possible (without having tested) that the Windows
version will also compile and run on ARM64."

So **ManyTalk 0.2.0 ships a Windows version for x86_64** beside the macOS one, verified on a machine
the administrator provides when the port needs it — the integrator asks the administrator for access
at that time, and nobody handles a password: access is the administrator's to set up —; **ARM64
Windows gets no binaries**, but the code is kept compiling for it, and running as far as can be
ensured without a test. 0.2.0's cut, P2.3's baseline and the release gate over 1000 seeds wait for
the port (ADR-022 L.6 as amended by D48; D49 kept the Level 0 flag, so round 3 follows L.6's kept
branch).

**What exists on main** (c81b0a8; its code is e57cb04's, the base of the cross-check below), each
item of the integrator's survey verified in the code, with what the survey missed.

1. *Dependencies.* The runtime and tooling crates are `std` only (ADR-007); `stateright` is a
   dev-dependency of `mt-conformance` alone, and with it `rand` 0.9 and `getrandom` 0.3.4 are in
   `Cargo.lock` for tests. No crate uses FFI; `unsafe` is denied workspace-wide and allowed in
   `mt-core` and `mt-heap` only (ADR-007's list).
2. *The entropy source* (`crates/mt-net/src/entropy.rs`): `/dev/urandom` under `#[cfg(unix)]`;
   every other platform answers `NetErrorKind::Unsupported` "rather than degrading to a weak
   source". On Windows `entropyBytes` therefore fails, `SessionToken` cannot make the server's
   token or a session id, `manytalk serve` cannot start — the port's first hard stop —, and
   `mt-net`'s entropy tests (`tests/pool.rs`, `tests/sync_net.rs`) fail.
3. *Standard input's kind* (`crates/manytalk/src/serve.rs`, `stdin_kind`): a terminal through
   `std::io::IsTerminal`, a pipe or a socket through Unix file types under `#[cfg(unix)]`. On
   Windows every non-terminal input is `Ignored`, so a pipe's `stop` line — the way
   `tools/browser_legs.py`, `tools/quickstart_check.py`, `crates/manytalk/tests/serve.rs` and
   `statement.rs` stop their servers — is never read. This is the cross-check's one warning (item
   14).
4. *The browser launch* (`serve.rs`, `open_in_browser`): `/usr/bin/open <url>`, which does not
   exist on Windows; a failure is a note on standard error, not a command failure.
5. *The broken pipe* (`crates/manytalk/src/output.rs`): exit status 141 when standard output's or
   standard error's reader is gone. The survey's premise that Windows reports a closed pipe as
   another error kind does not hold: the standard library maps both `ERROR_BROKEN_PIPE` and
   `ERROR_NO_DATA` (a write to a pipe whose reader closed) to `io::ErrorKind::BrokenPipe`
   (`library/std/src/sys/io/error/windows.rs`, read on 2026-10-31), so the module ends the process
   with 141 on Windows as it does on macOS, unchanged.
6. *The granted directories' paths* — **missed by the survey.** `manytalk serve --assets-dir` and
   `--sources-dir` canonicalise the directory (`granted_root`) and hand it to the image as a
   string; the corpus joins paths with `'/'` (`HttpRequestHandler`'s asset read, `assetsDir, '/',
   fileName`; `SourcesWriter >> read:` and `write:contents:`, `directory, '/', aRelativePath`). On
   Windows a canonical path is a verbatim path, `\\?\C:\…`, and under the verbatim prefix `/` is
   no separator — neither for `std::path`'s components nor for the file system —, so every asset
   read under `--assets-dir` and every read and write under `--sources-dir` is refused
   (`HostSettings::readable_file`, `writable_file`, `mt_net::source_file`): the page's assets
   from disk do not load, and the browser's edits are never written back (the reply's warnings
   say so; the image keeps its change).
7. *The heap's reservation* — **missed by the survey.** `HeapConfig::default()` reserves 2 GiB per
   semispace (`max_words: 1 << 28`, `crates/mt-heap/src/lib.rs`) through a zeroed `Vec`
   (`space.rs`, `zeroed_words`), whose comment states the contract: "The reservation is virtual:
   pages are committed as they are touched." That holds on macOS, where a large zeroed allocation
   is mapped lazily. On Windows the process heap (`HeapAlloc`, which Rust's system allocator
   calls) commits a large block when it allocates it: the pages stay untouched (demand-zero), but
   every heap charges 4 GiB against the system's commit limit (memory plus page file) at once.
   One `manytalk` process can bear that; a `cargo test` binary whose tests build or load images
   on every hardware thread at once — `mt-boot`'s `HeapImageBuilder` and `Heap::load` take the
   default reservation, and the kernel-image tests of `mt-interp`, `mt-tx`, `mt-facilities` and
   `mt-conformance` use them — asks for 4 GiB or more per concurrent test and can exhaust the
   commit limit, which aborts the binary.
8. *The main thread's stack* — **missed by the survey.** The reference executor runs on the main
   thread (worker 0), as do `build`, `verify` and `lint`; macOS gives it 8 MiB, the MSVC linker's
   default gives a Windows executable 1 MiB. The interpreter is a flat loop (no native frame per
   Smalltalk frame), but the parser and the compiler recurse in Rust, and so does `mt-values`'
   representation identity over a value's fields (`representation_identical`,
   `crates/mt-values/src/equality.rs`, as deep as the values nest), so what macOS runs may
   overflow on Windows. The worker threads have Rust's 2 MiB on both platforms.
9. *The C runtime* — **missed by the survey.** An MSVC build links the Visual C++ runtime
   (`VCRUNTIME140.dll`) dynamically by default, which a clean Windows 11 need not have.
10. *Timers* — **missed by the survey.** `std::thread::park_timeout` and `Condvar::wait_timeout`
    take whole milliseconds on Windows and wake on the system's timer tick, 15.6 ms by default;
    `std::thread::sleep` uses a high-resolution waitable timer where Windows offers one. The
    parallel executor's idle workers park for the 2 ms slice in which timers fire
    (`Scheduler::idle_parallel`), and the reference executor under `run` and `serve` waits on a
    condition variable (`wait_for_runnable`), so a sleep can end up to a tick late — never early
    (ADR-011 notes "WS-K3"), and `manytalk test`'s reference runs use the virtual clock and do not
    wait at all. `Instant` is the performance counter (well under a microsecond), so restricted
    Level 0's 15 µs floor (`LEVEL0_FLOOR_NS`), a measured duration and not a wait, is unaffected.
11. *Texts that name Unix* — partly missed. `serve`'s hint ("type stop (or press Ctrl-D)"; a
    Windows console ends input with Ctrl-Z and Enter), and `cli.rs`'s help texts (`/dev/null`,
    `/usr/bin/open`).
12. *The executable's name* — partly missed. `manytalk.exe`: `crates/manytalk/tests/lookup.rs`
    copies the binary to a file named `manytalk`, the benches look for `target/release/manytalk`
    (`crates/mt-conformance/benches/support/image.rs`, `family_costs.rs`, `tx_costs.rs`) and skip
    when they do not find it, and `scripts/package.sh` packages it as `manytalk`.
13. *The scripts and tools.* The gates are bash with perl one-liners for the wall-clock limits
    and the process groups and `/usr/bin/time -l` for peak memory (`scripts/stage5-gate.sh` to
    `stage7-gate.sh`, `release-gate.sh`), `package.sh` writes a `.tar.gz` with macOS-only flags
    (`COPYFILE_DISABLE`, `--no-mac-metadata`) and `shasum -a 256`; the tools are Python, standard
    library only. The benches read `sysctl` and `top`. The survey's details, and those it missed,
    are in C.1.
14. *The compile check from this Mac* (2026-10-31, rustc 1.99.1, the targets the integrator
    installed with the administrator's consent; no linking, no Windows toolchain):

    | Command, `--target` each of the two (`--workspace --all-targets`) | Result |
    |---|---|
    | `cargo check` | 0 errors, 1 warning |
    | `cargo check --release` | 0 errors, the same warning |
    | `cargo clippy` (default features) | 0 errors, the same warning |
    | `cargo clippy --all-features` | 0 errors, the same warning |
    | `cargo clippy -- -D warnings` (`check.sh`'s form; also `barrier-stats`) | 1 error: it |
    | `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` (no `--all-targets`) | clean |

    The warning, identical on both targets and every form: `dead_code` at
    `crates/manytalk/src/serve.rs:183`, "variant `Pipe` is never constructed" (`StdinKind::Pipe`,
    item 3) — nothing else, no error in any crate, test, bench or feature. The two targets
    compile the same Rust: no code of the workspace names `target_arch` (one
    `#[cfg(target_endian = "big")]` in `mt-heap`, the same on both), none uses `std::arch` or
    inline assembly. They do not compile it to the same instructions as macOS: rustc 1.99.1's
    `aarch64-pc-windows-msvc` enables only `neon` (`rustc --print cfg`), so an atomic
    compare-and-swap or add becomes a load-exclusive/store-exclusive loop (`ldaxr`, `stlxr`) — with
    a `dmb ish` after a sequentially consistent one — and an acquire load `ldar`, where
    `aarch64-apple-darwin` emits the ARMv8.1 atomics (`casal`, `ldaddal`) and `ldapr` (an
    `--emit asm` probe of both, D.4). A cross-check proves that every
    `#[cfg(windows)]` and `#[cfg(not(unix))]` arm compiles and lints; it proves nothing of linking
    or running.
15. *What is already portable* (read, to be confirmed by the machine's runs): the sockets but a
    write's timeout (B.12) — a loopback listener; `accept` non-blocking, then each connection set
    back to blocking with read and write timeouts, since Windows' accepted sockets inherit the
    listener's mode as BSD's do; a timeout is `TimedOut` on Windows and `WouldBlock` on macOS,
    both retried by `is_retry`; a reset or aborted connection is `ConnectionClosed` —; the image
    lookup through `std::env::current_exe` (a canonical verbatim path, joined with `Path::join`);
    the corpus read in sorted order (`mt_syntax::tonel`'s directory walks sort their entries), so
    the image does not depend on the file system's order; `available_parallelism` (the default
    worker count, logical processors − 1: on an x86_64 processor with simultaneous multithreading
    twice its cores' count, which only the measurements need to know, F.2); the console (the
    standard library writes UTF-16 to a Windows console, so UTF-8 text shows correctly — but text
    that is not UTF-8, B.9 —; a pipe carries UTF-8 bytes); the command line (UTF-16, so `--eval`
    takes any text); Ctrl-C (the console's default handler ends the process at once, as a signal
    does on macOS); no session-token file (the token is printed once, SECURITY.md); the tracked file
    names (none reserved on Windows, none differing only in case, the longest path 82 characters).
16. *Line endings.* No `.gitattributes`; all 1057 tracked files are LF in the index and in this
    checkout (`git ls-files --eol`). Git for Windows' installer suggests `core.autocrlf=true`, which
    would check them out with CRLF; what that does to the readers, the tests and the scripts is in
    B.7.

ARM64 Windows is not a second port: the code is the same Rust for both Windows targets (item 14),
and every test, soak and model check of the project already runs on ARM64 — Apple Silicon, whose
memory model is ARM64's — so x86_64's stronger ordering hides no ordering the suites have not met
on ARM64; but they meet it through other instructions than Windows' ARM64 target compiles to, and
D.4 closes that gap.

## Decision

### A. Targets and toolchain

**A.1 Shipped: `x86_64-pc-windows-msvc`.** The Windows archive's binary (E.1), built on the
administrator's machine from the release commit. The supported platform is **Windows 11 on x86_64**.
Windows 10, the floor of Rust's Windows targets, is neither tested nor claimed: it left
Microsoft's support in October 2025.

**A.2 Kept compiling: `aarch64-pc-windows-msvc`, no binary.** Compiled and linted from the Mac by
every `scripts/check.sh` (A.5) and linked on the administrator's machine at each verification (D.4);
no archive, and no claim beyond "builds from source; not tested". The x86_64 archive run under
Windows on ARM's x64 emulation is not supported (D.4).

**A.3 MSVC, not GNU.** Both MSVC targets are Tier 1 with host tools (`aarch64-pc-windows-msvc`
since Rust 1.91), rustup's default host on Windows, and the platform's own ABI, linker, debug
information and tools (`dumpbin`, the debuggers, the profilers); the only other ARM64 target,
`aarch64-pc-windows-gnullvm`, is Tier 2. The GNU targets' one advantage, no Visual Studio Build
Tools to install, concerns a user who builds from source, who installs them once as rustup
suggests (getting-started's Windows prerequisites); a user of the archive installs nothing (A.4).

**A.4 The C runtime linked in, and the main thread's stack as on macOS.** A new
`.cargo/config.toml`, read by every `cargo` command in the checkout:

```toml
# ADR-024 A.4 and D.4: the Windows (MSVC) targets only; macOS reads nothing of it.
[target.x86_64-pc-windows-msvc]
rustflags = ["-C", "target-feature=+crt-static", "-C", "link-arg=/STACK:8388608"]

[target.aarch64-pc-windows-msvc]
rustflags = ["-C", "target-feature=+crt-static,+lse", "-C", "link-arg=/STACK:8388608"]
```

`+crt-static` links the C runtime into `manytalk.exe`, so the archive runs on a Windows 11 without
the Visual C++ Redistributable (Context, item 9), which the archive's smoke test checks through the
executable's imports (E.1); `/STACK:8388608` gives the main thread the 8 MiB macOS gives it (item
8), so what compiles and runs under the reference executor on macOS has the same room on Windows;
`+lse` makes the atomics compiled into the workspace's code — its own, and the standard library's
generic and inline ones instantiated there, the `Atomic*` methods at its call sites — the
instructions the macOS suites run (D.4); the standard library's own functions (`Once`, thread
parking, its locks) keep the target's baseline, load-exclusive/store-exclusive, with the release
profile's thin LTO (D187) or without it (D.4's points 4, 5 and 8 as amended on 2026-12-11).
Cargo ignores the tables when
`RUSTFLAGS` is set: `scripts/quickstart-check.sh` already unsets it, and `scripts/package.sh`
refuses to build on Windows with it set. Alternative: a build script in `crates/manytalk` passing
the linker argument — it cannot make the runtime static (a target feature of every crate) and
would add a build step to macOS.

**A.5 The compile gate on the Mac.** `scripts/check.sh` gains a step after its clippy steps: for
each of the two targets, `cargo clippy --workspace --all-targets --target <t> -- -D warnings`,
with the default features and again with `--all-features` (an arm under `cfg(not(feature = …))`
compiles only without the feature), and `cargo doc --workspace --no-deps --target
x86_64-pc-windows-msvc` with `-D warnings` (the Windows-only items' documentation; the two targets
compile the same items). A target that is not installed fails the step with the line that installs
both (`rustup target add x86_64-pc-windows-msvc aarch64-pc-windows-msvc`), a prerequisite of
contributors that `CONTRIBUTING.md` and the development guide name, not of users. Cost, measured by
the review on this Mac: 4.1 to 4.4 s per command from an empty target directory, 0.4 s when
nothing changed, 1.5 s after a change to `mt-core`. The step lands after B.2's arm, since today's
warning (item 14) fails it. `rust-toolchain.toml` does not list the targets: rustup would then
download both standard libraries onto every machine that builds ManyTalk, the quickstart's clean
machine and every user's included, for a check only contributors run. The step runs on the Windows
machine too, with the Mac's toolchain version (D.2).

**A.6 What the gate cannot see**, and who sees it: linking and running (the administrator's machine,
D), and code that a later change puts behind `target_arch` — D.4's rule keeps both arms of every
such `cfg` compiled by A.5.

### B. The platform layer

**B.0 The rule.** Every change below is an item or an arm under `#[cfg(windows)]` beside the
existing code, or a Windows arm of a script, so that macOS compiles and runs what it does today:
its outputs, the suites' counts, the archive and the image — byte for byte, P1.5's check — stay as
they are (the release binary's bytes may differ, since line numbers move in edited files and panic
locations carry them). The platform's foreign calls live in two places (question 1): a
Windows-only module of `mt-net`, `mt_net::windows`, for the entropy, standard input's kind, a
socket's readability (B.12) and — only if B.8's measurement asks for it — the timer's resolution;
and `mt-heap`, which may hold `unsafe` already, for the reservation's virtual memory (B.6).
*Amendment 2026-11-12 (ADR-032 D.8, the administrator's decision D94, question 13; slice WS-R1P.4):*
the platform crate `mt-platform` (D52) is no longer Windows' alone and empty elsewhere: it gains
a `macos` and a `linux` module and portable ones beside `windows` — the machine's memory for the
heap's default ceiling (ADR-032 E.8), its cores by L3 slice for the copy threads' count-up (D.4),
a copy thread's placement (D.3) and the pages a heap gives back (E.3) —, each foreign function
behind a safe wrapper with its `std`-only fallback (ADR-007's note of 2026-11-12); `mt-heap` and
`manytalk` depend on it on every platform. B.0's rule stands for what this record ports: Windows'
arms stay under `cfg(windows)`. What macOS and Linux now compile of `mt-platform` is ADR-032's
build, and the outputs it changes on macOS (the count-up at each start, the copy threads' QoS
class) are that record's, not a Windows arm's.
*Amendment 2026-11-21 (ADR-032 D.8, the administrator's decision D130; slice WS-K30):* the crate
also maps the heap's semispaces on macOS and Linux (`Mapping`: `mmap`, `munmap`), returned when a
heap is dropped. Windows' arms are unchanged: the reservation arm keeps `Reservation`, and the
measuring build `zeroed-semispaces` takes `Mapping`'s fallback there, the zeroed allocation it
had.
*Verified 2026-11-13 on the administrator's Windows machine (slice WS-R1P.2; ADR-032's notes):* the
processor records read two groups of 64 processors, 64 cores in eight L3 slices of eight (32 MiB
each), and 63 copy threads placed through their handles all took their processors, 31 of them in
the second group, where they ran; `GlobalMemoryStatusEx` and a Job Object's process limit answer
the heap's default ceiling. The processor groups' handling is unchanged.
*Amendment 2026-11-13 (ADR-032 D.3, D.8; the administrator's decision D98; slice WS-R1P.6):* the
administrator: "Ok for GetCurrentProcessorNumberEx on Windows." `mt-platform`'s `windows` module
gains `GetCurrentProcessorNumberEx` (`kernel32`, `raw-dylib`), the processor the calling thread runs
on by its group and its number in the group, so that the copy threads' order is made around the
processor of the thread that leads their copies, as on Linux (ADR-007's note of the same day). It
stays under `cfg(windows)`, as B.0 asks; macOS's and Linux's builds are unchanged by it.
*Amendment 2026-11-19 (slice WS-N5; this record's section "Windows' processor groups for the
workers"):* `SetThreadGroupAffinity`, listed by ADR-032 D.8 and approved by D94, also gives a
parallel executor's worker its whole processor group (`mt_platform::WorkerPlacement`) once the
workers outnumber what one group holds; no function is added, and macOS and Linux set nothing.

**B.1 The entropy source** (item 2; §30.4). `mt_net::entropy::fill` gains a `#[cfg(windows)]` arm
that calls `ProcessPrng` in `bcryptprimitives.dll` — on Windows 10 and later "the primary
interface to the user-mode per-processor PRNGs", which the standard library already imports for
its hash keys, so the executable gains no DLL. It is declared with `#[link(name =
"bcryptprimitives", kind = "raw-dylib")]` (no import library needed, the same on both
architectures) in a new module, `mt_net::windows`, the one place of `mt-net` that may hold
`unsafe` (ADR-007's amendment, question 1); the call carries its `// SAFETY:` comment (the pointer
and the length are a live `&mut [u8]`'s), and a FALSE, which Windows documents as impossible from
Windows 10 on, becomes `NetErrorKind::Io` — never a weaker source. The `#[cfg(not(unix))]` arm
keeps refusing every other platform. Alternatives: the same declarations in a small platform crate
of their own, which keeps ADR-007's rule crate by crate (question 1); `getrandom` 0.3 — already in
`Cargo.lock` for the tests, without dependencies on Windows, making the same call — as a
Windows-only normal dependency of `mt-net`, the first third-party normal dependency, which ADR-007
ties to a `cargo deny` configuration, for ten lines, and which would not answer B.2;
`std::random`, still nightly-only in Rust 1.99; keys of `RandomState`, which are no documented
entropy source.

**B.2 Standard input's kind** (item 3). `serve::stdin_kind` gains a `#[cfg(windows)]` arm after
the terminal test: `GetFileType` of the standard input's handle (`kernel32`, through
`mt_net::windows`; the handle comes from `std::os::windows::io::AsRawHandle`) answers
`FILE_TYPE_PIPE` for an anonymous or named pipe and a socket — `Pipe`, watched —, `FILE_TYPE_CHAR`
for `NUL` and `FILE_TYPE_DISK` for a file — `Ignored`; a console is a terminal already, and so is
Git Bash's pseudo-terminal (`IsTerminal` recognises it). SECURITY.md's rule holds as written: a
terminal, a pipe or a socket is watched, `NUL` (Windows' `/dev/null`) and a file are not. The
warning of item 14 goes with it. On Windows the hint drops the end-of-input key, which differs
between consoles (Ctrl-Z and Enter in a Windows console, Ctrl-D in Git Bash): "type stop to stop
the server cleanly; Ctrl-C ends it at once". Alternative: every non-terminal input ignored on
Windows, so that the tools could stop their servers only by killing them — losing the clean stop's
exit status 0, which the gates check.

**B.3 The browser launch** (item 4; ADR-021 G.4). `open_in_browser` gains a `#[cfg(windows)]` form:
`%SystemRoot%\System32\cmd.exe /d /c start "" <url>` — an absolute path, as macOS names
`/usr/bin/open`, so that no `cmd.exe` in the working directory or on `PATH` stands in; `/d` skips
the AutoRun commands; `start` hands the URL to the default browser through the shell, as `open`
does on macOS. The URL is the corpus's, `http://127.0.0.1:<port>/?token=<32 hex digits>`; the arm
refuses, with a note and without launching, a URL holding a character outside
`[A-Za-z0-9:/?=._-]`, so no metacharacter of `cmd` can reach it. A launch failure stays a note on
standard error. SECURITY.md gains the Windows form of its line: the URL, token included, is visible
to the user's own processes while `cmd.exe` runs, and a browser that `start` launches keeps it in
its command line for as long as it runs (on macOS `open` hands it over by an Apple event); and on a
machine that audits process creation with command lines (Security event 4688 with command-line
logging, or Sysmon), the event log keeps `cmd.exe`'s command line, token included, for as long as
the log keeps its events — readable by the machine's administrators. The terminal's own trust
domain still (ADR-021 G.4) on a machine without such auditing, and `--open` stays off by default.
Alternatives:
`ShellExecuteW` (a third foreign function, `shell32`, to spare one short-lived process);
`explorer.exe <url>` (exit status 1 even on success, so no failure could be reported); `rundll32
url.dll,FileProtocolHandler` (a legacy entry point).

**B.4 The broken pipe** (item 5): unchanged — exit status 141 on every platform. The standard
library answers `BrokenPipe` for Windows' two codes, so `output.rs` ends the process quietly there
too, and `crates/manytalk/tests/cli.rs`' test of a reader that closes after one line holds as it
is. Windows has no convention of its own for the case (no `SIGPIPE`, no shell that reports one); a
status of 0 would claim a verdict that `test`, `verify`, `lint` or `build` did not reach
(`output.rs`' reason), and a Git Bash `set -o pipefail` pipeline reads 141 as on macOS. The
module's rustdoc names the Windows codes.

**B.5 The granted directories' paths** (item 6). One `#[cfg(windows)]` function in
`crates/manytalk/src/host.rs`, applied by `HostSettings::readable_file` and `writable_file` before
anything else: in the path the image hands to `fileRead` or `fileWrite`, every `/` becomes `\` — a
character no Windows file name may hold, so the change names no other file —, after which the
verbatim root's prefix test, `mt_net::source_file`'s rules and `resolve_under`'s canonical test
apply as on macOS. The corpus keeps joining with `'/'` and stays free of the platform: the host
owns the separator. A `..` the image writes stays a `..` component and is refused as before (under
a verbatim prefix `std::path` reports it as `ParentDir`). Windows' own ways out are refused by the
rules that exist: a junction or a symbolic link inside the root canonicalises elsewhere
(`source_file`'s directory test), and a name holding `:` (an alternate data stream) is no package
or class name. A reserved device name — `Aux`, `Con`, `Nul`, `Prn`, `Com1` to `Com9`, `Lpt1` to
`Lpt9`, in any case — is a valid package or class name, and under the verbatim root a write would
make the file, which Git and the Win32 tools then cannot handle: on Windows `mt_net::sources`
refuses such a package or class as it refuses a name that is not Tonel's (a `#[cfg(windows)]`
test of the name). `fileWrite`'s rename over the target (`mt-net`'s `pool.rs`, `write_file`)
gains a `#[cfg(windows)]` retry, at most ten tries over a second while the rename fails with the
operating system's code 5 (`ERROR_ACCESS_DENIED`, the standard library's `PermissionDenied`) or 32
(`ERROR_SHARING_VIOLATION`, which it leaves unmapped, hence the raw code): Windows refuses to
replace a file another process holds open, and a scanner or a sync client holds a freshly written
one for a moment. Tests: the Unix-only symbolic-link test of `sources.rs` gains a Windows twin
with a junction (`cmd /c mklink /J`, which needs no privilege), and `host.rs` a test of a
`/`-joined path under a verbatim root; both compile on the Mac (A.5) and run on the machine.
Alternative: hand the image the root without the verbatim prefix (`C:\…`, where `/` separates) —
the image's paths and the canonical root would then differ in their prefix's kind, and
`strip_prefix` and `starts_with` would fail in three more places.

**B.6 The heap's reservation** (item 7; ADR-011 A.2). On Windows a semispace reserves its words
with `VirtualAlloc(MEM_RESERVE)` and commits them ahead of use: `Space::acquire` — the one place
fresh words are carved off a space, for allocation chunks and for the collector's copy chunks —
keeps a committed mark, and a carve whose end would pass it first commits the pages
(`VirtualAlloc(MEM_COMMIT)`) up to that end and a step of 16 MiB beyond, then takes its words by
the compare-and-swap it takes today; a commit that fails answers `None` before anything is carved,
as a carve beyond the reservation does, which the allocator takes as a full space (it collects,
then reports out-of-memory). The collector cannot take it: its copy chunk is carved with
`.expect(…)` ("to-space holds at most the live data plus chunk tails", `gc.rs`, `Copier::open`),
and the image's load relocates through the same copy (`image.rs`). So on Windows a collection and
a load first commit the to-space up to the bound that comment states — the from-space's carved
words and a copy chunk per worker —, and a refusal there is reported as the heap's out-of-memory
before any object moves; the copy's carves then stay inside committed pages. Should a copy still
pass that bound — the comment states it, nothing enforces it —, `acquire` commits on demand as for
any carve, and a refusal there meets the `.expect`, as a carve beyond the reservation does on
macOS. Two workers' overlapping commits are harmless (committing a committed page changes
nothing), and no word is touched before its page is committed. `Space::over`, the loader's
from-space, keeps its plain allocation, and so does the class table's reservation (`classes.rs`:
`CLASS_CAPACITY` records of five words, 40 MiB zeroed lazily on macOS), which Windows charges at
once — 40 MiB per heap, which needs no reservation of its own. The words are reached through the
same `[AtomicU64]` slice — a Windows reservation type dereferences to it and is freed with
`VirtualFree` —, so no access path changes, and macOS keeps `zeroed_words`' `Vec`, whose lazy
mapping is the contract its comment states. `mt-heap` may already hold `unsafe`: the reservation,
its slice and its commits join ADR-007's list of its `unsafe` items, each with its `// SAFETY:`
comment. The cost is one atomic load per carve (a chunk, never an object) and on Windows a system
call per 16 MiB. Verified by `mt-heap`'s tests and `MANYTALK_GC_STRESS` on the machine, and by a
`manytalk run`'s commit charge there (its private bytes far below the 4 GiB a heap charges today).
Alternatives: a smaller reservation on Windows (a 512 MiB semispace would still charge 1 GiB per
heap and refuse `gc_costs`' 1 GB heaps); fewer test threads on Windows (`RUST_TEST_THREADS`), which
hides the charge from `cargo test` and leaves every `manytalk` process at 4 GiB.
*Note 2026-11-06 (ADR-027 B.2, the administrator's decisions D62 and D69; slice WS-N4.1):* the
run-time option `--zeroed-semispaces` of the Windows build alone (`HeapConfig::zeroed_semispaces`,
off by default) gives a process both semispaces as zeroed allocations instead of reservations — the
arm the loader's from-space takes, `Words::Plain`, which the process heap commits when it makes it
and whose carves and copies commit nothing ahead —: this item's 4 GiB of commit at the default
reservation from the heap's creation, the process's choice, for `run`, `test`, `serve` and `verify
--fixpoint`; `build` and `inspect` keep the reservation, and so does the image `run`, `test` and
`serve` build when none is found. Every item of it is `cfg(windows)`: the macOS build does not
know the option (a usage error, exit 2), so the Mac's code stays as it was (ADR-027 C.7).
*Note 2026-11-06 (ADR-027 B.1 (ii), the administrator's decision D69; slice WS-N4.1):* "so no access
path changes" held for the code, not for its cost. Every word access through the committed prefix
was a call into `mt-platform` — `Reservation::committed_words`, neither `#[inline]` nor generic,
under a release profile without LTO, where one codegen unit a crate changes no call into another —:
the Windows target's assembly held 1 327 call sites in `mt-heap`, `mt-interp` and `mt-authority`,
one a word in the allocator's fill and two a word in the collector's copy (WS-N3.1 counted 1 530 at
sixteen units). On Windows alone — the reservation's arm, every build but the measuring one
`zeroed-semispaces` — the reservation now carves: a reserved semispace's bump pointer is the
reservation's own, `Reservation::carve` commits up to a carve's end and 16 MiB beyond before its
compare-and-swap (the carve `Space::acquire` made, with its refusals), and `carved_words` lends the
words below the pointer; plain words — the loader's from-space and the switch's semispaces — keep
the space's own pointer and carve. Every operation borrows those words once through a view
(`mt-heap`'s `View`, which off the arm is `&Space`) and indexes the borrow, so that its one load is
the bump pointer's and an index is checked once, against the borrow's length; the fill writes one
subslice of the object after its carve, and the copier views its to-space again after each carve.
No call to `committed_words` is left on the path: the fill compiles to eight plain stores an
iteration, the copy to load/store pairs unrolled by four. The commit ahead of the carves is as this
item built it, the commit charge unchanged. On macOS the heap's code is what it was, shown by
`platform_study.py same-code` (ADR-027 C.7).
*Amended 2026-11-12 (ADR-032 E.3, E.8, E.9; slice WS-R1P.3; the parallel copy's commit bound is
WS-R1P.2's):* a session's reservation follows its ceiling — each semispace reserves the ceiling, a
quarter of the machine's memory by default (the administrator's Windows machine: about 64 GiB a
semispace, address space alone), its commit charge what the ceiling counts there —, the 16 MiB
steps ahead of the carves unchanged; a reservation the system refuses is answered
(`SharedHeap::try_new`), never the process's out-of-memory report. After a shrink the idle
semispace's committed pages above the new threshold are decommitted between rounds
(`Reservation::decommit_from`, `VirtualFree` with `MEM_DECOMMIT`; ADR-007's note of this date),
so "a committed page stays committed until the drop" holds below the bump pointer alone; a carve
or the copy's commit ahead commits them again, zeroed. Under `--zeroed-semispaces` the
reservation stays 2 GiB a semispace (ADR-027 B.2 as amended).
*Amended 2026-11-12 (ADR-032 A.4, E.9, F item 4; slice WS-R1P.2):* the collector's copy is the
parallel copy on Windows too, and its commit ahead counts what threads leave: before anything is
copied the to-space is committed up to `copy_bound`, the from-space's carved words, a committed
chunk's tail for each copying thread (a thread's chunk, the serial chunk over the threads grown
with the live heap, at most the serial chunk, ADR-032 A.4) and the serial chunk once for each
attempt label, whose chunk the threads share; with k threads at most k × 512 KiB above the
from-space's words for committed state (derived). A refusal is still the process's out-of-memory
report, and a carve past the bound commits on demand, several copying threads carving at once
(`Reservation::carve`). Each copying thread reads the to-space through a view of its own
(ADR-027 B.1 (ii) as amended). The serial copier's bound, one chunk a label and one for
committed state, stays the tests' oracle's.
*Verified 2026-11-13 on the administrator's Windows machine (slice WS-R1P.2; ADR-032's notes):* the
items of both amendments above ran there — the reservation the system refuses answered as
`ReservationRefused` (the process's own address space taken first), the touch's commit, the
decommit after a shrink and its recommit, the default ceiling from `GlobalMemoryStatusEx` and a
Job Object's limit, `--zeroed-semispaces`' 2 GiB and its refusals —, and so did the parallel copy
at 1 to 127 threads. `SharedHeap` keeps its declared order on the arm (`repr(C)`), since a
reservation's `Space` moved the allocation path's acquire loads past an AArch64 load's offset
(ADR-032 A.1).
*Amended 2026-11-19 (ADR-034 A.9, B.2, C.4, C.5; slice WS-RC3):* the sliding compaction's side
tables on this arm are reservations of their own (`mt_platform::ReservedTable`, a `Reservation`
lent as a table of atomics), committed ahead of a compaction's mark up to the share of whole
regions of the carved words, committed again ahead of the touch between rounds, and decommitted
where the heap gives them back; under `--zeroed-semispaces` zeroed allocations committed whole.
B.2's test of the method counts the copy's commit ahead: a collection whose to-space the system
refuses to commit compacts instead of reporting the process out of memory; under `never`, a fixed
heap, a save and a load the refusal stays that report (ADR-034 A.9's amendment).
*Amended 2026-11-20 (ADR-034 C.6; the administrator's decisions D124 and D125; slice WS-RC4):* the
heap's ceiling bounds its commit charge, both semispaces' committed pages and the side tables'.
**A copy commits ahead only within the room the ceiling leaves** (D125, "Cap it"): where its
commit ahead would pass the ceiling, the to-space above the copy's bound and the from-space above
its bump pointer give back the excess first, and the to-space is committed up to the room alone;
the copy's carves commit past it on demand. So **this item's "a refusal there is reported before
any object moves" holds for the commit ahead within the room, and no longer for a copy that
carves past it**: there a commit the system refuses ends the process inside the copy, the
objects half moved, with the same out-of-memory report (`Space::carve_for_copy`'s
`handle_alloc_error`, where the copy's `.expect` stood) — a copy under `never` near its bound
with many open attempt labels, or an image's save under a compacting heap, at the system's commit
limit. A pause whose charge, with what the heap commits before its next collection, passes the
ceiling gives back the excess alone inside the pause (`VirtualFree` with `MEM_DECOMMIT`, above a
bump pointer only); a pause within it gives nothing back. A carve's 16 MiB step stops at the
carve's limit (`Reservation::carve`), so a mutator's never commits past the threshold. Under
`--zeroed-semispaces` each semispace is half the ceiling, its commit the ceiling's (ADR-027 B.2
as amended). A fixed heap has no ceiling and is unchanged.
*Amended 2026-11-25 (ADR-033 stage C, H.3, H.9; the administrator's decisions D124, D125, D126 and
D136; slice WS-FC2):* **the frozen code region on this arm.** Windows formed no region until this
slice (`not(windows)` compiled it out); now a load at `--gc-frozen-code on` forms it as on macOS
and Linux, at `base + 2·SPACE_STRIDE`, `locate` masking four spaces and the count-up's scratch heap
four strides up. Its words are a reservation of their own (`Space::region`), not the loader's plain
allocation, which the process heap would commit whole: `frozen::region::reservation_words` of
address space — four times the load's selected words, at least 64 MiB (WS-FC3's bound, H.9) —
**committed up to the load's words alone** (about 16 MiB on the kernel image of the slice's tree), the carve's 16 MiB
step stopped at its limit, the region's top. **A re-form commits what its fold adds** before it
writes it (`Space::commit_region`, the reservation's commit up to the slid top and the words
folded); a commit the system refuses folds nothing, every selected object counted as cut and left
in the semispace behind outward slots, so that a fold never fails a re-form (H.9); the pages above
a re-form's new top are given back (`Space::give_back`, the decommit). **The heap's commit charge
counts the region's committed words once** (D124, D125), beside the side tables' and never cut
(ADR-034 C.6 as amended): a ceiling holds the semispaces, the side tables and the region together,
as the heap rule's floor and B.2's test count the region's words once (ADR-033 G.2). Under
`--zeroed-semispaces` the semispaces stay half the ceiling each and the region's words, committed
as it fills, lie above the ceiling's commit, as D126's side tables do (`docs/use/cli.md`). The region's
code reads its own and the semispace's words inside a stop through the committed prefix
(`Space::load`, `store`, `index` and `shape_at` compile on the arm since this slice, an acquire
load an access); the mutator's operations index a view's borrow as before (ADR-027 B.1 (ii)), and
`SharedHeap`'s four spaces of 56 bytes put `active` at 224, within ADR-032 A.1's bound — the
measuring build `placement` on the arm, four spaces of 64 bytes, is the one build that bound's
assertion lets off.

**B.7 Line endings** (item 16). A new `.gitattributes`, `* text=auto eol=lf`: every text file is
checked out with LF on every platform, whatever `core.autocrlf` says. A CRLF checkout breaks more
than the readers: the Rust readers (`mt-syntax`'s lexer and Tonel reader) and the corpus's
(`Scanner`, `ClassDefinitionReader`, `SourcesWriter`) take a CR for white space, but the CR stays
inside method sources, comments and multi-line string literals, so the image differs from
macOS's (D.1, item 4), the in-image compiler's golden methods (`CodeGeneratorTest`) and
`SourcesWriterTest`'s fixtures fail, and `SourcesWriter` writes LF chunks into CRLF files;
`web/embed.py --check` fails (it embeds `web/`'s bytes and checks against normalised text); every
bash script fails on its CRs; and the Rust tests that compare a file's text with an LF rendering
fail (`crates/mt-compiler/tests/golden.rs`, `crates/mt-interp/tests/level0.rs`,
`crates/manytalk/tests/serve.rs`). The readers stay as they are: a Tonel file a user saves with
CRLF compiles as today, its CRs kept in the text it carries, and the documents ask for LF in Tonel
files; a CRLF normalisation at read — in both compilers, since the fixpoint compares them — is a
later record's if users need it. The tools write LF on every platform: a text file a tool writes is
opened with `newline="\n"` (`web/embed.py`; `tools/matrixlib.py` and `spec_matrix.py`, which write
tracked files; `browser_legs.py`; the golden tests' `to_smalltalk.py`; the tools' tests' fixtures),
since Python's text mode writes CRLF on Windows. `git add --renormalize .` changes nothing today:
every tracked file is LF already.

**B.8 Timers** (item 10). No change in the first build. The tick bounds how late a sleep may end,
which nothing in the specification or ADR-011 bounds; the cost is a `SystemClock sleepMillis: 1`
that may last up to 16 ms under `run`, `serve` and the parallel executor, and the parallel suite's
timed tests are where it could show. WS-N2.1 measures it — a loop of `sleepMillis: 1` under each
executor, the suites' wall times — and if a test fails only by the tick, its bound widens (the
platform's timer is no defect of the runtime); if a user-visible behaviour suffers, a later change
raises the timer resolution for the session (`timeBeginPeriod(1)`, one more foreign function in
`mt_net::windows`), which Windows 11 honours only for a process the user can see. Restricted Level
0 needs nothing: its floor compares a measured duration, and a helper is woken by an unpark, never
by a timeout.
*Note 2026-11-04 (ADR-026 B.4, the administrator's decision D62; slice WS-N3.2):* a sleep's deadline
on the monotonic clock — `run`, `serve`, the parallel executor — ends through a timer thread of the
scheduler's own, which waits on a high-resolution waitable timer for the earliest pending deadline
and fires the due ones itself: `mt_platform::HighResolutionTimer`, `CreateWaitableTimerExW` with
`CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`, which Microsoft documents from Windows 10 version 1803
(build 17134), before every Windows 11 build, and its event, signalled by a park whose deadline
comes before every pending one (D52's list, as D62 extends it). A 1 ms sleep then lasts about
2 ms, its deadline rounded up to a whole millisecond, in place of the tick's 15.8 ms (data in
ADR-026's notes of slice N3.2). "No `timeBeginPeriod`" stands: the process asks Windows for no
finer tick, so the idle workers' 2 ms parks and the reference executor's waits end on the tick as
before and no worker wakes more often — `timeBeginPeriod(1)` cost the suite at 63 workers 6 %
(ADR-025 V3). Where the system refuses the flag no thread starts, and the waits are as above. The
virtual clock of `manytalk test` and the boot phase starts none.

**B.9 The console and the command line** (item 15). One change: `manytalk run`'s Transcript echo
(`host.rs`, `transcript_write`) writes the image's bytes as they are, and a Windows console refuses
bytes that are not UTF-8 — the standard library answers an error, which the echo ignores, so the
text would vanish —; on Windows, when standard output is a console (`IsTerminal`), the echo
replaces what is not UTF-8 with U+FFFD before it writes (`String::from_utf8_lossy`), so nothing is
lost, while output to a pipe or a file keeps its bytes as they are. The documents say that the
README's quickstart lines run as written in PowerShell (single quotes keep `'3 + 4'` one argument;
a Smalltalk string inside one doubles its quotes, `'Transcript show: ''hi'''`) and in Git Bash,
not in `cmd.exe`, whose quotes are double; and that output written to a console shows any text,
while output that PowerShell captures or pipes is decoded with `[Console]::OutputEncoding`, the
console's code page unless it is set to UTF-8.

**B.10 Ctrl-C, the stop and the background** (items 3, 15): no change beyond B.2. Ctrl-C ends the
process at once, as a signal does on macOS (the console's handler; exit status `0xC000013A`); a
`stop` line or the end of a piped input stops it cleanly; a server started from a script keeps
serving with its input at `NUL` (`< NUL` in `cmd`, `< /dev/null` in Git Bash, which hands over
`NUL`), and the documents give PowerShell's form once WS-N2.1 has tried it.

**B.11 Loopback, the firewall and the token** (ADR-008): no change. The listener binds `127.0.0.1`
only, which Windows Defender Firewall does not ask about — its prompt is for listeners that other
machines could reach —, and WS-N2.1 confirms that `serve` raises none. The default port, 8765, may
fall in a range Windows reserves for Hyper-V or WSL (`netsh interface ipv4 show excludedportrange
protocol=tcp` lists them), where the bind fails: `serve --port` chooses another, and
getting-started says so. The session token is printed once and stored nowhere, so there is no
token file whose permissions Windows would have to guard, and SECURITY.md's trust boundary, the
user account, is the same on both platforms.

**B.12 A socket's timeouts** (found while reading; §27.1's pool). `mt-net`'s pool waits on a
connection in slices of 25 ms (`WAIT_SLICE`; `pool.rs`, `Shared::read` and `Shared::write`): it
sets the socket's receive or send timeout to the slice, reads or writes, and after a timeout looks
at the handle's closed flag and the pool's stop flag and tries again — the bound that lets
`ServicePool::shutdown` terminate (the invariant of `pool.rs`' module documentation). Microsoft
documents both timeouts alike: "If a blocking receive call times out, the connection is in an
indeterminate state and should be closed", and the same of a send (`SO_RCVTIMEO`, `SO_SNDTIMEO`,
"SOL_SOCKET Socket Options"). On Windows that would be live in both directions. A POSIX `send`
that times out reports the bytes it took, a Windows `send` fails having taken an unknown part of
them, so a retry may send bytes twice; and reads time out all the time — an idle session polls its
socket with 20 ms reads (`HttpServer class >> pollTimeoutMillis`, `ConnectionTask >>
awaitRequestHead`), about fifty timeouts a second per tab, at any of which a race between the
timeout and arriving bytes could lose WebSocket bytes, too rarely for a verification to catch. So
on Windows:

- **A read waits with `WSAPoll`, and never times out.** On Windows the pool sets no receive
  timeout at all. A read waits for the socket's readability with `WSAPoll` (`ws2_32`, through
  `mt_net::windows`), for at most the slice — `POLLRDNORM` for data, `POLLHUP` or `POLLERR` for a
  connection the peer closed or reset —, looks at its flags between two waits as today, and reads
  only once the poll has reported the socket, the case of which Microsoft writes that "a subsequent
  recv operation is guaranteed to complete without blocking" (`WSAPoll`, Remarks). So no receive
  times out, the documented route, and the pool's bounded wait holds. `WSAPoll` rather than
  `select`: it states that guarantee in so many words, takes the slice in milliseconds, and asks
  one small structure where `select` asks an `fd_set` and a `timeval`; its one documented defect,
  failed `connect`s left unreported before Windows 10 version 2004, concerns connections the pool
  never makes.
- **A write takes one timeout.** It sets the operation's remaining time as its timeout, capped at
  30 s — the corpus's own `NetSocket class >> writeTimeoutMillis`, which `NetSocket >> write:`
  passes —, so that a `netWrite` with `nil`, which macOS waits for in slices without end, is one
  send of at most 30 s on Windows; a send that times out fails the operation with `TimedOut` and
  shuts the connection down, never retried, never answering a count it cannot know. The corpus's
  one writer already takes a short write for the connection's failure (`NetError`), which ends its
  serving and closes the socket (`ConnectionTask >> run`'s `ensure:`), as Microsoft advises, so the
  image behaves alike on both platforms; the `netWrite` row of `corpus/Web-Server/PRIMITIVES.md`
  says that on Windows a timeout fails instead of answering fewer bytes and that `nil` means 30 s,
  and `crates/mt-net/tests/sync_net.rs`' flood test, which expects the short count, gains a Windows
  arm. Whether `close` and `close_all`, which shut the
  socket down, wake a `send` blocked in another thread is not documented: WS-N2.1 tests "a close
  during a blocked send". Until that test passes, a Windows write's bound is its own timeout — the
  stated worst case 30 s, which `ServicePool::shutdown`'s join inherits —, and `pool.rs`' module
  documentation says so.

WS-N2.1 also runs a byte-exact race test of the reads: frames streamed to a served session for
several minutes against its 20 ms polls, every byte compared with what was sent. Rejected: a read
that waits by `TcpStream::peek` under a receive timeout — a peek is a blocking receive call too,
and Microsoft's sentence covers every receive that times out, so that a timed-out peek loses
nothing would be our inference, not documented behaviour; and non-blocking sockets polled as
`accept` is — a socket's mode is shared by its reader and its writer, so a waiting read would turn
into a busy poll.

**B.13 Floating point** (found while reading): `Float >> exp`, `ln`, `sin`, `cos` and `arcTan` call
the platform's math library (`crates/mt-interp/src/primitives/numbers.rs`), and so does
`raisedTo:` with a fractional exponent (`Number >> raisedTo:`, through `ln` and `exp`), so a result
may differ from macOS's in its last bit. No test asserts such a result today, and the image would
show one only if the boot computed such a value (D.1, item 4).

**B.14 The executable's name and file** (item 12): the tests, benches and scripts that name the
binary use `std::env::consts::EXE_SUFFIX`, or `.exe` in a Windows arm; `lookup.rs` copies it as
`manytalk.exe` there. Windows locks a running executable's file, so `cargo build` cannot replace
`target\release\manytalk.exe` while a server or a test run started from it runs: getting-started
says to stop it first.

**B.15 The texts** (item 11): `serve`'s hint (B.2), and `cli.rs`'s help, which names `/dev/null` and
`/usr/bin/open` per platform — a small change sent to the integrator, whose file it is (ADR-022
L.7).

### C. The scripts and gates on Windows

**C.1 What must run there, and what each script and tool meets.** For D.1: the build,
`scripts/check.sh` whole, the suites under both executors with and without `--level0` and the
fault-injection build's, the stage gates through `scripts/release-gate.sh` (their soaks, Rust rows,
exit tests, model check, interleavings and differential check), the fixpoint, the statement, the
browser checks, the quickstart and the archive. Not on Windows: the benches' binding checks (F.1),
the sample profiles (macOS's `sample`), the Pharo-sources tests (no Pharo sources there). What they
meet — the survey's items verified, and what it missed:

- *The gates' step runner* (`limit_pl` in the four gate scripts — `stage5-gate.sh`,
  `stage6-gate.sh`, `stage7-gate.sh` and `release-gate.sh`: a perl fork with `setpgrp`, `alarm`
  and a `kill` of the group; `/usr/bin/time -l` for the peak): under Git Bash a native program's
  descendants — cargo's test binaries, `manytalk`, Python, the browser — are not in the MSYS
  process group, so a limit would leave them running, and there is no `/usr/bin/time`.
- *`scripts/package.sh`*: its own `limit` (a perl `alarm` and `exec`, no process group);
  `--no-mac-metadata` and the ownership flags are bsdtar's (Git Bash's GNU tar refuses them),
  `shasum` may be absent, `uname -s` names the platform `MINGW64_NT-…`, and the binary is
  `manytalk.exe`.
- *`scripts/quickstart-check.sh` and `tools/quickstart_check.py`*: the block's lines run through
  `bash`, which on Windows can resolve to WSL's `bash.exe` in `System32` — searched before
  `PATH` —; process groups (`start_new_session`, `os.killpg`, `signal.SIGKILL`) and a selector on a
  pipe do not exist on Windows, and a TERM handler never runs in a process that Windows terminates.
- *`tools/browser_legs.py` and `tools/browser_check.py`*: the same process-group and selector calls;
  Chrome's macOS path; a stopped browser whose child processes keep its profile locked.
- *`tools/baseline_check.py`*: `sysctl` for the machine and `top` for the quiet reading — on
  Windows the machine is "not the release machine" whatever it is, and `--with-benches` would wait
  for a reading that never comes.
- *The tools' tests*: stubs named `manytalk` with a shebang, which Windows cannot execute;
  `"python3"` where `sys.executable` is meant; `grep` and `perl -pi`, which Git Bash has.
- *Text*: from Python 3.15 on, UTF-8 is the default encoding of files and pipes on Windows too (PEP
  686), so the tools' reads and writes without `encoding=` and their `text=True` pipes need nothing
  once the machine has it (D.2); newlines do (B.7).
- *MSYS's path conversion* may rewrite an argument that looks like a POSIX path before a native
  program sees it (the stage-7 gate passes comma-joined absolute paths); WS-N1.2 checks each such
  argument on the machine.
- *Rust tests* that assume Unix paths or LF line endings, missed by the survey: `mt-boot`'s
  `plan.rs` compares a `/`-joined literal with a joined path's display;
  `crates/manytalk/tests/serve.rs` puts a path's display, `\` included, into JSON unescaped;
  `lookup.rs` (the executable's name, and its canonical path in a message); `mt-net`'s
  `sources.rs` builds `Pkg/../Pkg/…` with `join`, which resolves the `..` under a verbatim root;
  `test_cmd.rs` runs `python3`, which the Store's stub answers with status 9009 when Python is
  missing; `crates/mt-net/tests/sync_net.rs`' flood test (B.12); and `mt-interp`'s executor test
  of two 200 ms sleeps under 390 ms, which the tick (B.8) brings closer to its bound.

**C.2 How: Git Bash, with Windows arms** (decided). Git for Windows is a prerequisite already — the
clone needs it —, and its Git Bash brings bash, perl and the core utilities, the scripts'
interpreters, so the gates stay one text for both platforms. What bash and perl cannot do the same
way on Windows gets a Windows arm, in a `MINGW*|MSYS*` branch of the `case "$(uname -s)"` the
scripts already have, their Darwin branch unchanged:

1. **The process tree.** A new standard-library module, `tools/proctree.py`: start a command as a
   tree — a process group on POSIX, as the tools do today; a Job Object on Windows (`ctypes`), which
   holds every descendant —, stop the tree, and read its peak memory (the job's accounting on
   Windows). Its command line, `proctree.py --limit S --log FILE -- command…`, is the gates' step
   runner in their Windows branch, with the wall time and the peak for the summary; macOS keeps
   the perl line its records were made with. The tools (`quickstart_check.py`, `browser_legs.py`,
   `browser_check.py`) start and stop their servers and browsers through it, read a child's pipe
   with a reader thread instead of a selector, and stop a server by its `stop` line as on macOS
   (B.2), a stuck one by terminating its tree.
2. **The archive** (E.1): the Windows branch of `package.sh` writes the zip and its `.sha256`
   through a new `tools/package_zip.py` (`zipfile`, `hashlib`), names the platform `windows`, and
   packages `manytalk.exe`; `tools/pe_imports.py` reads the executable's imports for the smoke
   test.
3. **The programs the tools run**: `bash` and Python through `shutil.which` and `sys.executable`,
   never by a bare name that Windows' search order resolves elsewhere; the browser found on Windows
   — Microsoft Edge, Windows' own, or Google Chrome, `MT_BROWSER` naming another —, both of which
   speak the DevTools protocol the checks use.
4. **The quickstart's block** runs through PowerShell on Windows (`powershell.exe -NoProfile
   -NonInteractive -Command <line>`), since the README says it runs there as written (B.9); Git
   Bash runs the rest of the script.
5. **The machine's facts**: a new standard-library tool, `tools/machine.py`, answers on Windows
   the processor's name (the registry's `ProcessorNameString`, through `winreg`;
   `PROCESSOR_IDENTIFIER` names only a family, a model and a stepping), the core count, and the
   total CPU usage as `top`'s second sample does — two readings of `GetSystemTimes` two seconds
   apart, through `ctypes`, free of the display language, where `typeperf`'s counter names are
   translated (`\Processor(_Total)\% Processor Time` fails on a German Windows).
   `baseline_check.py` names the machine through it — "not the release machine (D39)" — and reads
   the CPU usage through it, as the benches do (F.3).
6. **Python 3.15 or later**, answering as `python3` (35 lines of the seven scripts call it by that
   name), on the machine (D.2).
7. **The toolchain**: both gates' summaries name `rustc --version`, and on the Windows machine the
   work directory uses the Mac's toolchain version (D.2).

What keeping two platforms' gates in step costs: the scripts stay one text, each Windows branch a
few lines; the helpers are shared by both branches where they can be, so a change to what a gate
runs changes both platforms at once, and only a change to how a step runs touches a Windows branch.
What the Mac cannot catch is a Windows branch's behaviour: it runs when the Windows machine runs
the gates — at each verification and each release —, and `tools/tests` check the Windows
branches' command lines on the Mac through a platform override (`MT_PLATFORM=windows`), so that a
renamed option fails there the same day.

**C.3 Alternatives.** PowerShell twins of the seven scripts: two texts kept in step by hand, every
change to a gate made twice — rejected. One Python port of the gates for both platforms: one text,
and process handling Python does well on both, but about 1 450 lines of bash rewritten and the
macOS gate re-verified against its records days before the cut — a later record's, should Windows
become a platform people develop ManyTalk on. The gates in WSL: that would test Linux, not
Windows.

### D. Verification on the administrator's machine

**D.1 What "verified" means for 0.2.0** — on the administrator's x86_64 machine, at the release
candidate the macOS gate runs on:

1. The README's quickstart on a clean clone, every line exit status 0
   (`scripts/quickstart-check.sh`, the block through PowerShell, C.2).
2. `scripts/check.sh`, every gate.
3. The release gate, `scripts/release-gate.sh --seeds N` (question 3: 1000 recommended), every step
   passing but step 5, which reads the baseline as it does on any machine but the release machine
   ("not the release machine (D39)"): the stage-6 and stage-7 gates with every row passing over N
   parallel seeds and the reference runs, the fixpoint, the statement under both executors with
   and without `--level0`, the browser legs with Edge, the quickstart, `check.sh`, the version and
   the archive with its smoke test (E.1).
4. The image that the Windows binary builds is byte for byte the image the macOS binary builds
   from the same commit (their SHA-256) — the boot, the compiler and the image writer free of the
   platform —, or every difference is explained (B.13).
5. The archive's executable imports no Visual C++ runtime (E.1); and if the administrator's edition
   has Windows Sandbox, the archive's smoke test passes inside one — a clean Windows without Visual
   Studio or Rust —, which the administrator starts at the desktop with item 7.
6. ARM64: a release build of `manytalk` for `aarch64-pc-windows-msvc` links on the machine with
   Visual Studio's ARM64 build tools, and the executable's header names ARM64 (D.4); nothing runs.
7. The administrator's ten minutes at the desktop, which an SSH session cannot do: `serve --open`
   opens the default browser on the tools; a method saved in the browser under `serve --sources-dir`
   lands in its Tonel file; the archive downloaded through a browser behaves as E.2's documents say;
   `serve` raises no firewall prompt; a `run --eval` that prints non-ASCII text shows it correctly
   in Windows Terminal.

A finding in items 1 to 6 is fixed before the cut — as a Windows arm (B.0) — and its step run
again; a finding in item 7 is fixed or documented as the administrator decides.

**D.2 What the machine must provide, and when.** The administrator said: "Just tell me when the time
comes." So the integrator sends this list now, as information for the administrator's planning, and
asks for the access itself when the time comes (below):

| Need | What |
|---|---|
| Windows | Windows 11 on x86_64, a current feature update (24H2 or later); Pro or higher for D.1's sandbox (optional) |
| Processor | 8 or more hardware threads (the parallel soaks run on cores − 1 workers) |
| Memory | 16 GB for the build and the suites. The release gate runs its steps one after another, so it needs its largest step's peak: the Rust rows and the exit tests take about 4 GB per test thread (`docs/maintain/conformance.md`: the Rust rows peaked at 16.8 GB and the exit tests at 64.4 GB on the release machine's 16 threads), and cargo starts as many test threads as the machine has hardware threads; the model check at its full bound takes about 17 GB whatever the threads (`docs/maintain/development.md`). At the defaults that is about 32 GB on 8 hardware threads; with less memory the gate runs the Rust rows and the exit tests on fewer test threads, down to the model check's 17 GB (question 3) |
| Disk | 60 GB free for the debug, release and fault-injection builds; a Dev Drive, or a Defender exclusion for the work directory, if the administrator allows (real-time scanning slows a build) |
| Installed by the administrator (administrator rights; an agent never elevates) | Git for Windows (Git Bash); Visual Studio Build Tools 2022 or later with "Desktop development with C++" and the MSVC ARM64 build tools component; rustup (`rustup-init.exe`, default host `x86_64-pc-windows-msvc`); Python 3.15 or later answering as `python3` in Git Bash and PowerShell; Microsoft Edge (Windows' own), Google Chrome optional |
| Rust | the Mac's toolchain version, 1.100.1 today (1.99.1 until 2026-12-17; `rustup toolchain install 1.100.1` with the `aarch64-pc-windows-msvc` target), set for the work directory (`rustup override set 1.100.1`): `rust-toolchain.toml` names the `stable` channel, and a newer stable's lints would fail `-D warnings` on Windows alone; both gates' summaries name `rustc --version` |
| Access | Windows' OpenSSH Server, an account, a key and a scheduled task (D.3; question 4) |
| Network | reachable from the integrator's Mac over SSH; outbound HTTPS to crates.io and static.rust-lang.org for the first build |
| Unattended runs | the machine stays awake through a gate (its power settings) |

And when — each time the integrator asks the administrator first:

1. **When slices WS-N1.1 to WS-N1.3 have merged** (G): the first visit, WS-N2.1 — about one
   working day with the machine reachable, mostly builds and suites the agent runs; fixes follow on
   the Mac, and a short second visit confirms them.
2. **The release gate on the candidate**: a run whose length nobody knows until the first visit's
   rehearsal over 100 seeds measures it. The macOS gate itself will take about 2.5 to 3 hours for
   0.2.0 — 0.1.0's took 1 h 44 min, and step 1b adds a Level 0 soak of 263 s per 100 seeds
   (ADR-022's notes of slice D8.2) beside the stage-6 soak's 232 s —, and on a desktop with fewer
   workers, Windows' process start-up and the tick in parallel sleeps, 6 to 10 hours are as
   plausible as 3 to 6. It runs detached from SSH (D.3); the administrator's ten minutes (D.1,
   item 7) fit beside it.
3. **The archive at the tag**: about 15 minutes.

**D.3 How the agent reaches the machine** (question 4). SSH with a key; no agent types, stores or
sends a password.

- **The machine**: the administrator enables Windows' OpenSSH Server (an optional feature), creates
  or names a standard (not an administrator) account for the work and installs the integrator's
  public key in that account's `.ssh\authorized_keys`. For that account the server takes keys only
  — a `Match User` block in `sshd_config` with `PasswordAuthentication no` and
  `AuthenticationMethods publickey` —, so no password of it can be tried over the network. The Mac
  reaches port 22 over the local network, or a tunnel or VPN of the administrator's choice. The
  owner revokes the access by deleting the key's line.
- **The key**: a dedicated pair, made for this machine alone. Its private half lives on the
  integrator's Mac, `~/.ssh/<key>` with mode 600 and no passphrase, since no agent may
  type one — or, if the administrator wants a passphrase, in the administrator's own `ssh-agent`,
  which the owner unlocks for a visit.
- **The shell**: OpenSSH's default shell on Windows is `cmd.exe`, where a bare `bash` is WSL's;
  the agent starts Git Bash by its full path in every command,
  `"C:\Program Files\Git\bin\bash.exe" -lc '…'`, inside which the scripts' own `bash` and
  `python3` resolve as on the Mac.
- **The repository** travels as a `git bundle` of the candidate, copied with `scp` — no GitHub
  credential on the machine —, and the clean-clone check clones from it
  (`scripts/quickstart-check.sh --repo <bundle>`).
- **Long runs detached**: a run longer than a session — the release gate — must not live in its
  SSH session, which a dropped connection ends with every process it started. The owner creates
  once a scheduled task for that account that runs a fixed script in the work directory, which the
  agent writes; the agent starts it with `schtasks /run` and follows its log. With Task
  Scheduler's "Do not store password" option the task keeps no password and reaches local
  resources only, which the gate needs: it builds offline from the account's `CARGO_HOME`, which
  the first visit's builds fill.
- **Conduct**: the agent works in one directory of that account (`%USERPROFILE%\manytalk-verify`),
  starts and stops only its own processes (by exact process id; `tools/proctree.py` stops a whole
  tree, C.2), never touches the administrator's other files or processes, leaves nothing running,
  redacts every `token=` in a log before it leaves the machine, and copies back only logs and the
  archive with its `.sha256`.

Alternatives: a remote desktop session (which an agent cannot use from here), or a written runbook
the administrator runs, returning the logs (a round trip per finding).

**D.4 ARM64: "ensure as much as possible (without having tested)".** Eight things; one of them is
a run, on the Mac, and none runs on Windows' ARM64:

1. **The compile gate** (A.5): every `check.sh` compiles and lints every crate, test, bench and
   feature for `aarch64-pc-windows-msvc` with warnings as errors.
2. **No architecture-specific code**: none today (item 14); a change that adds a
   `cfg(target_arch)` keeps both arms compiled by A.5 and names them in its ADR (`CONTRIBUTING.md`'s
   rule from WS-N1.1 on).
3. **ARM64's memory model is exercised on macOS**: every test, soak, litmus test and model check
   runs on Apple Silicon, whose processors implement the ARMv8 memory model Windows' ARM64
   processors implement, so an ordering that x86_64's stronger model would hide is met there.
4. **The same atomic instructions** (`+lse`, A.4). By default rustc compiles the workspace's
   atomics for `aarch64-pc-windows-msvc` to load-exclusive/store-exclusive loops and `ldar` (item
   14), which no macOS run executes. With `+lse` the ARM64 build uses the ARMv8.1 atomics the macOS
   suites run (`casal`, `ldaddal`; an `--emit asm` probe of the pinned target shows them); its
   acquire loads stay `ldar`, which orders more strongly than macOS's `ldapr`, so nothing proven
   there is weakened. That holds for the atomics compiled into the workspace's code — the
   standard library's generic and inline ones among them —; the standard library's own functions
   keep the target's default (point 8), precompiled, or under the release profile's thin LTO
   (the administrator's decision D187) compiled again with their own attributes: a probe of a
   thin `+lse` build for the target, its objects kept with `-C save-temps` (2026-12-11), reads
   `casal` and `ldaddal` at the call sites of a crate and in the standard library's generic code
   instantiated there, and `ldaxr`, `ldxr`, `stxr` and `stlxr` in `std::sync::Once`'s `call`,
   `park_timeout` and the `RwLock`'s contended path. The ARM64 build runs both kinds, LTO or not;
   the probe sees both. The
   floor holds on every machine Windows 11 supports: the atomics are part of ARMv8.1-A, and
   every processor on Microsoft's lists is ARMv8.2-A or later — for Windows 11 as first released
   the Snapdragon 850, 7c, 7c Gen 2, 7c+ Gen 3, 8c, 8cx, 8cx Gen 2 and Gen 3, the QCM and QCS6490
   and 5430 and Microsoft SQ1 to SQ3 ("Windows 11 supported Qualcomm processors"), for 24H2 a
   shorter list with Snapdragon X added ("Windows 11, version 24H2 supported Qualcomm processors";
   both Microsoft Learn, read on 2026-10-31); and from 24H2 on Windows 11 itself
   "requires ARM v8.1 to run", an ARMv8.0 processor crashing at boot (OSnews, "First generation
   Windows on ARM PCs will not be able to run Windows 11 24H2", 2024-05-06, story 139585).
5. **The default instructions, run on the Mac.** A build that bypasses the configuration
   (`RUSTFLAGS` set, or built outside the checkout) gets the default sequences, and those have one
   behaviour no LSE processor shows: a `compare_exchange_weak` that fails spuriously. A run on the
   Mac with `RUSTFLAGS="-C target-feature=-lse,-rcpc"`, in a target directory of its own, compiles
   the workspace's atomics to the same load-exclusive/store-exclusive families and `ldar` as the
   default Windows target, which adds only a `dmb ish` after a sequentially consistent
   read-modify-write, a barrier that orders more (the same probe; the standard library's own
   functions, precompiled with macOS's base, which has LSE, kept theirs — 20 `casal` and an
   `ldaddal` in WS-N1.1's binary —, which point 8 covers; since D187 the release profile's thin
   LTO, `--release` included, compiles them with the run's `-lse,-rcpc` too on macOS: the release
   binary has no LSE instruction left, `ldaxr` 935 times and `stlxr` 3 005, and a probe's
   `Once::call` and `park_timeout` read load-exclusive/store-exclusive with thin LTO and LSE
   without, ADR-027's last amendment. That is macOS's: on the Windows target `+lse` does not reach
   those functions, point 4): `cargo test --workspace --release`, both suites,
   `Conformance-LevelZero` under `--level0` on both executors and the stage-6 soak's selection over
   100 parallel seeds. WS-N1.1 runs it once and the integrator again on the release candidate,
   each under the measuring lock. With it a rule in `CONTRIBUTING.md` from WS-N1.1 on: a
   `compare_exchange_weak` stands in a loop that retries on failure, as all five do today
   (`mt-heap`'s `space.rs`, `mt-authority`'s `tables.rs` twice, `mt-ledger`'s `lib.rs`,
   `mt-values`' `domain.rs`).
6. **The OS layer is exercised on x86_64 Windows**: the standard library's Windows code (threads,
   `WaitOnAddress` parks, slim reader/writer locks, condition variables, sockets, files, the
   console) is the same on both Windows architectures, and so is every arm of B.
7. **A release build linked for ARM64** on the administrator's machine at each verification (D.1,
   item 6): link errors are found, and the header names the machine.
8. **Rust's own guarantee**: `aarch64-pc-windows-msvc` is Tier 1, so the compiler's and the
   standard library's test suites run on it for every change of them — the standard library's
   atomics, precompiled with the target's defaults, included. With D187's thin LTO the shipped
   build's standard library keeps them (point 4), so the guarantee covers what ships as before; the
   workspace's call sites use `+lse`'s, the instructions every macOS run executes.

Both the pin and the run, because each covers what the other cannot: the pin makes what a source
build in the checkout runs the instruction sequences every macOS run exercises, and the run tests
the default sequences — a build that bypasses the configuration, and spurious failure — on the
same ARM64 hardware, for the cost of one run on the Mac per release.

What stays untested is the rest of the combination: ARM64 code generation for Windows beyond the
atomics (its calling convention, its unwinding), the timing of Windows' scheduler on ARM64
processors, and their behaviour under the soaks. Getting-started says so: "builds from source; not
tested". And the x86_64 archive run under Windows on ARM's x64 emulation is not supported: the
emulator's default multi-core setting trades x86's memory ordering for speed, while the x86_64
binary relies on the hardware's ordering for its acquire and release accesses (plain moves on
x86_64); a Windows on ARM user builds from source instead.

### E. The release

**E.1 The archive.** `manytalk-<version>-windows-x86_64.zip`, for 0.2.0
`manytalk-0.2.0-windows-x86_64.zip`: one top directory of that name holding `manytalk.exe`,
`kernel.mtimage` (built by it from `corpus/`, with sources), `corpus/`, `README.md`,
`CHANGELOG.md`, `SECURITY.md`, `LICENSE`, `docs/`, `spec/` and `CONTRIBUTING.md` — the macOS
archive's contents (ADR-021 G.1), the release commit's tracked files with LF line endings (B.7).
`scripts/package.sh` builds it on the Windows machine (C.2): the zip (deflated, its entries in
sorted order) and `<archive>.sha256` in the macOS file's format (`<hex>  <name>`), both written by
Python's standard library; then J.1 step 9's smoke test — `--version`, `run --eval '3 + 4'` from
the unpacked directory and from an unrelated one with no `build/`, `verify corpus kernel.mtimage`
—, and on Windows one more check: the executable's import table names no Visual C++ runtime DLL
(`VCRUNTIME*`, `MSVCP*`, `api-ms-win-crt-*`), read by `tools/pe_imports.py`, a reader of the PE
format in standard-library Python. The name says the platform as users say it and the architecture
as `uname -m` and Rust say it, the pattern of `manytalk-0.1.0-macos-arm64.tar.gz`.

**E.2 Unsigned** (question 2), as the macOS archive is (D37, question 15). What a user meets: a file
downloaded through a browser carries the mark of the web, and Windows' own extraction passes it on
to the extracted files; opened from Explorer, SmartScreen may show "Windows protected your PC" for
an unsigned program without reputation (More info, then Run anyway); started from a terminal it
usually runs. With Smart App Control on, which a fresh installation of Windows 11 may have, Windows
refuses an unsigned program it does not know outright: the archive may then not run at all, and
the user's one way out is to turn Smart App Control off, which Windows may not let them turn back
on without a reinstall — question 2 weighs it. The README's Windows lines, the counterpart of its
Gatekeeper note: check the digest first (`Get-FileHash .\manytalk-0.2.0-windows-x86_64.zip
-Algorithm SHA256` against the `.sha256`), then `Unblock-File` the zip before extracting it, and
the Smart App Control case as it stands.

**E.3 The release gate per platform.** macOS: as today, on the release machine (ADR-021 J.1,
ADR-022 K.4 and M: steps 0 to 9 over 1000 seeds, step 5's checks binding, D39). Windows: the same
script on the administrator's machine over the seeds question 3 decides, on the same candidate
commit, step 5 information only and every other step binding; its summary recorded beside the macOS
run's in `docs/maintain/conformance.md` ("The release gate"). Both pass before the administrator accepts
ADR-022, ADR-023 and this record as built (D49); each archive is then built again on the tagged
commit on its own platform, and both go to the GitHub release with their `.sha256` files.

**E.4 Versions.** `manytalk.exe --version` prints the macOS line, `manytalk 0.2.0 (image format 1,
bytecode 2, runtime layout 10)`: the image format is the same on both platforms (64-bit
little-endian words), and D.1's item 4 checks that the two images are the same bytes.

**E.5 The documents**, each written by the slice whose facts it states (G):

- `README.md`: the quickstart's prerequisites name Windows 11 on x86_64 beside macOS and say that
  the block runs as written in PowerShell and Git Bash (B.9); "The release archive" gains the
  Windows archive with E.2's lines.
- `docs/learn/getting-started.md`: section 1's Windows prerequisites (Git for Windows, the Build Tools,
  rustup, Python 3.15), the shells' quoting (B.9), `serve`'s stop and background (B.10), `--open`,
  the console's encoding, a port in a reserved range (B.11), a running `manytalk.exe` that keeps
  `cargo build` from replacing it (B.14), ARM64 "builds from source; not tested" and the emulated
  archive not supported (D.4).
- `SECURITY.md`: the Windows archive (unsigned, SmartScreen, Smart App Control, `Unblock-File`
  after the digest), `--open`'s Windows line with process-creation auditing (B.3), `NUL` beside
  `/dev/null` (B.2); "Supported versions" unchanged — 0.2.x, on both platforms.
- `CONTRIBUTING.md`: its line on `unsafe` ("`unsafe` only in `mt-core`, `mt-heap` and header
  access", line 115) as question 1 decides; the two Windows targets of `check.sh` (A.5); the
  release built on two platforms (E.3); D.4's rules for `target_arch` and `compare_exchange_weak`.
- `docs/maintain/development.md`: the prerequisites (the targets; on Windows D.2's list), the commands'
  Windows forms where they differ, the release gate's Windows run.
- `docs/understand/architecture.md`: a paragraph on the platform layer (`mt_net::windows`, the host's
  separator, the heap's reservation).
- `CHANGELOG.md`: the Windows version under 0.2.0's Added.

### F. Performance

**F.1 No §34.4 check binds on Windows.** D39 binds the three regression checks to the release
machine — the baseline is that machine's numbers —, and the administrator's machine is another
processor, another scheduler and another timer; `tools/baseline_check.py` already passes on any
other machine with "not the release machine (D39)". A regression on Windows shows as a failure of
the suites or as a user's report, not as a check; the soaks' per-test budget (`--test-budget`) still
bounds a pathological slowdown.

**F.2 The baseline as information** (question 5). Once, after the release gate on the candidate,
in one hold of at most 60 minutes on the quiet machine: the regression rows (`family_costs --only
scaling --runs 3`), the futures demo (`sched_costs --only futures`) and the flag's hand-off and
kernels (`level0_costs --only handoff,kernels --runs 3`) — published as data in a section of
`crates/mt-conformance/benches/RESULTS.md` whose heading does not name the baseline, as WS-P1.5's
did, so step 5 keeps reading the release machine's. It tells a Windows user what to expect, and it
shows the platform's wake costs, which restricted Level 0's 15 µs floor, set on macOS, assumes.

**F.3 The benches on Windows**: `support/image.rs` names `manytalk.exe`; `support/mod.rs` reads the
machine's CPU usage and the processor's name through `tools/machine.py` (C.2, item 5) as it runs
`top` and `sysctl` on macOS — two readings of `GetSystemTimes` two seconds apart, the second
sample as with `top`, so the quiet rule and the brackets hold there in any display language — and
the core count from the standard library; there is no load average, and the header says so. Small
changes to WS-P's files (ADR-022 L.7).

### G. Slices, rounds and the order

**G.1 The stream letter is `WS-N`** — the native platforms: the Windows version now, Linux when the
roadmap's M10 takes it.

**G.2 WS-N1.1 — the platform layer and the compile gate** (size M, on the Mac). Files:
`crates/mt-net/src/windows.rs` (new), `entropy.rs`, `sources.rs` (the device names, B.5),
`pool.rs` (`write_file`'s retry, B.5; the read's `WSAPoll` and the write's capped timeout, B.12,
with the module documentation's invariant) and `lib.rs` (its documentation);
`crates/manytalk/src/serve.rs` (B.2, B.3), `host.rs` (B.5; the Transcript echo, B.9) and
`output.rs` (the rustdoc of B.4); the Rust tests of C.1 (`crates/manytalk/tests/lookup.rs`,
`serve.rs` and `test_cmd.rs`, `mt-boot`'s `plan.rs` test, `mt-net`'s `sources.rs` test and
`tests/sync_net.rs`) and B.5's Windows tests; `.cargo/config.toml` (A.4) and `.gitattributes`
(B.7), both new; ADR-007's amendment as question 1 decides; the rows of E.5 that this slice's
facts settle (CONTRIBUTING's line on `unsafe`, its targets and its rules, the development guide's
prerequisites, the architecture's paragraph); and D.4's run without the ARMv8.1 atomics, once,
under the measuring lock. `scripts/check.sh`'s step (A.5), `cli.rs`'s help (B.15) and the
`netWrite` row of `corpus/Web-Server/PRIMITIVES.md` (B.12: on Windows a timeout fails instead of
answering fewer bytes, and `nil` means 30 s) go in separate commits — to WS-D8's file, to the
integrator and to WS-E's file —, the step's after B.2's arm, since today's warning fails it. It
verifies on the Mac: `check.sh` green with A.5's step for both targets (the warning gone); macOS
unchanged (B.0) — both suites' counts, the image's SHA-256 against main's, `package.sh`'s
listing —; `git add --renormalize .` changing nothing.

**G.3 WS-N1.2 — the scripts and tools** (size M, on the Mac). Files: `tools/proctree.py`,
`tools/package_zip.py`, `tools/pe_imports.py` and `tools/machine.py` (new, with their tests in
`tools/tests/`); the Windows branches of the four gate scripts' step runners, of
`scripts/package.sh` (its `limit` and E.1's archive) and of `scripts/quickstart-check.sh`;
`tools/quickstart_check.py`, `tools/browser_check.py`, `tools/browser_legs.py` and
`tools/baseline_check.py` (C.2), the tools that write text and the tools' tests (C.1, B.7); the
benches' `support/` (F.3); the gates' summaries naming `rustc --version` (C.2, item 7); and the
stage gates' switch for the test threads of the Rust rows and the exit tests (`--test-threads N`,
in `stage5-gate.sh`, `stage6-gate.sh` and `stage7-gate.sh`, whose own exit tests run Level 0's
Rust rows), which the release gate passes on a machine with less memory (question 3). The scripts
and tools are WS-D8's and `browser_check.py` WS-E9's (ADR-022 L.7), the benches WS-P's; no slice
of those streams runs in round 3, and each change goes in a separate commit named in the report.
It verifies on the Mac: the tools' tests and the gates' stub tests (`test_release_gate.py`,
`test_stage7_gate.py`, `test_package.py`) passing as before, the Windows branches' command lines
through the platform override, `release-gate.sh --dry-run` and the stage-7 gate over 10 seeds as
before.

**G.4 WS-N1.3 — the heap's reservation on Windows** (size S, on the Mac). Files:
`crates/mt-heap/src/space.rs` (B.6: the reservation type, `acquire`'s commit), `gc.rs` and
`image.rs` (the to-space committed before a collection's or a load's copy, a refusal reported as
out-of-memory), `lib.rs` (the documentation of `HeapConfig::max_words`), Windows-only unit tests of
the reservation and of a refused commit, ADR-007's list and a note in ADR-011 A.2. `mt-heap` is
WS-A's (in M8 WS-A12.3's and WS-W's), and WS-L1.5 may touch it in round 3: N1.3 rebases on L1.5
if both change `space.rs`. It verifies on the Mac `mt-heap`'s tests and clippy for both targets,
and on the machine (N2.1) the commit charge and `cargo test --workspace` at the default thread
count.

**G.5 WS-N2.1 — the first visit: verification and fixes** (size M, on the administrator's machine),
after N1.1 to N1.3 have merged: D.1's items 1 to 6 at a rehearsal size — the release gate over 100
seeds, through the scheduled task (D.3), whose wall time sets the candidate's run's (D.2) —,
B.6's commit charge, B.8's timer probe, B.12's two tests — "a close during a blocked send" (a send
to a peer that does not read, closed from another thread: does `close` wake it, or does it wait
for its timeout?) and the byte-exact race of the reads (frames streamed to a served session for
several minutes against its 20 ms polls, every byte compared) —, the images compared, the ARM64
link; every finding fixed on the Mac as a Windows arm
(B.0) and confirmed on the machine; the documents of E.5 that need the machine — the README's
Windows lines, getting-started's Windows forms, SECURITY.md's Windows lines — in separate commits
to WS-H2's files; its notes in this record.

**G.6 The integrator's steps** (ADR-022 L.6 as amended): the release candidate once WS-C9.1,
WS-L1.5 and WS-N2.1 have merged; P2.3's baseline on it (macOS); D.4's run without the ARMv8.1
atomics on it (macOS, under the measuring lock); the release gate on both platforms (E.3) and
F.2's hold if question 5 says so; the administrator's acceptance of ADR-022, ADR-023 and this record
as built; the tag `v0.2.0`; both archives built on the tag and attached.

**G.7 Shared files**: ADR-022 L.7 stays as it is — `cli.rs` the integrator's, `scripts/*` and
`tools/*` WS-D8's, `browser_check.py` WS-E9's, the benches WS-P's, `docs/*` WS-H2's, every change to
another stream's file a separate commit. WS-N's own files are the new ones (`mt_net::windows`,
`.cargo/config.toml`, `.gitattributes`, `tools/proctree.py`, `tools/package_zip.py`,
`tools/pe_imports.py`, `tools/machine.py`) and the Windows arms it adds. No slice of WS-N changes
the corpus's code — one row of `corpus/Web-Server/PRIMITIVES.md` is its only file there —, so
WS-C9.1 and WS-N do not meet.

**G.8 The order against 0.2.0's cut.** N1.1, N1.2 and N1.3 start now, beside WS-C9.1 and WS-L1.5;
N2.1 starts when the three have merged and the administrator's machine is ready (D.2); the candidate
follows WS-C9.1, WS-L1.5 and N2.1; then G.6. The critical path runs through the machine: N1.x →
N2.1 → the candidate → the two gates → the tag. A defect of the runtime itself that the machine
finds — not of the platform layer — is fixed on main, and the macOS gate runs on the fixed
candidate too.

## Consequences

- ManyTalk 0.2.0 ships two archives. A user of Windows 11 on x86_64 downloads one, checks its
  digest, unblocks it and runs `manytalk.exe` with nothing else installed; a user who builds from
  source installs Git for Windows, the Build Tools, rustup and Python once.
- Every contributor's `check.sh` needs the two Windows targets (one `rustup target add`) and
  compiles every Windows arm on every run, so a change that breaks Windows' compile fails on the
  Mac the same day.
- Windows' runtime differs from macOS's in four places — the entropy source, the heap's
  reservation, a socket's timeouts and the timer's tick —; everything else is the same code, and
  the host's separator, standard input's kind and the browser launch are the CLI's.
- `unsafe` gains a Windows-only home beside `mt-core` and `mt-heap` — a module of `mt-net`, or a
  platform crate (question 1) —, and `mt-heap`'s list a Windows-only item.
- A source build for Windows on ARM uses the ARMv8.1 atomics, which every processor Windows 11
  supports has (D.4).
- Each release needs the administrator's machine twice — the gate on the candidate, the archive at
  the tag — and one more run on the Mac, D.4's without the ARMv8.1 atomics.
- The gates keep one text; their Windows arms run only when the Windows machine runs them, so drift
  between releases is found at the next verification, not at the commit that caused it.

## Alternatives

- *The GNU targets* (A.3): no Build Tools to install, but no Tier 1 ARM64 target and not the
  platform's own debugging and profiling tools.
- *`getrandom` for the entropy* (B.1, question 1): a third-party normal dependency for ten lines,
  with ADR-007's `cargo deny`, and standard input's kind would still need a foreign call.
- *A platform crate for the foreign calls* (question 1): ADR-007's rule stays crate by crate, for
  one more crate.
- *The `+lse` pin alone, or the run without it alone* (D.4): the pin leaves a build that bypasses
  the configuration, and spurious failure, untested; the run alone leaves the default build on
  instructions no macOS suite runs.
- *Standard input classified without a foreign call* (B.2): every non-terminal input ignored, so
  the tools could no longer stop their servers cleanly.
- *The image handed a root without the verbatim prefix* (B.5): the prefixes' kinds would differ,
  and three more places of the host and of `mt_net::sources` would need changing.
- *Non-blocking sockets polled* (B.12): a socket's mode is shared by its reader and its writer.
- *A smaller reservation, or fewer test threads, on Windows* (B.6): either keeps charging commit for
  memory nobody touches, and the first refuses the largest heaps the benches measure.
- *PowerShell twins of the scripts* (C.3): two texts kept in step by hand. *One Python port of the
  gates*: the most robust process handling and one text, but about 1 450 lines of bash rewritten
  and the macOS gate re-verified days before the cut — a later record's, if Windows becomes a
  platform people develop on.
- *The two targets in `rust-toolchain.toml`* (A.5): every machine that builds ManyTalk would
  download both standard libraries.
- *A hosted Windows CI* (GitHub Actions): the administrator chose their own machine; hosted Windows
  runners would bill the private repository's minutes, and GitHub's hosted Windows ARM64 runners
  serve public repositories — an option, for x86_64 and ARM64 alike, once the repository is public
  (D37, question 7).
- *Signing* (E.2, question 2).

## Amendments to earlier ADRs

Pointers, each written by the slice that builds it:

- ADR-007: the `unsafe` rule's Windows-only module of `mt-net`, or its platform crate, as
  question 1 decides (WS-N1.1, with `CONTRIBUTING.md`'s line), and the Windows reservation in
  `mt-heap`'s list (WS-N1.3); no normal dependency is added, so "Auditing" is unchanged.
- ADR-011 A.2: the reservation committed ahead of use on Windows (WS-N1.3).
- ADR-021 G.1 (the second archive), G.4 (the browser launch on Windows), G.5 (the quickstart's
  block through PowerShell on Windows) and J.1 (the release gate per platform): notes by WS-N1.2
  and WS-N2.1.
- ADR-022 L.6 and M (the release's two archives and the order of round 3): a note at WS-N2.1's
  merge.
- ADR-008: none — the protocol and the security model are unchanged, and SECURITY.md's lines (E.5)
  say how they look on Windows.

## Open questions (defaults apply until decided)

*Decided on 2026-11-01 (D52)*: "The administrator's decisions (D52, 2026-11-01)" at the end.

The administrator's:

1. **`unsafe` for the platform's foreign calls** (B.0, B.1, B.2, B.6, B.8; ADR-007;
   `CONTRIBUTING.md`). Default: two homes of Windows-only `unsafe`, each block with its
   `// SAFETY:` comment — a module `mt_net::windows`, compiled only for Windows, for `ProcessPrng`
   (the entropy, without which `serve` cannot make its token), `GetFileType` (standard input's
   kind), `WSAPoll` (a socket's readability, B.12) and, only if WS-N2.1's timer probe asks for it,
   `timeBeginPeriod` (B.8); and `mt-heap`, which may hold `unsafe` already, for the reservation's
   `VirtualAlloc` and `VirtualFree` (B.6). ADR-007's rule ("`mt-core` and `mt-heap` opt in at crate
   level") and the line of `CONTRIBUTING.md` that repeats it ("`unsafe` only in `mt-core`,
   `mt-heap` and header access", line 115) are amended to name the module. Alternatives: a small
   platform crate — Windows-only foreign declarations behind safe wrappers, `mt-heap`'s
   virtual-memory calls among them, opting in at crate level — which keeps ADR-007's rule crate by
   crate for one more crate; or `getrandom` 0.3 as a Windows-only normal dependency of `mt-net` for
   the entropy (ADR-007's first third-party normal dependency, with a `cargo deny` configuration),
   standard input then classified less exactly (B.2's alternative).
2. **Signing** (E.2). Default: unsigned, as the macOS archive is (D37, question 15), with the digest
   and `Unblock-File` in the README. Its consequence is more than SmartScreen's warning: on a
   machine with Smart App Control on, Windows refuses an unsigned program it does not know, so the
   archive may not run there at all — its user can only turn Smart App Control off, which Windows
   may not let them turn back on without a reinstall. Alternative: Authenticode — a code-signing
   certificate in the administrator's or their company's name (a yearly cost and an identity check;
   or Microsoft's hosted signing service where its eligibility rules admit the administrator), the
   signature made on the administrator's machine at the tag, which no gate can test; a valid
   signature lets Smart App Control admit the program, while SmartScreen's reputation still builds
   over time.
3. **What "verified" means for 0.2.0 on Windows** (D.1, D.2, E.3). Default: the release gate over
   1000 seeds on the administrator's machine on the candidate — every step but step 5's checks,
   information there (D39) —, as the second macOS machine did before 0.1.0 (WS-P1.5), with D.1's
   items 4 to 7, run as D.3's scheduled task; its length is unknown until the 100-seed rehearsal
   measures it (6 to 10 hours are plausible). Memory: the gate needs its largest step's peak — the
   Rust rows and the exit tests about 4 GB per test thread at as many threads as the machine has
   hardware threads, the model check about 17 GB —, so about 32 GB on 8 hardware threads at the
   defaults; a machine with less runs the Rust rows and the exit tests on fewer test threads (the
   gates' switch, G.3), down to the model check's 17 GB, and a step that does not fit even then
   runs on macOS alone, named in the summary.
   Alternative: 100 seeds, the rehearsal size every M8 slice used, if the rehearsal shows the 1000
   seeds taking longer than the administrator wants to give the machine.
4. **Access to the machine** (D.3). Default: SSH with a dedicated key pair the integrator generates
   on the Mac for this machine alone — its private half in `~/.ssh/<key>`, mode 600,
   without a passphrase, since no agent may type one —, the public half installed by the
   administrator in a standard account's `authorized_keys`; the server taking keys only for that
   account (a `Match User` block with `PasswordAuthentication no`); Git Bash started by its full
   path in every command, since OpenSSH's default shell is `cmd.exe`, where a bare `bash` is WSL's;
   long runs as a scheduled task the owner creates once, storing no password; the repository as a
   `git bundle`. The owner revokes the access by deleting the key's line. Alternatives: a key with a
   passphrase held in the administrator's `ssh-agent`, which the owner unlocks for each visit; a key
   the administrator provides; no remote access — the administrator runs a written runbook and
   returns the logs.
5. **The baseline on Windows as information** (F.2). Default: yes, once on the candidate after the
   gate, one hold of at most 60 minutes, published as data and binding nothing. Alternative: none
   for 0.2.0.

Choices open to the administrator's taste without changing the design: the archive's name
(`windows-x86_64`, or Microsoft's `x64`), the stream letter `WS-N`, Edge as the browser legs'
default on Windows.

## Review and revision (2026-10-31)

The independent review of b58a9ae (against main c81b0a8) judged the record mergeable as Proposed
after four major fixes, with no blocking finding; every finding was accepted and is resolved in
the revision, none disputed.

**Major.**

1. *Reads kept the hazard B.12 removed from writes* — Microsoft's sentence covers receives as
   sends, and an idle session's 20 ms read polls time out about fifty times a second per tab.
   Resolved in B.12: reads no longer wait under a receive timeout on Windows — first by a peek,
   then, after the re-check below, by `WSAPoll` —, so the slices and the pool's invariant stay;
   that a close wakes a blocked send is no longer asserted — WS-N2.1 tests "a close during a
   blocked send" (G.5), and until it passes a Windows write's bound is its own timeout, 30 s at
   worst, which `ServicePool::shutdown`'s join inherits and `pool.rs`' documentation will state.
2. *The ARM64 argument claimed more than it covered* — the Windows target compiles atomics to
   load-exclusive/store-exclusive loops and `ldar`, which no macOS run executes, and only those can
   fail a `compare_exchange_weak` spuriously. Resolved by both remedies the review offered (D.4,
   points 4 and 5, and why both): `+lse` pinned for `aarch64-pc-windows-msvc` in A.4, its floor
   verified on Microsoft's processor list for Windows 11 24H2 (every model ARMv8.2-A or later); the
   run without the ARMv8.1 atomics on the Mac, by WS-N1.1 and on the candidate; and the rule that
   every `compare_exchange_weak` loops. Context, item 14, records the probe.
3. *"One night, three to six hours" was unfounded* — 0.2.0's gate adds step 1b, and a desktop with
   fewer workers may need 6 to 10 hours. Resolved in D.2 and D.3: the length is unknown until the
   100-seed rehearsal measures it, and the gate runs detached from SSH, as a scheduled task the
   owner creates, storing no password.
4. *The 64 GB premise was wrong* — the exit tests take about 4 GB per test thread. Resolved in D.2,
   G.3 and question 3: about 32 GB on 8 hardware threads, fewer test threads before leaving them
   out, and the Rust rows' 16.8 GB counted.

**Minor**, each resolved where named: B.6 (the collector's copy `expect`s its carve: the to-space
is committed before a collection's or a load's copy and a refusal reported as out-of-memory; the
class table's 40 MiB stays a plain allocation); B.5 (the rename retried on the raw codes 5 and 32;
device names refused on Windows); D.2 (the Mac's toolchain version pinned on the administrator's
machine, both gates naming `rustc --version`; the list sent now as information and the access asked
for when the time comes); A.5 and G.2 (the step's commit after B.2's arm; the measured cost); B.0,
E.5 and question 1 (two homes of `unsafe`, `timeBeginPeriod` among the calls if B.8 asks for it,
`CONTRIBUTING.md`'s line 115, the platform crate as the alternative); question 2, E.2 and B.3
(Smart App Control's consequence; process-creation auditing keeping `--open`'s command line);
D.3 and question 4 (where the key lives, key-only `sshd`, Git Bash by its full path); F.3 and C.2
(`tools/machine.py` with `GetSystemTimes` and the registry's processor name, since `typeperf`'s
counter names are translated); B.9 (the lossy echo on a console only); C.1 and G.3 (four scripts
carry `limit_pl`, `package.sh` its own `limit`); B.11, B.14 and E.5 (a reserved port range, the
running executable's locked file); and Context, item 8 (`mt-values`' recursion).

**The re-check** of dff20e0 (2026-10-31) judged the record mergeable as Proposed after one more fix
and two minors, all accepted:

1. *The peek was an inference* — Microsoft's sentence on `SO_RCVTIMEO` covers every blocking
   receive call that times out, a peek included. The integrator decided for the documented route:
   on Windows a read waits for readability with `WSAPoll`, chosen over `select` because its
   documentation states that a `recv` after a reported socket completes without blocking (B.12),
   and then reads with no receive timeout set, so the pool's bounded wait still holds; the peek is
   the rejected alternative; WS-N2.1 adds a byte-exact race test of the reads (G.5); question 1
   lists `WSAPoll`.
2. *Memory* — the Rust rows' own tests take about 4 GB each as well: the gates' thread switch now
   covers the Rust rows beside the exit tests, and D.2 and question 3 state the gate's peak at the
   default thread count (about 32 GB on 8 hardware threads, the model check's 17 GB the floor).
3. *`netWrite` with `nil`* — on Windows it would have been one unbounded send: the Windows write's
   timeout is capped at 30 s (B.12), and the `netWrite` row's change is listed among WS-N1.1's
   (G.2).

The nits: D.4 cites Microsoft's list for Windows 11 as first released beside 24H2's (every model
ARMv8.2-A or later) and gives the press report its source; D.4's point 5 says that the run reaches
the same load-exclusive/store-exclusive families, the default Windows target adding a `dmb ish`
after a sequentially consistent read-modify-write (Context, item 14, too); A.4 speaks of the
workspace's atomics, the standard library's staying the default; and B.6 says that a copy past the
pre-committed bound still commits on demand and meets the `.expect` on a refusal.

## The administrator's decisions (D52, 2026-11-01)

The integrator put the five questions to the administrator after the record's merge as Proposed. The
administrator answered on 2026-11-01: "ADR-024: you have a high-speed mount under […]. You may SSH
into a PowerShell via "ssh […]". Do the small separate platform crate for Windows support.
"verified" shall mean: git clone and full release gate. Otherwise, I follow your recommendations."
The elisions are a path and a host name of the administrator's network, kept out of the record.

1. **`unsafe` for the platform's foreign calls** (B.0, B.1, B.2, B.6, B.8, B.12; ADR-007).
   *Decided*: the alternative, a small platform crate. A new workspace crate, `mt-platform`, holds
   Windows' foreign declarations behind safe wrappers and opts in to `unsafe` at crate level, each
   block with its `// SAFETY:` comment:
   - `ProcessPrng`, the entropy (B.1);
   - `GetFileType`, standard input's kind (B.2);
   - `WSAPoll`, a socket's readability (B.12);
   - `VirtualAlloc` and `VirtualFree`, the heap's reservation (B.6);
   - `timeBeginPeriod`, only if WS-N2.1's timer probe asks for it (B.8);
   - since the administrator's decision D62 (2026-11-04; ADR-026 B.4, its question 5, (a)):
     `CreateWaitableTimerExW`, `CreateEventW`, `SetWaitableTimer`, `SetEvent`,
     `WaitForMultipleObjects` and `CloseHandle` (`kernel32`), the scheduler's timer thread
     (`HighResolutionTimer`; B.8's note, slice WS-N3.2).

   Off Windows the crate is empty but for its documentation. `mt-net` and `mt-heap` depend on it
   for Windows alone and call its wrappers, so neither gains Windows `unsafe` of its own.
   ADR-007's rule names the crate beside `mt-core` and `mt-heap`, and `CONTRIBUTING.md`'s line
   says the same. Where B and G name the module `mt_net::windows`, read the crate's wrappers:
   - WS-N1.1 builds the crate with every wrapper (G.2);
   - WS-N1.3 uses its virtual-memory wrappers, after N1.1 (G.4).
2. **Signing** (E.2). *Decided*: as recommended — unsigned, as the macOS archive is, with the
   digest and `Unblock-File` in the README.
3. **What "verified" means** (D.1, D.2, E.3). *Decided*: on the administrator's machine, a `git
   clone` of the candidate and the full release gate over it, `scripts/release-gate.sh --seeds 1000
   --with-benches`. Every step runs. Step 5's checks read as on every machine but the release
   machine (D39). D.1's other items stay as recommended:
   - the image compared with the Mac's (item 4);
   - the archive's imports (item 5);
   - the ARM64 link (item 6);
   - the administrator's minutes at the desktop (item 7).
4. **Access to the machine** (D.3). *Decided otherwise*: the administrator's own access, the
   alternative "a key the owner provides". D.3 changes as follows:
   - **Login.** The integrator's Mac reaches the machine through an SSH host the administrator
     configured, into the administrator's account. Its shell is PowerShell 7, not `cmd.exe`. In
     PowerShell a bare `bash` is WSL's too, so the agent starts Git Bash by its full path:
     `& 'C:\Program Files\Git\bin\bash.exe' -lc '…'`.
   - **Transfer.** A share of one of the machine's disks is mounted on the Mac over a fast
     network. The repository travels through it as a bundle, or a bare mirror, of the candidate,
     and the clean clone clones from it. No GitHub credential is on the machine. Logs and the
     archive come back the same way.
   - **Unchanged.** No dedicated key pair is made. D.3's conduct stands:
     - a work directory of the agent's own in the account;
     - only its own processes, stopped by exact process id;
     - nothing left running;
     - no elevation and no setting changed;
     - every `token=` redacted before a log leaves the machine.
   - **Long runs.** A run longer than a session is started as D.3 says, or by the means the
     first visit finds the session allows. The integrator asks the administrator before anything
     persistent is created on the machine, a scheduled task included.
5. **The baseline on Windows as information** (F.2). *Decided*: as recommended — once on the
   candidate after the gate, one hold of at most 60 minutes, published as data and binding
   nothing.

The choices left to the administrator's taste stand as proposed:
- the archive's name, `windows-x86_64`;
- the stream letter, `WS-N`;
- Edge as the browser legs' default on Windows.

**The machine** (the integrator's read-only look the same night). Windows 11 Pro, build 26300, on
x86_64. An AMD Ryzen Threadripper PRO 9985WX: 64 cores, 128 hardware threads, 255 GB of memory and
terabytes free. Already installed: Git for Windows 2.55 with Git Bash, Python 3.15.2 answering as
`python3`, rustup with the stable x86_64 toolchain, and Visual Studio Community 2026 with the x64
C++ build tools but not the ARM64 ones. Four consequences follow:
- **The ARM64 link** (D.1, item 6) needs Visual Studio's MSVC ARM64 build tools, which the
  administrator installs (administrator rights).
- **The toolchain**: Rust 1.99.1 with the `aarch64-pc-windows-msvc` target, installed in the
  account with rustup (D.2) and set for each work directory.
- **Memory.** The Rust rows and the exit tests at about 4 GB per test thread would ask about
  500 GB at 128 test threads. The gates' switch (G.3) is needed here too, for the opposite reason
  from D.2's: too many threads for the memory rather than too little memory.
- **Processor groups.** More than 64 hardware threads means more than one processor group. What
  `std::thread::available_parallelism` answers, how many workers the runtime starts and where
  Windows runs them are WS-N2.1's to establish. With 127 workers, the parallel soaks would also
  run at a worker count no machine so far has run.

## Implementation notes of slices N1.1 and N1.3 (2026-11-01)

Slices WS-N1.1 (G.2) and WS-N1.3 (G.4) built on one branch, on main f0083a22 with D52 as their
brief, every change an item or an arm under `cfg(windows)` (B.0). Their commits, each stream's
files apart:
- N1.1: the crate and the arms; the tests of C.1; `.cargo/config.toml` and `.gitattributes`; the
  flood test's loop; `scripts/check.sh`'s step (WS-D8's file); `cli.rs`'s help (the integrator's);
  the `netWrite` row (WS-E's file);
- N1.3: the reservation's prefix and its words (the crate); the heap's semispaces;
  `HeapConfig::max_words`'s documentation (both WS-A's files);
- the documents: this section, ADR-007's amendment, ADR-011 A.2's note, `CONTRIBUTING.md`, the
  roadmap and the CHANGELOG; the rows for `docs/maintain/development.md` and `docs/understand/architecture.md` go to
  the integrator.

**The crate as built.** `crates/mt-platform`, a workspace member with the workspace's lints and no
dependency, opts in to `unsafe` at crate level (`#![allow(unsafe_code)]`). Off Windows it compiles
to its documentation alone. Its Windows module declares six functions by hand in `unsafe extern
"system"` blocks with `kind = "raw-dylib"` — `ProcessPrng` (`bcryptprimitives`), `GetFileType`,
`VirtualAlloc` and `VirtualFree` (`kernel32`), `WSAPoll` and `WSAGetLastError` (`ws2_32`) — and
exports four safe wrappers:
- `fill_random(buffer: &mut [u8]) -> io::Result<()>`: `ProcessPrng`; a FALSE, documented as
  impossible, is an error, never a weaker source (B.1);
- `file_type(handle: BorrowedHandle<'_>) -> FileType`, `FileType` one of `Disk`, `Char`, `Pipe`,
  `Remote` and `Unknown` — an invalid or null handle is `Unknown` (B.2);
- `wait_readable(socket: BorrowedSocket<'_>, timeout: Duration) -> io::Result<Readiness>`,
  `Readiness` one of `Readable` and `TimedOut`: `WSAPoll` for `POLLRDNORM`, the timeout rounded up
  to whole milliseconds, a failure `WSAGetLastError`'s code (B.12);
- `Reservation` (B.6): `new(bytes) -> io::Result<Reservation>` reserves (`MEM_RESERVE`) and checks
  the base's word alignment; `len()` and `is_empty()`; `committed() -> usize`, the bytes committed
  from the start; `commit_to(&self, bytes) -> io::Result<()>` commits the pages past that prefix
  (`MEM_COMMIT`) and grows it by an atomic maximum once the system has answered — more than the
  reservation is `InvalidInput`, the system's refusal its error, the prefix unchanged —;
  `committed_words(&self) -> &[AtomicU64]`, the prefix lent as atomic words; the drop releases
  (`MEM_RELEASE`). `Send` and `Sync`.

`mt-net` (entropy, the pool), `manytalk` (`serve`) and `mt-heap` (the semispaces) depend on it in
`[target.'cfg(windows)'.dependencies]` and hold no Windows `unsafe` of their own; ADR-007 lists the
crate's `unsafe` items.

**The arms.**
- B.1, `mt-net`'s `entropy.rs`: `fill` calls `fill_random`; every platform but Unix and Windows
  is refused as before.
- B.2, `serve.rs`: standard input watched when it is a console (`is_terminal`) or `FILE_TYPE_PIPE`
  (a pipe or a socket), ignored when it is `NUL` or a file; the console's hint reads "type stop to
  stop the server cleanly; Ctrl-C ends it at once".
- B.3, `serve.rs`: `open_in_browser` runs `%SystemRoot%\System32\cmd.exe` with the raw argument
  `/d /c start "" <url>`, standard streams null. The URL is handed over only in the corpus's shape,
  every character in `[A-Za-z0-9:/?=._-]` (`launchable_url`, tested on every platform), so none of
  `cmd`'s metacharacters reaches the shell.
- B.4, `output.rs`: the rustdoc only. `ERROR_NO_DATA` and `ERROR_BROKEN_PIPE` are `BrokenPipe` to
  the standard library, so a closed pipe exits 141 there too.
- B.5:
  - `sources.rs`: a package or class named after a Windows device (`AUX`, `CON`, `NUL`, `PRN`,
    `COM0`–`COM9`, `LPT0`–`LPT9`, any case) is refused on Windows alone
    (`is_windows_device_name`); its tests build paths with the platform's separator, and a
    Windows test shows a junction leading nowhere out of the root;
  - `host.rs`: `image_path` turns the image's `/` into `\` on Windows before the canonical roots'
    rules apply (B.5's verbatim paths);
  - `pool.rs`: `write_file`'s rename retries for up to a second (ten times 100 ms) while Windows
    answers access denied or a sharing violation (raw errors 5 and 32).
- B.9, `host.rs`: a Transcript write that is not UTF-8 becomes U+FFFD on a Windows console only.
- B.12, `pool.rs`, with the module documentation's invariant: a read waits in slices with
  `wait_readable`, no receive timeout set; a write takes one capped timeout, the remaining time,
  at most `WINDOWS_WRITE_LIMIT` (30 s, also for `nil`), sending until done, and a send that times
  out shuts the connection down and fails with `TimedOut`. Until WS-N2.1's test of a close during
  a blocked send, `ServicePool::shutdown` may wait 30 s, as the module documentation says.
- B.6, `mt-heap` (WS-N1.3): `space::Words`, on Windows `Reserved` (a `Reservation`) or `Plain`
  (the loader's from-space; the class table keeps its allocation too), dereferences to the
  reservation's committed prefix, so every access path indexes the same `[AtomicU64]` slice and no
  word is reachable before its page is committed. `Space::acquire` commits up to a carve's end and
  `COMMIT_STEP_WORDS` (16 MiB) beyond before its compare-and-swap, the carve's own words alone when
  the system refuses the step, and answers `None` when it refuses those. `SharedHeap::copy` — a
  collection's and the image load's — first commits the to-space up to `copy_bound`: the
  from-space's carved words and a copy chunk per label the copier may keep open. macOS keeps the
  zeroed `Vec` and its code; the Windows parts are `cfg(windows)`. Windows-only tests: a semispace
  committing ahead of its carves, a refused commit carving nothing, a heap's commits and a
  collection's committed to-space; the crate's own two, the prefix with a refused commit and
  commits from eight threads at once.
- The tests of C.1: `lookup.rs` (`manytalk.exe`, the separator in the build message), `serve.rs`
  (a path's `\` escaped in JSON), `test_cmd.rs` (Windows' Store stub, exit 9009, counts as no
  `python3`), `mt-boot`'s `plan.rs` (the orphan's path as the platform shows it) and
  `sync_net.rs`' flood test (below).
- A.4 and B.7: `.cargo/config.toml` and `.gitattributes` as A.4 and B.7 give them; `git add
  --renormalize .` changes nothing.
- A.5, B.15 and B.12's row as G.2 lists them: `check.sh`'s step fails a missing target with the
  `rustup` line; `SERVE_USAGE` is one template with each platform's words (macOS's help byte for
  byte as before; Windows' "a console", `NUL` and `cmd /c start`); the row says that a Windows send
  that times out fails and that `nil` means 30 s.

**What ran on the administrator's machine** (data, no measurement), from a clone of a bundle of the
branch in a work directory of the slice's own, Rust 1.99.1 set for it, every command under a time
limit:
- at N1.1 (6dea980): `cargo build --workspace --all-targets`; the tests of `mt-platform` (5),
  `mt-net` (17, `pool` 7, `sync_net` 8) and `mt-heap` (35, 1 and 35); the CLI's tests of the arms
  (`manytalk`'s unit tests 45, `cli` 4, `lookup` 2, `serve` 19, `test_cmd` 5, `statement` 5);
  `mt-boot`'s unit tests (36); clippy for the workspace with the default features and with all
  of them — all passing and clean, but for the flood test at first (below);
- at N1.3 (97f43ec): the same, `mt-heap`'s unit tests with their three Windows tests (38), the
  CLI's exercising the semispaces' reservations and commits in every image they build and load;
- the release links at N1.3: x86_64 5,480,960 bytes, machine `0x8664`, neither `VCRUNTIME140` nor
  `api-ms-win-crt` among its strings, `--version` answering as on the Mac; ARM64 4,713,472 bytes,
  machine `0xAA64` (at N1.1 5,418,496 and 4,657,664 bytes); `--print cfg` for the ARM64 build
  lists `crt-static`, `lse` and `neon`;
- `[Environment]::ProcessorCount` answers 128 in PowerShell.

**D.4's run without the ARMv8.1 atomics** (point 5; WS-N1.1's one run, on the Mac, 2026-11-01, in
the integrator's window and under the measuring lock, at 1ca220c with Rust 1.99.1):
`RUSTFLAGS="-C target-feature=-lse,-rcpc"` in a target directory of its own. Every step passed:
- the instructions, counted in the release binary by `otool`: `ldaxr` 509, `stlxr` 2263, `casal`
  20 and `ldaddal` 1 — the last two the precompiled standard library's (point 8) —, where the
  default build has 0, 0, 336 and 99: the workspace's atomics ran as load-exclusive/store-exclusive
  loops, the default Windows target's family;
- `cargo test --workspace --release`: 1186 passed, 5 ignored, none failed — the debug run's 1195
  holding nine tests compiled with debug assertions alone (`mt-authority` 5, `mt-heap` 3,
  `mt-interp` 1);
- the image byte for byte the default build's (SHA-256 `2b22bdfa…ccfa8`);
- both suites, 1817 tests each, 1726 passed and 91 skipped;
- `Conformance-LevelZero` under `--level0`, 47 of 47 under each executor;
- the stage-6 soak's selection over parallel seeds 1 to 100 (15 workers, `--test-budget 100`):
  993 tests, 902 passed, 91 skipped, none failed, in 230 s.

So every `compare_exchange_weak` of the workspace survives the spurious failures the default
sequences allow, as far as these runs reach; the integrator repeats the run on the release
candidate (point 5).

*At 0.2.1* (the integrator, 2026-11-06): no such run on 0.2.0's candidate is recorded. On 0.2.1's
release commit eccfd2cb, whose code is its candidate's, the run passed every step (ADR-026,
"Verification at the release").

**Departures.**
1. *The reservation's slice is the crate's* (B.6, as D52 reads). B.6 put the slice over the
   committed words and the commits among `mt-heap`'s `unsafe`; D52 says that neither `mt-net` nor
   `mt-heap` gains Windows `unsafe`. So the crate's `Reservation` commits a prefix and lends it as
   atomic words, and `mt-heap`'s list is unchanged. The price, on Windows alone, is a read of the
   prefix's length (an acquire load, a plain load on x86_64) and of the variant at each word
   access: the release binaries grew by about 60 KB, and the cost is data for N2.1's baseline.
2. *A refusal before a copy ends the process.* B.6 reports it "as the heap's out-of-memory": a
   collection has no error path — the allocator's slow path, an explicit collection and the
   image's save all rely on it having run —, so the report is the process's, `handle_alloc_error`
   with the bytes asked ("memory allocation of N bytes failed" and an abort, as a failed
   allocation of the Rust allocator ends), before anything moves. A refused carve outside a copy
   keeps the graceful path: the allocator collects, then answers `OutOfMemory`.
3. *The copy's bound counts labels.* B.6's "a copy chunk per worker" is a copy chunk per label the
   copier may keep open (committed state's and each label of a chunk not discarded), its frames.
   The bound counts the from-space's garbage too, so near the commit limit a collection that would
   fit can be refused; committing on demand alone would move that refusal into the copy.
4. *A refused step* commits the carve's own words, so a heap near the commit limit fills its last
   16 MiB before it reports out-of-memory.
5. *The flood test* (`sync_net.rs`, C.1) failed on the machine: Windows' loopback took the whole
   32 MiB in one send within its 100 ms. Its Windows arm floods until a write does not complete,
   at most 32 times, and accepts either outcome B.12 allows: a short count from a deadline passing
   between two sends, or `TimedOut` after a send that timed out; a write after it fails.
6. *The Windows write sends until done* within its one deadline, so it answers a short count when
   the deadline passes between two completed sends — the count is then known — and fails only
   when a send times out.

**What WS-N1.2 and WS-N2.1 must know.**
- In PowerShell, .NET methods resolve a relative path against the process's directory, not
  `Set-Location`'s: `[IO.File]::ReadAllBytes((Resolve-Path …).Path)` (D.1, item 6's machine field:
  the PE offset at 0x3C, the field 4 bytes past it).
- `cargo test` stops at the first test binary that fails: a gate's Windows run that wants every
  result passes `--no-fail-fast`.
- The work clone checks out LF everywhere; `cargo` and Git Bash's tools ran as on the Mac.
- B.6's commit charge (G.5) is not measured: a heap now reserves 2 × 2 GiB of address space and
  commits what it carves plus up to 16 MiB per space — its class table's 40 MiB at once.
  `MANYTALK_GC_STRESS` under the suites is G.5's too.
- B.12's two tests (a close during a blocked send; the reads' byte-exact race) and B.8's timer
  probe are WS-N2.1's; until the first passes, the pool's shutdown may wait 30 s.
- The processor groups: `ProcessorCount` 128 is .NET's answer; what
  `std::thread::available_parallelism` and the runtime answer is WS-N2.1's to establish.
- B.2's console path (the hint) and B.9's console encoding need a console, which a command over
  SSH without a terminal does not have: the administrator's minutes at the desktop (D.1, item 7) see
  them.

## Implementation notes of slice N1.2 (WS-N, round 3, 2026-11-01)

Slice WS-N1.2 (G.3; C.1 to C.3, B.7, E.1, F.3; the administrator's decision D52), on main f0083a22
beside WS-N1.1, made the scripts and tools that the gates, the archive and the quickstart run work
under Git Bash on Windows as they work on macOS. No runtime code changed, and on macOS every script
runs what it ran: the same commands, the same perl runner, the same archive. The tools' tests went
from 307 to 358; they pass on the Mac (three Windows-only tests skipped) and on the administrator's
machine under Windows' Python 3.15.2 and Git Bash (the macOS archive's test skipped).

**What landed, by file.**

- **`tools/proctree.py`** (new; C.2 item 1). A command run as a process tree, stopped whole, its
  peak memory read.
  - On POSIX a process group (`start_new_session`), as the tools always started their servers
    and browsers; `stop` sends TERM to the group and KILL after a grace period.
  - On Windows a Job Object with kill-on-close. The command starts suspended
    (`CREATE_SUSPENDED`), joins the job and only then runs, resumed through a Toolhelp snapshot
    of its threads (`subprocess.Popen` keeps no thread handle), so no child starts outside the
    job; `stop` terminates the job and waits until it holds no process; the job's accounting
    gives the tree's peak committed memory; a job whose holder ends kills what is left.
  - `command(argv, cwd)` resolves a program on Windows (C.2 item 3): `python3` and `python` are
    this interpreter (`sys.executable`), a bare name is `PATH`'s (`shutil.which`, never
    `CreateProcess`'s search, which looks in `System32` first, where `bash.exe` is WSL's), a path
    is taken against the command's working directory with `PATHEXT`'s extensions
    (`target/release/manytalk` is `manytalk.exe`), a `#!` file runs under its interpreter, and a
    leading `env NAME=VALUE …` is taken apart. `args(argv, cwd)` adds MSYS's quoting for an MSYS
    program (departure 3). On POSIX both answer `argv` as it is.
  - `LineReader` reads a child's pipe on a thread of its own (no selector takes a Windows pipe),
    draining it, so the child never blocks on a full pipe.
  - Its command line, `proctree.py --limit S [--log FILE] [--name NAME] [--grace S] --
    COMMAND...`, is the gates' Windows step runner: the command's output into the log, at the
    limit `NAME: the limit of S s passed; stopping the step` and exit status 124 (the perl
    runner's words and status), and last the report `proctree: peak memory N MB (…); exit status
    E after T s`. A status beyond 255 (a Windows exception code) exits 255, named in
    hexadecimal; a signal 128 + its number; a missing program 127.
- **`tools/machine.py`** (new; C.2 item 5, F.3, D52). The processor's name (the registry's
  `ProcessorNameString` on Windows), the counts each named for what it counts — the cores, the
  logical processors, the processor groups, and the parallelism `available_parallelism` answers
  (on Windows the largest group's logical processors) —, the memory, the total CPU usage as
  `top`'s second sample reads it (departure 1), and the stage gates' test threads (below).
  `machine.py describe` on the administrator's machine: "AMD Ryzen Threadripper PRO 9985WX 64-Cores
  (Windows): 64 cores, 128 logical processors in 2 processor groups of up to 64
  (available_parallelism 64); 255 GiB of memory".
- **`tools/package_zip.py`** (new; E.1, C.2 item 2): the zip of `ROOT/NAME` (one top directory,
  entries in sorted order, deflated, each file's time and mode kept), its `.sha256` in `shasum -a
  256`'s format (`<hex>  <name>` and LF), the smoke test's unpacking, which refuses a name that
  leaves its directory before anything is written, and the listing.
- **`tools/pe_imports.py`** (new; E.1, D.1 item 6): a PE file's machine, stack reserve and imported
  DLLs, the delay-load ones included; `--check` fails on a C runtime DLL (`VCRUNTIME*`, `MSVCP*`,
  `api-ms-win-crt-*`) or a stack reserve under 8 MiB (departure 7); `--machine arm64` checks the
  header D.1's ARM64 link names. Read on the machine: `python.exe` imports `VCRUNTIME140.dll` and
  the CRT's API sets with a 3 MB stack, rustup's `cargo.exe` no C runtime with 2 MiB.
- **The four gates** (WS-D8's; C.2 items 1 and 7). A Windows branch in each step runner (`MINGW*`,
  `MSYS*`, `CYGWIN*`; `MT_PLATFORM=windows` takes it on any machine): `proctree.py --limit …
  --log …` through the interpreter's own path (departure 4), the summary's peak read from the
  log's last line. On Windows an absolute output directory is written `C:/…` (`cygpath -m`), and
  the release gate takes a `--out` given as `C:\…` or `C:/…` as absolute. Every gate's summary
  names `rustc --version` and the test threads. macOS keeps the perl runner and `/usr/bin/time`.
- **`scripts/package.sh`** (WS-D8's; E.1, A.4). Its Windows branch: the binary
  `target/release/manytalk.exe`, staged as `manytalk.exe`; the build refused with `RUSTFLAGS` or
  `CARGO_ENCODED_RUSTFLAGS` set; `manytalk-<version>-windows-<arch>.zip` (`windows-x86_64` from
  `uname -m`) and its `.sha256` by `package_zip.py`; the smoke test over the unpacked zip with
  `./manytalk.exe`, then `pe_imports.py --check`; every limit a Job Object.
- **`scripts/quickstart-check.sh`** and **`tools/quickstart_check.py`** (WS-D8's; C.2 item 4,
  B.9). On Windows a block line runs through `powershell.exe -NoProfile -NonInteractive` as an
  encoded command (departure 2); every line and the serve line's server run as trees; the
  server's output is read with `LineReader`; the clone, `CARGO_HOME` and `CARGO_TARGET_DIR` are
  written `C:/…`; `--repo` takes D52's bundle, as `git clone` does.
- **`tools/browser_legs.py`** (WS-D8's) and **`tools/browser_check.py`** (WS-E9's; C.2 items 1 and
  3). The legs and their servers start as trees and the URL line is read with `LineReader`. The
  browser check drives Microsoft Edge on Windows, else Google Chrome, `MT_BROWSER` naming another
  on any platform; it starts the browser as a tree, stops what is left of it after the leg on
  every platform, and removes the profile once the tree has ended.
- **`tools/baseline_check.py`** (WS-D8's; C.2 item 5, F.1). On a system that is no Mac the machine
  is named as `machine.py` describes it, never the release machine — "not the release machine
  (D39)" naming it —, and `--with-benches` reads the CPU usage through `machine.py`, where it
  waited for `top` until its deadline.
- **`tools/level0_diff.py`** (WS-D8's): its `manytalk` runs through `proctree.args`.
- **Text written with LF** (B.7): `tools/matrixlib.py` and `tools/spec_matrix.py` (the matrix and
  the coverage), `tools/browser_legs.py`, `web/embed.py` (WS-E9's),
  `crates/mt-compiler/tests/golden/to_smalltalk.py` (WS-B's), the measuring lock's pid and the
  tools' tests' fixtures.
- **The benches' `support/`** (WS-P's; F.3, B.14). `image.rs` names the binary
  `manytalk{EXE_SUFFIX}` (`binary_name`, `beside_bench`), which `family_costs.rs` and
  `tx_costs.rs` use too (departure 9); `mod.rs` reads the CPU usage and the machine through
  `machine.py` on Windows, says in the header that there is no load average, and leaves the load
  out of a section's line there. Clippy is clean over the benches for the Mac and both Windows
  targets; on macOS every line they print is as it was.
- **The tests.** `tools/tests/helpers.py` gives `BASH` (Git Bash's on Windows), a harness that
  runs a gate's own `record` and `run_step`, taken from its text, through the Windows branch on any
  machine, and one check of a stage gate's Windows branch and switch for the three stage gates.
  New: `test_proctree.py`, `test_machine.py`, `test_package_zip.py`, `test_pe_imports.py`; the
  package script's Windows branch over the stub repository; the PowerShell line built on every
  platform and run on Windows; the browser's choice; a machine that is no Mac; `sys.executable`
  where tests named `python3`.

**The switch, and how the release gate chooses it** (G.3, D.2, D52). The stage gates take
`--test-threads N` and pass it as `cargo test -- --test-threads N` to the Rust rows (`rust-rows`,
`soak-rust`) and the exit tests (`exit-tests`; in the stage-7 gate Level 0's Rust rows among them),
not to the model checks, which take about 17 GB whatever the threads. Its default is
`machine.py test-threads`: cargo's own — `RUST_TEST_THREADS` where set, else the parallelism —
wherever that many threads at about 4 GiB each fit in three quarters of the physical memory (the
rest the system's and the desktop's, the administrator's machine being a workstation), else
`⌊0.75 × memory / 4 GiB⌋`; it prints nothing where cargo's own fits, so that no gate passes the
switch there. The release gate takes the same switch, chooses the same way, and passes its choice
to steps 1 and 1b; the stage-7 gate passes it to the stage-6 gate inside. On the release machine
(128 GiB, a parallelism of 16) 24 would fit, so the Mac's commands are unchanged. On the
administrator's machine (255 GiB, a parallelism of 64) cargo's 64 would ask about 256 GiB: 47, which
the dry run lists (`scripts/stage6-gate.sh --seeds 3 --out C:/…/build/release-gate/stage6 --no-build
--test-threads 47 --dry-run`).

**What ran on the administrator's machine** (2026-11-01, Git Bash started by its full path; nothing
of the workspace built there):
- read-only probes: the shell (`MINGW64_NT-10.0-26300`, bash 5.3), Python 3.15.2 in UTF-8 mode
  (`python3` is an app execution alias in `WindowsApps`), WSL's `bash.exe` in `System32`, Edge
  (Chrome absent), Windows PowerShell 5.1 and PowerShell 7.6, two processor groups of 64,
  `GetSystemInfo`'s 64 against Python's 128, a commit limit equal to the 255.3 GiB of memory, the
  temporary directory on another drive than the work directory, `core.autocrlf` true for the
  system and false for the account;
- small probes of its own processes: a job holding a nested job (a suspended start resumed, a
  312 MB peak read, both levels stopped in 0.2 s); eight processes busy on group 1 for four
  seconds (the CPU reading); PowerShell's exit codes; Git Bash's handling of arguments (below);
- the branch cloned from a bundle on the share into the slice's work directory in the account
  (`rustup override set 1.99.1` there, `core.autocrlf=false` for the clone): the tools' tests,
  358 passing and one skipped in 59 s (27 s on the Mac; data), on the third run, the first two
  having found departures 3 and 4;
- the release gate's dry runs (the switch and the `C:/…` paths as above, a `--out` given as
  `C:\…` converted), every script's `--help` and refusal of a bad argument or of
  `--test-threads 0`, and `proctree.py` resolving `cargo`, Git's `bash` and the stage-6 gate's
  `#!` and running `cargo --version` as a tree with its report.

Nothing of it runs any more; the work directory stays for WS-N2.1.

**Departures**, each decided conservatively:

1. *The CPU reading sums `GetSystemTimes` over the processor groups* (C.2 item 5, F.3 named one
   reading). `GetSystemTimes` counts only the calling thread's group: on the administrator's machine
   127 s of time over a 2 s interval, 64 processors' worth of 128, and with eight processes busy on
   group 1 it read 1.81 % where the groups summed read 7.36 % (PDH's `\Processor
   Information(_Total)` 7.65 %, its `\Processor(_Total)` 1.83 %: group 0 alone). `machine.py` moves
   the reading thread into each group in turn (`SetThreadGroupAffinity`), reads, sums, and restores
   the thread's affinity; if one call ever spans every group, the sum counts each processor twice
   and the share stays right. PDH's English counter names, also free of the display language, are
   not used: one of its readings answered 0.00 %.
2. *The quickstart's line goes to PowerShell as an encoded command* (`-EncodedCommand`, UTF-16
   base64; C.2 item 4 wrote `-Command <line>`): no quoting stands between the README and the shell.
   The line is wrapped to answer `$LASTEXITCODE` where it ran a native command and 1 for a failed
   PowerShell command; progress records are off.
3. *An MSYS program gets its command line in MSYS's quoting* (new). An MSYS program — Git Bash's
   `bash`, `perl`, `grep` — that a native program starts reads the command line back its own way:
   an unquoted argument is globbed (the release gate's redaction pattern `[^\s&"\x27<>\\]+`
   reached bash as `[^s&\x27<>\]+`) and a doubled backslash inside quotes collapses; `MSYS=noglob`
   makes it worse. `proctree.args` quotes every argument of a program beside whose file
   `msys-2.0.dll` (or `cygwin1.dll`) lies, every backslash doubled and every quote escaped: 28
   hard arguments reached bash unchanged. The gates hand bash only plain arguments, and their own
   redaction (bash running perl) was never affected; two tests were.
4. *The scripts call Python by its own path on Windows* (new). `python3` on the administrator's
   machine is an app execution alias, and the interpreter it starts runs outside the job of the
   process that started it: one started by PowerShell outlived its tree's stop and kept the test's
   directory in use. The gates' Windows step runners, `package.sh` and `quickstart-check.sh` call
   the interpreter `python3 -c 'import sys; print(sys.executable)'` names, so a nested step runner
   stays inside its parent step's job; `proctree` itself runs `python3` as `sys.executable`.
5. *The switch's default passes nothing where cargo's own fits*, rather than always a number, so
   that the macOS gates' commands and their records stay as they were; the model checks keep
   cargo's own.
6. *The Windows summary's peak is the tree's committed memory* — the job's sum over its processes
   at its peak —, where macOS reports the largest process's resident size: the two columns measure
   different things, and before slice WS-N1.3 the Windows one carries B.6's 4 GiB a heap.
7. *`pe_imports.py --check` holds the stack reserve too* (E.1 named the imports): a binary built
   past `.cargo/config.toml` lacks both the static C runtime and A.4's 8 MiB stack, and the check
   names either. `package.sh` refuses to build under `RUSTFLAGS` and `CARGO_ENCODED_RUSTFLAGS`;
   with `--no-build` the check catches such a binary.
8. *`browser_check.py` stops what is left of the browser's tree after its leg on macOS too* (TERM to
   the group, KILL after 2 s), where it killed the main process only; a helper the browser left
   behind no longer outlives the check.
9. *`family_costs.rs` and `tx_costs.rs` find `manytalk.exe` too* (F.3 named `support/`): they
   located `manytalk` on their own, and `family_costs` is what the release gate's `--with-benches`
   runs, which D52 makes part of the Windows verification.

**What WS-N2.1 must know.**
- The gates run from Git Bash in a clone (`core.autocrlf=false` until WS-N1.1's `.gitattributes`
  merges): `scripts/release-gate.sh --seeds 1000 --with-benches` chooses 47 test threads there;
  `--test-threads N` overrides. A step's limit stops its whole tree, nested gates included.
- `python3` is an app execution alias there: anything that must stay inside a job names the
  interpreter by its path. A native program handing an MSYS program an argument with `[`, `*`, `?`
  or a backslash quotes it MSYS's way (`proctree.args`). Perl's in-place edit wants a path with
  forward slashes (the gates' logs are `C:/…`): with backslashes its work file lands in the
  current directory and cannot be renamed across drives.
- `available_parallelism` answers 64 there, one processor group: the runtime's default is 63
  workers and cargo's 64 test threads; whether workers run in both groups is D52's open question.
- The commit limit equals the memory (255.3 GiB, no page file to speak of): before WS-N1.3 every
  heap charges its 4 GiB against it, which the summaries' peak column shows.
- `quickstart-check.sh` clones and builds in `$TMPDIR`, `/tmp` by default, which lies on another
  drive than the work directory there: set `TMPDIR` to the work directory to keep the clean
  clone's gigabytes in it.
- Not yet run on Windows, all WS-N2.1's: `package.sh` with a real `manytalk.exe`, the quickstart
  check's clone and build, the browser legs against Edge, `--with-benches` and every gate's real
  run.

**Verification.** On the Mac:
- the tools' tests, 358 passing and three Windows-only ones skipped; the gates' stub tests
  (`test_release_gate.py`, `test_stage5_gate.py` to `test_stage7_gate.py`, `test_package.py`) as
  before and over the Windows branch through `MT_PLATFORM=windows`;
- `release-gate.sh --dry-run --seeds 7` listing byte for byte what main's script lists;
- `scripts/stage7-gate.sh --seeds 10`: every step passed in 906 s, the stage-6 gate inside in
  614 s, the suite under `--level0` 1817 tests with 1773 passing and 44 skipped, the summaries
  ending with `toolchain: rustc 1.99.1 (58cf8f9c3 2026-10-13); test threads of the Rust rows and
  the exit tests: cargo's default`;
- `scripts/check.sh` green.

On the administrator's machine the tools' tests and the dry runs above.

## Implementation notes of slice N2.1 (WS-N, round 3, 2026-11-01)

Slice WS-N2.1 (G.5, as D52 amends it) made the first visit to the administrator's machine, on main
59d89fe3 (slices WS-N1.1 to WS-N1.3, WS-L1.6 and WS-K10's fix), the administrator having said
"Please go on." Its builds, suites and probes ran on its own; the processor-group probe and the
release gate's rehearsal ran in the integrator's windows, one at a time. Every timing below was
taken on the administrator's workstation and is data, not a measurement. Commits: B.12's two tests
and the finding in `pool.rs`; `SECURITY.md`'s and the README's Windows lines (WS-H2's files,
separate commits); the rehearsal's two fixes, `tools/proctree.py`'s and `tools/browser_check.py`'s
(WS-E9's file, a separate commit); these notes, the roadmap and the CHANGELOG. Rows for `docs/*` go
to the integrator.

**The machine** (read-only probes and the runs below):
- Windows 11 Pro, build 26300, German display language (Windows' own messages in the logs are
  German; `tools/machine.py` reads `GetSystemTimes`, free of the language);
- an AMD Ryzen Threadripper PRO 9985WX: 64 cores, 128 logical processors in two processor groups
  of 64; `available_parallelism` answers 64, so the runtime's default is 63 workers, cargo's 64
  test threads and the gates' switch 47 (N1.2);
- 255 GiB of memory and a commit limit equal to it;
- the account's `TEMP` on another drive than the work directory;
- `core.autocrlf` `true` for the system and `false` for the account;
- Git for Windows 2.55 (bash 5.3), Python 3.15.2 (`python3` an app execution alias), PowerShell 7.6
  and Windows PowerShell 5.1, Microsoft Edge and no Chrome, Visual Studio Community 2026 with the
  x64 and ARM64 C++ tools (MSVC 14.51), rustup with Rust 1.99.1 and the ARM64 target, set for the
  work directory with `rustup override set 1.99.1`.

**The clean clone.** A `git bundle` of the branch on the share, `git clone` into the work
directory with `core.autocrlf` as the machine has it (`false` in effect): all 1072 tracked files
LF in the index and the work tree, and so in a throw-away clone made with `core.autocrlf=true` —
`.gitattributes` holds either way (B.7).

**The runs** (each step under a limit as a tree, `tools/proctree.py`; its peak the tree's
committed memory):

| Run | Wall time | Result |
|---|---|---|
| `scripts/check.sh` (D.1 item 2) | 25 min 4 s | every gate passed: `cargo test` 1206 passed, 5 ignored; `Conformance-LevelZero` 47 of 47 under both executors (63 workers); the tools' tests 358 passed, 1 skipped |
| release build, fault-injection build | 13 s, 12 s | after `check.sh`'s debug build |
| the image | 0.6 s | SHA-256 `2b22bdfa…ccfa8`, byte for byte the Mac's at the same commit (D.1 item 4) |
| the suite, reference / parallel (63 workers) | 42.4 s / 44.5 s | 1817 tests, 1726 passed, 91 skipped, as on macOS (29.6 s / 30.3 s there) |
| `--level0`, reference / parallel | 45.6 s / 49.9 s | 1817 tests, 1773 passed, 44 skipped |
| fault-injection build, without / with `--level0` | 43.6 s / 45.5 s | 1770 passed, 47 skipped / all 1817 passed |
| the x86_64 release binary (D.1 item 5) | — | `pe_imports.py --check`: no C runtime DLL, an 8 MiB stack; 5,481,984 bytes |
| the ARM64 release link (D.1 item 6) | 30 s | arm64 (`0xaa64`), PE32+, an 8 MiB stack, no C runtime DLL; 4,715,520 bytes |

The suites' peaks were 173 to 204 MB.

**The probes.**
- **Processor groups** (D52). A CPU-bound `parallelCollect:` under `run --parallel`, each group's
  CPU read once a second:
  - at the default 63 workers, both groups for the first three seconds — about 34 and 30 logical
    processors busy —, then from the fourth second on nearly all of them in group 0, 95 to 97 %
    of it against 3 to 7 % of group 1, the 63 workers sharing group 0's 32 cores with their
    siblings; the same in a second run; the process's groups read [0, 1] throughout;
  - at `--workers 127`, both groups at about 100 % throughout;
  - one fixed workload (504 items) took 6.48 s on 31 workers, 3.36 s and 3.42 s on 63 (1.93×) and
    3.16 s on 127 (1.07× more). No hang, no failure, no wrong answer; the suites and the stage
    gates' soaks run at 63 workers.
- **B.6, the commit charge.** `run --eval '3 + 4'` peaks at 118 MB of committed memory, where the
  same command built from f0083a22 — before slice WS-N1.3 — peaks at 4209 MB; allocating 200
  arrays of 100,000 slots, 338 MB.
- **B.8, the timer.** 200 sleeps of 1 ms (`SystemClock sleepMillis: 1`) take 3154 ms under either
  executor, about 15.8 ms each — the system's tick —, against 400 ms and 479 ms on macOS. No test
  fails by the tick; the suites take about 1.4× their macOS time. Decided with the integrator: no
  `timeBeginPeriod`; getting-started says how long a short sleep lasts on Windows.
- **B.12, a close during a blocked send.** Windows' loopback takes a great deal before a send
  blocks: a write of 512 MiB to a peer that reads nothing completed in 75 ms, and the first write to
  block was the second of 128 MiB. Once a send blocks, a close from another thread — the pool's
  shutdown of both directions — does not wake it: the write ended 28 s after the close, at its
  30 s send timeout, with `TimedOut`. So B.12's stated worst case stands: `ServicePool::shutdown`
  may wait up to 30 s for a peer that stopped reading with that much unread. The test
  `a_close_during_a_blocked_write` pins both platforms' behaviour (macOS's write back within 2 s of
  the close; Windows' at its own timeout, here 4 s), and `pool.rs` states the finding.
- **B.12, the race of the reads.** Byte for byte at both levels:
  `polled_reads_lose_no_byte_of_a_stream` for 300 s (`MT_READ_RACE_SECONDS`) — 21,702 frames of
  1 byte to 300 KB, 0.98 GB, 59,089 polls of 20 ms, 5,693 of them timed out —; and through a
  served session, 2,331 `eval.evaluate` frames of string literals of 1 byte to 70 KB with pauses
  shorter and longer than the session's 20 ms polls, 6.4 MB in 305 s, every reply's `printString`
  its source exactly, the server stopped by a stop line with status 0.
- **B.10, a server in the background from PowerShell.** `Start-Process -RedirectStandardInput
  NUL` is refused (PowerShell takes `NUL` for a file in the working directory); the server keeps
  serving with its input at `NUL` through `cmd`'s redirection (`Start-Process cmd -ArgumentList
  '/c …manytalk.exe serve … < NUL' -NoNewWindow`) and with its input from an empty file.
- **B.11.** Port 8765 lies outside the machine's excluded TCP ranges (3113, 5357, 49678–49977 and
  50000–50059).
- **B.14.** A running executable keeps `cargo build` from replacing it ("failed to remove file …
  (os error 5)"), tried with a throw-away crate; the rebuild passes once it is stopped.
- **Long runs.** A process `Start-Process` starts in the SSH session ends with the session; one
  that WMI creates (`Invoke-CimMethod -ClassName Win32_Process -MethodName Create`) outlives it,
  with the account's environment (cargo with the override, `python3`, the toolchain), and leaves
  nothing persistent behind. The rehearsal ran so: `gate.sh`, started through WMI, runs the gate
  as one `proctree.py` tree under a 12 h limit — stopping that one process ends every step —,
  with `TMPDIR` inside the work directory so that step 6's clean clone and its build stay on the
  work directory's drive, and copies the logs, every `token=` redacted, to the share when the gate
  ends. No scheduled task is needed.

**The release gate's rehearsal** (D.1 item 3; `scripts/release-gate.sh --seeds 100
--with-benches`): 1 h 13 min 35 s (4414.6 s) at
df07748, started through WMI at 09:39 and followed from the Mac, its tree peaking at 9.7 GB of
committed memory, test threads 47 (the switch's default there):

| Step | Outcome | Wall time | Peak |
|---|---|---|---|
| 0 the release binaries and the image | passed | 3 s, 3 s, 1 s | 353 MB |
| 1 the stage-6 gate | passed: stages 5 and 6, all 240 and all 290 rows, every test over 100 seeds | 1220 s | 9666 MB |
| 1b the stage-7 gate | passed: all 292 rows of stage 7; the differential check over 3259 outcomes, 65 traces and 400 workload runs, none disagreeing | 1067 s | 2200 MB |
| 2 the fixpoint | passed | 24 s | 958 MB |
| 3 the statement, both executors with and without `--level0`, and the matrix | passed | 0 to 1 s each | 118 MB |
| 4 the browser checks (Edge) | FAILED: 10 of 13 legs; `--regions`, `--edit` and `--takeover` timed out (finding 4, fixed: 13 of 13) | 213 s | 545 MB |
| 5 the baseline, `--with-benches` | FAILED: the baseline section's commit (9e0b819) has 203 changed files since, "re-measure" — on every machine until slice WS-P2.3's baseline lands —; the machine read "not the release machine (D39)"; bench data on 15 workers 10.20×, 10.63× and 4.52× (the release machine's recorded 9.99×, 8.41× and 5.76×) | 333 s | 306 MB |
| 6 the quickstart (D.1 item 1) | passed: all 9 lines, nothing downloaded | 107 s | 841 MB |
| 7 `check.sh` | FAILED: one test of the tools (finding 5, fixed: 358 passing) | 1430 s | 4134 MB |
| 8 the version | FAILED, as intended until the bump to 0.2.0 | 1 s | 17 MB |
| 9 the archive | passed: `manytalk-0.1.0-windows-x86_64.zip`, 9,662,958 bytes, 714 files, its `.sha256` and smoke test, `pe_imports.py --check` | 9 s | 183 MB |

Inside step 1: the reference runs 43 s, the Rust rows 88 s, the soak 425 s, the fault-injection
soak 56 s, the Rust rows' soak 135 s, the exit tests 50 s, the model check at its full bound 359 s
(9.6 GB), the interleavings 60 s. Inside step 1b: the reference runs under the flag 45 s, the
interleavings 138 s, `MANYTALK_GC_STRESS` 71 s and 122 s, the soak 514 s, the fault-injection soak
57 s, one worker 45 s, the workloads 16 s, the exit tests 52 s. The stage-6 soak costs 4.25 s a
seed there at 63 workers, against 0.86 s on the release machine at 15 (data). The slowest tests'
totals double from 50 to 100 seeds — `ObjectBranchesTest>>testObjectHasExactlyTheTwoRoots` 16.4 s
and 33.1 s, `BorrowTest>>testTenThousandRangeRegistrationsAreQuick` 11.4 s and 22.9 s,
`PackageManagerTest>>testTheSelectorIndexIsMaintainedAtEveryChangeOfTheManager` 4.0 s and 7.9 s —:
a cost per seed that does not grow, so at 1000 seeds the slowest takes about 330 s of its 1000 s
budget (`--test-budget 100`).

The fixes ran again on the machine: all 13 browser legs passed, and the tools' tests, 358 passing
and one skipped, with the gate's `target/release/manytalk.exe` in the checkout. The quickstart ran
once more as D.1 item 1 names it, `scripts/quickstart-check.sh --repo` over the bundle on the
share: all 9 lines passed, nothing downloaded, `test --parallel` 44.6 s of its line's 60 s. The
README's Windows archive block passed line by line against the gate's zip (the digest compared,
`Unblock-File`, `Expand-Archive`, `--version`, `run`, `verify`, `serve` stopped by a stop line), and
getting-started's PowerShell form of a server in the background (`Start-Process cmd -ArgumentList
'/c … serve … < NUL > …log 2>&1' -NoNewWindow`) kept serving until it was stopped.

**Findings.**
1. *A close does not wake a blocked send* (B.12, above): the 30 s stays the worst case,
   documented and tested; no fix — a wake would need `CancelIoEx`, a foreign function D52 did not
   list.
2. *A covered tab's screenshot* (step 4; `tools/browser_check.py`, WS-E9's file, commit
   bee12b2): the legs `--regions`, `--edit` and `--takeover` failed every time, "timed out" 30 s
   after a step that passed. A hook on the socket's receive showed the wait —
   `Page.captureScreenshot` of a tab that the leg's second tab covers —: headless Edge on Windows
   draws no frame for such a tab, and the capture waits until the DevTools socket's 30 s pass. On
   Windows `screenshot` now sends `Page.bringToFront` first; macOS's legs shoot as they did.
3. *A missing relative program found in the wrong directory* (step 7; `tools/proctree.py`, WS-N's
   own, commit 300ab28): `test_a_serve_line_whose_program_is_missing_fails`, which passed in a
   `check.sh` of its own, failed in the gate's, after step 0 had built `target/release/manytalk.exe`
   in the checkout. `proctree.command` handed `Popen` the bare relative name of a program missing
   under the command's directory, and `CreateProcess` looks such a name up in the parent's
   directory: the test started the real server. On Windows such a path now stays one under the
   command's directory, which `CreateProcess` reports missing, as POSIX resolves it.
4. *The quickstart check's PowerShell lines report a failing cmdlet's error as CLIXML* (a note,
   no fix, as the integrator decided): `tools/quickstart_check.py` hands each line to Windows
   PowerShell as `-EncodedCommand`, and with its error stream redirected PowerShell then writes
   errors as serialised objects (`#< CLIXML …`) — PowerShell 7 too, `-OutputFormat Text` changes
   nothing, `-Command` and `-Command -` write text. Only a failing line's message is harder to
   read; the verdicts are right. It shows in `check.sh` as the tools' tests' noise.
5. *The quickstart's `test` lines take 42 to 45 s there* against the check's 60 s a line: data for
   a slower Windows machine, no change.
6. No defect of the runtime. Three rows for after 0.2.0:
   - Windows packs the 63 workers into one processor group after a few seconds (above): spreading
     them over the groups needs `SetThreadGroupAffinity`, a foreign function D52 did not list;
   - the default worker count comes from one group's parallelism, 63 of the 127 the machine could
     run;
   - `run --eval`'s step budget (`STEP_BUDGET`, 200 million) counts the steps of the doit's own
     process, the child work it runs while helping included, so a long parallel doit ends with
     "step budget exhausted" after 10 to 16 s on the machine — on any platform.

**Departures.**
1. *The rehearsal ran through WMI, not a scheduled task* (G.5 named D.3's task): D52 left the means
   to the first visit, and WMI's process needs nothing persistent.
2. *The close test pins Windows' behaviour* rather than a wake it does not have.

**What the candidate's 1000-seed run needs.** The run is `scripts/release-gate.sh --seeds 1000
--with-benches` from a `git clone` of the candidate's bundle, every step (D52), on the same machine:
- **Its length**: about 4 to 4.5 hours. The steps that grow with the seeds — the two soaks of each
  stage gate and the Rust rows' soak, 1187 s of the rehearsal's 4415 s — grow about tenfold, to
  about 3.3 hours; the rest stays at about 54 minutes. Every limit holds it: step 1's 15,600 s and
  step 1b's 21,600 s against about 6800 s and 6200 s, the soaks' 13,800 s and 15,800 s against
  about 4250 s and 5140 s, the per-test budgets as above.
- **The switch**: 47 test threads, `tools/machine.py`'s choice there, which the gate prints; no
  `--test-threads` needed.
- **Detached**: through WMI, as the rehearsal ran — `gate.sh` in the share's slice directory is the
  pattern: one `proctree.py` tree under a limit above the run (12 h), the state and every step's log
  copied to the share with each `token=` redacted when it ends, and a waiter on the Mac that polls
  the share every 2 s. Nothing persistent is created, and no scheduled task is needed.
- **`TMPDIR`** set inside the work directory, so that step 6's clean clone and its build stay on
  the work directory's drive.
- **The baseline**: step 5 passes once WS-P2.3's baseline on the candidate is in `RESULTS.md`,
  reading "not the release machine (D39)" there; and step 8 once the version is 0.2.0.
- **The machine**: Edge for step 4 (no window is needed; it runs headless), the account's
  `CARGO_HOME` warm for the offline build, and nothing else of the administrator's running heavily
  for the run's hours.

## Implementation notes of slice K11 (WS-K11, round 3, 2026-11-01)

Slice WS-K11, a fix before the tag of 0.2.0, took up the finding of the release gate's 1000-seed
run on the administrator's machine. Its base was main 36c8d8e2, the release tree 4fe50c8b with the
gate's record. Commits: the fix with its tests (31ce1933: `mt-ledger`, `mt-interp`'s executor and
actors, `mt-facilities`' endpoints), then these notes, ADR-011's fix notes, the CHANGELOG and the
roadmap. Rows for `docs/*` went to the integrator. The runs on the administrator's machine ran in
the slice's window, one at a time, each under two minutes in an SSH session, from a clone of the
slice's bundle in its own work directory; every timing taken there is data, not a measurement.

**The finding.** `scripts/release-gate.sh --seeds 1000 --with-benches` on 4fe50c8b passed every
soak on the release machine (15 workers). On the administrator's machine (63 workers, the default
there) steps 1 and 1b failed on the same two tests in both soaks:
`ParallelCollectionTest>>testAFailedTransferCollectionDiscardsEverySuccessfulUnit` and
`ParallelCollectionTest>>testCollectTransferHandsEveryUnitToTheInvoker`. Their
`assertNoEndpointRecordIsLeft` counts the live endpoint records of the ledger the run shares, and
read "endpoint records live: 5 (pending 0, ready 0, abandoned 5)" in the stage-6 soak and "1 (…
abandoned 1)" in the stage-7 soak under the flag, from seed 1 on: records an earlier test had left,
still there 25 s later. The reference oracle and the 100-seed rehearsal had passed both tests.

**The cause** (ADR-011's "Fix notes (WS-K11, M8)" have the protocol). An endpoint record lives
until the endpoint is terminal and its producer has settled (§4.20.4), and the side that makes
both true frees it. At its settlement a transfer-mode producer took its endpoint step —
`Executor::settle_endpoint`, which keeps a `Ready` record for the claim — and only afterwards did
`Ledger::settle_child` remove its child record. A recipient whose termination swept in between
abandoned the record, sent its unit to managed discard, found the producer's child still live and
kept the record for a late offer; the producer, past its endpoint step, never came back to it. The
record stayed `Abandoned` with its recipient and its producer gone, so the lifetime was a runtime
defect, not a test's assumption.

*A widened window* showed which tests leave the records: a diagnostic build, never committed,
sleeping 300 µs between the two steps, on the Mac at 15 workers with `MANYTALK_LEDGER_WATCH=1`,
which names each test that leaves a record. Four tests leave one `Abandoned` record at every seed,
each a recipient that ends as its producer publishes: `ConformanceTransferTest`'s
`testPublicationBeforeRecipientTermination`, `testProducerPublishesBeforeRecipientTerminates` and
`testCancellationBeforeClaimAcceptance`, and
`ConcurrencyFacilitiesTest>>testRecipientTerminationDiscardsAReadyUnit`. Over the stage-6 soak's
selection at 20 seeds (52 s) the two tests above fail as on the administrator's machine, "endpoint
records live: 80 (pending 0, ready 0, abandoned 80)": 993 tests, 900 passed, 2 failed, 91 skipped.
With the fix the same diagnostic build leaves no record and nothing fails (902 passed).

*The unmodified base* (36c8d8e2), the four tests and the two that detect, at each machine's
default workers, with the ledger watch:

| Machine | Seeds | Without the flag | With `--level0` |
|---|---|---|---|
| the administrator's, 63 workers | 1000 | no record; 6 passed (11 s) | no record; 6 passed (10 s) |
| the administrator's, 63 workers | 10,000 | 4 records; 2 failed (109 s) | 6 records; 2 failed (108 s) |
| the Mac, 15 workers | 1000 | no record; 6 passed (5 s) | no record; 6 passed (5 s) |
| the Mac, 15 workers | 10,000 | 1 record; 2 failed (51 s) | 1 record; 2 failed (51 s) |

The records came from `testRecipientTerminationDiscardsAReadyUnit` (seeds 3624 and 5917; under
the flag 818, 1372, 5441, 7076 and 9580; on the Mac 9354, and 2645 under the flag),
`testPublicationBeforeRecipientTermination` (5998; under the flag 6814) and
`testProducerPublishesBeforeRecipientTerminates` (9609), and both detectors failed with their
number, "endpoint records live: 4 (pending 0, ready 0, abandoned 4)" and so on. The whole soak met
the window more often per seed — five records in its thousand seeds without the flag —, so the
selection alone needs more seeds than the gate's thousand; the release machine's soaks met none.

**The fix** (31ce1933). The producer's endpoint step is the ledger's, `Ledger::settle_endpoint`:
under the record's lock it runs the caller's transition of a failed or cancelled producer, then
frees a terminal record or keeps any other with `EndpointRecord::producer_settled` set, the
producer's offer being behind it. The termination's sweep frees a record that no longer waits for
its producer (`EndpointRecord::awaits_producer`: none bound, the step taken, or the child's record
gone), and so does the last step of a claim or an explicit abandonment
(`Ledger::free_endpoint_once_settled`). Whichever side comes last frees the record, exactly once.
The executor's endpoint step and the actors' `end_endpoint` call it, its critical section inside a
`NoAllocZone` (§27.6.8). Neither a layout nor the corpus changed: the image is byte for byte the
base's on both machines, SHA-256
`469685d6b76299dddf92782a8a2581e7fcd7a2eb71a65ada75b2348d72b9bfe8`.

**The tests** (`mt-ledger`; ADR-011's fix notes describe them):
`a_recipient_terminating_between_the_producers_endpoint_step_and_its_settlement_frees_it` forces
the window's order and fails without the fix's one line with one record live and abandoned;
`every_interleaving_of_producer_and_recipient_frees_the_endpoint_record_exactly_once` holds
§4.20.4's invariant — no endpoint record outlives both its recipient and its producer — over 39
schedules, of which four fail without that line, each with the recipient's termination between
the producer's step and its child's settlement. They are deterministic: no checkpoint can hold a
settlement between its endpoint step and its child's settlement, where nothing parks, so the
tests drive the ledger's calls in the executor's order instead.

**After the fix** (31ce1933; built in 12 s on the administrator's machine), the same selection:

| Machine | Seeds | Without the flag | With `--level0` |
|---|---|---|---|
| the administrator's, 63 workers | 1000 | no record; 6 passed (11 s) | no record; 6 passed (11 s) |
| the administrator's, 63 workers | 10,000 | no record; 6 passed (110 s) | no record; 6 passed (106 s) |
| the Mac, 15 workers | 1000 | no record; 6 passed (5 s) | no record; 6 passed (5 s) |
| the Mac, 15 workers | 10,000 | no record; 6 passed (49 s) | no record; 6 passed (48 s) |

**The release gate's steps it touches.** Step 0 builds the fixed binaries. Steps 1 and 1b carry
the finding: their soaks, the Rust rows and the exit tests run the fixed ledger. Steps 2, 3, 6 and
9 run the same image, byte for byte, with the fixed binary; step 7 runs the new tests. Step 5
fails with "re-measure" on a tree with the fix, since `.rs` files changed after the baseline's
commit (`tools/baseline_check.py`), although the fix moves none of its categories: a producer's
endpoint step takes the record's lock once where a terminal record took it twice, and sets a flag
where it kept one; a claim's free reads under one lock what it read before. That is for the
integrator to re-check on the new tree, as slice WS-P1.4 did after M7's fixes. Step 8 is
untouched.

**Departures.**
1. *The selection's 1000 seeds did not reproduce the records* on either machine; 10,000 seeds did,
   in under two minutes, so the whole soak's selection was not needed.
2. *The deterministic test is the ledger's*, the protocol's home, not the executor's (above).

**Rows for the integrator**, none of them fixed here:
1. A transfer-mode child whose materialisation fault injection refuses (`AfterChildAcceptance`,
   `ChildCreate`; `mt-interp`'s `primitives/concurrency.rs`) settles without an endpoint step, so
   its endpoint stays `Pending`: a claimer waits until its recipient terminates, whose sweep frees
   the record. Fault-injection builds only; no test drives it.
2. The termination's sweep reads the producer's child record inside the endpoint slab's lock,
   against ADR-018 D.1's order of the child shards before the endpoints; no path takes the two the
   other way round today. The new recipient-side free reads it after the lock is released.
3. `docs/maintain/conformance.md`'s slice A11 paragraph and `docs/maintain/development.md`'s "Ledger watch" could
   name this window.

## Verification on the administrator's machine (integrator, 2026-11-02)

D52 defines "verified" for 0.2.0: a `git clone` of the candidate and the full release gate over 1000
seeds on the administrator's x86_64 machine. On the release tree 32857e12 every step passed but step
4, which passed when rerun alone, and the administrator counts "verified" as met (D53, 2026-11-02):
- **The clone.** A bundle of main at 32857e12, carried over the share, cloned into a fresh work
  directory in the administrator's profile, `rustup override set 1.99.1` there, the clone's `HEAD`
  checked against the commit before the run.
- **The run.** `scripts/release-gate.sh --seeds 1000 --with-benches` under Git Bash, detached
  through WMI as one `tools/proctree.py` tree under an 8-hour limit (slice N2.1's notes, "Long
  runs"), `TMPDIR` in the work directory, 63 workers (the runtime's default there) and 47 test
  threads (`tools/machine.py`'s choice), from 01:41 to 07:29 (5 h 47 min, 17.1 GB at its peak):
  every step passed but step 4 (below).

| Step | Result | Wall time | The release machine's |
|---|---|---:|---:|
| 0 the binaries, the fault-injection build, a fresh image | passed | 29 s | 8 s |
| 1 the stage-6 gate: all 290 rows of stages 1 to 6 | passed | 9 556 s | 5 324 s |
| 1b the stage-7 gate: the differential check, all 292 rows of stages 1 to 7 | passed | 9 127 s | 4 725 s |
| 2 the fixpoint, 0 differences | passed | 26 s | 18 s |
| 3 the statement, both executors, with and without `--level0` | passed | 2 s | 1 s |
| 4 the thirteen browser legs | failed on one leg's console error; rerun alone, passed | 145 s; the rerun 131 s | 97 s |
| 5 the baseline, as information (D52): "not the release machine (D39)" | passed: the three recorded checks; the bench data 10.43×, 11.09× and 4.81× | 334 s | 250 s |
| 6 the quickstart on a fresh clone | passed | 108 s | 67 s |
| 7 `scripts/check.sh` | passed | 1 500 s | 1 626 s |
| 8 the version | passed | 0 s | 0 s |
| 9 the archive `manytalk-0.2.0-windows-x86_64.zip` | passed | 11 s | 2 s |

- **The first run**, on the candidate 4fe50c8b (5 h 51 min): steps 1 and 1b failed, both soaks on
  two `ParallelCollectionTest` tests, whose check found endpoint records an earlier test had left
  `Abandoned` for good at 63 workers; the release machine's 15 workers had not met the window.
  Slice WS-K11 fixed it (its notes above), and this run's soaks pass every test over 1000 seeds.
- **Step 4.** The `--cancel` leg passed all six of its checks, but the page logged one console
  error, `Failed to load resource: net::ERR_NO_BUFFER_SPACE` — Windows' WSAENOBUFS, a passing
  shortage of socket resources —, and any console error fails a leg (`tools/browser_check.py`); the
  leg took 22 s against 7 s in the first run. Nothing the gate runs just before step 4 opens sockets
  (the socket tests run in step 7), the page backs off between reconnects (0.5 s doubling to 10 s),
  and the server created no extra session; the machine's socket table and event log were not read
  (the administrator's conduct rules). Step 4, rerun alone on the same clone, binary and image
  (`tools/browser_legs.py`), passed all thirteen legs in 131 s without a console error, `--cancel`
  in 8 s.
- **The image** is the release machine's byte for byte (SHA-256
  469685d6b76299dddf92782a8a2581e7fcd7a2eb71a65ada75b2348d72b9bfe8, 12 810 920 bytes), as on every
  run since slice N2.1.
- **The archive** of this run, 9 674 868 bytes, is not the release's: the tag's is built again on
  the tagged commit, which carries the documents of M8's close.

## Amendment (ADR-028: K11's rows and N2.1's findings placed, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) amends this record: slice K11's three rows for
the integrator are answered by the fix slice WS-K12 (ADR-028 O.4, items 1, 4 and 5: the
termination's sweep in ADR-018 D.1's order, a transfer-mode child refused by fault injection taking
its endpoint step, the documents naming the window); slice N2.1's finding 6, `run --eval`'s step
budget counting a helper's steps, by item 3, its processor groups deferred to a later Windows round
(ADR-028 M row 3b: a foreign function D52 did not list, and the administrator's Windows machine to
measure); its findings 4 and 5 recorded (M rows 3d and 3e: the integrator's rulings stand, and M9's
Windows gate reports the quickstart's times).

*Slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* nothing changed here.

*Slice WS-K12 (2026-11-08; ADR-028's "Implementation notes of slice WS-K12"):* K11's three rows
built — the termination's sweep asks about a producer with the endpoint slab unlocked (row 2), a
transfer-mode child refused at its materialisation takes its endpoint step (row 1), and
`docs/maintain/conformance.md` and `docs/maintain/development.md` name the window (row 3) —, and N2.1's finding 6:
`manytalk run`'s budget counts the doit process's own steps (`Executor::run_until_own`).

## Windows' processor groups for the workers (design note of slice WS-N5, 2026-11-19)

Status: Proposed by slice WS-N5 on 2026-11-19 (13:49), ADR-028 M row 3b's item, prepared on the
release machine at the administrator's word of 2026-11-19 13:37 ("Yes, please still start what can
be prepared."), revised the same day by the integrator's word (option (c) of item 5 made explicit,
ADR-032 D.3's statement as built). The default worker count stays as it is until the administrator
decides it (item 5); the readings on the administrator's Windows machine, planned in item 6, were
taken on 2026-11-20 (item 9: the slice recommends (a)), and the administrator decided (a) with
Windows' own placement at every count the same day (D123, item 11). Spec:
§29 (one heap, its workers); ADR-011 A.2 (the parallel executor's workers), ADR-032 B, D.3, D.6 and
D.8 (the copy threads, their placement and the foreign functions).

**1. The function is listed; its use for the workers needs one line.** ADR-028 M row 3b deferred the
spread because `SetThreadGroupAffinity` was not on D52's list. ADR-032 D.8 has since listed it,
with `GetActiveProcessorCount`, and the administrator approved every function of that table (D94,
question 13); `mt-platform` declares it and wraps it for the copy threads (`pin_thread`, D.3). The
workers need no other function: their group is set through the same declaration, behind a second
safe wrapper beside `pin_thread`. What the records name is the purpose — B.0's amendment of
2026-11-12 and ADR-007's note of the same day say "a copy thread's placement" — and ADR-032 D.3
says that the workers are not pinned. So **ADR-024 B needs a one-line amendment** (B.0: the crate
also gives a worker its processor group, by this section), and ADR-007's note the same line; no
decision on a new function. D.3's sentence stays true: a worker is given a group of up to 64
processors, never a processor. Neither used nor needed: `SetThreadIdealProcessorEx` (a hint, which
on Windows 11 moves a thread's primary group without restricting it: an unlisted alternative for
later), `GetCurrentThread`, `GetThreadGroupAffinity`, `GetActiveProcessorGroupCount`.

**2. What Windows 11 promises, and N2.1's reading.** Microsoft's documentation of processor groups
(Win32, "Processor Groups", its section "Behavior starting with Windows 11 and Windows Server 2022";
the remarks of `SetThreadGroupAffinity`) says:
- "processes and their threads have processor affinities that by default span all processors in
  the system, across multiple groups on machines with more than 64 processors";
- "Each process is assigned a primary group at creation, and by default all of its threads'
  primary group is the same. Each thread's ideal processor is in the thread's primary group, so
  threads will preferentially be scheduled to processors on their primary group, but they are able
  to be scheduled to processors on any other group";
- `SetThreadGroupAffinity` "restricts a thread's affinity to the processors over the single
  processor group specified by the given GroupAffinity. This group will also become the thread's
  primary group";
- and the page's older rule: the system "initially assigns each process to a single group in a
  round-robin manner across the groups in the system", and "Each newly created thread is assigned to
  the same group as the thread that created it".

So Windows 11 promises that a worker *may* run in either group and that it *prefers* its primary
group, which every worker inherits from the session's thread; it promises no balance between the
groups. N2.1's reading is that preference at work: the 63 workers fit the 64 processors of their
primary group, so after the start's first seconds Windows keeps them there, 95 to 97 % of their
time, two to a core; at 127 they cannot fit, and both groups ran at about 100 %. The group was 0
in that run, but it is the process's primary group, given round-robin by process: ADR-025's probes
ran in group 1, and WS-P9.2 found the count-up's leader in group 1 in some starts (D.3 says "one
group of its choosing"). The first three seconds' spread is not explained by the documentation (a
judgement: the ideal processors settling after the threads' first runs). Nothing in it spreads 63
workers for good: that is the runtime's to do.
*Amendment 2026-11-20 (item 9):* the slice's readings did not reproduce N2.1's: the default 63
ran over both groups, one to a core, from the first second of a 36 s run, with nothing set.

**3. The mechanism.**
- *A group, not a processor.* Each worker the session spawns is given, through its `JoinHandle`'s
  handle just after its creation (as a copy thread is placed, `ThreadPlacement::on_spawn`), the
  affinity of its whole group — every processor of that group the topology reads,
  `GetLogicalProcessorInformationEx` —, so that Windows still places it within the group. Worker 0
  is the session's own thread: it keeps its default affinity (setting it would need
  `GetCurrentThread`) and counts in the group it runs in when the workers are made
  (`current_processor`, D98). A call Windows refuses leaves that worker where Windows puts it, and
  is counted. The price of a hard group: a worker can no longer move to the other group when another
  process loads its own; at more workers than a group holds, the even split weighs more.
- *When* (`mt_platform::GroupSpread`). *Amended by D123 (item 11): a shipped build spreads at no
  count (`Never`); what follows is the measuring build's `processors` and `cores`.* As first built,
  only when the worker threads — the default
  pool's and a secondary pool's together — outnumber the processors of worker 0's group, on the
  administrator's machine `--workers 65` and above (`--workers 127`): where Windows' preference
  cannot hold anyway (`PastProcessors`). With N ≤ 64 workers, the default 63 among them, nothing is
  called and nothing changes. Under option (c) of item 5 the trigger is one group's *cores*
  (`PastCores`): from 33 workers on there, so that 63 spread 32 and 31, each group holding no more
  workers than cores. One group (macOS, Linux, a machine of at most 64 processors) or groups
  unknown (the topology's fallback): no spread under either rule.
- *One to a core where the topology allows* (option (c)): a group's mask, not its cores' first
  processors. Windows places the group's workers within it and prefers an idle core to an idle
  sibling (a judgement: the pages read do not say it); the readings read each processor's busy
  share to see it. A mask of the cores' first processors would force one to a core, and would leave
  the siblings unusable to a worker whose core another process takes: not built.
- *Which group, by index: proportional and interleaved.* Each group's share of the threads is
  proportional to its processors (largest remainders, worker 0's group first on a tie), and the
  indices are dealt by a smooth weighted round-robin from worker 0's group, so that every prefix of
  the workers is spread in proportion: 127 workers on 64 + 64 processors, 64 and 63; 80, 40 and 40;
  on 48 + 16, three to one. Considered and not built:
  - *fill* (worker 0's group up to its processors, then the next): at 80 it packs 64 onto 32 cores
    and puts 16 on the other 32 — the packing the spread is meant to end —, and a secondary pool,
    numbered last, lands in one group;
  - *by L3 slice* (D.3's order for the copy threads, a slice's 16 processors a worker): it takes
    Windows' choice within a group away, a busy slice cannot lend to an idle one, and no reading
    says the interpreter gains from an L3 of its own (work moves between workers by stealing over
    one shared heap). The readings may try it later.
- *`--secondary-pool N`* (ADR-011 H.1): its threads, numbered after the default pool's, count in the
  trigger and are dealt in the same interleave, so each pool spreads over the groups.
- *The reference executor* has one worker: nothing changes.
- *A measuring build, never shipped* (`worker-groups`): `MANYTALK_WORKER_GROUPS` names the rule
  in place of the build's — `processors` (as built), `cores` (option (c)'s: the readings' 63
  spread) or `none` (no group set at any count: at 127, Windows' own) — and a line on standard
  error reports the assignment.

**4. The copy threads** (ADR-032 B, D.3, D.6).
- *Under the parallel executor no copy thread copies at these counts.* A collection offers k − 1
  seats and wakes only the copy threads the stopped workers leave (`copy_threads_wanted`: k − 1
  less the stopped workers); the count-up's cap there is 63 (D.6: the cores and the 64 processors
  `available_parallelism` answers, less one), so with 63 or 127 workers every seat goes to a
  stopped worker and no copy thread is woken. A collection copies where the workers run: today in
  one group, on 32 cores' sibling pairs, reaching four of the eight L3 slices' links (D.2: 66 to 78
  GB/s each). Spread, the stopped workers sit in both groups and a collection reaches all eight:
  D.3's aim — the second group's bandwidth — met by the workers rather than by copy threads.
- *D.3's premise does not hold as built* (a finding, read in the code; recorded under ADR-032 D.3
  as built): under the parallel executor
  the copy threads are not woken (above), and under the reference executor — `run`'s default — no
  workers occupy either group. Under `compact`, the count-up's default, the knee of 8 or 16 that
  WS-P9.2 read in 46 of 48 starts places every copy thread in the leader's group (the leader's
  slice, then the next ones in the topology's order, the leader's group's four slices before the
  other's): the other group is reached by `spread` (round-robin over the eight slices) or a knee
  above 31.
- *The count-up's order*: unchanged. It runs before the image loads, before any worker exists,
  around the session thread's processor; the spread happens after it.
- *`compact` against `spread`*: both place copy threads, which serve the reference executor and runs
  with fewer workers than the knee. Neither meets spread workers — those exist from 65 workers on,
  more than any knee —, unless `--gc-threads` exceeds the workers. Nothing to change.
- *The knee*: counted as before (pinned copy threads, a cached scratch heap, an idle machine) and
  applied unchanged, but at 127 or 63 spread its k − 1 seats go to unpinned stopped workers in both
  groups instead of one, and at 127 the 127 − k workers without a seat wait at their safepoints
  first by spinning, on the copiers' siblings among others (B.4; WS-P9.2's proxy read pauses 0 to
  13 % longer with 63 − k waiting). Whether the knee's undercount on Windows (63 threads copy
  fastest, the knee is 8 or 16) costs more or less once spread is the readings' to show.

**5. The default worker count and the groups: the administrator's decision.** *Decided 2026-11-20
by the administrator's decision D123 (item 11): (a), with Windows' own placement at every count.*
Three options, one named setting (`WORKER_DEFAULT` in `crates/manytalk/src/session.rs`, a
`WorkerDefault`), (a) as built:

| | (a) one group's processors less one: 63, packed (today) | (b) all processors less one: 127, spread | (c) 63, spread over both groups |
|---|---|---|---|
| as built | `OneGroupPacked`: the spread past a group's processors (`--workers 65` on) | `AllGroupsSpread`: the count from `GetActiveProcessorCount` over every group, (a)'s rule | `OneGroupSpread`: (a)'s count, the spread past a group's cores (`--workers 33` on): 32 and 31, one to a core where the topology allows |
| gives | the count every Windows gate, soak and suite has run since 0.2.0; 1.45 ms of thread creation at a parallel start (ADR-025 S4) | the rule as `default_workers` states it (the processors less one), as on macOS and on the administrator's Linux machine, whose identical processor runs 127 by default; every core and its sibling | (a)'s count and thread cost; a core for each worker, so the packing's price won back; a collection under `--parallel` copies over both groups' eight L3 slices (item 4) |
| costs | the packing: ADR-025 V2 read 64 workers on one group's 32 cores at 1.15 to 1.36 times Windows' own placement, and k workers on k/2 cores at 1.13 to 1.76 times k cores' time; half the cores idle in a long run | 3.0 ms of thread creation (S4); a stop over 126 workers; 127 workers in every parallel soak and gate on Windows, a count no Windows gate has run (the Linux machine's have); V2's 127 against 63 read 0.96 to 1.17, the 1 ms futures faster, the allocating rows slower | the default's workers held in their groups (a busy group's cannot move); the siblings left to the system, 63 of 128 processors busy in a CPU-bound run; no reading of 63 spread exists yet |

What the readings would have to show:
- *(c) over (a)*: 63 spread faster than 63 packed on the §34.4 parallel rows and the parallel suite,
  with the copy's pauses (D92's pause number on rung 10's 1 GiB churn) no longer;
- *(b) over (c)*: 127 spread faster than 63 spread by more than its costs — the start's 1.5 ms more
  and the stop over 126 workers —, its pauses no longer: 127 adds at most the siblings' yield over
  (c) (1.03 on a streaming read there, ADR-032 D.1; the interpreter's, not read);
- (a) stays where neither holds.

*How the readings tell (c) from (b)*: both on one binary, back to back in the same holds, at
`w63-cores` and `w127-processors`: the throughput from set B's parallel rows and the suite, the
copy's pauses from `gc-log` on the 512 MiB and 1 GiB churn, at the count-up's knee and at
`--gc-threads 63` — the seats taken from both groups in each, with 63 − k workers waiting under (c)
against 127 − k under (b).

*Recommendation* (the slice's, not a decision): **(c)**, once the readings confirm it over (a): it
keeps the count every Windows gate has run and its thread cost and ends the packing, where the
evidence so far puts the gain (ADR-025 V2: packing at 1.15 to 1.36; 127 against 63 at 0.96 to
1.17; N2.1's 1.07× for 127 over 63). (b) only if 127 spread beats 63 spread by more than 5 % on the
parallel rows without longer pauses. Until the administrator decides, (a) as built. Each option is
the one line `WORKER_DEFAULT`; the tests `the_worker_default_options` (each option's count and
spread on 64 + 64) and `the_default_workers_follow_the_decision` are ready for any, and
`docs/use/cli.md`'s `--parallel` row, the CHANGELOG and this section follow the change.

**6. The readings** on the administrator's Windows machine, after WS-P10.2's Windows part, on the
slice's last commit (or main after its merge), built there from a `git archive`: the shipped build,
`--features worker-groups` and `--features worker-groups,gc-log`. The conditions, each through
`MANYTALK_WORKER_GROUPS` on the `worker-groups` build: `w63-processors` (a), `w63-cores` (c),
`w127-processors` (b's placement) and `w127-none` (Windows' own).
- *Data outside holds* (about 25 minutes with the builds): `cargo test -p mt-platform -p manytalk`
  there (the assignment, the Windows calls); N2.1's probe — a CPU-bound `parallelCollect:` for
  20 s, each group's busy share read once a second, and each processor's once, so that one worker a
  core shows — at the four conditions, with the build's own line on standard error (expected: 63 +
  0 after the first seconds, 32 + 31, 64 + 63, both groups busy).
- *H1* (planned 40 minutes): set B's parallel rows at the four conditions, at 63 and 127 workers:
  `family_costs --runs 3 --only scaling`, `sched_costs` (futures, subdivisions), `gc_costs --only
  rate`.
- *H2* (planned 45 minutes): the parallel suite three times at `w63-processors`, `w63-cores` and
  `w127-processors`; rung 10's 512 MiB and 1 GiB churn under `--parallel` at the same three, at the
  count-up's knee and at `--gc-threads 63`, five timed runs and three `gc-log` runs each (the copy's
  pauses).
- *H3* (40 minutes, only if H1 and H2 leave the decision open): rung 11's S, T1 to T5 and F1 at the
  same three.

The machine time: about 2 hours with the quiet starts (D55's 1 %), 2¾ hours with H3.

**7. Linux.** Nothing applies, and nothing is built: Linux has no processor groups (one affinity
set over every processor), `available_parallelism` answers 128 on the administrator's Linux machine,
whose default is therefore 127 workers already, and its scheduler spreads them over the cores
itself. Linux ships nothing (ADR-034's notes), and the assignment answers no spread for one group.

**8. What the slice built on the release machine** (Part 2, 2026-11-19; nothing run on Windows yet):
- `mt-platform`'s `groups` module: `assign_groups`, the pure assignment of item 3, and
  `GroupSpread` (`PastProcessors` as built, `PastCores` for option (c), `Never`), tested on every
  platform on groups of 64 and 64, 64 and 0, 48 and 16 and one group, a secondary pool's threads
  among them; `Topology::groups`, each group's mask, processors and cores from the topology's
  records; `WorkerPlacement`, whose `on_spawn` gives a worker its group through its handle on
  Windows and counts what Windows took and refused, nothing elsewhere; `active_processors`.
- `windows::set_group_affinity`, the second wrapper of `SetThreadGroupAffinity` (`pin_thread`
  calls it with one processor's bit); its Windows test gives a thread each group in turn and reads
  its processor back there (`a_thread_given_a_group_runs_in_it`), compiled for both Windows
  targets and run on the machine with the readings.
- `manytalk`'s session gives each spawned worker its group on Windows (`#[cfg(windows)]`, so
  macOS's and Linux's code is as it was); `WORKER_DEFAULT`, item 5's decision as one line, (a)
  until it is made; the measuring feature `worker-groups`.
- Documents: B.0's amendment, ADR-007's note, ADR-032 D.3's statement as built, ADR-028 M row 3b's
  status, `docs/use/cli.md`'s `--parallel` and `--workers` rows and the executors' paragraph, the
  variable and the feature, `docs/maintain/development.md`, `docs/understand/architecture.md` and a CHANGELOG line
  (`--workers 65` and above now spread on Windows, `--workers 127` among them).

**9. The readings on the administrator's Windows machine** (2026-11-20, 03:36 to 04:51; the
integrator's words of 03:18 and 03:30; data and holds as item 6 plans them, D55's 1 %). The slice's
commit 0493a4c7, built there from a `git archive` in target directories of their own: the shipped
build, `worker-groups` (every timed run) and `worker-groups,gc-log` (the copy's pauses), the image
by the shipped binary (byte for byte the one WS-P10.2 read the same night), the benches
`family_costs`, `sched_costs` and `gc_costs`. The conditions, each through `MANYTALK_WORKER_GROUPS`:
`w63-processors` (a), `w63-cores` (c), `w127-processors` (b's placement), `w127-none` (Windows'
own). `cargo test -p mt-platform -p manytalk` there first: 204 passed, none failed, 2 ignored, the
Windows group tests among them (`a_thread_given_a_group_runs_in_it`,
`a_pinned_thread_reads_its_processor_back_in_every_group`,
`this_machine_spreads_where_it_has_groups`).
Every hold took the work directory's `MEASURING` after 60 s below 1 %, `OocOn=false` read before
it: h0 03:36:29 to 03:41:45 (5.3 min, floor 0.055 %), h1 03:42:50 to 04:12:04 (29.2 min, 0.07 %),
h2 04:13:08 to 04:33:14 (20.1 min, 0.05 %), h3 04:34:18 to 04:51:19 (17.0 min, 0.09 %); none void,
nothing dropped or deferred; the driver's 40 runs none marked, the benches' 318 bracketed runs 2
repeated and 1 kept marked (one rung 10 round at `w127-processors`, a reading of 1.6 %). The build's
own line confirmed each condition in every run: `w63-cores` 32 and 31 workers given=62,
`w127-processors` 64 and 63 given=126, refused=0 throughout; (a) and `none` set nothing.

*The probe* (N2.1's, item 6: one fixed CPU-bound `parallelCollect:` of 88 200 items, G.5's body at
L = 100 000, sized so that (a) lasts about 36 s; each processor's and each group's busy share read
once a second, `NtQuerySystemInformation` and `GetSystemTimes` per group; two rounds, the second in
the reverse order; the steady state from the fourth second):

| condition | doit, s (two rounds) | group 0 / group 1 busy | processors busy (≥ 50 %) | cores with two / one busy sibling |
|---|---|---|---|---|
| `w63-processors` (a) | 35.94, 36.11 | 51.7 / 46.9 %, 48.8 / 49.8 % | 33 + 30, 31 + 32 | 1.8 / 59.4, 1.6 / 60.0 |
| `w63-cores` (c) | 35.90, 35.88 | 49.7 / 48.8 %, 49.8 / 48.8 % | 32 + 31, 32 + 31 | 0.4 / 62.5, 0.6 / 61.9 |
| `w127-processors` | 34.03, 33.64 | 100.0 / 98.6 %, 99.9 / 98.6 % | 64 + 63 | 63.4 / 0.6, 63.6 / 0.4 |
| `w127-none` | 33.83, 33.88 | 99.1 / 99.5 %, 99.1 / 99.4 % | 64 + 64 | 64 / 0, 64 / 0 |

**Windows did not pack the default 63 workers**: from the first second to the last, with nothing
set, they ran over both groups, one to a core on about 60 of the 64 cores — what (c) sets by hand.
N2.1's reading of 2026-11-01 (95 to 97 % in group 0 from the fourth second) did not come back in
four runs of 36 s. Why it differs is not read; two candidates, neither verified: Process Lasso's
ProBalance, on during N2.1 and off since the administrator's D57 (2026-11-02), and Windows updates
since. 127 workers did the work in 33.6 to 34.0 s against 35.9 to 36.1 (1.06×): the siblings'
yield for the interpreter on this loop, as N2.1's 1.07×.

*H1, set B's parallel rows* (`family_costs --only scaling`, `sched_costs --only
futures,subdivisions`, `gc_costs --only rate`, `--runs 3`; the four conditions in two rounds, the
second in the reverse order; the median of the two rounds, whose ranges stayed within 2 % on the
rows above 200 ms): the geometric mean of each bench's rows at 63 or 127 workers, against
`w63-processors`:

| bench (rows) | `w63-processors` | `w63-cores` | `w127-processors` | `w127-none` |
|---|---:|---:|---:|---:|
| `family_costs` scaling (9) | 1 | 0.996 | 1.009 | 1.023 |
| `sched_costs` futures, subdivisions (4) | 1 | 1.035 | 1.041 | 1.005 |
| `gc_costs` rate (2) | 1 | 1.068 | 1.129 | 1.057 |
| all 15 | 1 | 1.015 | 1.033 | 1.023 |

The rows that move: the futures demo at 10 µs (540 ms; spread 626 and 641, `w127-none` 547), the
allocating futures (604 ms; 675 and 699, `none` 619), the scaling's 100 µs bodies inside a
transaction at window 0 (910 ms; 979 and 974, `none` 916) slower where the workers are held in their
groups; the scaling's window-16 rows faster (10 µs: 238 ms; 224 and 215, `none` 245).

*H2, the parallel suite* (`manytalk test --workers N`, three times each, rotated; 1872 tests, 1742
passed, 130 skipped, none failed in every run): `w63-processors` 36.10 s (36.06 to 36.22),
`w63-cores` 37.08 s (36.92 to 37.20; 1.027×), `w127-processors` 37.99 s (37.77 to 38.09; 1.052×).
*Rung 10's churn* under `--parallel`, five timed runs and three `gc-log` runs a cell (the pause
number, ms, WS-P9.2's definition: the loop's longest pause, or the one requested after the loop
where the loop collects none, marked †):

| condition | 512 MiB, the count-up (knee 8 in most runs) | 512 MiB, `--gc-threads 63` | 1 GiB, the count-up | 1 GiB, `--gc-threads 63` |
|---|---:|---:|---:|---:|
| `w63-processors` | 30.35 | 12.22 | 63.60 | 17.97 † |
| `w63-cores` | 30.53 | 12.15 | 65.72 | 18.21 † |
| `w127-processors` | 53.32 | 14.26 | 100.17 | 22.63 † |

The spread changes no pause at 63 workers; at 127 every pause is longer, at the knee by 1.6 to 1.75
times (the 127 − k workers waiting at their safepoints, B.4), at 63 copy threads by 1.17 to 1.26.

*H3, rung 11* (medians of three timed runs, ms; `w63-cores`, `w127-processors` against (a)): S
36 192, 1.027, 1.052; T1 12 437, 1.030, 1.031; T2 8 406, 1.011, 1.020; T3 2 646, 1.004, 1.010; T4
2 826, 1.032, 1.023; T5 2 430, 1.015, 1.028; F1 549, 0.999, 1.009.

*Item 5's test.* **(c) over (a): not met.** 63 spread is no faster than 63 as Windows places them:
1.015 times over set B's rows, 1.027 on the suite, 1.00 to 1.03 on rung 11, the pauses alike —
because the packing (a)'s costs named did not occur. **(b) over (c): not met.** 127 spread is
slower than either 63: 1.033 and 1.018 times over set B, 1.052 and 1.025 on the suite, its pauses
longer; it gains 6 % only on the probe's pure loop. And where 127 workers do run, the hard group
gives nothing over Windows' own placement: 1.010 times it over set B (the futures rows 1.13 and
1.17, the window-16 rows 0.88 and 0.89), equal on the probe.

*Recommendation* (the slice's, not a decision): **(a), the default as built**: 63 workers, which
Windows places over both groups itself. A question beside it for the administrator: the build's
spread past one group's processors (`--workers 65` and above) is backed by no reading — at 127 it
was not faster than Windows' own placement and slower on the futures rows —, so the slice would set
(a)'s rule to `none` (Windows' own at any count, one line: `WorkerDefault::spread`), the mechanism
kept for the measuring build and a later machine; as built until the administrator says so (item
11: decided so). Dropped: nothing (H3 ran, inside its plan). Left on the machine: see item 10.

**10. The review of 0493a4c7 and its reruns** (2026-11-20; merge after four minor fixes, no major).
Taken, each a commit of its own: m1 — `this_machine_spreads_where_it_has_groups` asserts on several
groups what the session's `on_spawn` does (127 spread, worker 1 counted given, its processor read
back in its group); m2 — ADR-032 D.3's amendment and `placement.rs` (the workers placed by group
from 65 on, never pinned); m3 — ADR-007's note (no `unsafe` block added: seven before and after);
m4 — the roadmap's row; n2, n3, n7, n8 as wording. Stated, not changed:
- n1: worker 0's group is the one its processor lies in when the workers are made, not the
  process's primary group; on unequal groups whether a count spreads may then differ by start
  (harmless on 64 + 64, where both groups hold 64).
- n4: some tests are weak — the worker-0 share fix of `assign_groups` changes no count the tests
  can see, a one-processor mask would pass the group test, `default_workers` is tested against its
  own expression; m1's test now covers the call itself.
- n5: a group's mask is the system's processors, not the process's allowed set; under a restricted
  affinity a call may be refused (counted, never fatal). Read: under `start /affinity 0xFF` 127
  workers were given their groups, none refused (worker 0 in group 1).
- n6: one topology read more at each parallel start on Windows, negligible beside the 63 threads'
  creation.

The reruns there at the fixed tip 8114f56c, after the holds (04:52 to 05:01): `cargo test -p
mt-platform -p manytalk` 204 passed, none failed, 2 ignored, the new test among them; the reviewer's
three `worker-groups` runs — `processors` at `--workers 127` 64 and 63, given=126, refused=0;
`cores` under `--parallel` 32 and 31, given=62; `processors` under `--parallel` spread=false — and
the optional n5 run above. Left on the machine: nothing (the work directory removed, its toolchain
override unset, no process).

**11. The decision D123 and the build after it** (the administrator, 2026-11-20 07:3x, recorded by
the integrator): "(a) Keep 63 (Recommended)", and for the workers past one processor group
"Windows' own placement (Recommended)". So:
- the default stays one group's processors less one (`WORKER_DEFAULT` = `OneGroupPacked`, 63 on
  the administrator's machine);
- shipped builds leave the workers' placement to Windows at every count, `--workers 65` and above
  included: `WorkerDefault::spread` answers `GroupSpread::Never` under (a), and the session's
  placement (`WorkerPlacement::new`, `on_spawn`, `worker_group_spread`) compiles under
  `all(windows, feature = "worker-groups")` alone, so that no shipped build calls
  `SetThreadGroupAffinity` for a worker; the copy threads' placement (ADR-032 D.3) is unchanged;
- the measuring build `worker-groups` keeps the mechanism: `MANYTALK_WORKER_GROUPS` names
  `processors`, `cores` or `none`, unset it places none, and its line on standard error reports;
- the tests: `the_shipped_default_never_spreads` pins (a)'s rule (no spread at 2 to 4 096 workers
  over two groups of 64), `the_worker_default_options` reads the three options' rules, and the
  two-group test `this_machine_spreads_where_it_has_groups` exercises the mechanism itself;
- options (b) and (c) stay in `WorkerDefault`, not chosen; ADR-032 D.3's amendment, ADR-028 M row
  3b, `docs/use/cli.md`, `docs/maintain/development.md`, `docs/understand/architecture.md`, the CHANGELOG and the roadmap's
  row say so. The Windows tests of this build wait for a window on the administrator's machine.

## Amendment (ADR-033 slice WS-FC3: the frozen region's reservation, 2026-11-24; built by WS-FC2)

ADR-033 H.9 reserves the frozen code region beyond its load's words, so that a re-form's fold-in
can grow it (the administrator's decision D136). On macOS and Linux slice WS-FC3 maps four times
the load's selected words, at least 64 MiB, of address space (`frozen::region::reservation_words`),
whose pages a re-form touches as it fills them and gives back above the region's new top. B.6's
arm on Windows — the reservation committed as the load fills it and as each re-form adds to it,
counted once in the commit charge (D124, D125) — is slice WS-FC2's, which adapts to this bound
(ADR-033 H.4: whichever merges second). *Built by slice WS-FC2 (2026-11-25; B.6's amendment of
that date, ADR-033's notes of the slice)* on WS-FC3's bound, unchanged.

## Amendment (ADR-036 slice WS-J2a: the JIT's code region on Windows, 2026-12-04)

ADR-036 C.3 and C.4 give the JIT executable memory on Windows by dual mapping, and slice WS-J2a
builds it in `mt-platform`'s `code_region.rs` under `cfg(windows)`, as B.0 asks: seven `kernel32`
functions declared with `raw-dylib`, as B.1's are (no import library, both architectures) —
`GetCurrentProcess` and `GetProcessMitigationPolicy` (`ProcessDynamicCodePolicy`: a process whose
Arbitrary Code Guard prohibits dynamic code is refused, as is error 1655 from any call),
`CreateFileMappingW` (`PAGE_EXECUTE_READWRITE | SEC_COMMIT`, backed by the paging file),
`MapViewOfFileEx` (a writable and an executable view), `CloseHandle`, `FlushInstructionCache` and
`UnmapViewOfFile` —, not `VirtualAlloc2` and `MapViewOfFile3`, whose placement is not needed; a
test declares `SetProcessMitigationPolicy` too, to turn the guard on in a child process of its
own and see the region refused. The
section is charged to the commit limit whole when made: the code budget and a page, 64 MiB by
default (`MANYTALK_JIT_CODE_BUDGET`). *Amended by slice WS-K80* (ADR-036 A.4 as amended, the
administrator's decision D185): the section is `SEC_RESERVE`'s, the limit's size (1 GiB by default,
`--jit-code-limit`), and its pages are committed as the region grows — `VirtualAlloc` (an eighth
function) with `MEM_COMMIT` on the writable view (`PAGE_READWRITE`) and on the executable one
(`PAGE_EXECUTE_READ`), never decommitted —, so that the commit charge is the region's size and a
page, 64 MiB at first, at most the limit; a refused commitment (the commit limit) leaves the region
its size, full, under the payback rule. The region with its trampolines stays below 4 GiB, the
unwind table's 32-bit offsets (`--jit-code-limit` at most 4095M). Compiled for Windows and
reviewed by reading, run there by slice WS-K80W (ADR-036's notes of slice WS-K80): a page
committed through one view is the section's, and a growth is charged to the system's commit
charge by its size, not to the process's private bytes (the section's pages are shared). Windows
on arm64 compiles the arm and refuses the region
(ADR-036 B.9). The heap's reservation arm gains `Reservation::carved_address`, the address of its
bump pointer as an integer, for the JIT's view (ADR-036 B.7). macOS's and Linux's builds are
unchanged: the JIT runs there as before. The protection-change fallback (C.3's second way) is
recorded, not built, unless the dual mapping fails at the first visit (ADR-036's notes of the
slice). *Slice WS-J2b (2026-12-04; the review of b404578b):* on x86-64 the region registers its
unwind data — the trampolines' frames and compiled code at the entry's depth — with two more
`kernel32` functions, `RtlAddFunctionTable` and `RtlDeleteFunctionTable` (exported by kernel32
and forwarded to ntdll, declared with `raw-dylib` as the others, x86-64 alone), so that Windows'
stack walks, crash reports and debuggers pass through compiled code; a test of `mt-jit` declares
`RtlCaptureContext`, `RtlLookupFunctionEntry` and `RtlVirtualUnwind`, the unwinder's walk that
debuggers and Rust's backtraces use, to see a walk from a helper reach the test
(`RtlCaptureStackBackTrace` walks code in images alone and stops at the region). The dual mapping
worked at the first visit, so the protection change stays unbuilt (ADR-036's notes of slice
WS-J2b).

## Amendment (D187: thin LTO and the standard library's atomics, 2026-12-11)

The administrator's decision D187 put `lto = "thin"` in the release profile (ADR-027's amendment
of the same day; slice WS-K84). What it changes for the atomics, measured, not assumed (slice
WS-PF5's symbol-by-symbol comparison of the Windows x86-64 builds; WS-K84's probes on arm64):

- **The workspace's code**: the atomics compiled into it — its own, and the standard library's
  generic and `#[inline]` ones instantiated there, the `Atomic*` methods at its call sites — follow
  the build's target features, LTO or not: `casal` and `ldaddal` under A.4's `+lse`.
- **The standard library's own functions** (`Once`, thread parking, its locks and channels, its
  internal `Arc`s) keep their own attributes under thin LTO: for `aarch64-pc-windows-msvc` the
  target's baseline, load-exclusive/store-exclusive, with `+lse` as without (a thin `+lse` build of
  a probe for the target, its objects kept with `-C save-temps`: `Once::call`, `park_timeout` and
  the `RwLock`'s contended path read `ldaxr`, `ldxr`, `stxr` and `stlxr`, the probe's own call site
  `casal` and `ldaddal`); WS-PF5 read the same on x86-64, the standard library's functions alike
  at every level of the x86-64 baseline. So the ARM64 build runs both kinds, as before D187, and
  D.4's probe sees both; point 8 covers the standard library's.
- **macOS, D.4's run** (point 5): there `-lse,-rcpc` under thin LTO does reach the standard
  library's own functions — the release binary has no LSE instruction left (`ldaxr` 935, `stlxr`
  3 005), where the build without LTO kept the precompiled library's 20 `casal` and 1 `ldaddal`,
  and the probe's `Once::call` and `park_timeout` read load-exclusive/store-exclusive with thin LTO
  and LSE without. The run covers more than before on macOS; it says nothing new of the Windows
  build's standard library.

A.4's paragraph and D.4's points 4, 5 and 8 say so. The development, test and `optimised`
profiles, without LTO, keep the precompiled library on every target.

## Amendment (The x86-64 baseline measured (WS-PF5; D188), 2026-12-13)

A.1's binary is built for Rust's default x86-64 baseline (SSE2): nothing in the repository sets
`target-cpu` or detects features at run time. The administrator asked what x86-64-v2 or v3 would
gain, with v4 and the JIT, and approved one measurement; slice WS-PF5 took it on the administrator's
Windows machine (2026-12-11/12), and the administrator kept the baseline (D188).

- **The arms**: release builds with thin LTO (D187) at `-C target-cpu=x86-64-v2`, `-v3`, `-v4` and
  without, each at layouts L0 and L1 (ADR-026), `+crt-static` and the stack size of A.4 carried in
  `RUSTFLAGS`, which replaces `.cargo/config.toml`'s flags. One image, byte-equal. The build took
  41.5 to 42.2 s at every level; the binary grew by 0.3 % (v2), 2.1 % (v3) and 1.2 % (v4).
- **What the levels compile**: v2 adds 23 `popcnt` in the collector and an inline `roundsd` for
  `f64::trunc`; v3 adds about 78 000 VEX instructions, `ymm` registers and BMI1/BMI2; v4 adds `zmm`
  and mask registers. The interpreter's step keeps its code (VEX forms); the collector's copy and
  the re-form's marking gain vector code. The standard library's own functions keep the target's
  baseline at every level (the D187 amendment above). L1 moves little on the MSVC link, so v2,
  which changes 28 instructions outside the mutator, served as the control for placement.
- **Timed** (D55's floor below 1 %, five rounds, the arms alternating; the ratio to v1 at L0 / L1):

  | Row | v2 | v3 | v4 |
  |---|---|---|---|
  | Interpreter rows, geometric mean | 1.004 / 0.999 | 0.981 / 0.981 | 0.991 / 0.981 |
  | One worker, the interpreter | 1.009 / 1.006 | 0.997 / 0.994 | 0.999 / 1.001 |
  | 10 µs, 15 workers, window 0, the interpreter | 1.002 / 1.000 | 1.035 / 1.044 | 1.047 / 1.042 |
  | 15 workers with the JIT, geometric mean | 1.007 / 1.016 | 1.010 / 0.991 | 0.996 / 0.992 |
  | The image suite, `--parallel --jit on` | 1.014 / 1.020 | 1.006 / 1.005 | 1.006 / 1.007 |
  | The verifying form at 15 workers | | 0.991 / 0.982 | |

  The collector's pauses (100 MB and 1 GB heaps, 1, 4 and 15 workers) stayed within, the copy bound
  by memory, not by instructions; placement alone moved single rows by 2 to 3 %.
- **The JIT** emits its own x86-64 code at the baseline whatever the build's level. Of the features
  a level or detection at run time would give it, flag-free shifts need a count register its
  templates never use, the multiply without a flag loses the overflow test, and one masking
  sequence of the barrier could save under 0.2 % of the suite. Its gaps are templates the baseline
  allows: `bitShift:`, `bitAnd:` and the like (443 000 calls in the suite, none in the scaling
  rows) and a `highBit` primitive.
- **Not chosen**: v3 as the baseline (it would exclude supported Windows 11 machines without AVX2
  for a mixed result), v4 (Intel's client processors have no AVX-512), a dispatch at run time per
  kernel, several builds in the archive, and feature detection in the JIT. A profile that shows a
  kernel that vectorizes reopens the question; the transaction row above, slowed by v3 and by fat
  LTO alike, wants a look before any such trial.
