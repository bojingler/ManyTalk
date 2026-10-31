# ADR-024: The Windows version — x86_64 shipped and verified, ARM64 kept compiling

Status: Proposed (2026-10-31). Written in a design round of milestone M8's round 3 by the owner's
decision D48, beside slices WS-C9.1 (the corpus review) and WS-L1.5, neither of which touches the
platform code; nothing of it is built before the owner decides its five questions ("Open
questions" at the end). It decides the targets and the toolchain, the platform layer — every
difference between macOS and Windows that the code meets, each answered by the smallest change
that keeps macOS as it is —, how the scripts and gates run on Windows, what the owner's machine
must provide and when, what "verified" means for 0.2.0 and what "ensure as much as possible
(without having tested)" means for ARM64, the release's second archive, and the slices. Date:
2026-10-31. Spec: §30.4 (external entropy is an external-effect interface), §30.1 (effect
categories), §27.1 (blocking native service on a separately bounded facility), §29 (one heap, one
tracing domain), §34 and §34.4 (the stages; performance validation); ADR-007 (dependencies and
`unsafe`), ADR-008 (loopback, the session token), ADR-011 A.2 (the shared heap's reservation, the
workers), ADR-021 G and J.1 (the archive, `--open`, the quickstart, the release gate), ADR-022 L.6,
L.7 and M (round 3, the shared files, the release); roadmap decisions D37 (question 15, the
unsigned archive), D39 (the checks bind the release machine), D45, D48 and D49.

## Context

**The owner's decision (D48, 2026-10-31).** After round 2's report: "Please earmark still for
version 0.2.0: 1. a code review of the corpus with regard to a Level 0 optimization and 2. a
Windows version/port." And the same day: "Regarding the windows port: I will provide access to a
x86_64 machine. Just tell me when the time comes. For the time beeing, we do not provide binaries
for Win11 ARM64, but should ensure as much as possible (without having tested) that the Windows
version will also compile and run on ARM64."

So **ManyTalk 0.2.0 ships a Windows version for x86_64** beside the macOS one, verified on a machine
the owner provides when the port needs it — the integrator asks the owner for access at that time,
and nobody handles a password: access is the owner's to set up —; **ARM64 Windows gets no
binaries**, but the code is kept compiling for it, and running as far as can be ensured without a
test. 0.2.0's cut, P2.3's baseline and the release gate over 1000 seeds wait for the port (ADR-022
L.6 as amended by D48; D49 kept the Level 0 flag, so round 3 follows L.6's kept branch).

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
   Smalltalk frame), but the parser and the compiler recurse in Rust, so a nesting that macOS
   compiles may overflow on Windows. The worker threads have Rust's 2 MiB on both platforms.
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
    installed with the owner's consent; no linking, no Windows toolchain):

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
    inline assembly. A cross-check proves that every `#[cfg(windows)]` and `#[cfg(not(unix))]` arm
    compiles and lints; it proves nothing of linking or running.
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
memory model is ARM64's — so x86_64's stronger ordering hides nothing the suites have not met on
ARM64 (D.4 says what that covers and what it does not).

## Decision

### A. Targets and toolchain

**A.1 Shipped: `x86_64-pc-windows-msvc`.** The Windows archive's binary (E.1), built on the
owner's machine from the release commit. The supported platform is **Windows 11 on x86_64**.
Windows 10, the floor of Rust's Windows targets, is neither tested nor claimed: it left
Microsoft's support in October 2025.

**A.2 Kept compiling: `aarch64-pc-windows-msvc`, no binary.** Compiled and linted from the Mac by
every `scripts/check.sh` (A.5) and linked on the owner's machine at each verification (D.4); no
archive, and no claim beyond "builds from source; not tested". The x86_64 archive run under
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
# ADR-024 A.4: Windows (MSVC) builds only; macOS reads nothing of it.
[target.'cfg(all(windows, target_env = "msvc"))']
rustflags = ["-C", "target-feature=+crt-static", "-C", "link-arg=/STACK:8388608"]
```

`+crt-static` links the C runtime into `manytalk.exe`, so the archive runs on a Windows 11 without
the Visual C++ Redistributable (Context, item 9), which the archive's smoke test checks through the
executable's imports (E.1); `/STACK:8388608` gives the main thread the 8 MiB macOS gives it (item
8), so what compiles and runs under the reference executor on macOS has the same room on Windows.
Cargo ignores the table when `RUSTFLAGS` is set: `scripts/quickstart-check.sh` already unsets it,
and `scripts/package.sh` refuses to build on Windows with it set. Alternative: a build script in
`crates/manytalk` passing the linker argument — it cannot make the runtime static (a target
feature of every crate) and would add a build step to macOS.

**A.5 The compile gate on the Mac.** `scripts/check.sh` gains a step after its clippy steps: for
each of the two targets, `cargo clippy --workspace --all-targets --target <t> -- -D warnings`,
with the default features and again with `--all-features` (an arm under `cfg(not(feature = …))`
compiles only without the feature), and `cargo doc --workspace --no-deps --target
x86_64-pc-windows-msvc` with `-D warnings` (the Windows-only items' documentation; the two targets
compile the same items). A target that is not installed fails the step with the line that installs
both (`rustup target add x86_64-pc-windows-msvc aarch64-pc-windows-msvc`), a prerequisite of
contributors that `CONTRIBUTING.md` and the development guide name, not of users. Cost: four to
six seconds per command on this Mac with the dependencies built (item 14), about a minute cold.
`rust-toolchain.toml` does not list the targets: rustup would then download both standard
libraries onto every machine that builds ManyTalk, the quickstart's clean machine and every user's
included, for a check only contributors run. The step runs on the Windows machine too.

**A.6 What the gate cannot see**, and who sees it: linking and running (the owner's machine, D),
and code that a later change puts behind `target_arch` — D.4's rule keeps both arms of every such
`cfg` compiled by A.5.

### B. The platform layer

**B.0 The rule.** Every change below is an item or an arm under `#[cfg(windows)]` beside the
existing code, or a Windows arm of a script, so that macOS compiles and runs what it does today:
its outputs, the suites' counts, the archive and the image — byte for byte, P1.5's check — stay as
they are (the release binary's bytes may differ, since line numbers move in edited files and panic
locations carry them). The platform's foreign calls stay in one module of a crate that may hold
`unsafe` (question 1).

**B.1 The entropy source** (item 2; §30.4). `mt_net::entropy::fill` gains a `#[cfg(windows)]` arm
that calls `ProcessPrng` in `bcryptprimitives.dll` — on Windows 10 and later "the primary
interface to the user-mode per-processor PRNGs", which the standard library already imports for
its hash keys, so the executable gains no DLL. It is declared with `#[link(name =
"bcryptprimitives", kind = "raw-dylib")]` (no import library needed, the same on both
architectures) in a new module, `mt_net::windows`, the one place of `mt-net` that may hold
`unsafe` (ADR-007's amendment, question 1); the call carries its `// SAFETY:` comment (the pointer
and the length are a live `&mut [u8]`'s), and a FALSE, which Windows documents as impossible from
Windows 10 on, becomes `NetErrorKind::Io` — never a weaker source. The `#[cfg(not(unix))]` arm
keeps refusing every other platform. Alternatives: `getrandom` 0.3 — already in `Cargo.lock` for
the tests, without dependencies on Windows, making the same call — as a Windows-only normal
dependency of `mt-net`, the first third-party normal dependency, which ADR-007 ties to a `cargo
deny` configuration, for ten lines, and which would not answer B.2; `std::random`, still
nightly-only in Rust 1.99; keys of `RandomState`, which are no documented entropy source.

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
its command line for as long as it runs (on macOS `open` hands it over by an Apple event) — the
terminal's own trust domain still (ADR-021 G.4), and `--open` stays off by default. Alternatives:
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
(`source_file`'s directory test), a name holding `:` (an alternate data stream) is no package or
class name, and a reserved device name (`CON`, `NUL`) under the verbatim root names a file, not the
device. `fileWrite`'s rename over the target (`mt-net`'s `pool.rs`, `write_file`) gains a
`#[cfg(windows)]` retry, at most ten tries over a second while the rename is refused as
`PermissionDenied`: Windows refuses to replace a file another process holds open, and real-time
scanning holds a freshly written one for a moment. Tests: the Unix-only symbolic-link test of
`sources.rs` gains a Windows twin with a junction (`cmd /c mklink /J`, which needs no privilege),
and `host.rs` a test of a `/`-joined path under a verbatim root; both compile on the Mac (A.5) and
run on the machine. Alternative: hand the image the root without the verbatim prefix (`C:\…`,
where `/` separates) — the image's paths and the canonical root would then differ in their
prefix's kind, and `strip_prefix` and `starts_with` would fail in three more places.

**B.6 The heap's reservation** (item 7; ADR-011 A.2). On Windows a semispace reserves its words
with `VirtualAlloc(MEM_RESERVE)` and commits them ahead of use: `Space::acquire` — the one place
fresh words are carved off a space, for allocation chunks and for the collector's copy chunks —
keeps a committed mark, and a carve whose end would pass it first commits the pages
(`VirtualAlloc(MEM_COMMIT)`) up to that end and a step of 16 MiB beyond, then takes its words by
the compare-and-swap it takes today; a commit that fails answers `None` before anything is carved,
as a carve beyond the reservation does, so the allocator's and the collector's existing paths take
it. Two workers' overlapping commits are harmless (committing a committed page changes nothing),
and no word is touched before its page is committed. `Space::over`, the loader's from-space,
keeps its plain allocation. The words are reached through the same `[AtomicU64]` slice — a
Windows reservation type dereferences to it and is freed with `VirtualFree` —, so no access path
changes, and macOS keeps `zeroed_words`' `Vec`, whose lazy mapping is the contract its comment
states. `mt-heap` may already hold `unsafe`: the reservation, its slice and its commits join
ADR-007's list of its `unsafe` items, each with its `// SAFETY:` comment. The cost is one atomic
load per carve (a chunk, never an object) and on Windows a system call per 16 MiB. Verified by
`mt-heap`'s tests and `MANYTALK_GC_STRESS` on the machine, and by a `manytalk run`'s commit charge
there (its private bytes in tens of megabytes, not 4 GiB). Alternatives: a smaller reservation on
Windows (a 512 MiB semispace would still charge 1 GiB per heap and refuse `gc_costs`' 1 GB
heaps); fewer test threads on Windows (`RUST_TEST_THREADS`), which hides the charge from `cargo
test` and leaves every `manytalk` process at 4 GiB.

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

**B.9 The console and the command line** (item 15). One change: `manytalk run`'s Transcript echo
(`host.rs`, `transcript_write`) writes the image's bytes as they are, and a Windows console refuses
bytes that are not UTF-8 — the standard library answers an error, which the echo ignores, so the
text would vanish —; on Windows the echo replaces what is not UTF-8 with U+FFFD before it writes
(`String::from_utf8_lossy`), so nothing is lost. The documents say that the README's quickstart
lines run as written in PowerShell (single quotes keep `'3 + 4'` one argument; a Smalltalk string
inside one doubles its quotes, `'Transcript show: ''hi'''`) and in Git Bash, not in `cmd.exe`,
whose quotes are double; and that output written to a console shows any text, while output that
PowerShell captures or pipes is decoded with `[Console]::OutputEncoding`, the console's code page
unless it is set to UTF-8.

**B.10 Ctrl-C, the stop and the background** (items 3, 15): no change beyond B.2. Ctrl-C ends the
process at once, as a signal does on macOS (the console's handler; exit status `0xC000013A`); a
`stop` line or the end of a piped input stops it cleanly; a server started from a script keeps
serving with its input at `NUL` (`< NUL` in `cmd`, `< /dev/null` in Git Bash, which hands over
`NUL`), and the documents give PowerShell's form once WS-N2.1 has tried it.

**B.11 Loopback, the firewall and the token** (ADR-008): no change. The listener binds `127.0.0.1`
only, which Windows Defender Firewall does not ask about — its prompt is for listeners that other
machines could reach —, and WS-N2.1 confirms that `serve` raises none. The session token is printed
once and stored nowhere, so there is no token file whose permissions Windows would have to guard,
and SECURITY.md's trust boundary, the user account, is the same on both platforms.

**B.12 A socket write's timeout** (found while reading; §27.1's pool). `mt-net`'s pool writes in
slices of 25 ms (`WAIT_SLICE`; `pool.rs`, `Shared::write`) and retries a slice that timed out,
counting what each `write` reported. A POSIX `send` that times out reports the bytes it took; a
blocking Windows `send` that times out fails after taking an unknown part of them — Microsoft's
documentation of `SO_SNDTIMEO` calls the connection "in an indeterminate state" —, so a retry could
send bytes twice when a browser stops reading for 25 ms under a large answer. On Windows the write
therefore takes the operation's remaining time as its one timeout, without slices — closing the
handle and the pool's shutdown already shut the socket down, which wakes a blocked `send` (`close`,
`close_all`) —, and a send that times out fails the operation with `TimedOut` and shuts the
connection's sending side down, never retried and never answering a count it cannot know. The
corpus's one writer, `NetSocket >> write:`, already takes a short write for the connection's
failure (`NetError`), so the image behaves alike on both platforms; the `netWrite` row of
`corpus/Web-Server/PRIMITIVES.md` says that on Windows a timeout fails instead of answering fewer
bytes, and `crates/mt-net/tests/sync_net.rs`' flood test, which expects the short count, gains a
Windows arm. Rejected: non-blocking writes polled as `accept` is — a socket's mode is shared by its
reader and its writer, so a concurrent read would turn into a poll. Reads keep their slices: the
documentation says the same of a receive that times out, but such a receive has handed the caller
nothing to count, and polling with `set_read_timeout` is how Windows programs commonly wait on a
socket; `crates/manytalk/tests/serve.rs` and the browser legs exercise it on the machine, and
should it fail there, reads take the single timeout too, which closing a handle already
interrupts.

**B.13 Floating point** (found while reading): `Float >> exp`, `ln`, `sin`, `cos` and `arcTan` call
the platform's math library (`crates/mt-interp/src/primitives/numbers.rs`), and so does
`raisedTo:` with a fractional exponent (`Number >> raisedTo:`, through `ln` and `exp`), so a result
may differ from macOS's in its last bit. No test asserts such a result today, and the image would
show one only if the boot computed such a value (D.1, item 4).

**B.14 The executable's name** (item 12): the tests, benches and scripts that name the binary use
`std::env::consts::EXE_SUFFIX`, or `.exe` in a Windows arm; `lookup.rs` copies it as
`manytalk.exe` there.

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

- *The gates' step runner* (`limit_pl` in the five gate scripts: a perl fork with `setpgrp`,
  `alarm` and a `kill` of the group; `/usr/bin/time -l` for the peak): under Git Bash a native
  program's descendants — cargo's test binaries, `manytalk`, Python, the browser — are not in the
  MSYS process group, so a limit would leave them running, and there is no `/usr/bin/time`.
- *`scripts/package.sh`*: `--no-mac-metadata` and the ownership flags are bsdtar's (Git Bash's GNU
  tar refuses them), `shasum` may be absent, `uname -s` names the platform `MINGW64_NT-…`, and the
  binary is `manytalk.exe`.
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
5. **The baseline check**: off macOS, `baseline_check.py` names the machine from its processor and
   core count (`PROCESSOR_IDENTIFIER`, `os.cpu_count()`), "not the release machine (D39)", and reads
   the CPU usage as the benches do (F.3).
6. **Python 3.15 or later**, answering as `python3` (35 lines of the seven scripts call it by that
   name), on the machine (D.2).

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

### D. Verification on the owner's machine

**D.1 What "verified" means for 0.2.0** — on the owner's x86_64 machine, at the release candidate
the macOS gate runs on:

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
5. The archive's executable imports no Visual C++ runtime (E.1); and if the owner's edition has
   Windows Sandbox, the archive's smoke test passes inside one — a clean Windows without Visual
   Studio or Rust —, which the owner starts at the desktop with item 7.
6. ARM64: a release build of `manytalk` for `aarch64-pc-windows-msvc` links on the machine with
   Visual Studio's ARM64 build tools, and the executable's header names ARM64 (D.4); nothing runs.
7. The owner's ten minutes at the desktop, which an SSH session cannot do: `serve --open` opens the
   default browser on the tools; a method saved in the browser under `serve --sources-dir` lands in
   its Tonel file; the archive downloaded through a browser behaves as E.2's documents say; `serve`
   raises no firewall prompt; a `run --eval` that prints non-ASCII text shows it correctly in
   Windows Terminal.

A finding in items 1 to 6 is fixed before the cut — as a Windows arm (B.0) — and its step run
again; a finding in item 7 is fixed or documented as the owner decides.

**D.2 What the machine must provide, and when.** The owner said: "Just tell me when the time
comes." What to prepare:

| Need | What |
|---|---|
| Windows | Windows 11 on x86_64, a current feature update (24H2 or later); Pro or higher for D.1's sandbox (optional) |
| Processor | 8 or more hardware threads (the parallel soaks run on cores − 1 workers) |
| Memory | 16 GB for the build and the suites; for the release gate's exit tests about 64 GB free, their peak resident size on the release machine (`docs/conformance.md`) — with less, they are left out on Windows (question 3) |
| Disk | 60 GB free for the debug, release and fault-injection builds; a Dev Drive, or a Defender exclusion for the work directory, if the owner allows (real-time scanning slows a build) |
| Installed by the owner (administrator rights; an agent never elevates) | Git for Windows (Git Bash); Visual Studio Build Tools 2022 or later with "Desktop development with C++" and the MSVC ARM64 build tools component; rustup (`rustup-init.exe`, default host `x86_64-pc-windows-msvc`) and `rustup target add aarch64-pc-windows-msvc`; Python 3.15 or later answering as `python3` in Git Bash and PowerShell; Microsoft Edge (Windows' own), Google Chrome optional |
| Access | Windows' OpenSSH Server, an account and a key (D.3; question 4) |
| Network | reachable from the integrator's Mac over SSH; outbound HTTPS to crates.io and static.rust-lang.org |
| Unattended runs | the machine stays awake through a gate (its power settings) |

And when — each time the integrator writes to the owner first:

1. **Now**: the preparation above, so that the first visit starts the day slices WS-N1.1 to N1.3
   have merged (G).
2. **The first visit** (WS-N2.1): about one working day with the machine reachable, mostly builds
   and suites the agent runs; fixes follow on the Mac, and a short second visit confirms them.
3. **The release gate on the candidate**: one night unattended — three to six hours at 1000 seeds
   on a desktop x86_64 against 1 h 44 min on the 16-core release machine, an estimate that the
   first visit's rehearsal replaces with a number —, and the owner's ten minutes (D.1, item 7).
4. **The archive at the tag**: about 15 minutes.

**D.3 How the agent reaches the machine** (question 4). SSH with a key: the owner enables Windows'
OpenSSH Server (an optional feature), creates or names a standard (not an administrator) account
for the work, installs the integrator's public key in that account's `.ssh\authorized_keys`, and
lets the Mac reach its port 22 — the local network, or a tunnel or VPN of the owner's choice. The
owner revokes the access by deleting the key's line. No agent types, stores or sends a password. The
private repository travels as a `git bundle` of the candidate, copied with `scp` — no GitHub
credential on the machine —, and the clean-clone check clones from it
(`scripts/quickstart-check.sh --repo <bundle>`). The agent works in one directory of that account
(`%USERPROFILE%\manytalk-verify`), starts and stops only its own processes (by exact process id;
`tools/proctree.py` stops a whole tree, C.2), never touches the owner's other files or processes,
leaves nothing running, redacts every `token=` in a log before it leaves the machine, and copies
back only logs and the archive with its `.sha256`. A long run lives in its SSH session: a dropped
connection ends it and the run starts again — or, if the owner allows, it runs as a scheduled task
of that account. Alternatives: a remote desktop session (which an agent cannot use from here), or a
written runbook the owner runs, returning the logs (a round trip per finding).

**D.4 ARM64: "ensure as much as possible (without having tested)".** Six things, none of them a
run:

1. **The compile gate** (A.5): every `check.sh` compiles and lints every crate, test, bench and
   feature for `aarch64-pc-windows-msvc` with warnings as errors.
2. **No architecture-specific code**: none today (item 14); a change that adds a
   `cfg(target_arch)` keeps both arms compiled by A.5 and names them in its ADR (`CONTRIBUTING.md`'s
   rule from WS-N1.1 on).
3. **ARM64's memory model is exercised on macOS**: every test, soak, litmus test and model check
   runs on Apple Silicon, whose processors implement the same ARMv8 memory model as Windows' ARM64
   processors, so an ordering that x86_64's stronger model would hide is met there — whatever the
   suites have found of that kind they found on ARM64.
4. **The OS layer is exercised on x86_64 Windows**: the standard library's Windows code (threads,
   `WaitOnAddress` parks, slim reader/writer locks, condition variables, sockets, files, the
   console) is the same on both Windows architectures, and so is every arm of B.
5. **A release build linked for ARM64** on the owner's machine at each verification (D.1, item 6):
   link errors are found, and the header names the machine.
6. **Rust's own guarantee**: `aarch64-pc-windows-msvc` is Tier 1, so the compiler's test suite runs
   on it for every change of the compiler and the standard library.

What stays untested is the combination: ARM64 code generation for Windows (its calling convention,
its unwinding), the timing of Windows' scheduler on ARM64 processors, and their behaviour under
the soaks. Getting-started says so: "builds from source; not tested". And the x86_64 archive run
under Windows on ARM's x64 emulation is not supported: the emulator's default multi-core setting
trades x86's memory ordering for speed, while the x86_64 binary relies on the hardware's ordering
for its acquire and release accesses (plain moves on x86_64); a Windows on ARM user builds from
source instead.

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
usually runs; with Smart App Control on, Windows may refuse an unsigned program outright. The
README's Windows lines, the counterpart of its Gatekeeper note: check the digest first
(`Get-FileHash .\manytalk-0.2.0-windows-x86_64.zip -Algorithm SHA256` against the `.sha256`), then
`Unblock-File` the zip before extracting it.

**E.3 The release gate per platform.** macOS: as today, on the release machine (ADR-021 J.1,
ADR-022 K.4 and M: steps 0 to 9 over 1000 seeds, step 5's checks binding, D39). Windows: the same
script on the owner's machine over the seeds question 3 decides, on the same candidate commit,
step 5 information only and every other step binding; its summary recorded beside the macOS run's
in `docs/conformance.md` ("The release gate"). Both pass before the owner accepts ADR-022, ADR-023
and this record as built (D49); each archive is then built again on the tagged commit on its own
platform, and both go to the GitHub release with their `.sha256` files.

**E.4 Versions.** `manytalk.exe --version` prints the macOS line, `manytalk 0.2.0 (image format 1,
bytecode 2, runtime layout 10)`: the image format is the same on both platforms (64-bit
little-endian words), and D.1's item 4 checks that the two images are the same bytes.

**E.5 The documents**, each written by the slice whose facts it states (G):

- `README.md`: the quickstart's prerequisites name Windows 11 on x86_64 beside macOS and say that
  the block runs as written in PowerShell and Git Bash (B.9); "The release archive" gains the
  Windows archive with E.2's lines.
- `docs/getting-started.md`: section 1's Windows prerequisites (Git for Windows, the Build Tools,
  rustup, Python 3.15), the shells' quoting (B.9), `serve`'s stop and background (B.10), `--open`,
  the console's encoding, ARM64 "builds from source; not tested" and the emulated archive not
  supported (D.4).
- `SECURITY.md`: the Windows archive (unsigned, SmartScreen, `Unblock-File` after the digest),
  `--open`'s Windows line (B.3), `NUL` beside `/dev/null` (B.2); "Supported versions" unchanged —
  0.2.x, on both platforms.
- `CONTRIBUTING.md`: the two Windows targets of `check.sh` (A.5), the release built on two
  platforms (E.3), D.4's rule for `target_arch`.
- `docs/development.md`: the prerequisites (the targets; on Windows D.2's list), the commands'
  Windows forms where they differ, the release gate's Windows run.
- `docs/architecture.md`: a paragraph on the platform layer (`mt_net::windows`, the host's
  separator, the heap's reservation).
- `CHANGELOG.md`: the Windows version under 0.2.0's Added.

### F. Performance

**F.1 No §34.4 check binds on Windows.** D39 binds the three regression checks to the release
machine — the baseline is that machine's numbers —, and the owner's machine is another processor,
another scheduler and another timer; `tools/baseline_check.py` already passes on any other machine
with "not the release machine (D39)". A regression on Windows shows as a failure of the suites or
as a user's report, not as a check; the soaks' per-test budget (`--test-budget`) still bounds a
pathological slowdown.

**F.2 The baseline as information** (question 5). Once, after the release gate on the candidate,
in one hold of at most 60 minutes on the quiet machine: the regression rows (`family_costs --only
scaling --runs 3`), the futures demo (`sched_costs --only futures`) and the flag's hand-off and
kernels (`level0_costs --only handoff,kernels --runs 3`) — published as data in a section of
`crates/mt-conformance/benches/RESULTS.md` whose heading does not name the baseline, as WS-P1.5's
did, so step 5 keeps reading the release machine's. It tells a Windows user what to expect, and it
shows the platform's wake costs, which restricted Level 0's 15 µs floor, set on macOS, assumes.

**F.3 The benches on Windows**: `support/image.rs` names `manytalk.exe`; `support/mod.rs` reads the
machine's CPU usage with `typeperf "\Processor(_Total)\% Processor Time" -si 2 -sc 2` (Windows'
own; the second sample, as with `top`), so the quiet rule and the brackets hold there, the
processor's name from `PROCESSOR_IDENTIFIER` and the core count from the standard library; there
is no load average, and the header says so. Small changes to WS-P's files (ADR-022 L.7).

### G. Slices, rounds and the order

**G.1 The stream letter is `WS-N`** — the native platforms: the Windows version now, Linux when the
roadmap's M10 takes it.

**G.2 WS-N1.1 — the platform layer and the compile gate** (size M, on the Mac). Files:
`crates/mt-net/src/windows.rs` (new), `entropy.rs`, `pool.rs` (`write_file`'s retry, B.5; the
write's timeout, B.12) and `lib.rs` (its documentation); `crates/manytalk/src/serve.rs` (B.2,
B.3), `host.rs` (B.5; the Transcript echo, B.9) and `output.rs` (the rustdoc of B.4); the Rust
tests of C.1 (`crates/manytalk/tests/lookup.rs`, `serve.rs` and `test_cmd.rs`, `mt-boot`'s
`plan.rs` test, `mt-net`'s `sources.rs` test and `tests/sync_net.rs`) and B.5's Windows tests;
`.cargo/config.toml` (A.4) and `.gitattributes` (B.7), both new; ADR-007's amendment; the rows of
E.5 that this slice's facts settle (CONTRIBUTING's targets and rule, the development guide's
prerequisites, the architecture's paragraph). `scripts/check.sh`'s step (A.5), `cli.rs`'s help
(B.15) and the `netWrite` row of `corpus/Web-Server/PRIMITIVES.md` (B.12) go in separate commits,
to WS-D8's file, to the integrator and to WS-E's file. It verifies on the Mac: `check.sh` green
with A.5's step for both targets (the warning gone); macOS unchanged (B.0) — both suites' counts,
the image's SHA-256 against main's, `package.sh`'s listing —; `git add --renormalize .` changing
nothing.

**G.3 WS-N1.2 — the scripts and tools** (size M, on the Mac). Files: `tools/proctree.py`,
`tools/package_zip.py` and `tools/pe_imports.py` (new, with their tests in `tools/tests/`); the
Windows branches of the five gate scripts' step runners, of `scripts/package.sh` (E.1) and of
`scripts/quickstart-check.sh`; `tools/quickstart_check.py`, `tools/browser_check.py`,
`tools/browser_legs.py` and `tools/baseline_check.py` (C.2), the tools that write text and the
tools' tests (C.1, B.7); the benches' `support/` (F.3); and, should the machine have less than
64 GB free (question 3), the stage-6 gate's switch that leaves the exit tests out and names them.
The scripts and tools are WS-D8's and `browser_check.py` WS-E9's (ADR-022 L.7), the benches
WS-P's; no slice of those streams runs in round 3, and each change goes in a separate commit named
in the report. It verifies on the Mac: the tools' tests and the gates' stub tests
(`test_release_gate.py`, `test_stage7_gate.py`, `test_package.py`) passing as before, the Windows
branches' command lines through the platform override, `release-gate.sh --dry-run` and the
stage-7 gate over 10 seeds as before.

**G.4 WS-N1.3 — the heap's reservation on Windows** (size S, on the Mac). Files:
`crates/mt-heap/src/space.rs` (B.6: the reservation type, `acquire`'s commit), `lib.rs` (the
documentation of `HeapConfig::max_words`), Windows-only unit tests of the reservation, ADR-007's
list and a note in ADR-011 A.2. `mt-heap` is WS-A's (in M8 WS-A12.3's and WS-W's), and WS-L1.5 may
touch it in round 3: N1.3 rebases on L1.5 if both change `space.rs`. It verifies on the Mac
`mt-heap`'s tests and clippy for both targets, and on the machine (N2.1) the commit charge and
`cargo test --workspace` at the default thread count.

**G.5 WS-N2.1 — the first visit: verification and fixes** (size M, on the owner's machine), after
N1.1 to N1.3 have merged: D.1's items 1 to 6 at a rehearsal size (the release gate over 100 seeds;
the candidate's run is E.3's), B.6's commit charge, B.8's timer probe, the images compared, the
ARM64 link; every finding fixed on the Mac as a Windows arm (B.0) and confirmed on the machine; the
documents of E.5 that need the machine — the README's Windows lines, getting-started's Windows
forms, SECURITY.md's Windows lines — in separate commits to WS-H2's files; its notes in this
record.

**G.6 The integrator's steps** (ADR-022 L.6 as amended): the release candidate once WS-C9.1,
WS-L1.5 and WS-N2.1 have merged; P2.3's baseline on it (macOS); the release gate on both platforms
(E.3) and F.2's hold if question 5 says so; the owner's acceptance of ADR-022, ADR-023 and this
record as built; the tag `v0.2.0`; both archives built on the tag and attached.

**G.7 Shared files**: ADR-022 L.7 stays as it is — `cli.rs` the integrator's, `scripts/*` and
`tools/*` WS-D8's, `browser_check.py` WS-E9's, the benches WS-P's, `docs/*` WS-H2's, every change to
another stream's file a separate commit. WS-N's own files are the new ones (`mt_net::windows`,
`.cargo/config.toml`, `.gitattributes`, `tools/proctree.py`, `tools/package_zip.py`,
`tools/pe_imports.py`) and the Windows arms it adds. No slice of WS-N changes the corpus's code —
one row of `corpus/Web-Server/PRIMITIVES.md` is its only file there —, so WS-C9.1 and WS-N do not
meet.

**G.8 The order against 0.2.0's cut.** N1.1, N1.2 and N1.3 start now, beside WS-C9.1 and WS-L1.5;
N2.1 starts when the three have merged and the owner's machine is ready (D.2); the candidate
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
  reservation, a socket write's timeout and the timer's tick —; everything else is the same code,
  and the host's separator, standard input's kind and the browser launch are the CLI's.
- `unsafe` gains a Windows-only module in `mt-net` (question 1), and `mt-heap`'s list a
  Windows-only item.
- Each release needs the owner's machine twice: the gate on the candidate, the archive at the tag.
- The gates keep one text; their Windows arms run only when the Windows machine runs them, so drift
  between releases is found at the next verification, not at the commit that caused it.

## Alternatives

- *The GNU targets* (A.3): no Build Tools to install, but no Tier 1 ARM64 target and not the
  platform's own debugging and profiling tools.
- *`getrandom` for the entropy* (B.1, question 1): a third-party normal dependency for ten lines,
  with ADR-007's `cargo deny`, and standard input's kind would still need a foreign call.
- *Standard input classified without a foreign call* (B.2): every non-terminal input ignored, so
  the tools could no longer stop their servers cleanly.
- *The image handed a root without the verbatim prefix* (B.5): the prefixes' kinds would differ,
  and three more places of the host and of `mt_net::sources` would need changing.
- *Non-blocking socket writes polled* (B.12): a socket's mode is shared by its reader and its
  writer.
- *A smaller reservation, or fewer test threads, on Windows* (B.6): either keeps charging commit for
  memory nobody touches, and the first refuses the largest heaps the benches measure.
- *PowerShell twins of the scripts* (C.3): two texts kept in step by hand. *One Python port of the
  gates*: the most robust process handling and one text, but about 1 450 lines of bash rewritten
  and the macOS gate re-verified days before the cut — a later record's, if Windows becomes a
  platform people develop on.
- *The two targets in `rust-toolchain.toml`* (A.5): every machine that builds ManyTalk would
  download both standard libraries.
- *A hosted Windows CI* (GitHub Actions): the owner chose their own machine; hosted Windows runners
  would bill the private repository's minutes, and GitHub's hosted Windows ARM64 runners serve
  public repositories — an option, for x86_64 and ARM64 alike, once the repository is public
  (D37, question 7).
- *Signing* (E.2, question 2).

## Amendments to earlier ADRs

Pointers, each written by the slice that builds it:

- ADR-007: the `unsafe` rule's Windows-only module of `mt-net` (question 1; WS-N1.1), and the
  Windows reservation in `mt-heap`'s list (WS-N1.3); no normal dependency is added, so "Auditing"
  is unchanged.
- ADR-011 A.2: the reservation committed ahead of use on Windows (WS-N1.3).
- ADR-021 G.1 (the second archive), G.4 (the browser launch on Windows), G.5 (the quickstart's
  block through PowerShell on Windows) and J.1 (the release gate per platform): notes by WS-N1.2
  and WS-N2.1.
- ADR-022 L.6 and M (the release's two archives and the order of round 3): a note at WS-N2.1's
  merge.
- ADR-008: none — the protocol and the security model are unchanged, and SECURITY.md's lines (E.5)
  say how they look on Windows.

## Open questions (defaults apply until decided)

The owner's:

1. **`unsafe` for the platform's foreign calls** (B.1, B.2, B.6; ADR-007). Default: a module
   `mt_net::windows`, compiled only for Windows, may hold `unsafe` for two foreign functions —
   `ProcessPrng`, the entropy without which `serve` cannot make its token, and `GetFileType`,
   standard input's kind —, each call with its `// SAFETY:` comment; and `mt-heap`, which may hold
   `unsafe` already, adds the Windows reservation to its list. Alternatives: `getrandom` 0.3 as a
   Windows-only normal dependency of `mt-net` for the entropy (ADR-007's first third-party normal
   dependency, with a `cargo deny` configuration) and standard input classified less exactly
   (B.2's alternative); or the two foreign calls in `mt-core` or `mt-heap`, the crates already
   allowed `unsafe`, which would give a core or heap crate an entropy and console duty it does not
   have.
2. **Signing** (E.2). Default: unsigned, as the macOS archive is (D37, question 15), with the digest
   and `Unblock-File` in the README. Alternative: Authenticode — a code-signing certificate in the
   owner's or their company's name (a yearly cost and an identity check; or Microsoft's hosted
   signing service where its eligibility rules admit the owner), the signature made on the owner's
   machine at the tag, which no gate can test; a signature alone does not give SmartScreen's
   reputation at once either.
3. **What "verified" means for 0.2.0 on Windows** (D.1, E.3). Default: the release gate over 1000
   seeds on the owner's machine on the candidate — every step but step 5's checks, information
   there (D39) —, as the second macOS machine did before 0.1.0 (WS-P1.5), with D.1's items 4 to 7;
   it needs a night unattended, and its exit tests need about 64 GB of memory free (58 to 66 GB at
   their peak on the release machine): on a machine with less, those tests — the transactional
   memory's stress tests, free of the platform and run on macOS — are left out on Windows and named
   in the summary. Alternative: 100 seeds, the rehearsal size every M8 slice used.
4. **Access to the machine** (D.3). Default: SSH with a key installed by the owner for a standard
   account, the repository as a `git bundle`, the key a dedicated pair that the integrator
   generates on the Mac for this purpose alone (the owner installs its public half and revokes it
   by deleting the line). Alternatives: a key the owner provides; no remote access — the owner runs
   a written runbook and returns the logs.
5. **The baseline on Windows as information** (F.2). Default: yes, once on the candidate after the
   gate, one hold of at most 60 minutes, published as data and binding nothing. Alternative: none
   for 0.2.0.

Choices open to the owner's taste without changing the design: the archive's name
(`windows-x86_64`, or Microsoft's `x64`), the stream letter `WS-N`, Edge as the browser legs'
default on Windows.

