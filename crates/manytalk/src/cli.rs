//! Argument parsing (hand-written, ADR-007: no dependencies) and the commands.
//!
//! Exit codes: 0 success, 1 the command ran and failed (compile errors, a mismatch, an
//! unreadable image, an unhandled exception), 2 usage error, an image without an entry point,
//! or a command that is not implemented yet, 141 the reader of standard output or standard error
//! went away before the command finished printing (`manytalk inspect <image> | head`; the status a
//! shell reports for a process `SIGPIPE` stopped, slice WS-K7, [`crate::output`]).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use std::time::Duration;

use mt_boot::{
    BootOptions, BootPlan, EntryPoint, entry_point_of, inspect_image, meta_is_compatible,
    plan_roots, read_header,
};
use mt_core::layout::RUNTIME_LAYOUT_VERSION;
use mt_interp::{Level0Form, PrimitiveRegistry};

use crate::fixpoint::FixpointArgs;
use crate::paste::{Word, command_line};
use crate::project::{ProjectArgs, ResolvedProject};
use crate::run::RunArgs;
use crate::serve::ServeArgs;
use crate::session::{ExecutorMode, RuntimeOptions, primitive_effects, primitive_registry};
use crate::test::TestArgs;

/// The general help text. Its first line names the release series from the crate's version
/// (`ManyTalk 0.11` for `0.11.0`, ADR-021 G.2), so that it never goes stale.
pub const USAGE: &str = concat!(
    "\
manytalk — a parallel Smalltalk (ManyTalk ",
    env!("CARGO_PKG_VERSION_MAJOR"),
    ".",
    env!("CARGO_PKG_VERSION_MINOR"),
    ": build, inspect, verify, run, test and serve images)

Usage: manytalk [runtime options] <command> [args]

To begin: manytalk serve --open, and the page docs/learn/01-the-first-expression.md

Commands:
  new <path>                      make the folder of a new project of your own
  build <corpus-dir> -o <image>   compile the corpus into an image
  build <corpus-dir> <root>... -o <image>
                                  compile the kernel's corpus and an application's sources roots
                                  into one image
  build --project <dir> [--kernel <dir>]
                                  build an application project's image, <dir>/build/<name>.mtimage
  inspect <image>                 describe an image
  inspect <corpus-dir>            list the packages with their temporaries and class-variables
                                  policies
  convert <dir> [--in-place | --out <dir>] [--to-classic] [--initialised]
                                  convert classic temporaries and class-side variables to the
                                  defaults of ManyTalk (or back)
  lint <corpus-dir> [--fix]       report redundant or unknown capture-plan names, keyword-per-facet
                                  plan selectors and boundary captures, and classes and packages
                                  without a comment and code-modification primitives declared
                                  outside the kernel's
  verify <corpus-dir> [<root>...] <image> [--fixpoint [--package <name>]]
                                  recompile the corpus and compare with the image; with --fixpoint,
                                  run the in-image compiler's bootstrap fixpoint over the whole
                                  corpus, or over one package
  verify --project <dir> [--kernel <dir>] [<image>]
                                  the same for an application project's image, over both roots
  run --eval <expression>         evaluate an expression against the kernel image
  run [--image <image>] [<image>] run an image's entry point
  run --project <dir>             evaluate what #run of the project's project.st says
  test [--image <image>] [--filter <text>]... [--coverage -o <file>] [--seed <n> | --seeds <a>..<b>]
                                  run the image's SUnit tests, one process per test and seed
  serve [--image <image>] [--port <n>] [--assets-dir <dir>] [--sources-dir <dir>] [--open]
        [--token-file <file>] [--mcp [--mcp-token-file <file>] [--mcp-tools all|read]
        [--watch on|off] [--approval call|task] [--approve-in any|browser] [--writer <name>]]
                                  serve the browser tools on 127.0.0.1 and print their URL;
                                  with --mcp also the MCP endpoint at /mcp
  run, test, serve and lint --project <dir> [--kernel <dir>]
                                  the same over an application project: run, test and serve build
                                  its image afresh first; serve lets the browser write its sources
                                  alone, test runs its tests, lint reports its findings
  mcp [--project <dir> [--kernel <dir>] | --image <image>] [--web-port <n>] [--token-file <file>]
      [--open] [--browser on|off] [--trace-file <file>] [--mcp-tools all|read] [--watch on|off]
      [--approval call|task] [--approve-in any|browser] [--writer <name>] [--list-tools]
                                  serve the image's MCP endpoint over standard input and output,
                                  for Claude Code or another MCP client
  mcp header (--token-file <file> | --port <n>)
                                  print the Authorization header of a manytalk serve --mcp, for a
                                  client's headers helper
  pack                            build a parcel (not implemented yet)
  version                         print the version and the image format, bytecode and runtime
                                  layout versions this build expects (also --version, -V)
  help [command]                  print this text, or the help of one command

Runtime options (before or after the command): for run, test, serve and verify --fixpoint, whose
session they configure; any other command refuses them (a usage error)
  --reference               the deterministic reference executor: one worker, and every scheduling
                            decision drawn from the seed, so that the order of the processes
                            repeats; no compiled code. The default of `test`, `mcp` and `verify`
  --parallel                the parallel executor: cores − 1 worker threads over the shared heap, at
                            least one, the real clock, another order in every run; with compiled
                            code (--jit). The default of `run` and `serve`
  --workers <n>             the parallel executor with <n> worker threads (the calling thread is
                            one of them; 1 runs the parallel scheduler on one thread)
  --seed <n>                the seed of every scheduling decision of the reference executor (default
                            1). `run` and `serve` take the reference executor for it, unless
                            --parallel or --workers is given too, where it decides nothing
  --seeds <a>..<b>          `test` alone: run each selected test once per seed and aggregate
  --timeout <seconds>       `test` alone: wall-clock limit of one test (none by default in
                            reference mode, whose deadlock detection is structural; 10 s in
                            parallel mode)
  --band-weights <a>,<b>,<c>
                            weighted round-robin weights of the low, normal and high band
                            (default 1,4,16)
  --ledger-children <n>     admission-ledger capacity for child records (default 65536)
  --ledger-endpoints <n>    admission-ledger capacity for endpoint records (default 16384)
  --ledger-actors <n>       admission-ledger capacity for actor records: the actors that exist at
                            once (default 4096; a terminated actor's record is reclaimed once
                            nothing refers to it)
  --ledger-leases <n>       admission-ledger capacity for lease records: the borrows and allocation
                            leases alive at once (default 16384)
  --ledger-aggregates <n>   admission-ledger capacity for scope records with their aggregates: the
                            task scopes, parallel collections and reductions alive at once (default
                            4096)
  --mailbox-capacity <n>    the default capacity of a mailbox spawned without one, which admits by
                            rejecting (default 1024; an actor declares capacity: #unbounded to be
                            bounded by the ledger alone)
  --secondary-pool <n>      configure the secondary pool (`Task execute:on: #secondary`):
                            under the parallel executor <n> worker threads of its own beside
                            the default pool's; the reference executor's one worker serves both
  --orec-stripes <n>        the size of the striped orec table of the shared locations outside
                            `SharedStorage` cells and `var` bindings: a power of two between 16 and
                            268435456 (default 262144 = 2^18, 2 MiB; `run`, `test`, `serve`)
  --speculation-window <n>  how many positions past a closed-child family's frontier may run ahead
                            inside a transaction as candidates (`run`, `test`, `serve`; default 16);
                            0 runs every member after its predecessors
  --level0                  run restricted Level 0, off by default: a send of a pure method may run
                            as a speculative attempt on a helper worker (`run`, `test`, `serve`,
                            `verify --fixpoint`; not `build`); also
                            `--level0=restricted`; the answers are the flag-off answers,
                            `RuntimeDiagnostics levelZero` counts the attempts
  --level0=broad            run broader Level 0, off by default:
                            restricted Level 0 whose continuation runs on past stores as
                            segments, released or recovered at resolution, for the same
                            commands; no other value of --level0 is accepted
  --heap-limit <size>       the heap's ceiling, its memory over both semispaces, a positive integer
                            with K, M or G (powers of 1024; 64M, 2G; below 4096G); by default a
                            quarter of physical memory: the collection threshold adapts to keep
                            pauses near 2.5 % of the time, at most the ceiling less the compaction's
                            side tables, about 0.98 of it (half of it under --gc-compact never), and
                            what still does not fit after a collection there is the existing
                            out-of-memory (`run`, `test`, `serve`, `verify --fixpoint`; not
                            `build`); a ceiling below the image and its side tables, about 1.02
                            times the image (twice it under never), or more than the system grants,
                            is a usage error
  --heap-fixed <size>       hold the heap at <size> instead (64M, 2G; below 2048G): the threshold
                            stays there, counted from the last copy's top, and allocation may occupy
                            no more (the same commands); not with --heap-limit
  --gc-threads <n>          copy each collection with <n> threads, the stopped workers first, then
                            copy threads of the heap's own (`run`, `test`, `serve`, `verify
                            --fixpoint`; not `build`); 1 the serial setting; default
                            MANYTALK_GC_THREADS, else a count-up at every start (at most 100 ms)
                            chooses the most threads and the volume one thread copies alone; one
                            thread under --reference with --level0 (a seed repeats). The count-up
                            counts the machine as it finds it and nothing counts again: on a busy
                            machine give <n> (or MANYTALK_GC_THREADS), which skips the count-up;
                            from about half a GiB live, give the cores less one
  --gc-placement <name>     where the copy threads go: compact (fill an L3 slice, then the next),
                            spread (one core of each slice in turn) or none; on macOS compact and
                            spread set their QoS class; default MANYTALK_GC_PLACEMENT, else compact
                            with the count-up, else spread
  --gc-compact <when>       which full collections compact the heap in place instead of copying it
                            (the same commands): auto, those whose copy would not fit under the
                            ceiling, so that a live set up to about 0.98 of --heap-limit runs;
                            never; or always (every full and requested one; an image's save still
                            copies); default MANYTALK_GC_COMPACT, else auto
  --gc-frozen-code <on|off> lay the image's code out at the load in a region of its own that no
                            collection copies or traces — its methods and blocks, their literals,
                            the Symbols and the completed values (the same commands and `mcp`; not
                            `build`); default MANYTALK_GC_FROZEN_CODE, else on
  --low-latency             engage the process-local young space, off by default (the same commands
                            and `mcp`; not `build`): each process allocates its short-lived objects
                            locally and collects them without stopping the others, every reference
                            store testing whether it publishes one — under every executor,
                            interpreted and compiled; every collection of the heap, a copy or a
                            compaction, takes the local spaces; without it the stores are as before;
                            not with --level0 (either form)
  --jit <on|off>            run bytecodes as compiled code between sends (the same commands and
                            `mcp`): on by default under the parallel executor (`run`, `serve`,
                            --parallel, --workers), off the opt-out; the reference executor runs no
                            compiled code, and `--jit on` with it is an error;
                            compiled for arm64 on macOS, x86-64 on Windows and Linux, inside a
                            transaction's attempt too, elsewhere interpreted; a notice that the JIT
                            is off where --jit on or MANYTALK_JIT=on asked for it and there is none;
                            beside --level0 (either form) nothing compiled, no code region and no
                            notice, --jit on included; default MANYTALK_JIT, else on
  --jit-code-limit <size>   the size the JIT's code region grows up to (the same commands and
                            `mcp`): it starts at 64M; full, it is flushed at once when most of its
                            code is dead, doubles when the code it refused shows the working set
                            does not fit, else is flushed once its code paid for itself; K, M or G
                            from 16K to 1024G (on Windows 4095M); default MANYTALK_JIT_CODE_LIMIT,
                            else 1G
  --method-cache-sets <n>   the sets of each worker's method cache, 64 bytes each, fixed for the
                            session (the same commands and `mcp`): a power of two between 64 and
                            65536; default MANYTALK_METHOD_CACHE_SETS, else a set per 8 of the
                            image's methods, from 1024 to 16384, resized as code loads
"
);

/// What `manytalk` alone says after its error: where to begin, and where the commands are. The general
/// help would push both off the screen.
pub const BEGIN: &str = "\
To begin: manytalk serve --open, and the page docs/learn/01-the-first-expression.md
All commands: manytalk help
";

/// The Windows build's runtime option `--zeroed-semispaces` in the general help, printed after
/// [`USAGE`]'s runtime options (ADR-027 B.2, the owner's decision D62): the option is in the
/// Windows build's grammar and help alone (D69 question 3 (a)), so the Mac's text stays as it is.
#[cfg(windows)]
pub const ZEROED_SEMISPACES_USAGE: &str = concat!(
    "  --zeroed-semispaces       the heap's two semispaces as zeroed allocations, which Windows\n",
    "                            commits at once: the ceiling's commit per process from its start,\n",
    "                            at most 2G, each semispace half of it, so that the live set it\n",
    "                            holds stays below half the ceiling, where by default the heap\n",
    "                            commits as it fills (`run`,\n",
    "                            `test`, `serve`, `verify --fixpoint`; not `build`)\n",
);

/// Help of `manytalk build`.
pub const BUILD_USAGE: &str = "\
Usage: manytalk build <corpus-dir> [<root>...] -o <image> [options]
       manytalk build --project <dir> [--kernel <dir>] [-o <image>] [options]

Reads the Tonel packages under <corpus-dir>, compiles every method, lowers the result into a heap,
runs the in-image boot phase (`Smalltalk bootstrap` in the privileged shared-region process) and the
work it left to quiescence, and writes the image with its idle actors. Compile errors are reported
as file:line:column: message and no image is written; a failing boot fails the build with its
report, and so does an actor that is not idle or holds a region an image cannot carry. Primitive
effect categories come from this binary's primitive table. No runtime option applies: one given
before the command or after it is a usage error. The image is written to a temporary file beside
<image> and renamed over it, so that no reader loads half an image.

Several roots: one is the kernel's corpus, the root that defines the class Object, and every other
an application's sources root, in any order; their packages are ordered together by their
requirements, the kernel's first, and a package name or a method two roots define is an error. The
boot initialises the kernel's classes alone; the application's methods are installed and its
classes' class-side initialize sent after it, in ordinary processes (the load step). The image's
corpus hash covers every root.

With --project <dir> the roots are the kernel's corpus — --kernel <dir>, else corpus/ in the working
directory or next to the executable — and the sources root its project.st names (src by default),
and the image is <dir>/build/<name>.mtimage unless -o names another. The expression of #run in
project.st is compiled into the image, which manytalk run <image> then runs; one that does not
compile is an error, with its line in project.st.

Options:
  -o, --output <image>       the image file to write (required without --project)
  --project <dir>            build the application project at <dir>
  --kernel <dir>             the kernel's corpus for --project
  --no-sources               do not keep method sources in the image
  --no-boot                  skip the boot phase (a pre-boot image, for tests of the boot)
  --salt <n>                 hash salt of the image (decimal or 0x hex)
  --id-key <n>               object-ID bijection key (decimal or 0x hex)
  --extra-global <name>      declare a global defined outside the corpus (repeatable)
";

/// Help of `manytalk inspect`.
pub const INSPECT_USAGE: &str = "\
Usage: manytalk inspect <image>
       manytalk inspect <corpus-dir>

With a corpus directory: the packages in load order with their temporaries policy (`#temporaries :
#immutable | #classic`), classes, methods and requirements.

Prints the header (format, bytecode and layout versions, salt, corpus hash, flags), the entry point
(what manytalk run <image> runs: #run of the project it was built from, or none), the segments, the
counts of classes, methods, symbols, globals, objects and descriptors, the value-domain state, which
well-known classes the image has, how many of the primitives its methods declare this binary
implements, and how many of its methods restricted Level 0's static candidacy summary lets speculate
by their bytecode (`speculable methods: N of M`).
";

/// Help of `manytalk verify`.
pub const VERIFY_USAGE: &str = "\
Usage: manytalk verify <corpus-dir> [<root>...] <image>
                      [--fixpoint [--package <name>] [runtime options]]
       manytalk verify --project <dir> [--kernel <dir>] [<image>] [--fixpoint ...]

Recompiles the corpus and compares its content hash, the bytecode version and the runtime layout
version with the image header. Exit status 1 on any mismatch. With several roots — the kernel's
corpus and an application's sources roots, in any order — or with --project (the kernel's corpus and
the project's sources root; the image <dir>/build/<name>.mtimage unless one is named), the hash is
over every root's packages in their load order, the kernel's first, so the check proves the kernel's
sources and the application's. With --project also #run of project.st is compared with the image's
entry point.

With --fixpoint the bootstrap fixpoint follows: the image is loaded and the in-image compiler
(Kernel-Compiler) recompiles every method whose source the image carries — of every class of the
image, package by package, or of the classes of the package named by --package —, comparing each
model slot by slot with the installed method — header, bytecodes, temporaries, literals (Floats by
IEEE bit pattern, bindings and classes by identity, blocks with their manifests), pragmas — and
reports one line per difference, `Class>>selector: <what>: image <x>, recompiled <y>`, with both
disassemblies, then the summary `fixpoint: N methods, M blocks, D differences` and the wall time.
Exit status 1 on a difference, when no class of the image belongs to the package, or when the image
was built with --no-sources. The report runs in a process as `run --eval` does: the methods of each
package are compiled by the callbacks of one parallelCollect:, which --parallel and --workers <n>
spread over the parallel executor's workers; the comparison stays serial. The runtime options
configure the fixpoint's session: without --fixpoint each is a usage error, and so are --seeds and
--timeout, test's alone, with it.

Options:
  --project <dir>            verify the application project at <dir>
  --kernel <dir>             the kernel's corpus for --project
  --fixpoint                 run the bootstrap fixpoint after the checks, over the whole corpus
  --package <name>           recompile this package only (requires --fixpoint)
  --level0                   run the fixpoint's process under restricted Level 0, off by default;
                             --level0=broad under broader Level 0
  --heap-limit <size>        the fixpoint heap's ceiling over both semispaces (64M, 2G); by default
                             a quarter of physical memory
  --heap-fixed <size>        hold the fixpoint's heap at <size> (64M, 2G)
  --gc-threads <n>           copy each collection with <n> threads; one thread under the reference
                             executor with --level0; default a count-up; on a busy machine give <n>,
                             which skips the count-up; from about half a GiB live, give the cores
                             less one
  --gc-placement <name>      where the copy threads go: compact, spread or none
  --gc-compact <when>        compact collections in place: auto (the default), never or always;
                             default MANYTALK_GC_COMPACT
  --gc-frozen-code <on|off>  freeze the image's code at the load in a region no collection copies:
                             on (the default) or off; default MANYTALK_GC_FROZEN_CODE
  --jit <on|off>             compiled code (inside attempts too): on by default under --parallel or
                             --workers, off the opt-out; the reference executor runs none (--jit on
                             an error there); default MANYTALK_JIT
  --jit-code-limit <size>    the size the code region grows up to, from 64M: K, M or G; default
                             MANYTALK_JIT_CODE_LIMIT, else 1G
  --method-cache-sets <n>    the sets of each worker's method cache, a power of two between 64 and
                             65536; default MANYTALK_METHOD_CACHE_SETS, else by the image's methods,
                             1024 to 16384
";

/// Help of `manytalk run`.
pub const RUN_USAGE: &str = "\
Usage: manytalk run --eval <expression> [--image <image>] [runtime options]
       manytalk run [--image <image>] [<image>]
       manytalk run --project <dir> [--kernel <dir>] [--build-dir <dir>] [--eval <expression>]
       manytalk run ... --no-step-limit [--listen <address>:<port>]...
                    [--connect [<address>:]<port>]... [--data-dir <dir>]
                    [--keys-dir <dir>] [--secrets-dir <dir>]

Loads the image: --image, else $MANYTALK_IMAGE, else build/kernel.mtimage in the working directory,
else kernel.mtimage next to the executable (the release archive's layout; built into
build/kernel.mtimage from corpus/ in the working directory or next to the executable when none
exists), compiles <expression> as a doit on nil into the image, runs it in a fresh process and
prints the result's printString. Without --eval the image's entry point runs (exit status 2 when it
has none), and with --project what #run of its project.st says: #run : 'Account demo' (exit status 2
when it says nothing, with the line to write, and nothing is built). An unhandled exception prints
its report to standard error and exits with status 1; so does a deadlock (every process parked),
with its `deadlock: parked at #x waiting for #y` report.

The program runs on all cores but one, compiled on macOS on arm64, Windows and Linux on x86-64. Its
processes run at the same time, so their order, and that of what they print, may be another one in
every run. With --reference one worker runs them in turn, in an order that repeats: the one of
--seed 1, or of the seed that is given.

A program runs until it ends or is stopped (Ctrl+C). With --reference its evaluation ends after 200
million steps of its own as well, unless --no-step-limit is given.

Options:
  --eval <expression>        the expression to evaluate
  --image <image>            the image to load
  --project <dir>            build the application project at <dir> afresh, over the kernel's corpus
                             (--kernel <dir>, else the one this command finds), and run in its
                             image; not with --image
  --build-dir <dir>          with --project: build the image into <dir>/<name>.mtimage instead of
                             <project>/build/, so that processes started together on one project
                             each have their own
  --no-step-limit            with --reference or --seed: run the evaluation without the limit of 200
                             million steps, until it answers or the process is stopped (SIGINT,
                             SIGTERM: the signal's default); without them there is no limit
  --connect <port>           grant netConnect the loopback port <port> (1-65535; repeatable): a
                             node's peers, a caller's server. Without it the image connects only to
                             the ports its own open listeners are bound to; every other port signals
                             NetError
  --connect <address>:<port> the same for a port of another machine: 192.0.2.7:7401 or
                             [2001:db8::7]:7401, a literal address, no name
  --listen <address>:<port>  let the image listen on this address of the machine (repeatable; a
                             literal one, never all of them): without it, on loopback alone. A
                             connection beyond loopback carries nothing before it is secured with
                             TLS 1.3
  --data-dir <dir>           grant the image the directory <dir> to read and write files in
                             (SystemData; made when missing; at most once): paths relative to it, at
                             most four plain names, no symbolic link followed. One process per
                             directory: run locks it, and a second run over it is refused
  --keys-dir <dir>           grant the image the directory <dir> of private keys, which it uses by
                             name and never reads (SystemTrust; at most once): made when missing,
                             for its user alone; refused when others may enter it, when another
                             process holds it, and in or around the data directory
  --secrets-dir <dir>        grant the directory <dir> of enrollment secrets, likewise; another
                             one than --keys-dir's. ManyTalk encrypts neither: encrypt the disk
  --workers <n>              the worker threads (default: the cores less one, at least one); 1 runs
                             one process at a time, still with compiled code
  --reference                one worker whose order repeats, and no compiled code
  --seed <n>                 the same with another order: the seed of every scheduling decision
                             (default 1); beside --workers or --parallel it decides nothing
  --parallel                 the parallel executor, which runs without it too
  --level0                   run restricted Level 0 (also --level0=restricted), off by default;
                             --level0=broad runs broader Level 0
  --heap-limit <size>        the heap's ceiling over both semispaces (64M, 2G); by default a quarter
                             of physical memory
  --heap-fixed <size>        hold the heap at <size> (64M, 2G)
  --gc-threads <n>           copy each collection with <n> threads; one thread under the reference
                             executor with --level0; default a count-up; on a busy machine give <n>,
                             which skips the count-up; from about half a GiB live, give the cores
                             less one
  --gc-placement <name>      where the copy threads go: compact, spread or none
  --gc-compact <when>        compact collections in place: auto (the default), never or always;
                             default MANYTALK_GC_COMPACT
  --gc-frozen-code <on|off>  freeze the image's code at the load in a region no collection copies:
                             on (the default) or off; default MANYTALK_GC_FROZEN_CODE
  --jit <on|off>             compiled code (inside attempts too): on by default, off the opt-out;
                             with --reference there is none (--jit on an error there); default
                             MANYTALK_JIT
  --jit-code-limit <size>    the size the code region grows up to, from 64M: K, M or G; default
                             MANYTALK_JIT_CODE_LIMIT, else 1G
  --method-cache-sets <n>    the sets of each worker's method cache, a power of two between 64 and
                             65536; default MANYTALK_METHOD_CACHE_SETS, else by the image's methods,
                             1024 to 16384
";

/// Help of `manytalk test`.
pub const TEST_USAGE: &str = "\
Usage: manytalk test [--image <image>] [--filter <substring>] [--coverage -o <results.json>]
                     [--seed <n> | --seeds <a>..<b>] [--timeout <seconds>] [--test-budget <k>]
                     [--jobs <n> [--timings <results.json>]]

Loads the image: --image, else $MANYTALK_IMAGE, else build/kernel.mtimage in the working directory,
else kernel.mtimage next to the executable (the release archive's layout; built into
build/kernel.mtimage from corpus/ in the working directory or next to the executable when none
exists), enumerates every TestCase subclass of the image and runs each of its test* methods as
`(Class selector: #sel) runCase` in a fresh process under the reference executor, once per seed.
Prints one line per test (`Package.Class>>selector ... ok | FAIL: message | ERROR: message`; in a
soak it ends with the seeds run and the test's wall time, `[1000 seeds, 12.345 s]`) and a summary,
then the actor turns that outlived the seed of their test, if any — a report, never a failure; exit
status 1 when any test failed or errored. A deadlock is an error with the `deadlock: parked at #x
waiting for #y` report; every failure message names its seed. Every run grants the image a scratch
data directory of its own (SystemData), made in the system's temporary directory when the run starts
and removed with its files when it ends, shared by the run's tests and seeds; and beside it scratch
directories of private keys and of secrets (SystemTrust).

Options:
  --image <image>            the image to load
  --project <dir>            build the application project at <dir> afresh, over the kernel's corpus
                             (--kernel <dir>, else the one this command finds), and run the tests of
                             its packages alone, those it adds to kernel test classes among them;
                             not with --image
  --filter <substring>       run only the tests whose Package.Class>>selector contains it;
                             repeatable, a test runs when it matches any of them
  --coverage -o <file>       write the version-1 results file of docs/maintain/conformance.md (with
                             run.mode, run.seed or run.seeds, and per test seed or
                             seeds_run/failed_seeds, orders and checkpoints); each needs the
                             other (-o alone is a usage error)
  --seed <n>                 the seed of every scheduling decision (default 1)
  --seeds <a>..<b>           run every selected test once per seed; the worst outcome counts
                             (a parallel soak: `--parallel --seeds 1..1000`)
  --timeout <seconds>        wall-clock limit of one test (none by default in reference mode: a
                             parked test is a structural deadlock, a runaway one exhausts the
                             step budget; 10 s in parallel mode)
  --test-budget <k>          in a soak, stop a test's remaining seeds and fail it once its seeds
                             have used k times the per-test limit (--timeout, 10 s in parallel
                             mode): 20 by default, 0 for none; no limit, no budget
  --jobs <n>                 run the tests in n sessions side by side, each a process of its
                             own (default 1: one session, as without the option); the tests
                             whose method declares <runsAlone> run first, alone; the lines come
                             as the tests end, the results file in the order of their names
  --timings <results.json>   with --jobs: plan the sessions from this earlier results file's
                             duration_ms, longest first (default: the file -o names, when it
                             exists); without one, the tests are dealt out in name order
  --parallel, --workers <n>  run under the parallel executor (run.mode \"parallel\" in the
                             results file)
  --level0                   run restricted Level 0 (also --level0=restricted), off by default;
                             --level0=broad runs broader Level 0
  --heap-limit <size>        the heap's ceiling over both semispaces (64M, 2G); by default a quarter
                             of physical memory
  --heap-fixed <size>        hold the heap at <size> (64M, 2G)
  --gc-threads <n>           copy each collection with <n> threads; one thread under the reference
                             executor with --level0; default a count-up; on a busy machine give <n>,
                             which skips the count-up; from about half a GiB live, give the cores
                             less one
  --gc-placement <name>      where the copy threads go: compact, spread or none
  --gc-compact <when>        compact collections in place: auto (the default), never or always;
                             default MANYTALK_GC_COMPACT
  --gc-frozen-code <on|off>  freeze the image's code at the load in a region no collection copies:
                             on (the default) or off; default MANYTALK_GC_FROZEN_CODE
  --jit <on|off>             compiled code (inside attempts too): on by default under --parallel or
                             --workers, off the opt-out; the reference executor runs none (--jit on
                             an error there); default MANYTALK_JIT
  --jit-code-limit <size>    the size the code region grows up to, from 64M: K, M or G; default
                             MANYTALK_JIT_CODE_LIMIT, else 1G
  --method-cache-sets <n>    the sets of each worker's method cache, a power of two between 64 and
                             65536; default MANYTALK_METHOD_CACHE_SETS, else by the image's methods,
                             1024 to 16384
";

/// The text of [`SERVE_USAGE`] with the platform's words (ADR-024 B.15): what standard input is
/// when it is interactive, the null device and how a background start names it, and the browser
/// launcher.
macro_rules! serve_usage {
    ($terminal:literal, $null:literal, $background:literal, $open:literal) => {
        concat!(
            "\
Usage: manytalk serve [--image <image>] [--port <n>] [--assets-dir <dir>] [--sources-dir <dir>]
                      [--open] [--token-file <file>]
                      [--mcp [--mcp-token-file <file>] [--mcp-tools all|read]
                      [--watch on|off] [--approval call|task] [--approve-in any|browser]
                      [--writer <name>]]

Loads the image: --image, else $MANYTALK_IMAGE, else build/kernel.mtimage in the working directory,
else kernel.mtimage next to the executable (the release archive's layout; built into
build/kernel.mtimage from corpus/ in the working directory or next to the executable when none
exists), starts the image's web server (WebTools) on 127.0.0.1 with a fresh session token, prints
one line `serving http://127.0.0.1:<port>/?token=<token>` — the URL to open in a browser; the token
is shown nowhere else — and serves the browser, workspace, transcript, processes, regions and
inspector tools until it is stopped. A clean stop (exit status 0) comes from a line `stop` or the
end of standard input when standard input is
",
            $terminal,
            ", a pipe or a socket (never
",
            $null,
            " or a file, so a server started in the background with ",
            $background,
            " keeps running), or
from the page's Stop server button (the `server.stop` operation); Ctrl-C ends the process at once
(SIGHUP, SIGINT and SIGTERM remove the token files the server wrote first). The server never binds
any other address, and it answers only a request whose Host header names it, 127.0.0.1:<port> or
localhost:<port>. Transcript output is shown in the browser, not on the terminal.

The image runs on all cores but one, compiled on macOS on arm64, Windows and Linux on x86-64:
evaluations and the processes of a program run at the same time, in an order that may be another one
every time. With --reference one worker runs them in turn.

With --mcp the same server also serves the image's MCP endpoint (corpus/Mcp-Server) at
http://127.0.0.1:<port>/mcp over Streamable HTTP, for Claude Code or another MCP client attached to
the running image, which a browser tab may share. The endpoint has a token of its own, the MCP
token, presented only as `Authorization: Bearer <token>` on /mcp: it opens no page and no /ws, and
the page's token opens no /mcp. The MCP token is written to its file alone — never to standard
output, standard error or a log —, which a client's headers helper reads (manytalk mcp header).

Options:
  --image <image>            the image to load
  --port <n>                 the port to bind (default 8765; 0 picks a free port)
  --assets-dir <dir>         serve the page, scripts and styles from the files of <dir> (the
                             repository's web/ while developing them) instead of the copies
                             embedded in the image; the image may then read that directory
  --sources-dir <dir>        let the browser's edits rewrite the Tonel files of <dir>, a working
                             copy of corpus/: after every change — a method saved or removed, a
                             class or package defined, changed or versioned — the files it touches
                             (<Package>/<Class>.class.st, <Class>.extension.st, package.st) are
                             rewritten, so manytalk build and verify from <dir> see the change; a
                             removal deletes no file but names the one to delete by hand; the image
                             may write, and read back, exactly the class, extension and package.st
                             files of <dir>'s package directories, nothing else
  --project <dir>            build the application project at <dir> afresh, over the kernel's corpus
                             (--kernel <dir>, else the one this command finds), and serve it: the
                             browser may write the project's sources root alone, and every change of
                             the kernel's code is refused; not with --image or --sources-dir
  --open                     launch the default browser on the printed URL (",
            $open,
            "),
                             after the serving line; off by default — the URL carries the
                             session token (SECURITY.md), so opening it is opt-in
  --token-file <file>        also write the URL with the page's token to <file>, for a script:
                             created afresh, readable by its user alone, removed at a clean stop
                             and at SIGHUP, SIGINT and SIGTERM, after a kill or a crash by the
                             next start; a file there is replaced only when empty or written by
                             manytalk
  --mcp                      also serve the MCP endpoint at /mcp, with a token of its own; under
                             --project its code tools write the project's sources root, as the
                             browser does (every --project takes the project's lock,
                             <dir>/build/mcp.lock, as manytalk mcp --project does: a second process
                             for the project serves it read-only)
  --mcp-token-file <file>    with --mcp: the file the MCP token is written to, alone (default
                             ~/.manytalk/tokens/<port>.mcp.token, outside every project): created
                             afresh, readable by its user alone, removed at a clean stop and at
                             SIGHUP, SIGINT and SIGTERM, after a kill or a crash by the next
                             start; standard error names the file, never the token
  --mcp-tools all|read       with --mcp: the endpoint's tools — all (the default), or read, the
                             read-only profile: browsing, the transcript, image_info and the
                             diagnostics alone; with the MCP token of its own a boundary: no request
                             on /mcp evaluates, changes code or cancels
  --watch on|off             with --mcp: whether watch_changes answers with an MCP task that
                             completes once another writer changed code a workspace depends on; off
                             by default
  --approval call|task       with --mcp: how a write that would replace another writer's version
                             asks the user — call (the default): on the tools/call itself, by
                             elicitation; task: as an MCP task awaiting the user, where the request
                             carries the tasks extension
  --approve-in any|browser   with --mcp: where the user approves such a write — any (the default):
                             Claude Code's dialog or the page's Approvals; browser: the page alone,
                             the dialog's answer never a yes
  --writer <name>            with --mcp: the one writer every workspace a Claude Code session opens
                             (its client) is, Claude Code <name>, so that one's sessions replace
                             each other's code unasked, two at once included; visible ASCII, at most
                             64 bytes; session, empty or not given: a writer per session; a
                             placeholder left unexpanded: ClaudeMCP
  --workers <n>              the worker threads (default: the cores less one, at least one); 1 runs
                             one process at a time, still with compiled code
  --reference                one worker, every scheduling decision drawn from the seed, and no
                             compiled code
  --seed <n>                 the same with this seed (default 1); beside --workers or --parallel it
                             decides nothing
  --parallel                 the parallel executor, which runs without it too
  --level0                   run restricted Level 0 in every connection's doit (also
                             --level0=restricted), off by default; --level0=broad runs broader Level
                             0
  --heap-limit <size>        the heap's ceiling over both semispaces (64M, 2G); by default a quarter
                             of physical memory
  --heap-fixed <size>        hold the heap at <size> (64M, 2G)
  --gc-threads <n>           copy each collection with <n> threads; one thread under the reference
                             executor with --level0; default a count-up; on a busy machine give <n>,
                             which skips the count-up; from about half a GiB live, give the cores
                             less one
  --gc-placement <name>      where the copy threads go: compact, spread or none
  --gc-compact <when>        compact collections in place: auto (the default), never or always;
                             default MANYTALK_GC_COMPACT
  --gc-frozen-code <on|off>  freeze the image's code at the load in a region no collection copies:
                             on (the default) or off; default MANYTALK_GC_FROZEN_CODE
  --jit <on|off>             compiled code (inside attempts too): on by default, off the opt-out;
                             with --reference there is none (--jit on an error there); default
                             MANYTALK_JIT
  --jit-code-limit <size>    the size the code region grows up to, from 64M: K, M or G; default
                             MANYTALK_JIT_CODE_LIMIT, else 1G
  --method-cache-sets <n>    the sets of each worker's method cache, a power of two between 64 and
                             65536; default MANYTALK_METHOD_CACHE_SETS, else by the image's methods,
                             1024 to 16384
"
        )
    };
}

/// Help of `manytalk serve`.
#[cfg(not(windows))]
pub const SERVE_USAGE: &str =
    serve_usage!("a terminal", "/dev/null", "`< /dev/null`", "/usr/bin/open");

/// Help of `manytalk serve` on Windows (ADR-024 B.15): a console for the terminal, `NUL` for
/// `/dev/null` (B.2), and `cmd`'s `start` for `/usr/bin/open` (B.3).
#[cfg(windows)]
pub const SERVE_USAGE: &str =
    serve_usage!("a console", "NUL", "its input from NUL", "cmd /c start");

/// Help of `manytalk mcp` (ADR-035 C.3; slice WS-MC1b).
pub const MCP_USAGE: &str = "\
Usage: manytalk mcp [--project <dir> [--kernel <dir>] | --image <image>]
                    [--web-port <n>] [--token-file <file>] [--open] [--browser on|off]
                    [--trace-file <file>] [runtime options]
       manytalk mcp --list-tools [--project <dir> [--kernel <dir>] | --image <image>]

Serves the image's MCP endpoint (corpus/Mcp-Server) over standard input and standard output: the
client — Claude Code, or any MCP client — starts the command and owns the image. Each message is one
line of JSON-RPC on standard input or standard output; standard output carries the endpoint's
messages alone, and everything else — the build's messages, the Transcript, the command's own notes
— goes to standard error. The image runs under the reference executor, one worker whose order
repeats and no compiled code, unless --parallel or --workers <n> is given. Both eras of MCP are served: the modern revision 2026-07-28 statelessly,
the legacy ones through initialize. No port is bound and no token is made unless --web-port or
--browser on asks, and no token is ever printed.

With --project <dir> and a project.st there, the command takes the project's lock
(<dir>/build/mcp.lock; a lock whose holder is gone is taken over), removes the temporary files an
interrupted write left in the sources root, builds the project's image afresh from the kernel's
corpus and the project's sources root, and lets the endpoint's code tools write the project's
sources root alone. The lock refuses no start: while another manytalk mcp or a manytalk serve
--project holds it, this one serves the project read-only, naming that process, and keeps no change
journal. A file changed on disk is never overwritten: the image notices it and adopt_changes takes
it in on the user's approval. Without a project.st it serves the kernel image with no write
grant and takes no lock.

The end of standard input, SIGHUP (the terminal closed), SIGINT and SIGTERM stop it cleanly:
every workspace's evaluation cancelled and every workspace closed, the Transcript drained, the
lock released, exit status 0.

Options:
  --project <dir>            the application project to build and serve (the plugin passes
                             the Claude Code project's directory); not with --image
  --kernel <dir>             the kernel's corpus the project is built over (default: the one
                             this command finds)
  --image <image>            without --project: the image to serve instead of the kernel image
  --web-port <n>             also serve the browser tools on 127.0.0.1:<n> (0 picks a free port)
                             on the same image, so that the developer watches the agent's work;
                             needs --token-file or --open
  --token-file <file>        with --web-port: the file the browser tools' URL, with its token,
                             is written to — created afresh, readable by its user alone, removed
                             at a clean stop, after a kill or a crash by the next start; standard
                             error names the file, never the token;
                             optional with --open, but then the URL after a restart of the image
                             (a crash's, a hang's, rewind_image's) is in no file
  --open                     with --web-port: launch the default browser on the browser tools
                             once they serve, for the first image alone — never again after a
                             restart; off by default — the URL carries the page's token, which
                             the launcher's command line shows local processes for a moment
                             (SECURITY.md), so opening it is opt-in
  --browser on|off           on: the browser tools on a free port and the browser opened on them,
                             --web-port 0 --open in one word (a --web-port given keeps its port);
                             off (the default), or a placeholder a plugin left unexpanded:
                             neither — the plugin's browser option
  --trace-file <file>        copy every line read and written, after the milliseconds since the
                             start and < or >, to <file> (created afresh, readable by its user
                             alone): what the client sent and was answered — sources and print
                             strings among them
  --mcp-tools all|read       the endpoint's tools: all (the default), or read, the read-only profile
                             — over stdio a profile, not a boundary: the process that starts the
                             image owns it
  --watch on|off             whether watch_changes answers with an MCP task that completes once
                             another writer changed code a workspace depends on: off by default, the
                             plugin's watch option
  --approval call|task       how a write that would replace another writer's version asks the user:
                             call (the default), on the tools/call itself by elicitation; task, as
                             an MCP task awaiting the user where the request carries the tasks
                             extension
  --approve-in any|browser   where the user approves such a write: any (the default), the dialog or
                             the browser page's Approvals; browser, the page alone, the dialog's
                             answer never a yes — needs --web-port
  --writer <name>            the one writer every workspace a Claude Code session opens (its client)
                             is, Claude Code <name>: one's sessions, later ones and two at once,
                             replace each other's code without asking, and a grant is the name's —
                             the plugin's writer option, ClaudeMCP by default; visible ASCII, at
                             most 64 bytes; session, empty or not given: a writer per session; a
                             placeholder left unexpanded: ClaudeMCP
  --list-tools               print the tool table of a fresh image — the tools/list definitions,
                             one JSON object a line, in the table's order — and exit

       manytalk mcp header (--token-file <file> | --port <n>)

Prints `{\"Authorization\": \"Bearer <token>\"}`, the header a client presents on the /mcp of a
manytalk serve --mcp, read from the MCP token's file — <file>, or the default file of the server on
port <n>, ~/.manytalk/tokens/<n>.mcp.token —, for Claude Code's headersHelper, which runs it on
every connection: the token is in no configuration file, and a restarted server, whose token is new,
is reached without an edit. Exit status 1 when the file cannot be read, and when its server ended
without its stop (killed or crashed): the dead token is not printed, and the file is removed with
the other token files of servers that are gone.
";

/// The subcommands the CLI knows about, in the order they become available.
pub const COMMANDS: &[&str] = &[
    "new", "build", "inspect", "verify", "run", "serve", "test", "convert", "lint", "mcp", "pack",
];

/// Arguments of `manytalk build`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildArgs {
    /// The sources roots as given: the kernel's corpus and any application's sources roots, in any order
    /// (ADR-035 B.3); empty under `--project`.
    pub roots: Vec<PathBuf>,
    /// The image to write; `None` under `--project` without `-o`: the project's image.
    pub output: Option<PathBuf>,
    /// `--project` and `--kernel` (ADR-035 B.2).
    pub project: ProjectArgs,
    /// Planner and builder options.
    pub options: BootOptions,
    /// `--no-boot`: write the pre-boot image.
    pub no_boot: bool,
}

/// A parsed command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// `help` or `help <command>`.
    Help(Option<String>),
    /// `version`.
    Version,
    /// `new <path>`.
    New(PathBuf),
    /// `build`.
    Build(BuildArgs),
    /// `inspect <image>`.
    Inspect(PathBuf),
    /// `verify <corpus-dir> [<root>...] <image> [--fixpoint [--package <name>]]`, or `verify
    /// --project <dir> [--kernel <dir>] [<image>]`.
    Verify {
        /// The sources roots as given: the kernel's corpus and any application's, in any order (ADR-035
        /// B.3); empty under `--project`.
        roots: Vec<PathBuf>,
        /// The image; `None` under `--project` without one: the project's image.
        image: Option<PathBuf>,
        /// `--project` and `--kernel` (ADR-035 B.2).
        project: ProjectArgs,
        /// `--fixpoint`: the bootstrap fixpoint after the checks (ADR-021 B.4), over the whole
        /// corpus (slice WS-B6.3) or over one package with `--package` (slice WS-B6.2).
        fixpoint: Option<FixpointArgs>,
    },
    /// `run`.
    Run(RunArgs),
    /// `test`.
    Test(TestArgs),
    /// `serve`.
    Serve(ServeArgs),
    /// `mcp` (ADR-035 C.3).
    Mcp(crate::mcp::McpArgs),
    /// `mcp header` (ADR-035 D.3; slice WS-MC3): the MCP token's file it reads.
    McpHeader(crate::mcp::HeaderSource),
    /// `convert` (ADR-012 §7).
    Convert(crate::convert::ConvertArgs),
    /// `lint` (ADR-012 §7).
    Lint(crate::lint::LintArgs),
    /// A known command that a later milestone implements.
    NotImplemented {
        /// The command.
        name: String,
        /// Whether `--reference` was given.
        reference: bool,
    },
}

/// Parses a `u64` written in decimal or as `0x` hexadecimal.
pub fn parse_u64(text: &str) -> Result<u64, String> {
    let parsed = match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => text.parse(),
    };
    parsed.map_err(|_| format!("`{text}` is not an unsigned 64-bit number"))
}

/// Parses `--seeds A..B`.
pub fn parse_seeds(text: &str) -> Result<(u64, u64), String> {
    let (a, b) = text
        .split_once("..")
        .ok_or_else(|| format!("`{text}` is not a seed range A..B"))?;
    let (a, b) = (parse_u64(a)?, parse_u64(b)?);
    if a > b {
        return Err(format!("`{text}`: the first seed is after the last"));
    }
    Ok((a, b))
}

/// Parses `--band-weights a,b,c`.
pub fn parse_weights(text: &str) -> Result<[u32; 3], String> {
    let parts: Vec<&str> = text.split(',').collect();
    if parts.len() != 3 {
        return Err(format!("`{text}` is not three band weights a,b,c"));
    }
    let mut weights = [0u32; 3];
    for (slot, part) in weights.iter_mut().zip(parts) {
        *slot = u32::try_from(parse_u64(part.trim())?)
            .map_err(|_| format!("`{part}` is too large for a band weight"))?;
    }
    Ok(weights)
}

/// Parses `--heap-limit SIZE` (ADR-032 E.8, E.9), the heap's ceiling, into words: a positive
/// integer with `K`, `M` or `G`, powers of 1024. A bare number, another unit, zero and a size whose
/// reservation, the ceiling itself, would not fit a semispace's address range (`SPACE_STRIDE`:
/// 4096 GiB or more) are refused.
pub fn parse_heap_limit(text: &str) -> Result<usize, String> {
    parse_heap_size(text, "a heap limit", 1, "4096G")
}

/// Parses `--heap-fixed SIZE` (ADR-032 E.8; ADR-031 J.2's hold) into words, as
/// [`parse_heap_limit`] does, its reservation twice the size (2048 GiB or more refused).
pub fn parse_heap_fixed(text: &str) -> Result<usize, String> {
    parse_heap_size(text, "a fixed heap size", 2, "2048G")
}

/// A heap size in words whose reservation, `reserved` times it, fits below `SPACE_STRIDE`.
fn parse_heap_size(text: &str, what: &str, reserved: u64, below: &str) -> Result<usize, String> {
    let refused = || {
        format!(
            "`{text}` is not {what}: a positive integer with K, M or G (64M, 2G), \
             below {below}"
        )
    };
    let (digits, unit) = [("K", 1u64 << 10), ("M", 1 << 20), ("G", 1 << 30)]
        .into_iter()
        .find_map(|(suffix, unit)| Some((text.strip_suffix(suffix)?, unit)))
        .ok_or_else(refused)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(refused());
    }
    let bytes = digits
        .parse::<u64>()
        .ok()
        .and_then(|n| n.checked_mul(unit))
        .filter(|&bytes| bytes > 0 && bytes.saturating_mul(reserved) < mt_heap::SPACE_STRIDE)
        .ok_or_else(refused)?;
    usize::try_from(bytes / 8).map_err(|_| refused())
}

/// The heap options that exclude each other (ADR-032 E.8), checked whichever comes second: a
/// ceiling and a fixed heap together, and on Windows with `--zeroed-semispaces`, whose
/// semispaces are committed whole — half the ceiling each since the administrator's decision
/// D125 (ADR-034 C.6), at most 2 GiB a semispace (the review's N3) —, a ceiling above 2 GiB or a
/// fixed heap above 1 GiB (its reservation twice it; WS-R1P.3's review, m3).
fn check_heap_options(runtime: &RuntimeOptions) -> Result<(), String> {
    if runtime.heap_limit_words.is_some() && runtime.heap_fixed_words.is_some() {
        return Err(
            "`--heap-limit` and `--heap-fixed` exclude each other: a ceiling the rule adapts \
             below, or a heap held fixed"
                .to_string(),
        );
    }
    #[cfg(windows)]
    if runtime.zeroed_semispaces
        && runtime
            .heap_limit_words
            .is_some_and(|words| words > crate::session::ZEROED_CEILING_WORDS)
    {
        return Err(
            "`--heap-limit` above 2G with `--zeroed-semispaces`, whose semispaces, half the \
             ceiling each, are committed whole"
                .to_string(),
        );
    }
    #[cfg(windows)]
    if runtime.zeroed_semispaces
        && runtime
            .heap_fixed_words
            .is_some_and(|words| words > crate::session::ZEROED_CEILING_WORDS / 2)
    {
        return Err(
            // ADR-032 E.8.
            "`--heap-fixed` above 1G with `--zeroed-semispaces`, whose reservation stays 2 GiB a \
             semispace, twice the fixed heap"
                .to_string(),
        );
    }
    Ok(())
}

/// Parses one runtime option at `args[*i]` into `runtime`; `Ok(false)` when the flag is not a
/// runtime option.
fn parse_runtime_flag(
    args: &[&String],
    i: &mut usize,
    runtime: &mut RuntimeOptions,
) -> Result<bool, String> {
    match args[*i].as_str() {
        "--reference" => {
            runtime.executor = ExecutorMode::Reference;
            runtime.executor_option = Some("--reference");
        }
        "--parallel" => {
            if !runtime.is_parallel() {
                runtime.executor = RuntimeOptions::on_all_cores().executor;
            }
            runtime.executor_option = Some("--parallel");
        }
        "--workers" => {
            let text = value(args, i, "--workers")?;
            let workers = u32::try_from(parse_u64(&text)?)
                .ok()
                .filter(|n| (1..=4096).contains(n))
                .ok_or_else(|| format!("`{text}` is not a worker count between 1 and 4096"))?;
            runtime.executor = ExecutorMode::Parallel { workers };
            runtime.executor_option = Some("--workers");
        }
        "--seed" => {
            runtime.seed = parse_u64(&value(args, i, "--seed")?)?;
            // A seed is given for an order that repeats, the reference executor's. An option that
            // names the executor counts more, before it or after it.
            runtime.executor_option.get_or_insert("--seed");
        }
        "--seeds" => runtime.seeds = Some(parse_seeds(&value(args, i, "--seeds")?)?),
        "--timeout" => {
            let text = value(args, i, "--timeout")?;
            let seconds: f64 = text
                .parse()
                .ok()
                .filter(|s: &f64| *s > 0.0)
                .ok_or_else(|| format!("`{text}` is not a positive number of seconds"))?;
            runtime.timeout = Some(Duration::from_secs_f64(seconds));
        }
        "--band-weights" => {
            runtime.band_weights = parse_weights(&value(args, i, "--band-weights")?)?;
        }
        "--ledger-children" => {
            runtime.capacities.children =
                u32::try_from(parse_u64(&value(args, i, "--ledger-children")?)?)
                    .map_err(|_| "--ledger-children is too large".to_string())?;
        }
        "--ledger-endpoints" => {
            runtime.capacities.endpoints =
                u32::try_from(parse_u64(&value(args, i, "--ledger-endpoints")?)?)
                    .map_err(|_| "--ledger-endpoints is too large".to_string())?;
        }
        "--ledger-actors" => {
            runtime.capacities.actors =
                u32::try_from(parse_u64(&value(args, i, "--ledger-actors")?)?)
                    .map_err(|_| "--ledger-actors is too large".to_string())?;
        }
        "--mailbox-capacity" => {
            let capacity = u32::try_from(parse_u64(&value(args, i, "--mailbox-capacity")?)?)
                .map_err(|_| "--mailbox-capacity is too large".to_string())?;
            if capacity == 0 {
                return Err("--mailbox-capacity must be positive".to_string());
            }
            runtime.capacities.mailbox_default = capacity;
        }
        "--ledger-leases" => {
            runtime.capacities.leases =
                u32::try_from(parse_u64(&value(args, i, "--ledger-leases")?)?)
                    .map_err(|_| "--ledger-leases is too large".to_string())?;
        }
        "--ledger-aggregates" => {
            runtime.capacities.aggregates =
                u32::try_from(parse_u64(&value(args, i, "--ledger-aggregates")?)?)
                    .map_err(|_| "--ledger-aggregates is too large".to_string())?;
        }
        "--secondary-pool" => {
            let text = value(args, i, "--secondary-pool")?;
            let workers = u32::try_from(parse_u64(&text)?)
                .ok()
                .filter(|n| (1..=4096).contains(n))
                .ok_or_else(|| {
                    format!("`{text}` is not a secondary-pool worker count between 1 and 4096")
                })?;
            runtime.secondary_pool = Some(workers);
        }
        "--orec-stripes" => {
            // ADR-019 D.1: the session's striped orecs, a power of two.
            let stripes = parse_u64(&value(args, i, "--orec-stripes")?)?;
            runtime.orec_stripes =
                mt_authority::StripeTable::check(stripes).map_err(|e| e.to_string())?;
        }
        "--speculation-window" => {
            // ADR-020 J.2 (slice M6.0): parsed and handed to the session; read from WS-F4.2.
            runtime.speculation_window =
                u32::try_from(parse_u64(&value(args, i, "--speculation-window")?)?)
                    .map_err(|_| "--speculation-window is too large".to_string())?;
        }
        // ADR-022 A.1 (slice M8.0): restricted Level 0, off by default, `--level0=restricted` its
        // explicit form; since slice M9.0 (ADR-028 A.2) `--level0=broad` beside it, broader Level
        // 0, its chain of segments built by slice WS-L2.1; any other value is a usage error, and
        // `--level-0` stays an unknown option. Handed to the session's `World`
        // (`Session::over_with`).
        "--level0" | "--level0=restricted" => {
            runtime.level0 = Level0Form::Restricted;
            refuse_low_latency_with_level0(runtime)?;
        }
        "--level0=broad" => {
            runtime.level0 = Level0Form::Broad;
            refuse_low_latency_with_level0(runtime)?;
        }
        // ADR-037 F.3 (the administrator's decisions D193 (4), D195; slice WS-Y2): the
        // process-local young space, off by default, handed to the image's load
        // (`RuntimeOptions::heap_config`, `HeapConfig::low_latency`), which every executor reads.
        "--low-latency" => {
            runtime.low_latency = true;
            refuse_low_latency_with_level0(runtime)?;
        }
        // ADR-037 A.2 (the administrator's decision D193 (1); slice WS-Y3): the local space's
        // budget, spelled as the collector's switches; `MANYTALK_GC_LOCAL_BUDGET` when it is
        // absent. Read only under `--low-latency`.
        "--gc-local-budget" => {
            runtime.gc_local_budget = Some(crate::session::parse_gc_local_budget(&value(
                args,
                i,
                "--gc-local-budget",
            )?)?);
        }
        // ADR-027 B.2, D62: the session's heap on zeroed semispaces, the Windows build's option
        // alone (D69 question 3 (a)). Handed to the image's load (`Session::open_with`).
        #[cfg(windows)]
        "--zeroed-semispaces" => {
            runtime.zeroed_semispaces = true;
            check_heap_options(runtime)?;
        }
        // ADR-032 E.8 (slice WS-R1P.3): the session's heap's ceiling, handed to the image's load
        // (`Session::open_with`, `RuntimeOptions::heap_config`).
        "--heap-limit" => {
            runtime.heap_limit_words = Some(parse_heap_limit(&value(args, i, "--heap-limit")?)?);
            check_heap_options(runtime)?;
        }
        // ADR-032 E.8: the session's heap held at SIZE, ADR-031 J.2's hold of slice WS-K15.
        "--heap-fixed" => {
            runtime.heap_fixed_words = Some(parse_heap_fixed(&value(args, i, "--heap-fixed")?)?);
            check_heap_options(runtime)?;
        }
        // ADR-032 D.4, D.6 (slice WS-R1P.1): the collection's copying threads, handed to the
        // image's load (`RuntimeOptions::heap_config`); `MANYTALK_GC_THREADS` when it is absent.
        "--gc-threads" => {
            runtime.gc_threads = Some(crate::session::parse_gc_threads(&value(
                args,
                i,
                "--gc-threads",
            )?)?);
        }
        // ADR-032 D.3, D.4 (slice WS-R1P.4): where the copy threads go, handed to the session's
        // start (`RuntimeOptions::copy_setting`); `MANYTALK_GC_PLACEMENT` when it is absent.
        "--gc-placement" => {
            runtime.gc_placement = Some(crate::session::parse_gc_placement(&value(
                args,
                i,
                "--gc-placement",
            )?)?);
        }
        // ADR-034 B.1 (slice WS-RC1): which full collections compact, handed to the image's load
        // (`RuntimeOptions::heap_config`); `MANYTALK_GC_COMPACT` when it is absent.
        "--gc-compact" => {
            runtime.gc_compact = Some(crate::session::parse_gc_compact(&value(
                args,
                i,
                "--gc-compact",
            )?)?);
        }
        // ADR-033 stage C, H.3 (slice WS-FC1): whether the load forms the frozen code region,
        // handed to the image's load (`RuntimeOptions::heap_config`); `MANYTALK_GC_FROZEN_CODE`
        // when it is absent. On every platform since slice WS-FC2 (Windows' arm).
        "--gc-frozen-code" => {
            runtime.gc_frozen_code = Some(crate::session::parse_gc_frozen_code(&value(
                args,
                i,
                "--gc-frozen-code",
            )?)?);
        }
        // ADR-032 E.10 (slice WS-K92): the idle trigger, handed to the session's scheduler
        // (`RuntimeOptions::gc_idle`); `MANYTALK_GC_IDLE` when it is absent.
        "--gc-idle" => {
            runtime.gc_idle = Some(crate::session::parse_gc_idle(&value(
                args,
                i,
                "--gc-idle",
            )?)?);
        }
        // ADR-036 B.1 (slice WS-J1a): the session's compiled code, on by default under the
        // parallel executor since slice WS-J5a; `MANYTALK_JIT` when it is absent. `on` needs the
        // parallel executor (`refuse_jit_under_reference`, checked once the options are read).
        "--jit" => runtime.jit = Some(crate::session::parse_jit(&value(args, i, "--jit")?)?),
        // Slice WS-K80 (D185): the size the code region grows up to; `MANYTALK_JIT_CODE_LIMIT`
        // when it is absent.
        "--jit-code-limit" => {
            runtime.jit_code_limit = Some(crate::session::parse_jit_code_limit(&value(
                args,
                i,
                "--jit-code-limit",
            )?)?);
        }
        // Slice WS-M2 (D201 (5)): every worker's method cache fixed at N sets;
        // `MANYTALK_METHOD_CACHE_SETS` when it is absent.
        "--method-cache-sets" => {
            runtime.method_cache_sets = Some(crate::session::parse_method_cache_sets(&value(
                args,
                i,
                "--method-cache-sets",
            )?)?);
        }
        flag if flag.starts_with("--level0=") => {
            return Err(format!(
                // ADR-022 A.1, ADR-028 A.2.
                "`{flag}` is not a form of Level 0: `--level0` (`--level0=restricted`) or \
                 `--level0=broad`"
            ));
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// `--low-latency` with either Level 0 form, in either order, is a usage error (ADR-037 F.3, J.6;
/// slice WS-Y2): Level 0 with the local space is a later amendment of the build, so Level 0's
/// modes have no on twin (`mt_interp`'s `Mode::Store`).
fn refuse_low_latency_with_level0(runtime: &RuntimeOptions) -> Result<(), String> {
    if runtime.low_latency && runtime.level0.is_on() {
        return Err(
            "`--low-latency` and `--level0` exclude each other: Level 0 with the process-local \
             young space is not built"
                .to_string(),
        );
    }
    Ok(())
}

/// The usage error of a runtime option given to a command it changes nothing for (slice WS-K25;
/// ADR-011 A's amendment of 2026-11-19): it names the option, as given, and where it applies.
fn not_an_option(flag: &str, command: &str) -> String {
    let article = if command.starts_with('i') || command == "mcp" {
        "an"
    } else {
        "a"
    };
    let applies = match flag {
        // ADR-011 A.1.
        "--seeds" | "--timeout" => "it applies to `test` alone",
        _ => "the runtime options apply to `run`, `test`, `serve`, `mcp` and `verify --fixpoint`",
    };
    format!("`{flag}` is not {article} {command} option: {applies}")
}

/// A command that opens no session — `build`, `inspect`, `convert`, `lint` — refuses a runtime
/// option given before it, `before`, the first one given (slice WS-K25; ADR-011 A); its help, asked
/// for after the command, is printed as before.
fn without_session(
    command: &str,
    parsed: Result<Command, String>,
    before: Option<&str>,
) -> Result<Command, String> {
    match (parsed, before) {
        (Ok(Command::Help(name)), _) => Ok(Command::Help(name)),
        (parsed, None) => parsed,
        (_, Some(flag)) => Err(not_an_option(flag, command)),
    }
}

/// `--seeds` and `--timeout` are `test`'s alone (ADR-011 A.1): given to `run`, `serve` or `verify
/// --fixpoint`, before the command or after it, either is a usage error (slice WS-K25).
fn refuse_test_options(runtime: &RuntimeOptions, command: &str) -> Result<(), String> {
    if runtime.seeds.is_some() {
        return Err(not_an_option("--seeds", command));
    }
    if runtime.timeout.is_some() {
        return Err(not_an_option("--timeout", command));
    }
    Ok(())
}

/// `run` and `serve` use all cores, and compiled code with them, unless an option says which
/// executor runs (the administrator's decision D269; [`RuntimeOptions::executor_option`]). With
/// `--reference`, or with a `--seed` alone, that is the reference executor, and `--jit on` is
/// refused.
fn all_cores_by_default(runtime: &mut RuntimeOptions) -> Result<(), String> {
    match runtime.executor_option {
        None => {
            runtime.executor = RuntimeOptions::on_all_cores().executor;
            Ok(())
        }
        Some("--seed") if runtime.jit == Some(true) => Err(
            "`--jit on` needs the parallel executor (`--parallel` or `--workers <n>`): `--seed` \
             alone asks for the reference executor, which runs no compiled code"
                .to_string(),
        ),
        Some(_) => refuse_jit_under_reference(runtime),
    }
}

/// `--jit on` with the reference executor — `--reference`, or the default of `test`, `mcp` and
/// `verify --fixpoint` — is a usage error (ADR-036 B.8, ADR-011 A's amendment of slice WS-J1a): the
/// reference executor stays the interpreter and the oracle, and runs no compiled code.
fn refuse_jit_under_reference(runtime: &RuntimeOptions) -> Result<(), String> {
    if runtime.jit == Some(true) && !runtime.is_parallel() {
        return Err(
            "`--jit on` needs the parallel executor (`--parallel` or `--workers <n>`): the \
             reference executor runs no compiled code"
                .to_string(),
        );
    }
    Ok(())
}

/// Parses the arguments after the program name.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let mut runtime = RuntimeOptions::default();
    let mut reference = false;
    let mut command = None;
    // The first runtime option given before the command, as given: the commands that open no
    // session refuse it (slice WS-K25).
    let mut before: Option<&str> = None;
    let all: Vec<&String> = args.iter().collect();
    let mut i = 0;
    while i < all.len() {
        match all[i].as_str() {
            "--help" | "-h" => return Ok(Command::Help(None)),
            "--version" | "-V" => return Ok(Command::Version),
            "--reference" => {
                reference = true;
                parse_runtime_flag(&all, &mut i, &mut runtime)?;
                before.get_or_insert("--reference");
                i += 1;
            }
            other if other.starts_with('-') => {
                if !parse_runtime_flag(&all, &mut i, &mut runtime)? {
                    return Err(format!("unknown global option `{other}`"));
                }
                before.get_or_insert(other);
                i += 1;
            }
            _ => {
                command = Some(all[i].clone());
                i += 1;
                break;
            }
        }
    }
    let Some(command) = command else {
        return Err("a command is required".to_string());
    };
    let rest: Vec<&String> = all[i..].to_vec();
    match command.as_str() {
        "help" => Ok(Command::Help(rest.first().map(|s| s.to_string()))),
        "version" => Ok(Command::Version),
        // ADR-022 A.1, I (slice M8.0): `build` takes no `--level0` — the boot phase never
        // speculates —, given before the command as after it (`parse_build` refuses it there);
        // since slice M9.0 in either form (ADR-028 A.2).
        "build" if runtime.level0.is_on() => {
            Err("`--level0` is not a build option: the boot phase never speculates".to_string())
        }
        // ADR-032 E.8: `run`, `test`, `serve` and `verify --fixpoint` take the ceiling and the
        // fixed heap, not `build`.
        "build" if runtime.heap_limit_words.is_some() => Err(
            "`--heap-limit` is not a build option: give it to the command that runs the image"
                .to_string(),
        ),
        "build" if runtime.heap_fixed_words.is_some() => Err(
            "`--heap-fixed` is not a build option: give it to the command that runs the image"
                .to_string(),
        ),
        "build" if runtime.gc_threads.is_some() => {
            // ADR-032 D.4.
            Err(
                "`--gc-threads` is not a build option: give it to the command that runs the image"
                    .to_string(),
            )
        }
        "build" if runtime.gc_placement.is_some() => {
            // ADR-032 D.3.
            Err("`--gc-placement` is not a build option: give it to the command that runs the image".to_string())
        }
        "build" if runtime.gc_compact.is_some() => {
            // ADR-034 B.1.
            Err(
                "`--gc-compact` is not a build option: give it to the command that runs the image"
                    .to_string(),
            )
        }
        // ADR-033 G.1: the build forms no region — its heap is the one a save writes (G.5).
        "build" if runtime.gc_frozen_code.is_some() => Err(
            "`--gc-frozen-code` is not a build option: the build forms no frozen region"
                .to_string(),
        ),
        // Slice WS-K25: every other runtime option before `build` changed nothing; now refused
        // as the ones above are, the build's help excepted.
        "build" => without_session("build", parse_build(&rest), before),
        "run" => parse_run(&rest, runtime),
        "test" => parse_test(&rest, runtime),
        "serve" => parse_serve(&rest, runtime),
        "mcp" => parse_mcp(&rest, runtime),
        "new" => without_session(
            "new",
            crate::new_project::parse(&rest)
                .map(|path| path.map_or(Command::Help(Some("new".into())), Command::New)),
            before,
        ),
        "convert" => without_session(
            "convert",
            crate::convert::parse(&rest)
                .map(|c| c.map_or(Command::Help(Some("convert".into())), Command::Convert)),
            before,
        ),
        "lint" => without_session(
            "lint",
            crate::lint::parse(&rest)
                .map(|l| l.map_or(Command::Help(Some("lint".into())), Command::Lint)),
            before,
        ),
        "inspect" => without_session(
            "inspect",
            match rest.as_slice() {
                [image] if !image.starts_with('-') => Ok(Command::Inspect(PathBuf::from(image))),
                [flag] if is_help(flag) => Ok(Command::Help(Some("inspect".into()))),
                _ => Err("inspect takes exactly one image path".to_string()),
            },
            before,
        ),
        "verify" => parse_verify(&rest, runtime, before),
        c if COMMANDS.contains(&c) => Ok(Command::NotImplemented {
            name: c.to_string(),
            reference,
        }),
        other => Err(format!("unknown command `{other}`")),
    }
}

fn is_help(flag: &str) -> bool {
    matches!(flag, "--help" | "-h")
}

fn value(args: &[&String], i: &mut usize, flag: &str) -> Result<String, String> {
    *i += 1;
    args.get(*i)
        .map(|s| s.to_string())
        .ok_or_else(|| format!("{flag} needs a value"))
}

/// Takes `dir` as the directory `flag` names, which is given at most once and not empty.
fn once(slot: &mut Option<PathBuf>, flag: &str, dir: &str) -> Result<(), String> {
    if slot.is_some() {
        return Err(format!("{flag} is given twice"));
    }
    if dir.is_empty() {
        return Err(format!("{flag} needs a directory"));
    }
    *slot = Some(PathBuf::from(dir));
    Ok(())
}

/// What `run --connect` grants (TESSERA's decisions T32 and T70): a port from 1 to 65535, as `mcp
/// header --port` takes one, which is `127.0.0.1`'s, or an address with its port; anything else is a
/// usage error.
fn connect_address(text: &str) -> Result<SocketAddr, String> {
    if text.contains([':', '.', '[']) {
        return network_address("--connect", text);
    }
    text.parse::<u16>()
        .ok()
        .filter(|port| *port != 0)
        .map(crate::host::loopback)
        .ok_or_else(|| format!("`{text}` is not a port number (1–65535)"))
}

/// The address with its port that `option` was given ([`mt_net::parse_endpoint`]; T70).
fn network_address(option: &str, text: &str) -> Result<SocketAddr, String> {
    mt_net::parse_endpoint(text).map_err(|why| format!("{option}: {why}"))
}

fn parse_build(args: &[&String]) -> Result<Command, String> {
    let mut roots = Vec::new();
    let mut output = None;
    let mut options = BootOptions::default();
    let mut no_boot = false;
    let mut project = ProjectArgs::default();
    let mut i = 0;
    while i < args.len() {
        if project.parse_flag(args, &mut i)? {
            i += 1;
            continue;
        }
        match args[i].as_str() {
            "-o" | "--output" => output = Some(PathBuf::from(value(args, &mut i, "-o")?)),
            "--no-sources" => options.include_sources = false,
            "--no-boot" => no_boot = true,
            "--salt" => options.hash_salt = parse_u64(&value(args, &mut i, "--salt")?)?,
            "--id-key" => options.id_key = parse_u64(&value(args, &mut i, "--id-key")?)?,
            "--extra-global" => options
                .extra_globals
                .push(value(args, &mut i, "--extra-global")?),
            flag if is_help(flag) => return Ok(Command::Help(Some("build".into()))),
            flag if flag.starts_with('-') => {
                return Err(format!("unknown build option `{flag}`"));
            }
            path => roots.push(PathBuf::from(path)),
        }
        i += 1;
    }
    project.check()?;
    if project.is_project() {
        if let Some(root) = roots.first() {
            return Err(format!(
                "unexpected argument `{}`: --project names the roots (the kernel's corpus and the project's sources)",
                root.display()
            ));
        }
    } else {
        if roots.is_empty() {
            return Err("build needs a corpus directory".to_string());
        }
        if output.is_none() {
            return Err("build needs -o <image>".to_string());
        }
    }
    Ok(Command::Build(BuildArgs {
        roots,
        output,
        project,
        options,
        no_boot,
    }))
}

/// `verify <corpus-dir> <image> [--fixpoint] [--package <name>]` with the runtime flags of the
/// fixpoint's process (ADR-021 B.4; slices WS-B6.2 and WS-B6.3: without `--package` the whole
/// corpus). Without `--fixpoint` `verify` opens no session, so a runtime option, given before
/// the command (`before`, the first one) or after it, is a usage error, and `--seeds` and
/// `--timeout` are one with it too (slice WS-K25).
fn parse_verify(
    args: &[&String],
    runtime: RuntimeOptions,
    before: Option<&str>,
) -> Result<Command, String> {
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut fixpoint = false;
    let mut package = None;
    let mut runtime = runtime;
    let mut first_runtime = before;
    let mut project = ProjectArgs::default();
    let mut i = 0;
    while i < args.len() {
        if project.parse_flag(args, &mut i)? {
            i += 1;
            continue;
        }
        match args[i].as_str() {
            "--fixpoint" => fixpoint = true,
            "--package" => package = Some(value(args, &mut i, "--package")?),
            flag if is_help(flag) => return Ok(Command::Help(Some("verify".into()))),
            flag if flag.starts_with('-') => {
                if !parse_runtime_flag(args, &mut i, &mut runtime)? {
                    return Err(format!("unknown verify option `{flag}`"));
                }
                first_runtime.get_or_insert(flag);
            }
            path => paths.push(PathBuf::from(path)),
        }
        i += 1;
    }
    project.check()?;
    if project.is_project() {
        if paths.len() > 1 {
            return Err(
                "verify --project takes at most an image path: --project names the roots"
                    .to_string(),
            );
        }
    } else if paths.len() < 2 {
        return Err("verify takes a corpus directory and an image path".to_string());
    }
    if package.is_some() && !fixpoint {
        return Err("--package needs --fixpoint".to_string());
    }
    refuse_test_options(&runtime, "verify")?;
    if let (false, Some(flag)) = (fixpoint, first_runtime) {
        return Err(format!(
            // ADR-021 B.4.
            "`{flag}` needs `--fixpoint`: the runtime options configure the fixpoint's session, \
             and `verify` opens none without it"
        ));
    }
    refuse_jit_under_reference(&runtime)?;
    let image = paths.pop();
    Ok(Command::Verify {
        roots: paths,
        image,
        project,
        fixpoint: fixpoint.then_some(FixpointArgs { package, runtime }),
    })
}

fn parse_run(args: &[&String], runtime: RuntimeOptions) -> Result<Command, String> {
    let mut run = RunArgs {
        runtime,
        ..RunArgs::default()
    };
    let mut i = 0;
    while i < args.len() {
        if run.project.parse_flag(args, &mut i)? {
            i += 1;
            continue;
        }
        match args[i].as_str() {
            "--eval" | "-e" => run.eval = Some(value(args, &mut i, "--eval")?),
            "--image" => run.image = Some(PathBuf::from(value(args, &mut i, "--image")?)),
            // ADR-T01 F row H12 (TESSERA's decision T28): a long-running node's two options.
            "--no-step-limit" => run.no_step_limit = true,
            "--build-dir" => {
                let dir = value(args, &mut i, "--build-dir")?;
                if run.build_dir.is_some() {
                    return Err("--build-dir is given twice".to_string());
                }
                run.build_dir = Some(PathBuf::from(dir));
            }
            // TESSERA's decisions T32 and T70: what `netConnect` may reach, repeatable, and
            // where the image may listen beyond loopback.
            "--connect" => {
                let text = value(args, &mut i, "--connect")?;
                run.connect.push(connect_address(&text)?);
            }
            "--listen" => {
                let text = value(args, &mut i, "--listen")?;
                run.listen.push(network_address("--listen", &text)?);
            }
            // ADR-T01 F row H5: the data directory, at most once.
            "--data-dir" => {
                let dir = value(args, &mut i, "--data-dir")?;
                if run.data_dir.is_some() {
                    return Err("--data-dir is given twice".to_string());
                }
                if dir.is_empty() {
                    return Err("--data-dir needs a directory".to_string());
                }
                run.data_dir = Some(PathBuf::from(dir));
            }
            // ADR-T01 F row H8: the directories of keys and of secrets, each at most once.
            "--keys-dir" => {
                let dir = value(args, &mut i, "--keys-dir")?;
                once(&mut run.keys_dir, "--keys-dir", &dir)?;
            }
            "--secrets-dir" => {
                let dir = value(args, &mut i, "--secrets-dir")?;
                once(&mut run.secrets_dir, "--secrets-dir", &dir)?;
            }
            flag if is_help(flag) => return Ok(Command::Help(Some("run".into()))),
            flag if flag.starts_with('-') => {
                if !parse_runtime_flag(args, &mut i, &mut run.runtime)? {
                    return Err(format!("unknown run option `{flag}`"));
                }
            }
            path => {
                if run.image.is_some() {
                    return Err(format!("unexpected argument `{path}`"));
                }
                run.image = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }
    refuse_test_options(&run.runtime, "run")?;
    all_cores_by_default(&mut run.runtime)?;
    refuse_image_with_project(&run.project, run.image.as_deref())?;
    if run.build_dir.is_some() && !run.project.is_project() {
        return Err(
            "`--build-dir` needs `--project`: it names the directory the project's image is built into, instead of <project>/build/ (an image given with --image is not built)"
                .to_string(),
        );
    }
    Ok(Command::Run(run))
}

fn parse_test(args: &[&String], runtime: RuntimeOptions) -> Result<Command, String> {
    let mut test = TestArgs {
        runtime,
        ..TestArgs::default()
    };
    let mut output_flag = "-o";
    let mut i = 0;
    while i < args.len() {
        if test.project.parse_flag(args, &mut i)? {
            i += 1;
            continue;
        }
        match args[i].as_str() {
            "--image" => test.image = Some(PathBuf::from(value(args, &mut i, "--image")?)),
            "--filter" => test.filters.push(value(args, &mut i, "--filter")?),
            "--coverage" => test.coverage = true,
            flag @ ("-o" | "--output") => {
                output_flag = flag;
                test.output = Some(PathBuf::from(value(args, &mut i, "-o")?));
            }
            "--jobs" => {
                // Slice WS-K86: the tests in N sessions side by side, each a process of its own
                // (`test::jobs`).
                let text = value(args, &mut i, "--jobs")?;
                test.jobs = u32::try_from(parse_u64(&text)?)
                    .ok()
                    .filter(|n| (1..=crate::test::MAX_JOBS).contains(n))
                    .ok_or_else(|| {
                        format!(
                            "`{text}` is not a job count between 1 and {}",
                            crate::test::MAX_JOBS
                        )
                    })?;
            }
            "--timings" => test.timings = Some(PathBuf::from(value(args, &mut i, "--timings")?)),
            "--test-budget" => {
                // ADR-022 J row 8 (slice WS-D8.1): a soak's per-test budget, a multiple of the
                // per-test limit (`RuntimeOptions::test_budget_limit`); 0 sets none.
                let text = value(args, &mut i, "--test-budget")?;
                test.runtime.test_budget = u32::try_from(parse_u64(&text)?).map_err(|_| {
                    format!("`{text}` is not a test budget: a multiple of the per-test limit")
                })?;
            }
            flag if is_help(flag) => return Ok(Command::Help(Some("test".into()))),
            flag => {
                if !parse_runtime_flag(args, &mut i, &mut test.runtime)? {
                    return Err(format!("unknown test option `{flag}`"));
                }
            }
        }
        i += 1;
    }
    // Slice WS-K25: the file `-o` names is the results file `--coverage` writes; alone it wrote
    // nothing. `--coverage` without `-o` is refused when the command runs (`test::run`, exit 2).
    if test.output.is_some() && !test.coverage {
        return Err(format!(
            "`{output_flag}` needs `--coverage`: it names the results file `--coverage` writes, \
             and `test` writes none without it"
        ));
    }
    // Slice WS-K86: `--timings` plans the sessions of `--jobs` above 1; without them it would
    // change nothing (slice WS-K25's rule).
    if test.timings.is_some() && test.jobs <= 1 {
        return Err(
            "`--timings` needs `--jobs <n>` above 1: it plans the sessions the tests run in side \
             by side, and one job runs them all in one"
                .to_string(),
        );
    }
    refuse_jit_under_reference(&test.runtime)?;
    refuse_image_with_project(&test.project, test.image.as_deref())?;
    Ok(Command::Test(test))
}

fn parse_serve(args: &[&String], runtime: RuntimeOptions) -> Result<Command, String> {
    let mut serve = ServeArgs {
        runtime,
        ..ServeArgs::default()
    };
    let mut i = 0;
    while i < args.len() {
        if serve.project.parse_flag(args, &mut i)? {
            i += 1;
            continue;
        }
        match args[i].as_str() {
            "--image" => serve.image = Some(PathBuf::from(value(args, &mut i, "--image")?)),
            "--port" => {
                let text = value(args, &mut i, "--port")?;
                serve.port = text
                    .parse()
                    .map_err(|_| format!("`{text}` is not a port number (0–65535)"))?;
            }
            "--assets-dir" => {
                serve.assets_dir = Some(PathBuf::from(value(args, &mut i, "--assets-dir")?));
            }
            "--sources-dir" => {
                serve.sources_dir = Some(PathBuf::from(value(args, &mut i, "--sources-dir")?));
            }
            "--open" => serve.open = true,
            "--token-file" => {
                serve.token_file = Some(PathBuf::from(value(args, &mut i, "--token-file")?));
            }
            "--mcp" => serve.mcp = true,
            "--mcp-token-file" => {
                serve.mcp_token_file =
                    Some(PathBuf::from(value(args, &mut i, "--mcp-token-file")?));
            }
            "--mcp-tools" => {
                serve.mcp_tools = Some(crate::mcp::ToolProfile::parse(&value(
                    args,
                    &mut i,
                    "--mcp-tools",
                )?)?);
            }
            "--watch" => {
                let watch =
                    crate::mcp::NoticeOptions::parse_watch(&value(args, &mut i, "--watch")?)?;
                serve.mcp_notices.get_or_insert_with(Default::default).watch = watch;
            }
            "--approval" => {
                let task =
                    crate::mcp::NoticeOptions::parse_approval(&value(args, &mut i, "--approval")?)?;
                serve
                    .mcp_notices
                    .get_or_insert_with(Default::default)
                    .approval_task = task;
            }
            "--approve-in" => {
                let browser = crate::mcp::NoticeOptions::parse_approve_in(&value(
                    args,
                    &mut i,
                    "--approve-in",
                )?)?;
                serve
                    .mcp_notices
                    .get_or_insert_with(Default::default)
                    .approve_in_browser = browser;
            }
            "--writer" => {
                let writer =
                    crate::mcp::NoticeOptions::parse_writer(&value(args, &mut i, "--writer")?)?;
                serve
                    .mcp_notices
                    .get_or_insert_with(Default::default)
                    .writer = writer;
            }
            flag if is_help(flag) => return Ok(Command::Help(Some("serve".into()))),
            flag => {
                if !parse_runtime_flag(args, &mut i, &mut serve.runtime)? {
                    return Err(format!("unknown serve option `{flag}`"));
                }
            }
        }
        i += 1;
    }
    refuse_test_options(&serve.runtime, "serve")?;
    all_cores_by_default(&mut serve.runtime)?;
    refuse_image_with_project(&serve.project, serve.image.as_deref())?;
    if serve.project.is_project() && serve.sources_dir.is_some() {
        return Err(
            // ADR-035 B.5.
            "`--sources-dir` is not a --project option: under a project the browser writes the project's sources root, and nothing else"
                .to_string(),
        );
    }
    if !serve.mcp
        && (serve.mcp_token_file.is_some()
            || serve.mcp_tools.is_some()
            || serve.mcp_notices.is_some())
    {
        return Err(
            // ADR-035 C.5.
            "`--mcp-token-file`, `--mcp-tools`, `--watch`, `--approval`, `--approve-in` and `--writer` are options of the MCP endpoint: add `--mcp`"
                .to_string(),
        );
    }
    Ok(Command::Serve(serve))
}

/// Parses `manytalk mcp header`'s arguments (ADR-035 D.3; slice WS-MC3): the MCP token's file,
/// or the port of the server whose default file it is.
fn parse_mcp_header(args: &[&String]) -> Result<Command, String> {
    let mut file = None;
    let mut port = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--token-file" => {
                file = Some(PathBuf::from(value(args, &mut i, "--token-file")?));
            }
            "--port" => {
                let text = value(args, &mut i, "--port")?;
                port = Some(
                    text.parse::<u16>()
                        .ok()
                        .filter(|port| *port != 0)
                        .ok_or_else(|| format!("`{text}` is not a port number (1–65535)"))?,
                );
            }
            flag if is_help(flag) => return Ok(Command::Help(Some("mcp".into()))),
            flag => return Err(format!("unknown mcp header option `{flag}`")),
        }
        i += 1;
    }
    let source = match (file, port) {
        (Some(file), None) => crate::mcp::HeaderSource::File(file),
        (None, Some(port)) => crate::mcp::HeaderSource::Port(port),
        _ => {
            return Err(
                // ADR-035 D.3.
                "`mcp header` reads one MCP token's file: give `--token-file <file>` or `--port <n>`"
                    .to_string(),
            );
        }
    };
    Ok(Command::McpHeader(source))
}

/// Parses `manytalk mcp`'s arguments (ADR-035 C.3; slice WS-MC1b).
fn parse_mcp(args: &[&String], runtime: RuntimeOptions) -> Result<Command, String> {
    if args.first().is_some_and(|first| first.as_str() == "header") {
        if runtime != RuntimeOptions::default() {
            return Err("`mcp header` takes no runtime option".to_string());
        }
        return parse_mcp_header(&args[1..]);
    }
    let mut mcp = crate::mcp::McpArgs {
        runtime,
        ..crate::mcp::McpArgs::default()
    };
    // Slice WS-CC3: `--browser on` is `--web-port 0 --open`, a `--web-port` given keeping its port.
    let mut browser = false;
    let mut i = 0;
    while i < args.len() {
        if mcp.project.parse_flag(args, &mut i)? {
            i += 1;
            continue;
        }
        match args[i].as_str() {
            "--image" => mcp.image = Some(PathBuf::from(value(args, &mut i, "--image")?)),
            "--web-port" => {
                let text = value(args, &mut i, "--web-port")?;
                mcp.web_port = Some(
                    text.parse()
                        .map_err(|_| format!("`{text}` is not a port number (0–65535)"))?,
                );
            }
            "--token-file" => {
                mcp.token_file = Some(PathBuf::from(value(args, &mut i, "--token-file")?));
            }
            "--open" => mcp.open = true,
            "--browser" => {
                browser = crate::mcp::parse_browser(&value(args, &mut i, "--browser")?)?;
            }
            "--trace-file" => {
                mcp.trace_file = Some(PathBuf::from(value(args, &mut i, "--trace-file")?));
            }
            "--list-tools" => mcp.list_tools = true,
            "--mcp-tools" => {
                mcp.tools = crate::mcp::ToolProfile::parse(&value(args, &mut i, "--mcp-tools")?)?;
            }
            "--watch" => {
                mcp.notices.watch =
                    crate::mcp::NoticeOptions::parse_watch(&value(args, &mut i, "--watch")?)?;
            }
            "--approval" => {
                mcp.notices.approval_task =
                    crate::mcp::NoticeOptions::parse_approval(&value(args, &mut i, "--approval")?)?;
            }
            "--approve-in" => {
                mcp.notices.approve_in_browser = crate::mcp::NoticeOptions::parse_approve_in(
                    &value(args, &mut i, "--approve-in")?,
                )?;
            }
            "--writer" => {
                mcp.notices.writer =
                    crate::mcp::NoticeOptions::parse_writer(&value(args, &mut i, "--writer")?)?;
            }
            flag if is_help(flag) => return Ok(Command::Help(Some("mcp".into()))),
            flag => {
                if !parse_runtime_flag(args, &mut i, &mut mcp.runtime)? {
                    return Err(format!("unknown mcp option `{flag}`"));
                }
            }
        }
        i += 1;
    }
    refuse_test_options(&mcp.runtime, "mcp")?;
    refuse_jit_under_reference(&mcp.runtime)?;
    refuse_image_with_project(&mcp.project, mcp.image.as_deref())?;
    if browser {
        mcp.web_port.get_or_insert(0);
        mcp.open = true;
    }
    if mcp.list_tools && (mcp.web_port.is_some() || mcp.trace_file.is_some() || mcp.open) {
        return Err("`--list-tools` prints the tool table and serves nothing".to_string());
    }
    // Slice WS-CC3: the browser tools' URL, with its token, goes to the file, to the browser, or
    // to both — never to standard output, which carries MCP messages alone (ADR-035 C.3, D.3).
    if mcp.web_port.is_none() && (mcp.token_file.is_some() || mcp.open) {
        return Err(format!(
            "`{}` belongs to the browser tools: add `--web-port <n>`, which serves them, or give `--browser on` (a free port, the browser opened on it)",
            if mcp.open { "--open" } else { "--token-file" }
        ));
    }
    if mcp.web_port.is_some() && mcp.token_file.is_none() && !mcp.open {
        return Err(
            "`--web-port` needs `--token-file` or `--open`: standard output carries MCP messages alone, so the browser tools' URL, with its token, goes to the file or to the browser"
                .to_string(),
        );
    }
    if mcp.notices.approve_in_browser && mcp.web_port.is_none() {
        return Err(
            // D142.
            "`--approve-in browser` takes the user's approval in the browser page alone: add `--web-port` with `--token-file` or `--open`, or `--browser on`, which serve the page on the same image"
                .to_string(),
        );
    }
    Ok(Command::Mcp(mcp))
}

/// `--project` and `--kernel` checked, and `--image` refused beside `--project`: a project's
/// image is the one its build makes (ADR-035 B.3).
fn refuse_image_with_project(project: &ProjectArgs, image: Option<&Path>) -> Result<(), String> {
    project.check()?;
    if project.is_project() && image.is_some() {
        return Err(
            "`--image` is not a --project option: the command builds the project's image afresh and runs it"
                .to_string(),
        );
    }
    Ok(())
}

/// Runs a parsed command.
pub fn run(command: Command) -> ExitCode {
    match command {
        Command::Help(None) => {
            out!("{USAGE}");
            #[cfg(windows)]
            out!("{ZEROED_SEMISPACES_USAGE}");
            ExitCode::SUCCESS
        }
        Command::Help(Some(name)) => match name.as_str() {
            "new" => {
                out!("{}", crate::new_project::NEW_USAGE);
                ExitCode::SUCCESS
            }
            "build" => {
                out!("{BUILD_USAGE}");
                ExitCode::SUCCESS
            }
            "inspect" => {
                out!("{INSPECT_USAGE}");
                ExitCode::SUCCESS
            }
            "verify" => {
                out!("{VERIFY_USAGE}");
                ExitCode::SUCCESS
            }
            "run" => {
                out!("{RUN_USAGE}");
                ExitCode::SUCCESS
            }
            "test" => {
                out!("{TEST_USAGE}");
                ExitCode::SUCCESS
            }
            "serve" => {
                out!("{SERVE_USAGE}");
                ExitCode::SUCCESS
            }
            "mcp" => {
                out!("{MCP_USAGE}");
                ExitCode::SUCCESS
            }
            "convert" => {
                out!("{}", crate::convert::CONVERT_USAGE);
                ExitCode::SUCCESS
            }
            "lint" => {
                out!("{}", crate::lint::LINT_USAGE);
                ExitCode::SUCCESS
            }
            other if COMMANDS.contains(&other) => {
                outln!("manytalk {other}: not implemented yet; see docs/maintain/roadmap.md");
                ExitCode::SUCCESS
            }
            other => {
                errln!("manytalk: unknown command `{other}`\n");
                out!("{USAGE}");
                #[cfg(windows)]
                out!("{ZEROED_SEMISPACES_USAGE}");
                ExitCode::from(2)
            }
        },
        Command::New(path) => crate::new_project::execute(&path),
        Command::Version => {
            // ADR-021 G.2 (slice M7.0): the three format versions beside the release version,
            // since a user who reports an image mismatch needs them.
            outln!(
                "manytalk {} (image format {}, bytecode {}, runtime layout {})",
                env!("CARGO_PKG_VERSION"),
                mt_heap::FORMAT_VERSION,
                mt_bytecode::BYTECODE_VERSION,
                RUNTIME_LAYOUT_VERSION
            );
            ExitCode::SUCCESS
        }
        Command::Build(args) => build(&args),
        Command::Inspect(image) => inspect(&image),
        Command::Verify {
            roots,
            image,
            project,
            fixpoint,
        } => verify(&roots, image.as_deref(), &project, fixpoint.as_ref()),
        Command::Run(args) => crate::run::run(&args),
        Command::Test(args) => crate::test::run(&args),
        Command::Serve(args) => crate::serve::run(&args),
        Command::Mcp(args) => crate::mcp::run(&args),
        Command::McpHeader(source) => crate::mcp::header(&source),
        Command::Convert(args) => crate::convert::run(&args),
        Command::Lint(args) => crate::lint::run(&args),
        Command::NotImplemented { name, reference } => {
            let mode = if reference { " (reference mode)" } else { "" };
            errln!("manytalk {name}{mode}: not implemented yet; see docs/maintain/roadmap.md");
            ExitCode::from(2)
        }
    }
}

/// The roots, the image and the application's packages a build or a verification works on:
/// `--project`'s (ADR-035 B.2, B.3), or the roots given, in whatever order: the kernel's corpus first,
/// every other root an application's. `Err` after printing why, a kernel of another runtime layout
/// included ([`crate::session::check_kernel_layout`]).
struct Roots {
    roots: Vec<PathBuf>,
    image: Option<PathBuf>,
    application: Vec<String>,
    project: Option<ResolvedProject>,
}

impl Roots {
    fn of(
        command: &str,
        roots: &[PathBuf],
        image: Option<&Path>,
        project: &ProjectArgs,
    ) -> Result<Roots, ExitCode> {
        let fail = |message: String| {
            errln!("manytalk {command}: {message}");
            ExitCode::from(1)
        };
        let resolved = crate::project::resolve(project).map_err(fail)?;
        if let Some(project) = &resolved {
            project.check_kernel().map_err(fail)?;
        }
        for (at, root) in roots.iter().enumerate() {
            // The command as it was given, with the right corpus in this root's place.
            let line = |corpus: Word| {
                let mut words: Vec<Word> = roots.iter().map(|root| Word::Path(root)).collect();
                words[at] = corpus;
                words.extend((command == "build").then_some(Word::Option("-o")));
                words.extend(image.map(Word::Path));
                command_line(&format!("manytalk {command}"), &words)
            };
            crate::session::check_kernel_layout(root, None, Some(&line)).map_err(fail)?;
        }
        match resolved {
            Some(resolved) => Ok(Roots {
                roots: resolved.roots().to_vec(),
                image: Some(image.map_or_else(|| resolved.image(), Path::to_path_buf)),
                application: resolved.application.clone(),
                project: Some(resolved),
            }),
            None => {
                let mut roots = roots.to_vec();
                crate::project::kernel_first(&mut roots);
                let mut application = Vec::new();
                for root in roots.iter().skip(1) {
                    application.extend(
                        mt_syntax::tonel::package_names(root).map_err(|e| fail(e.to_string()))?,
                    );
                }
                Ok(Roots {
                    roots,
                    image: image.map(Path::to_path_buf),
                    application,
                    project: None,
                })
            }
        }
    }

    fn plan(&self, options: &BootOptions) -> Result<mt_boot::BootPlan, mt_syntax::TonelError> {
        let roots: Vec<&Path> = self.roots.iter().map(PathBuf::as_path).collect();
        plan_roots(&roots, options)
    }

    /// The roots as the report names them: the one corpus, or every root joined.
    fn describe(&self) -> String {
        let roots: Vec<String> = self.roots.iter().map(|r| r.display().to_string()).collect();
        roots.join(" and ")
    }
}

fn build(args: &BuildArgs) -> ExitCode {
    let started = Instant::now();
    let options = BootOptions {
        primitive_effects: primitive_effects(),
        ..args.options.clone()
    };
    let roots = match Roots::of("build", &args.roots, args.output.as_deref(), &args.project) {
        Ok(roots) => roots,
        Err(code) => return code,
    };
    let output = roots
        .image
        .clone()
        .expect("the parser requires -o without --project");
    let plan = match roots.plan(&options) {
        Ok(plan) => plan,
        Err(error) => {
            errln!("{error}");
            errln!("manytalk build: cannot read the corpus; no image written");
            return ExitCode::from(1);
        }
    };
    outln!("{}", plan.summary);
    if let Some(project) = &roots.project {
        outln!(
            "project {}: {}; application packages: {}",
            project.project.name(),
            project.describe(),
            if roots.application.is_empty() {
                "none".to_string()
            } else {
                roots.application.join(", ")
            }
        );
    }
    // Boundary-capture warnings (slice A13): reported, never fatal.
    for warning in &plan.warnings {
        errln!("warning: {warning}");
    }
    for unknown in roots.project.iter().flat_map(ResolvedProject::unknown_keys) {
        errln!("warning: {unknown}");
    }
    if !plan.is_ok() {
        for error in &plan.errors {
            errln!("{error}");
        }
        errln!(
            "manytalk build: {} error{}; no image written",
            plan.errors.len(),
            if plan.errors.len() == 1 { "" } else { "s" }
        );
        return ExitCode::from(1);
    }
    let problem = roots.project.as_ref().and_then(|p| p.run_problem(&plan));
    if let Some(problem) = problem {
        errln!("{problem}");
        errln!("manytalk build: 1 error; no image written");
        return ExitCode::from(1);
    }
    if roots.project.is_some()
        && let Some(parent) = output.parent()
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        errln!(
            "manytalk build: cannot create {}: {error}",
            parent.display()
        );
        return ExitCode::from(1);
    }
    match crate::build::build_application(
        &plan,
        &options,
        !args.no_boot,
        &roots.application,
        (roots.project.as_ref())
            .and_then(ResolvedProject::run)
            .map(|run| run.source.as_str()),
        &output,
    ) {
        Ok(outcome) => {
            if let Some(project) = &roots.project {
                project.report_entry_warnings(&outcome);
            }
            let report = &outcome.report;
            outln!(
                "{}: {} bytes ({} heap words, {} objects allocated), {}",
                output.display(),
                report.image_bytes,
                report.heap_words,
                report.objects_allocated,
                report.stats
            );
            match outcome.boot_selector {
                Some(selector) => outln!(
                    "boot: Smalltalk {selector} done in {:.3} s, {} steps",
                    outcome.boot_elapsed.as_secs_f64(),
                    outcome.boot_steps
                ),
                None => outln!("boot: skipped (--no-boot); the image is pre-boot"),
            }
            if !outcome.boot_transcript.is_empty() {
                outln!("boot transcript:\n{}", outcome.boot_transcript.trim_end());
            }
            if let Some(load) = &outcome.load {
                outln!(
                    // ADR-035 B.7.
                    "load: {} methods of the application installed after the boot ({} checked absent before), {} facilities bound, class-side initialize run for {} of {} classes{}, their class sides sealed, in {:.3} s",
                    load.methods,
                    load.absent_before,
                    load.facilities,
                    load.initialized.len(),
                    load.classes,
                    if load.initialized.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", load.initialized.join(", "))
                    },
                    load.elapsed.as_secs_f64()
                );
                if !load.transcript.is_empty() {
                    outln!("load transcript:\n{}", load.transcript.trim_end());
                }
            }
            outln!(
                "corpus hash {}; built in {:.3} s",
                plan.corpus_hash_hex(),
                started.elapsed().as_secs_f64()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            errln!("manytalk build: {error}");
            ExitCode::from(1)
        }
    }
}

fn read_image(path: &Path) -> Result<Vec<u8>, ExitCode> {
    std::fs::read(path).map_err(|error| {
        errln!("manytalk: cannot read {}: {error}", path.display());
        ExitCode::from(1)
    })
}

/// Whether `registry` — this binary's, [`primitive_registry`] — implements the primitive `name`
/// (it is in the registry and not the always-failing placeholder). The caller builds the registry
/// once for all its names (ADR-022 J row 7, slice WS-E9.1), where `inspect` built one — the
/// three tables indexed by name — for every name it printed.
pub fn primitive_is_implemented(registry: &PrimitiveRegistry, name: &str) -> bool {
    registry.is_implemented(name)
}

fn inspect(image: &Path) -> ExitCode {
    if image.is_dir() {
        return crate::packages::inspect_corpus(image);
    }
    let bytes = match read_image(image) {
        Ok(bytes) => bytes,
        Err(code) => return code,
    };
    match inspect_image(&bytes) {
        Ok(report) => {
            outln!("{}:", image.display());
            out!("{report}");
            let registry = primitive_registry();
            let (implemented, missing): (Vec<&String>, Vec<&String>) = report
                .primitive_names
                .iter()
                .partition(|name| primitive_is_implemented(&registry, name));
            outln!(
                "primitives:       {} used by the image, {} implemented by this binary",
                report.primitive_names.len(),
                implemented.len()
            );
            if !missing.is_empty() {
                let names: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
                outln!("  not implemented: {}", names.join(" "));
            }
            // ADR-022 B.4 (slice WS-B8.1): the static candidacy summary over every method.
            outln!(
                // ADR-022 B.3.
                "speculable methods: {} of {} (by their bytecode)",
                report.speculable_methods,
                report.census_methods
            );
            if !meta_is_compatible(&report.header.meta) {
                outln!(
                    "note: this build expects bytecode version {} and layout version {}",
                    mt_bytecode::BYTECODE_VERSION,
                    RUNTIME_LAYOUT_VERSION
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            errln!("manytalk inspect: {}: {error}", image.display());
            ExitCode::from(1)
        }
    }
}

fn verify(
    roots: &[PathBuf],
    image: Option<&Path>,
    project: &ProjectArgs,
    fixpoint: Option<&FixpointArgs>,
) -> ExitCode {
    let roots = match Roots::of("verify", roots, image, project) {
        Ok(roots) => roots,
        Err(code) => return code,
    };
    let image = roots
        .image
        .clone()
        .expect("the parser requires an image without --project");
    let image = image.as_path();
    let bytes = match read_image(image) {
        Ok(bytes) => bytes,
        Err(code) => return code,
    };
    let header = match read_header(&bytes) {
        Ok(header) => header,
        Err(error) => {
            errln!("manytalk verify: {}: {error}", image.display());
            return ExitCode::from(1);
        }
    };
    let plan = match roots.plan(&BootOptions::default()) {
        Ok(plan) => plan,
        Err(error) => {
            errln!("{error}");
            return ExitCode::from(1);
        }
    };
    let mut ok = true;
    for error in &plan.errors {
        errln!("{error}");
        ok = false;
    }
    let corpus_hash = plan.corpus_hash_hex();
    let image_hash = header.corpus_hash_hex();
    outln!("corpus hash: {corpus_hash}");
    outln!("image hash:  {image_hash}");
    if corpus_hash != image_hash {
        outln!("mismatch: the corpus sources differ from the ones the image was built from");
        ok = false;
    }
    outln!(
        "bytecode version: image {}, this build {}",
        header.meta.bytecode_version,
        mt_bytecode::BYTECODE_VERSION
    );
    if header.meta.bytecode_version != mt_bytecode::BYTECODE_VERSION {
        outln!("mismatch: bytecode version");
        ok = false;
    }
    outln!(
        "layout version:   image {}, this build {}",
        header.layout_version(),
        RUNTIME_LAYOUT_VERSION
    );
    if header.layout_version() != RUNTIME_LAYOUT_VERSION {
        outln!("mismatch: runtime layout version");
        ok = false;
    }
    // D273: what the image runs is `#run` of the project, which no hash covers.
    if ok && let Some(project) = &roots.project {
        ok = verify_entry_point(project, &plan, &bytes);
    }
    if !ok {
        outln!("verify failed");
        return ExitCode::from(1);
    }
    outln!("ok: {} matches {}", image.display(), roots.describe());
    // The bootstrap fixpoint after the checks (ADR-021 B.4; slice WS-B6.2).
    match fixpoint {
        Some(args) => crate::fixpoint::run(image, args),
        None => ExitCode::SUCCESS,
    }
}

/// Whether the image `bytes` runs what the `project.st` of `project` says, and says so where it does not.
/// A `#run` that is wrong over `plan` stands for none, as for the build of every command but `build` and
/// `run`, and is a warning.
fn verify_entry_point(project: &ResolvedProject, plan: &BootPlan, bytes: &[u8]) -> bool {
    let problem = project.run_problem(plan);
    if let Some(problem) = &problem {
        errln!("warning: {problem}");
    }
    let run = project.run().filter(|_| problem.is_none());
    let entry = match entry_point_of(bytes) {
        Ok(entry) => entry,
        Err(error) => {
            outln!("mismatch: the image's entry point cannot be read: {error}");
            return false;
        }
    };
    let same = match (&entry, run) {
        (EntryPoint::Missing, None) | (EntryPoint::WithoutSource, Some(_)) => true,
        (EntryPoint::Expression(source), Some(run)) => *source == run.source,
        _ => false,
    };
    if !same {
        outln!(
            "mismatch: the entry point: image {entry}, {} {}",
            project.file().display(),
            run.map_or("none", |run| run.source.as_str())
        );
    }
    same
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::DEFAULT_PORT;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn every_documented_command_is_known() {
        for c in ["build", "run", "serve", "test", "verify", "pack", "inspect"] {
            assert!(COMMANDS.contains(&c), "{c} missing from COMMANDS");
            assert!(USAGE.contains(c), "{c} missing from USAGE");
        }
    }

    #[test]
    fn parses_build_options() {
        let command = parse(&args(&[
            "build",
            "corpus",
            "-o",
            "out.mtimage",
            "--no-sources",
            "--salt",
            "0x10",
            "--id-key",
            "7",
            "--extra-global",
            "Zork",
        ]))
        .unwrap();
        let Command::Build(build) = command else {
            panic!("{command:?}");
        };
        assert_eq!(build.roots, [PathBuf::from("corpus")]);
        assert_eq!(build.output, Some(PathBuf::from("out.mtimage")));
        assert!(!build.options.include_sources);
        assert_eq!(build.options.hash_salt, 16);
        assert_eq!(build.options.id_key, 7);
        assert_eq!(build.options.extra_globals, ["Zork"]);
        let command = parse(&args(&["build", "--output", "x", "corpus"])).unwrap();
        assert!(
            matches!(command, Command::Build(ref b) if b.options == BootOptions::default() && !b.no_boot)
        );
        let command = parse(&args(&["build", "corpus", "-o", "x", "--no-boot"])).unwrap();
        assert!(matches!(command, Command::Build(b) if b.no_boot));
        assert_eq!(
            parse(&args(&["build", "corpus"])).unwrap_err(),
            "build needs -o <image>"
        );
        assert_eq!(
            parse(&args(&["build", "-o", "x"])).unwrap_err(),
            "build needs a corpus directory"
        );
        // ADR-035 B.3 (slice WS-AP1): the kernel's corpus and an application's sources roots.
        assert!(matches!(
            parse(&args(&["build", "a", "b", "-o", "x"])).unwrap(),
            Command::Build(ref b) if b.roots == [PathBuf::from("a"), PathBuf::from("b")]
        ));
        let Command::Build(project) =
            parse(&args(&["build", "--project", "p", "--kernel", "k"])).unwrap()
        else {
            panic!("a project's build");
        };
        assert_eq!(
            (project.roots.len(), project.output, project.project),
            (
                0,
                None,
                ProjectArgs {
                    project: Some(PathBuf::from("p")),
                    kernel: Some(PathBuf::from("k")),
                }
            )
        );
        assert_eq!(
            parse(&args(&["build", "a", "--project", "p"])).unwrap_err(),
            "unexpected argument `a`: --project names the roots (the kernel's corpus and the project's sources)"
        );
        assert_eq!(
            parse(&args(&["build", "a", "-o"])).unwrap_err(),
            "-o needs a value"
        );
        assert_eq!(
            parse(&args(&["build", "a", "--salt", "zz", "-o", "x"])).unwrap_err(),
            "`zz` is not an unsigned 64-bit number"
        );
        assert_eq!(
            parse(&args(&["build", "a", "--bogus", "-o", "x"])).unwrap_err(),
            "unknown build option `--bogus`"
        );
        assert_eq!(
            parse(&args(&["build", "--help"])).unwrap(),
            Command::Help(Some("build".into()))
        );
    }

    #[test]
    fn parses_run_options() {
        assert_eq!(
            parse(&args(&["run", "--eval", "3 + 4"])).unwrap(),
            Command::Run(RunArgs {
                image: None,
                eval: Some("3 + 4".into()),
                runtime: RuntimeOptions::on_all_cores(),
                project: ProjectArgs::default(),
                no_step_limit: false,
                build_dir: None,
                connect: Vec::new(),
                listen: Vec::new(),
                data_dir: None,
                keys_dir: None,
                secrets_dir: None,
            })
        );
        assert_eq!(
            parse(&args(&["run", "-e", "x", "--image", "k.mtimage"])).unwrap(),
            Command::Run(RunArgs {
                image: Some(PathBuf::from("k.mtimage")),
                eval: Some("x".into()),
                runtime: RuntimeOptions::on_all_cores(),
                project: ProjectArgs::default(),
                no_step_limit: false,
                build_dir: None,
                connect: Vec::new(),
                listen: Vec::new(),
                data_dir: None,
                keys_dir: None,
                secrets_dir: None,
            })
        );
        assert_eq!(
            parse(&args(&["run", "k.mtimage"])).unwrap(),
            Command::Run(RunArgs {
                image: Some(PathBuf::from("k.mtimage")),
                eval: None,
                runtime: RuntimeOptions::on_all_cores(),
                project: ProjectArgs::default(),
                no_step_limit: false,
                build_dir: None,
                connect: Vec::new(),
                listen: Vec::new(),
                data_dir: None,
                keys_dir: None,
                secrets_dir: None,
            })
        );
        assert_eq!(
            parse(&args(&["run"])).unwrap(),
            Command::Run(RunArgs::default())
        );
        assert_eq!(
            parse(&args(&["run", "a", "b"])).unwrap_err(),
            "unexpected argument `b`"
        );
        assert_eq!(
            parse(&args(&["run", "--eval"])).unwrap_err(),
            "--eval needs a value"
        );
        assert_eq!(
            parse(&args(&["run", "--bogus"])).unwrap_err(),
            "unknown run option `--bogus`"
        );
        assert_eq!(
            parse(&args(&["run", "--help"])).unwrap(),
            Command::Help(Some("run".into()))
        );
    }

    /// ADR-T01 F row H12 (TESSERA's decision T28): `--no-step-limit` with or without a
    /// project, `--build-dir <dir>` under `--project` alone, carried into the command's
    /// arguments; without them the step budget holds and the image goes to `<project>/build/`.
    /// `--build-dir` with `--image` or without `--project` is a usage error, and so is a second
    /// one or one without its directory.
    #[test]
    fn parses_runs_long_running_options() {
        let Command::Run(plain) = parse(&args(&["run", "--eval", "3"])).unwrap() else {
            panic!("run parses as run");
        };
        assert!(!plain.no_step_limit);
        assert_eq!(plain.build_dir, None);
        assert_eq!(
            parse(&args(&[
                "run",
                "--no-step-limit",
                "--eval",
                "3",
                "--parallel"
            ]))
            .unwrap(),
            Command::Run(RunArgs {
                eval: Some("3".into()),
                runtime: RuntimeOptions {
                    executor_option: Some("--parallel"),
                    ..RuntimeOptions::on_all_cores()
                },
                no_step_limit: true,
                ..RunArgs::default()
            })
        );
        assert_eq!(
            parse(&args(&[
                "run",
                "--project",
                "p",
                "--build-dir",
                "nodes/1",
                "--no-step-limit",
                "-e",
                "x"
            ]))
            .unwrap(),
            Command::Run(RunArgs {
                eval: Some("x".into()),
                project: ProjectArgs {
                    project: Some(PathBuf::from("p")),
                    kernel: None,
                },
                no_step_limit: true,
                build_dir: Some(PathBuf::from("nodes/1")),
                ..RunArgs::default()
            })
        );
        for refused in [
            &["run", "--build-dir", "b", "--eval", "3"][..],
            &[
                "run",
                "--build-dir",
                "b",
                "--image",
                "k.mtimage",
                "--eval",
                "3",
            ][..],
            &["run", "--build-dir", "b", "k.mtimage"][..],
        ] {
            let message = parse(&args(refused)).unwrap_err();
            assert!(
                message.starts_with("`--build-dir` needs `--project`"),
                "{refused:?}: {message}"
            );
        }
        assert_eq!(
            parse(&args(&[
                "run",
                "--project",
                "p",
                "--build-dir",
                "b",
                "--image",
                "i"
            ]))
            .unwrap_err(),
            "`--image` is not a --project option: the command builds the project's image afresh and runs it"
        );
        assert_eq!(
            parse(&args(&[
                "run",
                "--project",
                "p",
                "--build-dir",
                "a",
                "--build-dir",
                "b"
            ]))
            .unwrap_err(),
            "--build-dir is given twice"
        );
        assert_eq!(
            parse(&args(&["run", "--project", "p", "--build-dir"])).unwrap_err(),
            "--build-dir needs a value"
        );
        // The options are `run`'s alone.
        assert_eq!(
            parse(&args(&["test", "--no-step-limit"])).unwrap_err(),
            "unknown test option `--no-step-limit`"
        );
        assert!(
            parse(&args(&["serve", "--project", "p", "--build-dir", "b"]))
                .unwrap_err()
                .contains("--build-dir"),
        );
        assert!(RUN_USAGE.contains("--no-step-limit") && RUN_USAGE.contains("--build-dir <dir>"));
    }

    /// TESSERA's decision T32: `run --connect <port>`, repeatable, grants `netConnect` a
    /// loopback port of 1 to 65535, carried into the command's arguments in the order given;
    /// without it nothing is granted. Any other value, a missing one, or the option on another
    /// command is a usage error.
    #[test]
    fn parses_runs_connect_grants() {
        let Command::Run(plain) = parse(&args(&["run", "--eval", "3"])).unwrap() else {
            panic!("run parses as run");
        };
        assert!(plain.connect.is_empty());
        assert_eq!(
            parse(&args(&[
                "run",
                "--project",
                "p",
                "--build-dir",
                "nodes/2",
                "--connect",
                "7411",
                "--no-step-limit",
                "--connect",
                "1",
                "--connect",
                "65535",
                "-e",
                "x"
            ]))
            .unwrap(),
            Command::Run(RunArgs {
                eval: Some("x".into()),
                project: ProjectArgs {
                    project: Some(PathBuf::from("p")),
                    kernel: None,
                },
                no_step_limit: true,
                build_dir: Some(PathBuf::from("nodes/2")),
                connect: [7411, 1, 65535].map(crate::host::loopback).to_vec(),
                ..RunArgs::default()
            })
        );
        let Command::Run(image) = parse(&args(&[
            "run",
            "--connect",
            "80",
            "k.mtimage",
            "--parallel",
        ]))
        .unwrap() else {
            panic!("run parses as run");
        };
        assert_eq!(image.connect, [crate::host::loopback(80)]);
        assert_eq!(image.image, Some(PathBuf::from("k.mtimage")));
        for refused in ["0", "65536", "-1", "x", "", "localhost"] {
            assert_eq!(
                parse(&args(&["run", "--connect", refused, "--eval", "3"])).unwrap_err(),
                format!("`{refused}` is not a port number (1–65535)"),
                "{refused:?}"
            );
        }
        assert_eq!(
            parse(&args(&["run", "--eval", "3", "--connect"])).unwrap_err(),
            "--connect needs a value"
        );
        // `run`'s alone: every other command grants no port.
        assert_eq!(
            parse(&args(&["test", "--connect", "80"])).unwrap_err(),
            "unknown test option `--connect`"
        );
        for command in [
            &["serve", "--connect", "80"][..],
            &["mcp", "--connect", "80"][..],
            &["build", "corpus", "-o", "k.mtimage", "--connect", "80"][..],
        ] {
            assert!(
                parse(&args(command)).unwrap_err().contains("--connect"),
                "{command:?}"
            );
        }
        assert!(RUN_USAGE.contains("--connect <port>"));
    }

    /// TESSERA's decision T70, the cases M1-01 and M1-02: `run --listen <address>:<port>` and
    /// `run --connect <address>:<port>`, repeatable, literal addresses alone; every other form is a
    /// usage error of one sentence that names the option, and no other command knows either.
    #[test]
    fn parses_runs_addresses_beyond_loopback() {
        let Command::Run(node) = parse(&args(&[
            "run",
            "--listen",
            "192.0.2.7:7401",
            "--connect",
            "[2001:DB8:0::8]:7402",
            "--listen",
            "[2001:db8::7]:7401",
            "--connect",
            "7403",
            "--connect",
            "127.0.0.1:7404",
            "-e",
            "x",
        ]))
        .unwrap() else {
            panic!("run parses as run");
        };
        let at = |text: &str| text.parse::<SocketAddr>().unwrap();
        assert_eq!(
            node.listen,
            [at("192.0.2.7:7401"), at("[2001:db8::7]:7401")]
        );
        assert_eq!(
            node.connect,
            [
                at("[2001:db8::8]:7402"),
                at("127.0.0.1:7403"),
                at("127.0.0.1:7404")
            ]
        );
        for option in ["--listen", "--connect"] {
            for refused in [
                "node-2:7401",
                "0.0.0.0:7401",
                "[::]:7401",
                "224.0.0.1:7401",
                "[ff02::1]:7401",
                "255.255.255.255:7401",
                "192.0.2.7:0",
                "192.0.2.7:65536",
                "192.0.2.7:",
                "192.0.2.7",
                ":7401",
                "[fe80::1%en0]:7401",
                "[::ffff:192.0.2.7]:7401",
                "80.5",
            ] {
                let refusal = parse(&args(&["run", option, refused, "-e", "x"])).unwrap_err();
                assert!(
                    refusal.starts_with(&format!("{option}: `")) && !refusal.contains('\n'),
                    "{option} {refused}: {refusal}"
                );
            }
            for command in [
                &["test", option, "192.0.2.7:7401"][..],
                &["serve", option, "192.0.2.7:7401"][..],
                &["mcp", option, "192.0.2.7:7401"][..],
                &["build", "corpus", "-o", "k", option, "192.0.2.7:7401"][..],
                &["verify", "corpus", "k", option, "192.0.2.7:7401"][..],
            ] {
                let refusal = parse(&args(command)).unwrap_err();
                assert!(refusal.contains(option), "{command:?}: {refusal}");
            }
            // `inspect` has no options, and says that it takes one path.
            assert!(parse(&args(&["inspect", option, "192.0.2.7:7401"])).is_err());
        }
        // `--listen` names an address, always: a port alone is loopback's, which needs no grant.
        assert!(parse(&args(&["run", "--listen", "7401", "-e", "x"])).is_err());
        assert!(RUN_USAGE.contains("--listen <address>:<port>"));
    }

    /// ADR-T01 F row H5: `run --data-dir <dir>`, at most once, grants the image a data directory,
    /// carried into the command's arguments as given (made and fixed when the command runs);
    /// without it none is granted. Given twice, without a value or with an empty one, or on another
    /// command — `test` grants a scratch directory of its own —, a usage error.
    #[test]
    fn parses_runs_data_directory() {
        let Command::Run(plain) = parse(&args(&["run", "--eval", "3"])).unwrap() else {
            panic!("run parses as run");
        };
        assert_eq!(plain.data_dir, None);
        assert_eq!(
            parse(&args(&[
                "run",
                "--project",
                "p",
                "--build-dir",
                "nodes/2",
                "--data-dir",
                "nodes/2/data",
                "--no-step-limit",
                "--connect",
                "7411",
                "-e",
                "x"
            ]))
            .unwrap(),
            Command::Run(RunArgs {
                eval: Some("x".into()),
                project: ProjectArgs {
                    project: Some(PathBuf::from("p")),
                    kernel: None,
                },
                no_step_limit: true,
                build_dir: Some(PathBuf::from("nodes/2")),
                connect: vec![crate::host::loopback(7411)],
                data_dir: Some(PathBuf::from("nodes/2/data")),
                ..RunArgs::default()
            })
        );
        let Command::Run(image) = parse(&args(&[
            "run",
            "k.mtimage",
            "--data-dir",
            "d",
            "--parallel",
        ]))
        .unwrap() else {
            panic!("run parses as run");
        };
        assert_eq!(image.data_dir, Some(PathBuf::from("d")));
        assert_eq!(image.image, Some(PathBuf::from("k.mtimage")));
        assert_eq!(
            parse(&args(&[
                "run",
                "--data-dir",
                "a",
                "--data-dir",
                "b",
                "--eval",
                "3"
            ]))
            .unwrap_err(),
            "--data-dir is given twice"
        );
        assert_eq!(
            parse(&args(&["run", "--eval", "3", "--data-dir"])).unwrap_err(),
            "--data-dir needs a value"
        );
        assert_eq!(
            parse(&args(&["run", "--data-dir", "", "--eval", "3"])).unwrap_err(),
            "--data-dir needs a directory"
        );
        // `run`'s alone: `test` grants its scratch directory, and no other command grants one.
        assert_eq!(
            parse(&args(&["test", "--data-dir", "d"])).unwrap_err(),
            "unknown test option `--data-dir`"
        );
        for command in [
            &["serve", "--data-dir", "d"][..],
            &["mcp", "--data-dir", "d"][..],
            &["build", "corpus", "-o", "k.mtimage", "--data-dir", "d"][..],
        ] {
            assert!(
                parse(&args(command)).unwrap_err().contains("--data-dir"),
                "{command:?}"
            );
        }
        assert!(RUN_USAGE.contains("--data-dir <dir>"));
        let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(words(TEST_USAGE).contains("scratch data directory"));
    }

    /// ADR-T01 F row H8: `run --keys-dir <dir>` and `--secrets-dir <dir>`, each at most once and
    /// each without the other, carried as given; on another command — `test` grants scratch ones —
    /// a usage error.
    #[test]
    fn parses_runs_key_directories() {
        let run = |options: &[&str]| {
            let command = [&["run", "--eval", "3"], options].concat();
            parse(&args(&command)).map(|command| match command {
                Command::Run(run) => (run.keys_dir, run.secrets_dir),
                _ => panic!("run parses as run"),
            })
        };
        let path = |text: &str| Some(PathBuf::from(text));
        assert_eq!(run(&[]), Ok((None, None)));
        assert_eq!(run(&["--keys-dir", "k"]), Ok((path("k"), None)));
        assert_eq!(run(&["--secrets-dir", "s"]), Ok((None, path("s"))));
        assert_eq!(
            run(&["--secrets-dir", "s", "--data-dir", "d", "--keys-dir", "k"]),
            Ok((path("k"), path("s")))
        );
        for flag in ["--keys-dir", "--secrets-dir"] {
            assert_eq!(
                run(&[flag, "a", flag, "b"]),
                Err(format!("{flag} is given twice"))
            );
            assert_eq!(run(&[flag]), Err(format!("{flag} needs a value")));
            assert_eq!(run(&[flag, ""]), Err(format!("{flag} needs a directory")));
            for command in [
                &["test", flag, "d"][..],
                &["serve", flag, "d"][..],
                &["mcp", flag, "d"][..],
                &["build", "corpus", "-o", "k.mtimage", flag, "d"][..],
            ] {
                let refused = parse(&args(command)).unwrap_err();
                assert!(refused.contains(flag), "{command:?}: {refused}");
            }
            assert!(RUN_USAGE.contains(&format!("{flag} <dir>")));
        }
        assert!(TEST_USAGE.contains("directories of private keys and of secrets"));
    }

    #[test]
    fn parses_the_other_commands() {
        assert_eq!(
            parse(&args(&["inspect", "k.mtimage"])).unwrap(),
            Command::Inspect(PathBuf::from("k.mtimage"))
        );
        assert_eq!(
            parse(&args(&["inspect"])).unwrap_err(),
            "inspect takes exactly one image path"
        );
        assert_eq!(
            parse(&args(&["inspect", "-h"])).unwrap(),
            Command::Help(Some("inspect".into()))
        );
        assert_eq!(
            parse(&args(&["verify", "corpus", "k.mtimage"])).unwrap(),
            Command::Verify {
                roots: vec![PathBuf::from("corpus")],
                image: Some(PathBuf::from("k.mtimage")),
                project: ProjectArgs::default(),
                fixpoint: None,
            }
        );
        assert_eq!(
            parse(&args(&["verify", "corpus"])).unwrap_err(),
            "verify takes a corpus directory and an image path"
        );
        assert_eq!(
            parse(&args(&["verify", "--help"])).unwrap(),
            Command::Help(Some("verify".into()))
        );
        // ADR-021 B.4 (slice WS-B6.2): the per-package fixpoint, with the runtime flags of its
        // process; `--package` alone is a usage error.
        assert_eq!(
            parse(&args(&[
                "verify",
                "corpus",
                "k.mtimage",
                "--fixpoint",
                "--package",
                "Kernel-Objects",
                "--parallel"
            ]))
            .unwrap(),
            Command::Verify {
                roots: vec![PathBuf::from("corpus")],
                image: Some(PathBuf::from("k.mtimage")),
                project: ProjectArgs::default(),
                fixpoint: Some(FixpointArgs {
                    package: Some("Kernel-Objects".into()),
                    runtime: RuntimeOptions {
                        executor_option: Some("--parallel"),
                        ..RuntimeOptions::on_all_cores()
                    },
                }),
            }
        );
        // Slice WS-B6.3: without `--package` the fixpoint covers the whole corpus, under the
        // parallel executor as the release gate runs it (ADR-021 J.1, step 2).
        assert_eq!(
            parse(&args(&["verify", "corpus", "k.mtimage", "--fixpoint"])).unwrap(),
            Command::Verify {
                roots: vec![PathBuf::from("corpus")],
                image: Some(PathBuf::from("k.mtimage")),
                project: ProjectArgs::default(),
                fixpoint: Some(FixpointArgs::default()),
            }
        );
        assert_eq!(
            parse(&args(&[
                "verify",
                "corpus",
                "k.mtimage",
                "--fixpoint",
                "--parallel"
            ]))
            .unwrap(),
            Command::Verify {
                roots: vec![PathBuf::from("corpus")],
                image: Some(PathBuf::from("k.mtimage")),
                project: ProjectArgs::default(),
                fixpoint: Some(FixpointArgs {
                    package: None,
                    runtime: RuntimeOptions {
                        executor_option: Some("--parallel"),
                        ..RuntimeOptions::on_all_cores()
                    },
                }),
            }
        );
        assert_eq!(
            parse(&args(&["verify", "corpus", "k.mtimage", "--package", "P"])).unwrap_err(),
            "--package needs --fixpoint"
        );
        assert_eq!(
            parse(&args(&["verify", "corpus", "k.mtimage", "--bogus"])).unwrap_err(),
            "unknown verify option `--bogus`"
        );
        assert!(VERIFY_USAGE.contains("--fixpoint") && VERIFY_USAGE.contains("--package"));
        assert!(!VERIFY_USAGE.contains("not built yet"));
        assert_eq!(
            parse(&args(&["--reference", "pack"])).unwrap(),
            Command::NotImplemented {
                name: "pack".into(),
                reference: true,
            }
        );
        assert_eq!(
            parse(&args(&["pack"])).unwrap(),
            Command::NotImplemented {
                name: "pack".into(),
                reference: false,
            }
        );
        assert_eq!(
            parse(&args(&[
                "test",
                "--filter",
                "Safe",
                "--coverage",
                "-o",
                "r.json"
            ]))
            .unwrap(),
            Command::Test(TestArgs {
                image: None,
                filters: vec!["Safe".into()],
                coverage: true,
                output: Some(PathBuf::from("r.json")),
                runtime: RuntimeOptions::default(),
                project: ProjectArgs::default(),
                jobs: 1,
                timings: None,
            })
        );
        assert_eq!(
            parse(&args(&[
                "test",
                "--filter",
                "Conformance-",
                "--filter",
                "SchedulerTest"
            ]))
            .unwrap(),
            Command::Test(TestArgs {
                filters: vec!["Conformance-".into(), "SchedulerTest".into()],
                ..TestArgs::default()
            })
        );
        assert_eq!(
            parse(&args(&["test", "--image", "k.mtimage"])).unwrap(),
            Command::Test(TestArgs {
                image: Some(PathBuf::from("k.mtimage")),
                ..TestArgs::default()
            })
        );
        assert_eq!(
            parse(&args(&["test", "--bogus"])).unwrap_err(),
            "unknown test option `--bogus`"
        );
        assert_eq!(
            parse(&args(&["test", "--help"])).unwrap(),
            Command::Help(Some("test".into()))
        );
        assert_eq!(parse(&args(&["help"])).unwrap(), Command::Help(None));
        assert_eq!(
            parse(&args(&["help", "build"])).unwrap(),
            Command::Help(Some("build".into()))
        );
        assert_eq!(parse(&args(&["--help"])).unwrap(), Command::Help(None));
        assert_eq!(parse(&args(&["-V"])).unwrap(), Command::Version);
        assert_eq!(parse(&args(&["version"])).unwrap(), Command::Version);
        assert_eq!(parse(&args(&[])).unwrap_err(), "a command is required");
        assert_eq!(
            parse(&args(&["frobnicate"])).unwrap_err(),
            "unknown command `frobnicate`"
        );
        assert_eq!(
            parse(&args(&["--verbose", "build"])).unwrap_err(),
            "unknown global option `--verbose`"
        );
    }

    #[test]
    fn parses_mcp_options() {
        // ADR-035 C.3 (slice WS-MC1b).
        use crate::mcp::McpArgs;
        assert_eq!(
            parse(&args(&["mcp"])).unwrap(),
            Command::Mcp(McpArgs::default())
        );
        let Command::Mcp(mcp) = parse(&args(&[
            "mcp",
            "--project",
            "app",
            "--kernel",
            "k",
            "--web-port",
            "0",
            "--token-file",
            "t",
            "--trace-file",
            "trace",
            "--reference",
        ]))
        .unwrap() else {
            panic!("not mcp");
        };
        assert_eq!(mcp.project.project, Some(PathBuf::from("app")));
        assert_eq!(mcp.project.kernel, Some(PathBuf::from("k")));
        assert_eq!(mcp.web_port, Some(0));
        assert_eq!(mcp.token_file, Some(PathBuf::from("t")));
        assert_eq!(mcp.trace_file, Some(PathBuf::from("trace")));
        let Command::Mcp(mcp) = parse(&args(&["mcp", "--list-tools", "--image", "i"])).unwrap()
        else {
            panic!("not mcp");
        };
        assert!(mcp.list_tools);
        assert_eq!(mcp.image, Some(PathBuf::from("i")));
        // ADR-035 K.4 items 5 and 6 (slice WS-MV3): the watch task and the approval's way, the
        // watch off for a placeholder a plugin left unexpanded.
        let Command::Mcp(mcp) =
            parse(&args(&["mcp", "--watch", "on", "--approval", "task"])).unwrap()
        else {
            panic!("not mcp");
        };
        assert_eq!(
            mcp.notices,
            crate::mcp::NoticeOptions {
                watch: true,
                approval_task: true,
                approve_in_browser: false,
                writer: None
            }
        );
        let Command::Mcp(mcp) = parse(&args(&["mcp", "--watch", "${user_config.watch}"])).unwrap()
        else {
            panic!("not mcp");
        };
        assert!(!mcp.notices.watch);
        assert_eq!(
            mcp.notices.host_pairs(),
            [
                ("watch", "off".to_string()),
                ("approval", "call".to_string()),
                ("approveIn", "any".to_string())
            ]
        );
        // D142 (slice WS-MV3b): the browser page alone approves, which needs a page.
        let Command::Mcp(mcp) = parse(&args(&[
            "mcp",
            "--web-port",
            "0",
            "--token-file",
            "t",
            "--approve-in",
            "browser",
        ]))
        .unwrap() else {
            panic!("not mcp");
        };
        assert!(mcp.notices.approve_in_browser);
        assert_eq!(
            mcp.notices.host_pairs()[2],
            ("approveIn", "browser".to_string())
        );
        // D146 (slice WS-MV8): one writer name for all of one's Claude Code sessions, the
        // plugin's default for a placeholder left unexpanded, a writer per session when empty.
        for (given, writer) in [
            ("ClaudeMCP", Some("ClaudeMCP")),
            ("alice@laptop", Some("alice@laptop")),
            ("${user_config.writer}", Some(crate::mcp::DEFAULT_WRITER)),
            ("", None),
            // The review's m1: the word for a writer per session, never a name.
            ("session", None),
            ("sessions", Some("sessions")),
        ] {
            let Command::Mcp(mcp) = parse(&args(&["mcp", "--writer", given])).unwrap() else {
                panic!("not mcp");
            };
            assert_eq!(mcp.notices.writer.as_deref(), writer, "{given:?}");
            assert_eq!(
                mcp.notices.host_pairs().get(3),
                writer.map(|name| ("writer", name.to_string())).as_ref(),
                "{given:?}"
            );
        }
        let Command::Serve(serve) =
            parse(&args(&["serve", "--mcp", "--writer", "ClaudeMCP"])).unwrap()
        else {
            panic!("not serve");
        };
        assert_eq!(
            serve.mcp_notices.and_then(|notices| notices.writer),
            Some("ClaudeMCP".to_string())
        );
        for (refused, says) in [
            (&["mcp", "--writer", "two words"][..], "visible ASCII"),
            (&["mcp", "--writer", "tab\there"], "visible ASCII"),
            (&["mcp", "--writer", "Grüezi"], "visible ASCII"),
            (&["mcp", "--writer", &"w".repeat(65)], "at most 64 bytes"),
            (
                &["mcp", "--writer", "8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10"],
                "session id's shape",
            ),
            (&["mcp", "--writer"], "--writer"),
            (&["serve", "--writer", "ClaudeMCP"], "add `--mcp`"),
        ] {
            let error = parse(&args(refused)).unwrap_err();
            assert!(error.contains(says), "{refused:?}: {error}");
        }
        assert!(
            parse(&args(&["mcp", "--writer", &"w".repeat(64)])).is_ok(),
            "64 bytes are a name"
        );
        for (refused, says) in [
            (&["mcp", "--watch", "maybe"][..], "on or off"),
            (&["mcp", "--approval", "later"], "on the call or as a task"),
            (&["serve", "--watch", "on"], "add `--mcp`"),
            (&["mcp", "--approve-in", "browser"], "add `--web-port`"),
            (&["mcp", "--approve-in", "dialog"], "the browser page alone"),
            (&["serve", "--approve-in", "browser"], "add `--mcp`"),
        ] {
            let error = parse(&args(refused)).unwrap_err();
            assert!(error.contains(says), "{refused:?}: {error}");
        }
        let Command::Serve(serve) =
            parse(&args(&["serve", "--mcp", "--approval", "task"])).unwrap()
        else {
            panic!("not serve");
        };
        assert_eq!(
            serve.mcp_notices,
            Some(crate::mcp::NoticeOptions {
                watch: false,
                approval_task: true,
                approve_in_browser: false,
                writer: None
            })
        );
        let Command::Serve(serve) =
            parse(&args(&["serve", "--mcp", "--approve-in", "browser"])).unwrap()
        else {
            panic!("not serve");
        };
        assert!(serve.mcp_notices.unwrap().approve_in_browser);
        assert_eq!(
            parse(&args(&["mcp", "--help"])).unwrap(),
            Command::Help(Some("mcp".into()))
        );
        for (refused, says) in [
            (
                &["mcp", "--web-port", "0"][..],
                "needs `--token-file` or `--open`",
            ),
            (
                &["mcp", "--token-file", "t"],
                "`--token-file` belongs to the browser tools",
            ),
            (
                &["mcp", "--web-port", "x", "--token-file", "t"],
                "not a port number",
            ),
            (
                &["mcp", "--project", "a", "--image", "i"],
                "not a --project option",
            ),
            (&["mcp", "--kernel", "k"], "needs `--project`"),
            (
                &["mcp", "--seed", "1", "--seeds", "1..2"],
                "is not an mcp option",
            ),
            (&["mcp", "--frob"], "unknown mcp option"),
            (
                &[
                    "mcp",
                    "--list-tools",
                    "--web-port",
                    "0",
                    "--token-file",
                    "t",
                ],
                "serves nothing",
            ),
        ] {
            let error = parse(&args(refused)).unwrap_err();
            assert!(error.contains(says), "{refused:?}: {error}");
        }
    }

    /// Slice WS-CC3: `mcp --open` beside `--web-port`, `--token-file` optional with it, and
    /// `--browser on|off`, the plugin's `browser` option, as `--web-port 0 --open` — a placeholder
    /// left unexpanded is off, a `--web-port` given keeps its port.
    #[test]
    fn parses_mcp_open_and_browser() {
        let mcp = |list: &[&str]| match parse(&args(list)) {
            Ok(Command::Mcp(mcp)) => mcp,
            other => panic!("{list:?}: {other:?}"),
        };
        assert!(!crate::mcp::McpArgs::default().open);
        let opened = mcp(&["mcp", "--web-port", "0", "--open"]);
        assert_eq!((opened.web_port, opened.open), (Some(0), true));
        assert_eq!(opened.token_file, None);
        let both = mcp(&["mcp", "--web-port", "8797", "--token-file", "t", "--open"]);
        assert_eq!(both.web_port, Some(8797));
        assert_eq!(both.token_file, Some(PathBuf::from("t")));
        assert!(both.open);
        let on = mcp(&["mcp", "--project", "app", "--browser", "on"]);
        assert_eq!((on.web_port, on.open, on.token_file), (Some(0), true, None));
        assert_eq!(mcp(&["mcp", "--browser", "true"]).web_port, Some(0));
        let kept = mcp(&["mcp", "--web-port", "8798", "--browser", "on"]);
        assert_eq!((kept.web_port, kept.open), (Some(8798), true));
        let kept = mcp(&["mcp", "--browser", "on", "--web-port", "8798"]);
        assert_eq!((kept.web_port, kept.open), (Some(8798), true));
        for off in ["off", "false", "", "${user_config.browser}"] {
            assert_eq!(
                mcp(&["mcp", "--browser", off]),
                crate::mcp::McpArgs::default(),
                "--browser {off:?}"
            );
        }
        // The last `--browser` wins; off undoes no `--web-port` given.
        assert_eq!(
            mcp(&["mcp", "--browser", "on", "--browser", "off"]),
            crate::mcp::McpArgs::default()
        );
        let given = mcp(&[
            "mcp",
            "--browser",
            "off",
            "--web-port",
            "0",
            "--token-file",
            "t",
        ]);
        assert_eq!((given.web_port, given.open), (Some(0), false));
        // `--approve-in browser` takes the page `--browser on` serves.
        assert!(
            mcp(&["mcp", "--browser", "on", "--approve-in", "browser"])
                .notices
                .approve_in_browser
        );
        for (refused, says) in [
            (
                &["mcp", "--open"][..],
                "`--open` belongs to the browser tools",
            ),
            (
                &["mcp", "--browser", "off", "--open"],
                "add `--web-port <n>`",
            ),
            (
                &["mcp", "--token-file", "t", "--open"],
                "`--open` belongs to the browser tools",
            ),
            (
                &["mcp", "--browser", "maybe"],
                "are on (served on a free port",
            ),
            (&["mcp", "--browser"], "needs a value"),
            (
                &["mcp", "--list-tools", "--browser", "on"],
                "serves nothing",
            ),
            (
                &["mcp", "--list-tools", "--web-port", "0", "--open"],
                "serves nothing",
            ),
            (&["mcp", "--approve-in", "browser"], "or `--browser on`"),
            (
                &["mcp", "--browser", "off", "--approve-in", "browser"],
                "add `--web-port`",
            ),
        ] {
            let error = parse(&args(refused)).unwrap_err();
            assert!(error.contains(says), "{refused:?}: {error}");
        }
        // A plugin's placeholder for the list-tools check: off serves nothing, so it is no error.
        assert!(mcp(&["mcp", "--list-tools", "--browser", "${user_config.browser}"]).list_tools);
        // The help names both, and `serve --open` with `--mcp` parses as before.
        assert!(MCP_USAGE.contains("--open") && MCP_USAGE.contains("--browser on|off"));
        assert!(USAGE.contains("[--open] [--browser on|off]"));
        assert!(matches!(
            parse(&args(&["serve", "--mcp", "--open"])).unwrap(),
            Command::Serve(ref serve) if serve.open && serve.mcp
        ));
    }

    #[test]
    fn parses_serve_options() {
        assert_eq!(
            parse(&args(&["serve"])).unwrap(),
            Command::Serve(ServeArgs::default())
        );
        assert_eq!(ServeArgs::default().port, DEFAULT_PORT);
        assert_eq!(
            parse(&args(&[
                "serve",
                "--image",
                "k.mtimage",
                "--port",
                "0",
                "--assets-dir",
                "web"
            ]))
            .unwrap(),
            Command::Serve(ServeArgs {
                image: Some(PathBuf::from("k.mtimage")),
                port: 0,
                assets_dir: Some(PathBuf::from("web")),
                sources_dir: None,
                open: false,
                runtime: RuntimeOptions::on_all_cores(),
                project: ProjectArgs::default(),
                ..ServeArgs::default()
            })
        );
        assert_eq!(
            parse(&args(&["serve", "--port", "99999"])).unwrap_err(),
            "`99999` is not a port number (0–65535)"
        );
        assert_eq!(
            parse(&args(&["serve", "--port"])).unwrap_err(),
            "--port needs a value"
        );
        assert_eq!(
            parse(&args(&["serve", "--bogus"])).unwrap_err(),
            "unknown serve option `--bogus`"
        );
        assert_eq!(
            parse(&args(&["serve", "k.mtimage"])).unwrap_err(),
            "unknown serve option `k.mtimage`"
        );
        assert_eq!(
            parse(&args(&["serve", "--help"])).unwrap(),
            Command::Help(Some("serve".into()))
        );
        assert!(SERVE_USAGE.contains("--assets-dir"));
        // `--open` (ADR-021 G.4): parsed, off by default, in the help.
        // ADR-035 C.5, D.3, D.5 (slice WS-MC3): the MCP endpoint's options, which need --mcp.
        let Command::Serve(mcp) = parse(&args(&[
            "serve",
            "--mcp",
            "--mcp-token-file",
            "m.token",
            "--mcp-tools",
            "read",
            "--token-file",
            "p.token",
        ]))
        .unwrap() else {
            panic!("not serve")
        };
        assert!(mcp.mcp);
        assert_eq!(mcp.mcp_token_file, Some(PathBuf::from("m.token")));
        assert_eq!(mcp.mcp_tools, Some(crate::mcp::ToolProfile::Read));
        assert_eq!(mcp.token_file, Some(PathBuf::from("p.token")));
        for (line, needle) in [
            (&["serve", "--mcp-tools", "read"][..], "add `--mcp`"),
            (&["serve", "--mcp-token-file", "m"], "add `--mcp`"),
            (&["serve", "--mcp", "--mcp-tools", "write"], "all and read"),
        ] {
            let error = parse(&args(line)).unwrap_err();
            assert!(error.contains(needle), "{line:?}: {error}");
        }
        assert_eq!(
            parse(&args(&["mcp", "header", "--token-file", "f"])).unwrap(),
            Command::McpHeader(crate::mcp::HeaderSource::File(PathBuf::from("f")))
        );
        assert_eq!(
            parse(&args(&["mcp", "header", "--port", "8796"])).unwrap(),
            Command::McpHeader(crate::mcp::HeaderSource::Port(8796))
        );
        for line in [
            &["mcp", "header"][..],
            &["mcp", "header", "--port", "1", "--token-file", "f"],
            &["mcp", "header", "--port", "0"],
            &["mcp", "header", "--bogus"],
        ] {
            assert!(parse(&args(line)).is_err(), "{line:?}");
        }
        let Command::Mcp(read) = parse(&args(&["mcp", "--mcp-tools", "read"])).unwrap() else {
            panic!("not mcp")
        };
        assert_eq!(read.tools, crate::mcp::ToolProfile::Read);
        let open = parse(&args(&["serve", "--open"])).unwrap();
        assert!(matches!(open, Command::Serve(ref s) if s.open));
        assert!(!ServeArgs::default().open);
        assert!(SERVE_USAGE.contains("--open"));
        // `--sources-dir` (ADR-021 D.6; slice WS-E8.4): parsed, absent by default, in the help
        // and the overview; it needs a value.
        let sources = parse(&args(&[
            "serve",
            "--sources-dir",
            "copy/corpus",
            "--port",
            "0",
        ]))
        .unwrap();
        assert!(
            matches!(sources, Command::Serve(ref s) if s.sources_dir == Some(PathBuf::from("copy/corpus")) && s.port == 0)
        );
        assert_eq!(ServeArgs::default().sources_dir, None);
        assert_eq!(
            parse(&args(&["serve", "--sources-dir"])).unwrap_err(),
            "--sources-dir needs a value"
        );
        assert!(SERVE_USAGE.contains("--sources-dir <dir>"));
        assert!(USAGE.contains("[--sources-dir <dir>]"));
    }

    #[test]
    fn runtime_flags_parse_before_and_after_the_command() {
        let command = parse(&args(&[
            "--reference",
            "--seed",
            "7",
            "test",
            "--seeds",
            "1..3",
            "--timeout",
            "2.5",
            "--band-weights",
            "1,2,3",
            "--ledger-children",
            "100",
            "--ledger-endpoints",
            "10",
            "--ledger-actors",
            "12",
            "--ledger-leases",
            "14",
            "--ledger-aggregates",
            "16",
            "--mailbox-capacity",
            "8",
            "--secondary-pool",
            "2",
        ]))
        .unwrap();
        let Command::Test(test) = command else {
            panic!("{command:?}");
        };
        assert_eq!(test.runtime.secondary_pool, Some(2));
        assert_eq!(
            parse(&args(&["test", "--secondary-pool", "0"])).unwrap_err(),
            "`0` is not a secondary-pool worker count between 1 and 4096"
        );
        assert_eq!(test.runtime.seed, 7);
        assert_eq!(test.runtime.seeds, Some((1, 3)));
        assert_eq!(test.runtime.timeout, Some(Duration::from_secs_f64(2.5)));
        assert_eq!(test.runtime.band_weights, [1, 2, 3]);
        assert_eq!(test.runtime.capacities.children, 100);
        assert_eq!(test.runtime.capacities.endpoints, 10);
        assert_eq!(test.runtime.capacities.actors, 12);
        assert_eq!(test.runtime.capacities.leases, 14);
        assert_eq!(test.runtime.capacities.aggregates, 16);
        assert_eq!(test.runtime.capacities.mailbox_default, 8);
        let command = parse(&args(&["run", "--seed", "9", "--eval", "x"])).unwrap();
        assert!(matches!(command, Command::Run(ref r) if r.runtime.seed == 9));
        let command = parse(&args(&["serve", "--seed", "3"])).unwrap();
        assert!(matches!(command, Command::Serve(ref s) if s.runtime.seed == 3));
        assert_eq!(
            parse(&args(&["test", "--seeds", "5..2"])).unwrap_err(),
            "`5..2`: the first seed is after the last"
        );
        assert_eq!(
            parse(&args(&["test", "--seeds", "5"])).unwrap_err(),
            "`5` is not a seed range A..B"
        );
        assert_eq!(
            parse(&args(&["test", "--band-weights", "1,2"])).unwrap_err(),
            "`1,2` is not three band weights a,b,c"
        );
        assert_eq!(
            parse(&args(&["test", "--timeout", "0"])).unwrap_err(),
            "`0` is not a positive number of seconds"
        );
        assert_eq!(
            parse(&args(&["test", "--seed"])).unwrap_err(),
            "--seed needs a value"
        );
        assert_eq!(parse_seeds("1..1000"), Ok((1, 1000)));
        assert_eq!(parse_weights("1, 4, 16"), Ok([1, 4, 16]));
        assert!(USAGE.contains("--seeds") && TEST_USAGE.contains("--timeout"));
    }

    #[test]
    fn orec_stripes_are_a_power_of_two_for_run_test_and_serve() {
        // ADR-019 D.1, A.7 (slice M5.0): default 2^18.
        assert_eq!(RuntimeOptions::default().orec_stripes, 1 << 18);
        for command in ["run", "test", "serve"] {
            let parsed = parse(&args(&[command, "--orec-stripes", "1024"])).unwrap();
            let runtime = match parsed {
                Command::Run(r) => r.runtime,
                Command::Test(t) => t.runtime,
                Command::Serve(s) => s.runtime,
                other => panic!("{other:?}"),
            };
            assert_eq!(runtime.orec_stripes, 1024, "{command}");
        }
        let before = parse(&args(&["--orec-stripes", "0x10000", "test"])).unwrap();
        assert!(matches!(before, Command::Test(t) if t.runtime.orec_stripes == 1 << 16));
        for bad in ["1000", "8", "0", "536870912"] {
            assert_eq!(
                parse(&args(&["test", "--orec-stripes", bad])).unwrap_err(),
                format!(
                    "`{bad}` is not a power of two between 16 and 268435456 (the orec stripes)"
                )
            );
        }
        assert_eq!(
            parse(&args(&["run", "--orec-stripes"])).unwrap_err(),
            "--orec-stripes needs a value"
        );
        assert!(USAGE.contains("--orec-stripes"));
    }

    /// Slice WS-M2 (D201 (5); ADR-039 I): `--method-cache-sets N` for every session command and
    /// `mcp`, before the command and after it, a power of two from 64 to 65 536; every other value
    /// and a missing one are usage errors, the first naming the range; `build` opens no session.
    #[test]
    fn the_method_caches_sets_are_a_power_of_two_for_every_session() {
        assert_eq!(RuntimeOptions::default().method_cache_sets, None);
        let commands: [&[&str]; 5] = [
            &["run", "--eval", "3"],
            &["test"],
            &["serve"],
            &["verify", "--fixpoint", "corpus", "k.mtimage"],
            &["mcp"],
        ];
        for command in commands {
            for words in [
                [command, &["--method-cache-sets", "64"]].concat(),
                [&["--method-cache-sets", "64"], command].concat(),
            ] {
                let runtime = match parse(&args(&words)).unwrap() {
                    Command::Run(r) => r.runtime,
                    Command::Test(t) => t.runtime,
                    Command::Serve(s) => s.runtime,
                    Command::Verify { fixpoint, .. } => fixpoint.unwrap().runtime,
                    Command::Mcp(m) => m.runtime,
                    other => panic!("{other:?}"),
                };
                assert_eq!(runtime.method_cache_sets, Some(64), "{words:?}");
            }
        }
        for sets in (6..=16).map(|bit| 1usize << bit) {
            let text = sets.to_string();
            let parsed = parse(&args(&["test", "--method-cache-sets", &text])).unwrap();
            assert!(
                matches!(parsed, Command::Test(t) if t.runtime.method_cache_sets == Some(sets))
            );
        }
        for bad in [
            "0", "1", "32", "96", "1000", "65535", "131072", "-64", "x", "",
        ] {
            assert_eq!(
                parse(&args(&["test", "--method-cache-sets", bad])).unwrap_err(),
                format!(
                    "`{bad}` is not a power of two between 64 and 65536 (the method cache's sets)"
                )
            );
        }
        assert_eq!(
            parse(&args(&["test", "--method-cache-sets"])).unwrap_err(),
            "--method-cache-sets needs a value"
        );
        for usage in [USAGE, RUN_USAGE, TEST_USAGE, SERVE_USAGE] {
            assert!(usage.contains("--method-cache-sets <n>"));
        }
    }

    #[test]
    fn the_speculation_window_is_parsed_for_run_test_and_serve() {
        // ADR-020 J.2, A.6 (slices M6.0, WS-F4.2): parsed, default 16 (D35, stream default 11).
        assert_eq!(RuntimeOptions::default().speculation_window, 16);
        for command in ["run", "test", "serve"] {
            let parsed = parse(&args(&[command, "--speculation-window", "16"])).unwrap();
            let runtime = match parsed {
                Command::Run(r) => r.runtime,
                Command::Test(t) => t.runtime,
                Command::Serve(s) => s.runtime,
                other => panic!("{other:?}"),
            };
            assert_eq!(runtime.speculation_window, 16, "{command}");
        }
        let before = parse(&args(&["--speculation-window", "0", "test"])).unwrap();
        assert!(matches!(before, Command::Test(t) if t.runtime.speculation_window == 0));
        assert_eq!(
            parse(&args(&["test", "--speculation-window", "4294967296"])).unwrap_err(),
            "--speculation-window is too large"
        );
        assert_eq!(
            parse(&args(&["run", "--speculation-window"])).unwrap_err(),
            "--speculation-window needs a value"
        );
        assert!(USAGE.contains("--speculation-window"));
    }

    #[test]
    fn the_level0_switch_is_parsed_for_run_test_serve_and_verify_and_refused_by_build() {
        // ADR-022 A.1 (slice M8.0): `--level0` and `--level0=restricted`, off by default, for the
        // global position and every command that runs Smalltalk; since slice M9.0 (ADR-028 A.2)
        // `--level0=broad` beside them, the session's form; any other value is a usage error,
        // `--level-0` stays unknown, and `build` refuses either form before the command as after
        // it.
        assert_eq!(RuntimeOptions::default().level0, Level0Form::Off);
        for (flag, form) in [
            ("--level0", Level0Form::Restricted),
            ("--level0=restricted", Level0Form::Restricted),
            ("--level0=broad", Level0Form::Broad),
        ] {
            for command in ["run", "test", "serve"] {
                let runtime = match parse(&args(&[command, flag])).unwrap() {
                    Command::Run(r) => r.runtime,
                    Command::Test(t) => t.runtime,
                    Command::Serve(s) => s.runtime,
                    other => panic!("{other:?}"),
                };
                assert_eq!(runtime.level0, form, "{command} {flag}");
            }
            let before = parse(&args(&[flag, "run", "--eval", "3"])).unwrap();
            assert!(
                matches!(before, Command::Run(r) if r.runtime.level0 == form),
                "{flag} global"
            );
            let verify = parse(&args(&[
                "verify",
                "corpus",
                "k.mtimage",
                "--fixpoint",
                flag,
            ]));
            assert!(
                matches!(&verify, Ok(Command::Verify { fixpoint: Some(f), .. }) if f.runtime.level0 == form),
                "{verify:?}"
            );
            assert_eq!(
                parse(&args(&[flag, "build", "corpus", "-o", "k.mtimage"])).unwrap_err(),
                "`--level0` is not a build option: the boot phase never speculates"
            );
            assert_eq!(
                parse(&args(&["build", "corpus", "-o", "k.mtimage", flag])).unwrap_err(),
                format!("unknown build option `{flag}`")
            );
        }
        assert!(
            matches!(parse(&args(&["run"])), Ok(Command::Run(r)) if r.runtime.level0 == Level0Form::Off)
        );
        for bad in [
            "wide",
            "",
            "restricted,broad",
            "Restricted",
            "Broad",
            "full",
            "off",
        ] {
            let flag = format!("--level0={bad}");
            let message = parse(&args(&["run", &flag])).unwrap_err();
            assert!(message.contains("is not a form of Level 0"), "{message}");
            assert!(message.contains(&format!("`{flag}`")), "{message}");
        }
        assert_eq!(
            parse(&args(&["run", "--level-0"])).unwrap_err(),
            "unknown run option `--level-0`"
        );
        for text in [USAGE, RUN_USAGE, TEST_USAGE, SERVE_USAGE, VERIFY_USAGE] {
            assert!(text.contains("--level0"), "{text}");
            assert!(text.contains("--level0=broad"), "{text}");
        }
        assert!(!BUILD_USAGE.contains("--level0"));
    }

    /// ADR-027 B.2, the owner's decision D62 (Windows only, D69 question 3 (a)):
    /// `--zeroed-semispaces`, off by default, before the command and after it for every command
    /// that loads an image to run Smalltalk, carried into the session's heap; `build` takes no
    /// runtime option after the command; the help names the charge.
    #[cfg(windows)]
    #[test]
    fn the_zeroed_semispaces_switch_is_parsed_for_run_test_serve_and_verify() {
        assert!(!RuntimeOptions::default().zeroed_semispaces);
        assert!(!RuntimeOptions::default().heap_config().zeroed_semispaces);
        let runtime_of = |words: &[&str]| match parse(&args(words)).unwrap() {
            Command::Run(r) => r.runtime,
            Command::Test(t) => t.runtime,
            Command::Serve(s) => s.runtime,
            Command::Verify {
                fixpoint: Some(f), ..
            } => f.runtime,
            other => panic!("{other:?}"),
        };
        for command in [
            &["run", "--eval", "3"][..],
            &["test"],
            &["serve"],
            &["verify", "corpus", "k.mtimage", "--fixpoint"],
        ] {
            let after = [command, &["--zeroed-semispaces"]].concat();
            let before = [&["--zeroed-semispaces"], command].concat();
            for words in [after, before] {
                let runtime = runtime_of(&words);
                assert!(runtime.zeroed_semispaces, "{words:?}");
                // ADR-032 E.8 (N3): the ceiling at most 2 GiB; ADR-034 C.6 (D125): each
                // semispace half of it, so that both, committed whole, stay within it.
                let config = runtime.heap_config();
                assert!(config.zeroed_semispaces, "{words:?}");
                let ceiling = config.ceiling_words.expect("a ceiling");
                assert!(ceiling <= 1 << 28, "{words:?}");
                assert_eq!(config.max_words, ceiling / 2, "{words:?}");
            }
            assert!(!runtime_of(command).zeroed_semispaces, "{command:?}");
        }
        // ADR-032 E.8 (the review's N3, and WS-R1P.3's m3): with the switch a ceiling above 2 GiB
        // and a fixed heap above 1 GiB are refused, whichever option comes first; at the cap they
        // open, the reservation 2 GiB a semispace.
        for words in [
            &[
                "--zeroed-semispaces",
                "--heap-limit",
                "3G",
                "run",
                "--eval",
                "3",
            ][..],
            &[
                "--heap-limit",
                "3G",
                "run",
                "--eval",
                "3",
                "--zeroed-semispaces",
            ],
            &[
                "--zeroed-semispaces",
                "--heap-fixed",
                "1025M",
                "run",
                "--eval",
                "3",
            ],
            &[
                "--heap-fixed",
                "2G",
                "run",
                "--eval",
                "3",
                "--zeroed-semispaces",
            ],
        ] {
            let error = parse(&args(words)).unwrap_err();
            assert!(
                error.contains("with `--zeroed-semispaces`"),
                "{words:?}: {error}"
            );
        }
        let limit = runtime_of(&["--zeroed-semispaces", "--heap-limit", "2G", "test"]);
        assert_eq!(limit.heap_config().max_words, 1 << 27);
        // ADR-034 C.6 (D125, "Halve its semispaces"): at 1G each semispace 512 MiB, and the
        // threshold's bound half the ceiling under every setting, without C′.
        for setting in ["auto", "always", "never"] {
            let runtime = runtime_of(&[
                "--zeroed-semispaces",
                "--heap-limit",
                "1G",
                "--gc-compact",
                setting,
                "test",
            ]);
            let config = runtime.heap_config();
            assert_eq!(config.max_words, 1 << 26, "{setting}");
            assert_eq!(config.ceiling_words, Some(1 << 27), "{setting}");
            assert_eq!(config.compacting_bound_words(), 1 << 26, "{setting}");
            assert_eq!(config.bound_words(), 1 << 26, "{setting}");
        }
        let fixed = runtime_of(&["--zeroed-semispaces", "--heap-fixed", "1G", "test"]);
        let config = fixed.heap_config();
        assert!(config.zeroed_semispaces);
        assert_eq!(
            (config.fixed_words, config.max_words),
            (Some(1 << 27), 1 << 28)
        );
        assert_eq!(
            parse(&args(&[
                "build",
                "corpus",
                "-o",
                "k.mtimage",
                "--zeroed-semispaces"
            ]))
            .unwrap_err(),
            "unknown build option `--zeroed-semispaces`"
        );
        assert!(!USAGE.contains("--zeroed-semispaces"));
        assert!(
            ZEROED_SEMISPACES_USAGE.starts_with("  --zeroed-semispaces ")
                && ZEROED_SEMISPACES_USAGE.contains("the ceiling's commit per process")
        );
        assert!(
            ZEROED_SEMISPACES_USAGE
                .lines()
                .all(|line| line.chars().count() <= 100),
            "{ZEROED_SEMISPACES_USAGE}"
        );
    }

    /// ADR-032 E.8 (slice WS-R1P.3): `--heap-limit SIZE` and `--heap-fixed SIZE`, before the
    /// command and after it for every command that loads an image to run Smalltalk, carried into
    /// the session's heap: the ceiling — the reservation per semispace, the threshold's bound half
    /// of it —, or the fixed heap — the initial threshold at it and the reservation twice it.
    #[test]
    fn the_heap_limit_and_the_fixed_heap_are_parsed_for_run_test_serve_and_verify() {
        let runtime_of = |words: &[&str]| match parse(&args(words)).unwrap() {
            Command::Run(r) => r.runtime,
            Command::Test(t) => t.runtime,
            Command::Serve(s) => s.runtime,
            Command::Verify {
                fixpoint: Some(f), ..
            } => f.runtime,
            other => panic!("{other:?}"),
        };
        let limit = &["--heap-limit", "64M"][..];
        let fixed = &["--heap-fixed", "64M"][..];
        for command in [
            &["run", "--eval", "3"][..],
            &["test"],
            &["serve"],
            &["verify", "corpus", "k.mtimage", "--fixpoint"],
        ] {
            for words in [[command, limit].concat(), [limit, command].concat()] {
                let runtime = runtime_of(&words);
                assert_eq!(runtime.heap_limit_words, Some(8 << 20), "{words:?}");
                let config = runtime.heap_config();
                assert_eq!(config.ceiling_words, Some(8 << 20), "{words:?}");
                assert_eq!(config.fixed_words, None, "{words:?}");
                assert_eq!(config.bound_words(), 4 << 20, "{words:?}");
                assert_eq!(config.max_words, 8 << 20, "{words:?}");
            }
            for words in [[command, fixed].concat(), [fixed, command].concat()] {
                let runtime = runtime_of(&words);
                assert_eq!(runtime.heap_fixed_words, Some(8 << 20), "{words:?}");
                let config = runtime.heap_config();
                assert_eq!(config.fixed_words, Some(8 << 20), "{words:?}");
                assert_eq!(config.ceiling_words, None, "{words:?}");
                assert_eq!(config.initial_words, 8 << 20, "{words:?}");
                assert_eq!(config.max_words, 16 << 20, "{words:?}");
            }
            // The executor beside it, either way round.
            let parallel = [command, limit, &["--workers", "2"]].concat();
            assert!(runtime_of(&parallel).is_parallel(), "{parallel:?}");
            assert_eq!(runtime_of(&parallel).heap_limit_words, Some(8 << 20));
            assert_eq!(runtime_of(command).heap_limit_words, None, "{command:?}");
            assert_eq!(runtime_of(command).heap_fixed_words, None, "{command:?}");
            // Both together are a usage error, whichever comes first.
            for words in [
                [command, limit, fixed].concat(),
                [fixed, command, limit].concat(),
            ] {
                let error = parse(&args(&words)).unwrap_err();
                assert!(error.contains("exclude each other"), "{words:?}: {error}");
            }
        }
    }

    /// ADR-032 E (slice WS-R1P.3): without an option the session's heap has the default ceiling,
    /// a quarter of physical memory (or 4 GiB where nothing answers), the rule's clock by the
    /// executor — counts under the reference executor (E.7), the wall clock under the parallel one
    /// (E.2) — and the work between rounds on; everything else is `HeapConfig::default()`'s but the
    /// copying threads (ADR-032 D.6; slice WS-R1P.1) and, since slice WS-FC4, the frozen code
    /// region, formed by default (ADR-033 H.4, D136).
    #[test]
    fn without_an_option_the_heap_has_the_default_ceiling_and_the_rule() {
        let config = RuntimeOptions::default().heap_config();
        let ceiling = crate::session::default_ceiling_words();
        assert_eq!(
            config,
            mt_heap::HeapConfig {
                copy_threads: config.copy_threads,
                copy_threads_at_live_words: config.copy_threads_at_live_words,
                clock: mt_heap::RuleClock::Steps,
                pages: true,
                frozen: crate::session::DEFAULT_GC_FROZEN_CODE,
                ceiling_is_default: true,
                ..mt_heap::HeapConfig::with_ceiling(ceiling)
            }
        );
        assert!(config.copy_threads >= 1);
        // §28.3: the same size given is a limit, which a change of a class's layout keeps.
        let given = RuntimeOptions {
            heap_limit_words: Some(ceiling),
            ..RuntimeOptions::default()
        };
        assert!(!given.heap_config().ceiling_is_default);
        let parallel = RuntimeOptions {
            executor: ExecutorMode::Parallel { workers: 2 },
            ..RuntimeOptions::default()
        };
        assert_eq!(parallel.heap_config().clock, mt_heap::RuleClock::Wall);
        // E.8: a quarter of physical memory over both semispaces; 4 GiB where nothing answers;
        // at most what the semispaces' spacing allows.
        use crate::session::ceiling_words_of;
        assert_eq!(ceiling_words_of(Some(128 << 30)), (32 << 30) / 8);
        assert_eq!(ceiling_words_of(None), (4 << 30) / 8);
        assert_eq!(
            ceiling_words_of(Some(u64::MAX)),
            (mt_heap::SPACE_STRIDE / 2 / 8) as usize
        );
        assert_eq!(
            ceiling_words_of(mt_platform::physical_memory()),
            crate::session::default_ceiling_words()
        );
    }

    /// ADR-032 D.4, D.6 (slice WS-R1P.1): `--gc-threads N`, before the command and after it for
    /// every command that loads an image to run Smalltalk, carried into the session's heap as
    /// `HeapConfig::copy_threads`; without it the environment's value or D.6's default.
    #[test]
    fn the_gc_threads_are_parsed_for_run_test_serve_and_verify() {
        let runtime_of = |words: &[&str]| match parse(&args(words)).unwrap() {
            Command::Run(r) => r.runtime,
            Command::Test(t) => t.runtime,
            Command::Serve(s) => s.runtime,
            Command::Verify {
                fixpoint: Some(f), ..
            } => f.runtime,
            other => panic!("{other:?}"),
        };
        let threads = &["--gc-threads", "8"][..];
        for command in [
            &["run", "--eval", "3"][..],
            &["test"],
            &["serve"],
            &["verify", "corpus", "k.mtimage", "--fixpoint"],
        ] {
            for words in [[command, threads].concat(), [threads, command].concat()] {
                let runtime = runtime_of(&words);
                assert_eq!(runtime.gc_threads, Some(8), "{words:?}");
                assert_eq!(runtime.heap_config().copy_threads, 8, "{words:?}");
            }
            let parallel = [command, threads, &["--workers", "2"]].concat();
            assert!(runtime_of(&parallel).is_parallel(), "{parallel:?}");
            assert_eq!(runtime_of(&parallel).gc_threads, Some(8));
            assert_eq!(runtime_of(command).gc_threads, None, "{command:?}");
        }
        // ADR-032 question 2's scope as amended (2026-11-12): one thread under the reference
        // executor with a Level 0 form, whatever the option says; the parallel executor and the
        // flag-off reference executor take the count.
        let copies = |words: &[&str]| match parse(&args(words)).unwrap() {
            Command::Run(r) => r.runtime.heap_config().copy_threads,
            other => panic!("{other:?}"),
        };
        let run = ["run", "--eval", "3", "--gc-threads", "8", "--reference"];
        assert_eq!(copies(&run), 8);
        assert_eq!(copies(&[&run[..], &["--level0"]].concat()), 1);
        assert_eq!(copies(&[&run[..], &["--level0=broad"]].concat()), 1);
        assert_eq!(
            copies(&[&run[..], &["--level0", "--workers", "4"]].concat()),
            8
        );
        let one = parse(&args(&["run", "--eval", "3", "--gc-threads", "1"])).unwrap();
        let Command::Run(run) = one else {
            panic!("{one:?}")
        };
        assert_eq!(
            run.runtime.heap_config().copy_threads,
            1,
            "the serial setting"
        );
    }

    /// ADR-032 D.3, D.4 (slice WS-R1P.4): `--gc-placement NAME` for the same commands, before the
    /// command and after it; another name, a missing value and `build` are usage errors; the
    /// default is `compact` where the count-up runs and `spread` under `--gc-threads`.
    #[test]
    fn the_gc_placement_is_parsed_for_run_test_serve_and_verify() {
        use mt_platform::Placement;
        let runtime_of = |words: &[&str]| match parse(&args(words)).unwrap() {
            Command::Run(r) => r.runtime,
            Command::Test(t) => t.runtime,
            Command::Serve(s) => s.runtime,
            Command::Verify {
                fixpoint: Some(f), ..
            } => f.runtime,
            other => panic!("{other:?}"),
        };
        let spread = &["--gc-placement", "spread"][..];
        for command in [
            &["run", "--eval", "3"][..],
            &["test"],
            &["serve"],
            &["verify", "corpus", "k.mtimage", "--fixpoint"],
        ] {
            for words in [[command, spread].concat(), [spread, command].concat()] {
                let runtime = runtime_of(&words);
                assert_eq!(runtime.gc_placement, Some(Placement::Spread), "{words:?}");
                assert_eq!(runtime.gc_placement(), Placement::Spread, "{words:?}");
            }
        }
        for name in ["compact", "none"] {
            let runtime = runtime_of(&["run", "--eval", "3", "--gc-placement", name]);
            assert_eq!(runtime.gc_placement.map(Placement::name), Some(name));
        }
        if std::env::var_os("MANYTALK_GC_PLACEMENT").is_none()
            && std::env::var_os("MANYTALK_GC_THREADS").is_none()
        {
            // On every platform since slice WS-R1P.2, Windows' reservation arm included.
            let counted = runtime_of(&["run", "--eval", "3"]);
            assert!(counted.counts_up());
            assert_eq!(counted.gc_placement(), Placement::Compact);
            let fixed = runtime_of(&["run", "--eval", "3", "--gc-threads", "4"]);
            assert!(!fixed.counts_up());
            assert_eq!(fixed.gc_placement(), Placement::Spread);
            // One thread under the reference executor with a Level 0 form: nothing to count.
            let level0 = ["run", "--eval", "3", "--level0", "--reference"];
            assert!(!runtime_of(&level0).counts_up());
        }
        assert!(parse(&args(&["run", "--eval", "3", "--gc-placement", "wide"])).is_err());
        assert_eq!(
            parse(&args(&["run", "--eval", "3", "--gc-placement"])).unwrap_err(),
            "--gc-placement needs a value"
        );
        assert_eq!(
            parse(&args(&[
                "--gc-placement",
                "none",
                "build",
                "corpus",
                "-o",
                "k.mtimage"
            ]))
            .unwrap_err(),
            "`--gc-placement` is not a build option: give it to the command that runs the image"
        );
    }

    /// ADR-037 F.3 (the administrator's decisions D193 (4), D195; slice WS-Y2): `--low-latency`
    /// for `run`, `test`, `serve`, `verify --fixpoint` and `mcp`, before the command and after
    /// it, carried into the session's heap as `HeapConfig::low_latency`, off without it; with
    /// either Level 0 form, in either order, and before `build` it is a usage error.
    #[test]
    fn the_low_latency_switch_is_parsed_for_the_sessions_and_refused_with_level0() {
        let runtime_of = |words: &[&str]| match parse(&args(words)).unwrap() {
            Command::Run(r) => r.runtime,
            Command::Test(t) => t.runtime,
            Command::Serve(s) => s.runtime,
            Command::Mcp(m) => m.runtime,
            Command::Verify {
                fixpoint: Some(f), ..
            } => f.runtime,
            other => panic!("{other:?}"),
        };
        let on = &["--low-latency"][..];
        for command in [
            &["run", "--eval", "3"][..],
            &["test"],
            &["serve"],
            &["mcp"],
            &["verify", "corpus", "k.mtimage", "--fixpoint"],
        ] {
            for words in [[command, on].concat(), [on, command].concat()] {
                let runtime = runtime_of(&words);
                assert!(runtime.low_latency, "{words:?}");
                assert!(runtime.heap_config().low_latency, "{words:?}");
            }
            let off = runtime_of(command);
            assert!(
                !off.low_latency && !off.heap_config().low_latency,
                "{command:?}"
            );
            for level0 in ["--level0", "--level0=restricted", "--level0=broad"] {
                for words in [
                    [command, on, &[level0]].concat(),
                    [command, &[level0], on].concat(),
                    [on, command, &[level0]].concat(),
                ] {
                    let error = parse(&args(&words)).unwrap_err();
                    assert!(error.contains("exclude each other"), "{words:?}: {error}");
                }
            }
        }
        for words in [
            &["--low-latency", "build", "corpus", "-o", "k.mtimage"][..],
            &["build", "corpus", "-o", "k.mtimage", "--low-latency"],
        ] {
            let error = parse(&args(words)).unwrap_err();
            assert!(error.contains("--low-latency"), "{words:?}: {error}");
        }
        // The parallel executor and the JIT beside it.
        let runtime = runtime_of(&[
            "run",
            "--eval",
            "3",
            "--parallel",
            "--jit",
            "on",
            "--low-latency",
        ]);
        assert!(runtime.low_latency && runtime.jit());
    }

    /// ADR-033 stage C, H.3 (slice WS-FC1): `--gc-frozen-code on|off` for `run`, `test`, `serve`,
    /// `verify --fixpoint` and `mcp`, before the command and after it, carried into the session's
    /// heap as `HeapConfig::frozen`, on without it (the default since slice WS-FC4, H.4); another
    /// word, a missing value and `build`, which forms no region (G.1, G.5), are usage errors. On
    /// Windows alike since slice WS-FC2.
    #[test]
    fn the_gc_frozen_code_setting_is_parsed_for_run_test_serve_verify_and_mcp() {
        let runtime_of = |words: &[&str]| match parse(&args(words)).unwrap() {
            Command::Run(r) => r.runtime,
            Command::Test(t) => t.runtime,
            Command::Serve(s) => s.runtime,
            Command::Mcp(m) => m.runtime,
            Command::Verify {
                fixpoint: Some(f), ..
            } => f.runtime,
            other => panic!("{other:?}"),
        };
        let on = &["--gc-frozen-code", "on"][..];
        for command in [
            &["run", "--eval", "3"][..],
            &["test"],
            &["serve"],
            &["mcp"],
            &["verify", "corpus", "k.mtimage", "--fixpoint"],
        ] {
            for words in [[command, on].concat(), [on, command].concat()] {
                let runtime = runtime_of(&words);
                assert_eq!(runtime.gc_frozen_code, Some(true), "{words:?}");
                assert!(runtime.gc_frozen_code(), "{words:?}");
                assert!(runtime.heap_config().frozen, "{words:?}");
            }
            let off = runtime_of(&[command, &["--gc-frozen-code", "off"]].concat());
            assert_eq!(off.gc_frozen_code, Some(false));
            assert!(!off.heap_config().frozen, "{command:?}");
            assert_eq!(runtime_of(command).gc_frozen_code, None, "{command:?}");
            if std::env::var_os("MANYTALK_GC_FROZEN_CODE").is_none() {
                assert_eq!(
                    runtime_of(command).heap_config().frozen,
                    crate::session::DEFAULT_GC_FROZEN_CODE,
                    "the default"
                );
            }
        }
        // On since slice WS-FC4 switched the default (ADR-033 H.4, D136).
        const {
            assert!(
                crate::session::DEFAULT_GC_FROZEN_CODE,
                "on since slice WS-FC4 switched the default (ADR-033 H.4, D136)"
            );
        }
        for word in ["yes", "ON", "1", ""] {
            let error =
                parse(&args(&["run", "--eval", "3", "--gc-frozen-code", word])).unwrap_err();
            assert!(error.contains("on or off"), "{word:?}: {error}");
        }
        assert_eq!(
            parse(&args(&["run", "--eval", "3", "--gc-frozen-code"])).unwrap_err(),
            "--gc-frozen-code needs a value"
        );
        assert_eq!(
            parse(&args(&[
                "--gc-frozen-code",
                "off",
                "build",
                "corpus",
                "-o",
                "k.mtimage"
            ]))
            .unwrap_err(),
            "`--gc-frozen-code` is not a build option: the build forms no frozen region"
        );
        assert!(
            parse(&args(&[
                "build",
                "corpus",
                "-o",
                "k.mtimage",
                "--gc-frozen-code",
                "on"
            ]))
            .is_err(),
            "after `build` an unknown option of it"
        );
        assert!(
            parse(&args(&[
                "verify",
                "corpus",
                "k.mtimage",
                "--gc-frozen-code",
                "on"
            ]))
            .unwrap_err()
            .starts_with("`--gc-frozen-code` needs `--fixpoint`"),
            "verify opens no session without --fixpoint"
        );
        assert!(
            parse(&args(&[
                "mcp",
                "header",
                "--port",
                "1",
                "--gc-frozen-code",
                "on"
            ]))
            .is_err(),
            "`mcp header` opens no session"
        );
    }

    /// ADR-036 B.1, B.8 (slice WS-J1a): `--jit on|off` for `run`, `test`, `serve`, `mcp` and
    /// `verify --fixpoint`, before the command and after it; `on` needs the parallel executor,
    /// which `run` and `serve` have by default (D269) — with the reference executor, the others'
    /// default or `--reference`, a usage error. Since slice
    /// WS-J5a the parallel executor runs the JIT by default, and C.1's notice is for a session that
    /// asked for it (`jit_asked`); under either Level 0 form no session runs it, and so none makes a
    /// code region (D.4 (b); slice WS-J5a's review).
    #[test]
    fn the_jit_setting_is_parsed_and_needs_the_parallel_executor() {
        let runtime_of = |words: &[&str]| match parse(&args(words)).unwrap() {
            Command::Run(r) => r.runtime,
            Command::Test(t) => t.runtime,
            Command::Serve(s) => s.runtime,
            Command::Mcp(m) => m.runtime,
            Command::Verify {
                fixpoint: Some(f), ..
            } => f.runtime,
            other => panic!("{other:?}"),
        };
        let on = &["--jit", "on", "--workers", "1"][..];
        let refused = "`--jit on` needs the parallel executor (`--parallel` or `--workers <n>`): \
                       the reference executor runs no compiled code";
        for command in [
            &["run", "--eval", "3"][..],
            &["test"],
            &["serve"],
            &["mcp"],
            &["verify", "corpus", "k.mtimage", "--fixpoint"],
        ] {
            let all_cores = matches!(command[0], "run" | "serve");
            for words in [[command, on].concat(), [on, command].concat()] {
                let runtime = runtime_of(&words);
                assert_eq!(runtime.jit, Some(true), "{words:?}");
                assert!(runtime.jit(), "{words:?}");
            }
            let off = runtime_of(&[command, &["--jit", "off"]].concat());
            assert_eq!(off.jit, Some(false));
            assert!(!off.jit());
            let off = runtime_of(&[command, &["--jit", "off", "--parallel"]].concat());
            assert!(!off.jit(), "{command:?}: `--jit off`, the opt-out");
            assert!(!off.jit_asked());
            assert_eq!(runtime_of(command).jit, None, "{command:?}");
            let plain = runtime_of(&[command, &["--reference"]].concat());
            assert!(!plain.jit(), "the reference executor never compiles");
            assert_eq!(
                runtime_of(command).jit(),
                all_cores && std::env::var("MANYTALK_JIT").as_deref() != Ok("off"),
                "{command:?}"
            );
            // ADR-036 F, D164 (2) (slice WS-J5a): the parallel executor without `--jit` runs the
            // JIT by default, unless the environment says `MANYTALK_JIT=off`; nothing was asked.
            for parallel in [&["--parallel"][..], &["--workers", "1"]] {
                let default = runtime_of(&[command, parallel].concat());
                assert_eq!(default.jit, None, "{command:?} {parallel:?}");
                let environment = std::env::var("MANYTALK_JIT").ok();
                assert_eq!(
                    default.jit(),
                    environment.as_deref() != Some("off"),
                    "{command:?} {parallel:?}: the default (MANYTALK_JIT {environment:?})"
                );
                assert_eq!(default.jit_asked(), environment.as_deref() == Some("on"));
                let asked = runtime_of(&[command, parallel, &["--jit", "on"]].concat());
                assert!(asked.jit() && asked.jit_asked(), "{command:?} {parallel:?}");
            }
            // ADR-036 D.4 (b) (slice WS-J5a's review): under either Level 0 form the session
            // runs no compiled code and makes no code region, asked for or by default.
            for words in [
                [command, &["--parallel", "--level0"]].concat(),
                [command, &["--workers", "1", "--level0=broad"]].concat(),
                [command, &["--workers", "4", "--level0", "--jit", "on"]].concat(),
                [command, &["--parallel", "--level0=broad", "--jit", "on"]].concat(),
            ] {
                assert!(
                    !runtime_of(&words).jit(),
                    "{words:?}: Level 0 stays interpreted"
                );
            }
            for words in [
                [command, &["--jit", "on"]].concat(),
                [&["--jit", "on"], command].concat(),
            ] {
                if all_cores {
                    assert!(runtime_of(&words).jit(), "{words:?}");
                } else {
                    assert_eq!(parse(&args(&words)).unwrap_err(), refused, "{words:?}");
                }
            }
            for words in [
                [command, &["--jit", "on", "--reference"]].concat(),
                [&["--reference"], command, &["--jit", "on"]].concat(),
                [command, &["--workers", "2", "--jit", "on", "--reference"]].concat(),
            ] {
                assert_eq!(parse(&args(&words)).unwrap_err(), refused, "{words:?}");
            }
        }
        const {
            assert!(
                crate::session::DEFAULT_JIT,
                "on since slice WS-J5a, the candidate of J5's go/no-go (ADR-036 F, D164 (2))"
            )
        };
        // C.1's notice where there is no code region is for a session that asked for the JIT.
        assert!(runtime_of(&["run", "--eval", "3", "--jit", "on"]).jit_asked());
        assert!(!runtime_of(&["run", "--eval", "3", "--jit", "off"]).jit_asked());
        assert_eq!(
            runtime_of(&["run", "--eval", "3"]).jit,
            None,
            "the default asks for nothing"
        );
        for word in ["yes", "ON", "1", ""] {
            let error = parse(&args(&["run", "--eval", "3", "--jit", word])).unwrap_err();
            assert!(error.contains("on or off"), "{word:?}: {error}");
        }
        assert_eq!(
            parse(&args(&["run", "--eval", "3", "--jit"])).unwrap_err(),
            "--jit needs a value"
        );
        assert!(
            parse(&args(&[
                "--jit",
                "off",
                "build",
                "corpus",
                "-o",
                "k.mtimage"
            ]))
            .is_err(),
            "the build runs no session"
        );
    }

    /// The administrator's decision D269: without an option `run` and `serve` take the parallel
    /// executor on all cores, with compiled code; `test`, `mcp` and `verify --fixpoint` keep the
    /// reference executor. `--reference` is the way back for `run` and `serve`, and so is a
    /// `--seed` alone, whose order only the reference executor repeats; an option that names the
    /// executor counts more than a seed, before it or after it.
    #[test]
    fn run_and_serve_take_all_cores_by_default() {
        let runtime_of = |words: &[&str]| match parse(&args(words)) {
            Ok(Command::Run(r)) => r.runtime,
            Ok(Command::Test(t)) => t.runtime,
            Ok(Command::Serve(s)) => s.runtime,
            Ok(Command::Mcp(m)) => m.runtime,
            Ok(Command::Verify {
                fixpoint: Some(f), ..
            }) => f.runtime,
            other => panic!("{words:?}: {other:?}"),
        };
        let all_cores = ExecutorMode::Parallel {
            workers: crate::session::default_workers(),
        };
        for command in [
            &["run", "--eval", "3"][..],
            &["run", "k.mtimage"],
            &["run", "--project", "p", "--no-step-limit", "--eval", "3"],
            &["serve"],
            &["serve", "--project", "p"],
            &["serve", "--project", "p", "--mcp"],
        ] {
            assert_eq!(runtime_of(command), RuntimeOptions::on_all_cores());
            assert_eq!(runtime_of(command).executor, all_cores, "{command:?}");
            for (option, executor) in [
                (&["--parallel"][..], all_cores),
                (&["--workers", "3"], ExecutorMode::Parallel { workers: 3 }),
                (&["--reference"], ExecutorMode::Reference),
                (&["--seed", "7"], ExecutorMode::Reference),
                (&["--seed", "7", "--parallel"], all_cores),
                (
                    &["--workers", "3", "--seed", "7"],
                    ExecutorMode::Parallel { workers: 3 },
                ),
                (&["--seed", "7", "--reference"], ExecutorMode::Reference),
                (&["--workers", "3", "--reference"], ExecutorMode::Reference),
                (
                    &["--reference", "--workers", "3"],
                    ExecutorMode::Parallel { workers: 3 },
                ),
                (&["--level0"], all_cores),
            ] {
                for words in [[command, option].concat(), [option, command].concat()] {
                    assert_eq!(runtime_of(&words).executor, executor, "{words:?}");
                }
            }
            // A seed before the command and an executor after it, and the other way round.
            let seeded = [&["--seed", "7"][..], command, &["--parallel"]].concat();
            assert_eq!(runtime_of(&seeded).executor, all_cores, "{seeded:?}");
            assert_eq!(runtime_of(&seeded).seed, 7);
            let named = [&["--parallel"][..], command, &["--seed", "7"]].concat();
            assert_eq!(runtime_of(&named).executor, all_cores, "{named:?}");
            for words in [
                [command, &["--seed", "7", "--jit", "on"]].concat(),
                [&["--jit", "on", "--seed", "7"], command].concat(),
            ] {
                assert_eq!(
                    parse(&args(&words)).unwrap_err(),
                    "`--jit on` needs the parallel executor (`--parallel` or `--workers <n>`): \
                     `--seed` alone asks for the reference executor, which runs no compiled code",
                    "{words:?}"
                );
            }
        }
        for command in [
            &["test"][..],
            &["mcp"],
            &["mcp", "--project", "p"],
            &["verify", "corpus", "k.mtimage", "--fixpoint"],
        ] {
            assert_eq!(runtime_of(command), RuntimeOptions::default());
            assert_eq!(runtime_of(command).executor, ExecutorMode::Reference);
        }
    }

    /// Slice WS-K80 (D185; ADR-036 A.4 as amended): `--jit-code-limit SIZE` for the session
    /// commands, the size the code region grows up to — below 1G it lowers the default limit,
    /// above it raises it, up to the largest the mechanics take (1024G; on Windows 4095M, the
    /// unwind table's 32-bit offsets) —, the region starting at 64M or the limit below it. A
    /// size out of range, a malformed one, a missing value and `build` are usage errors.
    #[test]
    fn the_jit_code_limit_is_parsed_and_bounds_the_region() {
        let runtime_of = |words: &[&str]| match parse(&args(words)).unwrap() {
            Command::Run(r) => r.runtime,
            other => panic!("{other:?}"),
        };
        let run = |limit: &str| {
            runtime_of(&[
                "run",
                "--eval",
                "3",
                "--parallel",
                "--jit-code-limit",
                limit,
            ])
        };
        let (mib, gib) = (1usize << 20, 1usize << 30);
        assert_eq!(run("2G").jit_code_limit, Some(2 * gib));
        assert_eq!(run("512M").jit_code_limit, Some(512 * mib));
        assert_eq!(run("16K").jit_code_limit, Some(16 << 10));
        assert_eq!(run("4095M").jit_code_limit, Some(4095 * mib));
        let default = runtime_of(&["run", "--eval", "3", "--parallel"]);
        assert_eq!(default.jit_code_limit, None);
        // The region's first size and limit, `MANYTALK_JIT_CODE_BUDGET` and
        // `MANYTALK_JIT_CODE_LIMIT` unset (as `cargo test` runs; the check script unsets them).
        if std::env::var_os("MANYTALK_JIT_CODE_BUDGET").is_none()
            && std::env::var_os("MANYTALK_JIT_CODE_LIMIT").is_none()
        {
            assert_eq!(default.jit_code_size(), (64 * mib, gib));
            assert_eq!(run("2G").jit_code_size(), (64 * mib, 2 * gib));
            assert_eq!(run("32M").jit_code_size(), (32 * mib, 32 * mib));
        }
        let largest = if cfg!(all(windows, target_arch = "x86_64")) {
            "4095M"
        } else {
            "1024G"
        };
        assert_eq!(run(largest).jit_code_limit, Some(mt_interp::JIT_MAX_LIMIT));
        let past = if cfg!(all(windows, target_arch = "x86_64")) {
            "4G"
        } else {
            "1025G"
        };
        for word in [past, "8K", "1T", "2g", "G", "-1M", ""] {
            let error = parse(&args(&[
                "run",
                "--eval",
                "3",
                "--parallel",
                "--jit-code-limit",
                word,
            ]))
            .unwrap_err();
            assert!(
                error.contains("is not a code limit")
                    && error.contains(&format!("16K to {largest}")),
                "{word:?}: {error}"
            );
        }
        assert_eq!(
            parse(&args(&["run", "--eval", "3", "--jit-code-limit"])).unwrap_err(),
            "--jit-code-limit needs a value"
        );
        assert!(
            parse(&args(&[
                "--jit-code-limit",
                "2G",
                "build",
                "corpus",
                "-o",
                "k.mtimage"
            ]))
            .is_err(),
            "the build runs no session"
        );
        assert!(RUN_USAGE.contains("--jit-code-limit <size>"));
    }

    /// ADR-034 B.1 (slices WS-RC1, WS-RC2): `--gc-compact never|auto|always` for `run`, `test`,
    /// `serve` and `verify --fixpoint`, before the command and after it, carried into the
    /// session's heap as `HeapConfig::compaction`, `auto` without it; another word (`budget`
    /// too, retired by slice WS-RC2d: B.3, D116), a missing value and `build` are usage errors.
    /// Under the reference executor with a Level 0 form `always` gives a compaction the
    /// collection's threads and keeps every copy at one thread (A.8, question 7:
    /// `HeapConfig::serial_copies`); `auto`, the default, keeps the start as it was there, one
    /// thread and no count-up, its rare compactions at one thread too (WS-RC2's departure).
    #[test]
    fn the_gc_compact_setting_is_parsed_for_run_test_serve_and_verify() {
        use mt_heap::Compaction;
        let runtime_of = |words: &[&str]| match parse(&args(words)).unwrap() {
            Command::Run(r) => r.runtime,
            Command::Test(t) => t.runtime,
            Command::Serve(s) => s.runtime,
            Command::Verify {
                fixpoint: Some(f), ..
            } => f.runtime,
            other => panic!("{other:?}"),
        };
        let always = &["--gc-compact", "always"][..];
        for command in [
            &["run", "--eval", "3"][..],
            &["test"],
            &["serve"],
            &["verify", "corpus", "k.mtimage", "--fixpoint"],
        ] {
            for words in [[command, always].concat(), [always, command].concat()] {
                let runtime = runtime_of(&words);
                assert_eq!(runtime.gc_compact, Some(Compaction::Always), "{words:?}");
                assert_eq!(runtime.heap_config().compaction, Compaction::Always);
            }
            let never = runtime_of(&[command, &["--gc-compact", "never"]].concat());
            assert_eq!(never.heap_config().compaction, Compaction::Never);
            let auto = runtime_of(&[command, &["--gc-compact", "auto"]].concat());
            assert_eq!(auto.gc_compact, Some(Compaction::Auto));
            assert_eq!(runtime_of(command).gc_compact, None, "{command:?}");
            if std::env::var_os("MANYTALK_GC_COMPACT").is_none() {
                assert_eq!(
                    runtime_of(command).heap_config().compaction,
                    Compaction::Auto,
                    "the default"
                );
            }
        }
        let error = parse(&args(&["run", "--eval", "3", "--gc-compact", "sometimes"])).unwrap_err();
        assert!(error.contains("never, auto or always"), "{error}");
        let budget = parse(&args(&["run", "--eval", "3", "--gc-compact", "budget"])).unwrap_err();
        assert!(budget.contains("never, auto or always"), "{budget}");
        assert_eq!(
            parse(&args(&["run", "--eval", "3", "--gc-compact"])).unwrap_err(),
            "--gc-compact needs a value"
        );
        assert_eq!(
            parse(&args(&[
                "--gc-compact",
                "always",
                "build",
                "corpus",
                "-o",
                "k.mtimage"
            ]))
            .unwrap_err(),
            "`--gc-compact` is not a build option: give it to the command that runs the image"
        );
        // Question 7: under the reference executor with a Level 0 form copies keep one thread and
        // a compaction takes the collection's; the parallel executor's copies take them too.
        let config = |words: &[&str]| runtime_of(words).heap_config();
        let level0 = [
            "run",
            "--eval",
            "3",
            "--gc-threads",
            "8",
            "--level0",
            "--reference",
        ];
        let copying = config(&level0);
        assert_eq!((copying.copy_threads, copying.serial_copies), (1, true));
        let compacting = config(&[&level0[..], always].concat());
        assert_eq!(
            (compacting.copy_threads, compacting.serial_copies),
            (8, true)
        );
        let parallel = config(&[&level0[..], always, &["--workers", "4"]].concat());
        assert_eq!((parallel.copy_threads, parallel.serial_copies), (8, false));
        // `auto` (WS-RC2): the Level 0 reference start as before, every collection at one thread.
        let auto = config(&[&level0[..], &["--gc-compact", "auto"]].concat());
        assert_eq!((auto.copy_threads, auto.serial_copies), (1, true));
    }

    /// ADR-032 D.4: a count of 0 (but in the oracle's build), past the limit or no number is a
    /// usage error, and `build` takes no `--gc-threads`; D.6's default is the processors less one,
    /// within 1 and 16.
    #[test]
    fn gc_thread_counts_and_their_usage_errors() {
        assert_eq!(crate::session::parse_gc_threads("15"), Ok(15));
        assert_eq!(crate::session::parse_gc_threads(" 4096"), Ok(4096));
        for bad in ["4097", "-1", "x", "", "2.5"] {
            assert!(crate::session::parse_gc_threads(bad).is_err(), "{bad}");
        }
        assert_eq!(
            crate::session::parse_gc_threads("0").is_ok(),
            mt_heap::COPIER_ORACLE
        );
        assert!(parse(&args(&["run", "--eval", "3", "--gc-threads", "0x"])).is_err());
        assert_eq!(
            parse(&args(&["run", "--eval", "3", "--gc-threads"])).unwrap_err(),
            "--gc-threads needs a value"
        );
        assert_eq!(
            parse(&args(&[
                "--gc-threads",
                "4",
                "build",
                "corpus",
                "-o",
                "k.mtimage"
            ]))
            .unwrap_err(),
            "`--gc-threads` is not a build option: give it to the command that runs the image"
        );
        let default = crate::session::default_gc_threads();
        let processors = std::thread::available_parallelism().map_or(1, |n| n.get()) as u32;
        assert_eq!(default, processors.saturating_sub(1).clamp(1, 16));
    }

    /// ADR-032 E.8, E.9: the sizes accepted, powers of 1024 in words: a ceiling below 4096 GiB
    /// (its reservation is the ceiling), a fixed heap below 2048 GiB (twice it).
    #[test]
    fn heap_sizes_are_positive_integers_with_a_binary_unit() {
        for parse in [parse_heap_limit, parse_heap_fixed] {
            assert_eq!(parse("1K"), Ok(128));
            assert_eq!(parse("64M"), Ok(8 << 20));
            assert_eq!(parse("2G"), Ok(1 << 28));
            assert_eq!(parse("31G"), Ok(31 << 27));
            assert_eq!(parse("64G"), Ok(1 << 33), "past today's 32G");
        }
        let largest = parse_heap_limit("4095G").unwrap();
        assert!((largest as u64) * 8 < mt_heap::SPACE_STRIDE);
        assert!(parse_heap_limit("4096G").is_err());
        let largest = parse_heap_fixed("2047G").unwrap();
        assert!((2 * largest as u64) * 8 < mt_heap::SPACE_STRIDE);
        assert!(parse_heap_fixed("2048G").is_err());
    }

    /// ADR-032 E.8: every usage error, each one exit status 2 by `main`'s rule for a parse error,
    /// before the command and after it.
    #[test]
    fn heap_size_usage_errors_before_and_after_the_command() {
        for (option, what, too_large) in [
            ("--heap-limit", "is not a heap limit", "4096G"),
            ("--heap-fixed", "is not a fixed heap size", "2048G"),
        ] {
            for size in [
                "64",  // a bare number
                "64T", // another unit
                "64k", // the units are upper case
                "64m",
                "64MB",
                "0K", // zero
                "0G",
                too_large,            // the reservation would not fit
                "99999999999999999G", // overflows
                "G",                  // no digits
                "+64M",               // digits only
                "-1M",
                "1.5G",
                " 64M",
                "",
            ] {
                for words in [
                    vec![option, size, "run", "--eval", "3"],
                    vec!["run", "--eval", "3", option, size],
                    vec!["test", option, size],
                    vec![option, size, "serve"],
                    vec!["verify", "corpus", "k.mtimage", "--fixpoint", option, size],
                ] {
                    let error = parse(&args(&words)).unwrap_err();
                    assert!(error.contains(what), "{words:?}: {error}");
                }
            }
            // A missing value, before the command and after it.
            assert_eq!(
                parse(&args(&["run", "--eval", "3", option])).unwrap_err(),
                format!("{option} needs a value")
            );
            assert_eq!(
                parse(&args(&[option])).unwrap_err(),
                format!("{option} needs a value")
            );
            // `build` takes no runtime option, before the command as after it.
            assert_eq!(
                parse(&args(&[option, "64M", "build", "corpus", "-o", "k"])).unwrap_err(),
                format!(
                    "`{option}` is not a build option: give it to the command that runs the image"
                )
            );
            assert_eq!(
                parse(&args(&["build", "corpus", "-o", "k", option, "64M"])).unwrap_err(),
                format!("unknown build option `{option}`")
            );
        }
    }

    /// ADR-031 J.2: the help names the option, within the help's width.
    #[test]
    fn the_help_names_the_heap_limit() {
        for text in [USAGE, RUN_USAGE, TEST_USAGE, SERVE_USAGE, VERIFY_USAGE] {
            assert!(text.contains("--heap-limit <size>"), "{text}");
            // ADR-032 E.8 (slice WS-R1P.3): the fixed heap beside it.
            assert!(text.contains("--heap-fixed <size>"), "{text}");
            // ADR-032 D.4 (slice WS-R1P.1): the copying threads beside it, and their placement
            // (slice WS-R1P.4).
            assert!(text.contains("--gc-threads <n>"), "{text}");
            assert!(text.contains("--gc-placement <name>"), "{text}");
            // D107 (slice WS-R1P.7) and D109 (slice WS-H6.1): `--gc-threads`' two cases, a busy
            // machine and large live heaps, beside it.
            let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(words.contains("skips the count-up"), "{text}");
            assert!(
                words.contains("from about half a GiB live, give the cores less one"),
                "{text}"
            );
            assert!(text.lines().all(|l| l.chars().count() <= 100), "{text}");
        }
        assert!(!BUILD_USAGE.contains("--heap-limit"));
        assert!(!BUILD_USAGE.contains("--heap-fixed"));
        assert!(!BUILD_USAGE.contains("--gc-threads"));
        assert!(!BUILD_USAGE.contains("--gc-placement"));
    }

    /// ADR-027 B.2, D69 question 3 (a): off Windows `--zeroed-semispaces` is an unknown option —
    /// a usage error, exit 2 — before the command as after it, and the help does not name it, so
    /// that the Mac's binary stays main's (C.7).
    #[cfg(not(windows))]
    #[test]
    fn the_zeroed_semispaces_switch_is_unknown_off_windows() {
        assert_eq!(
            parse(&args(&["--zeroed-semispaces", "run", "--eval", "3"])).unwrap_err(),
            "unknown global option `--zeroed-semispaces`"
        );
        assert_eq!(
            parse(&args(&["run", "--eval", "3", "--zeroed-semispaces"])).unwrap_err(),
            "unknown run option `--zeroed-semispaces`"
        );
        assert!(!USAGE.contains("--zeroed-semispaces"));
    }

    #[test]
    fn the_serve_help_names_the_platforms_null_device_and_browser_launcher() {
        // ADR-024 B.15: `/dev/null` and `/usr/bin/open` on macOS, `NUL` and `cmd`'s `start` on
        // Windows; the lines stay within the help's width.
        let (null, open) = if cfg!(windows) {
            ("with its input from NUL keeps", "(cmd /c start),")
        } else {
            ("with `< /dev/null` keeps", "(/usr/bin/open),")
        };
        assert!(SERVE_USAGE.contains(null), "{SERVE_USAGE}");
        assert!(SERVE_USAGE.contains(open), "{SERVE_USAGE}");
        assert!(
            SERVE_USAGE.lines().all(|line| line.chars().count() <= 100),
            "{SERVE_USAGE}"
        );
    }

    #[test]
    fn the_test_budget_is_a_test_option() {
        // ADR-022 J row 8 (slice WS-D8.1): `--test-budget K`, a soak's per-test budget as a
        // multiple of the per-test limit — 20 by default, 0 for none — is `test`'s alone.
        let budget = |words: &[&str]| match parse(&args(words)).unwrap() {
            Command::Test(test) => test.runtime.test_budget,
            other => panic!("not a test command: {other:?}"),
        };
        assert_eq!(budget(&["test"]), crate::session::DEFAULT_TEST_BUDGET);
        assert_eq!(
            budget(&["test", "--seeds", "1..1000", "--test-budget", "5"]),
            5
        );
        assert_eq!(budget(&["test", "--test-budget", "0", "--parallel"]), 0);
        assert_eq!(
            parse(&args(&["test", "--test-budget"])).unwrap_err(),
            "--test-budget needs a value"
        );
        assert!(
            parse(&args(&["test", "--test-budget", "x"]))
                .unwrap_err()
                .contains("not an unsigned 64-bit number")
        );
        assert!(
            parse(&args(&["test", "--test-budget", "4294967296"]))
                .unwrap_err()
                .contains("is not a test budget")
        );
        assert_eq!(
            parse(&args(&["run", "--test-budget", "5"])).unwrap_err(),
            "unknown run option `--test-budget`"
        );
        assert!(TEST_USAGE.contains("--test-budget <k>"));
    }

    /// Every runtime option but the Level 0, heap and collector ones, each with a value where it
    /// takes one: before slice WS-K25 `build` accepted these before the command and changed
    /// nothing with them.
    fn plain_runtime_options() -> Vec<&'static [&'static str]> {
        let mut options: Vec<&'static [&'static str]> = vec![
            &["--reference"][..],
            &["--parallel"],
            &["--workers", "2"],
            &["--seed", "7"],
            &["--seeds", "1..3"],
            &["--timeout", "2.5"],
            &["--band-weights", "1,2,3"],
            &["--ledger-children", "100"],
            &["--ledger-endpoints", "10"],
            &["--ledger-actors", "12"],
            &["--ledger-leases", "14"],
            &["--ledger-aggregates", "16"],
            &["--mailbox-capacity", "8"],
            &["--secondary-pool", "2"],
            &["--orec-stripes", "1024"],
            &["--speculation-window", "0"],
            &["--jit-code-limit", "2G"],
            &["--method-cache-sets", "64"],
        ];
        if cfg!(windows) {
            options.push(&["--zeroed-semispaces"]);
        }
        options
    }

    /// The Level 0, heap and collector options, which `build` refuses with reasons of their own.
    const SESSION_HEAP_OPTIONS: &[&[&str]] = &[
        &["--level0"],
        &["--level0=broad"],
        &["--heap-limit", "64M"],
        &["--heap-fixed", "64M"],
        &["--gc-threads", "2"],
        &["--gc-placement", "spread"],
        &["--gc-compact", "never"],
        &["--gc-frozen-code", "on"],
    ];

    /// Slice WS-K25 (ADR-011 A's amendment of 2026-11-19): a runtime option before a command that
    /// opens no session — `build`, `inspect`, `convert`, `lint` — is a usage error naming it and
    /// the commands it applies to; `--seeds` and `--timeout` name `test`. The Level 0, heap and
    /// collector options keep `build`'s reasons of their own.
    #[test]
    fn runtime_options_before_a_command_without_a_session_are_usage_errors() {
        let commands = [
            ("build", &["build", "corpus", "-o", "k.mtimage"][..]),
            ("inspect", &["inspect", "k.mtimage"][..]),
            ("convert", &["convert", "corpus"][..]),
            ("lint", &["lint", "corpus"][..]),
        ];
        assert_eq!(
            parse(&args(&[
                "--seed",
                "7",
                "build",
                "corpus",
                "-o",
                "k.mtimage"
            ]))
            .unwrap_err(),
            "`--seed` is not a build option: the runtime options apply to `run`, `test`, `serve`, \
             `mcp` and `verify --fixpoint`"
        );
        assert_eq!(
            parse(&args(&["--timeout", "3", "inspect", "k.mtimage"])).unwrap_err(),
            "`--timeout` is not an inspect option: it applies to `test` alone"
        );
        for (name, command) in commands {
            let mut options = plain_runtime_options();
            if name != "build" {
                options.extend_from_slice(SESSION_HEAP_OPTIONS);
            }
            for option in options {
                let words = [option, command].concat();
                assert_eq!(
                    parse(&args(&words)).unwrap_err(),
                    not_an_option(option[0], name),
                    "{words:?}"
                );
            }
            // The first option given is the one named.
            let words = [&["--parallel", "--seed", "3"][..], command].concat();
            assert_eq!(
                parse(&args(&words)).unwrap_err(),
                not_an_option("--parallel", name),
                "{words:?}"
            );
        }
        assert!(not_an_option("--seeds", "lint").contains("it applies to `test` alone"));
        // The options `build` refused before keep their messages.
        assert_eq!(
            parse(&args(&[
                "--seed", "7", "--level0", "build", "corpus", "-o", "k"
            ]))
            .unwrap_err(),
            "`--level0` is not a build option: the boot phase never speculates"
        );
        assert_eq!(
            parse(&args(&[
                "--heap-limit",
                "64M",
                "build",
                "corpus",
                "-o",
                "k"
            ]))
            .unwrap_err(),
            "`--heap-limit` is not a build option: give it to the command that runs the image"
        );
        // A refusal comes before the command's own usage errors.
        assert_eq!(
            parse(&args(&["--seed", "7", "build"])).unwrap_err(),
            not_an_option("--seed", "build")
        );
        assert_eq!(
            parse(&args(&["--seed", "7", "inspect"])).unwrap_err(),
            not_an_option("--seed", "inspect")
        );
        assert!(BUILD_USAGE.contains("No runtime option applies"));
        assert!(USAGE.contains("any other command refuses them"));
    }

    /// Slice WS-K25: `verify` opens a session only with `--fixpoint`; without it a runtime option,
    /// before the command or after it, is a usage error naming it.
    #[test]
    fn runtime_options_given_to_verify_need_the_fixpoint() {
        let verify = &["verify", "corpus", "k.mtimage"][..];
        assert_eq!(
            parse(&args(&["verify", "corpus", "k.mtimage", "--parallel"])).unwrap_err(),
            "`--parallel` needs `--fixpoint`: the runtime options configure the fixpoint's \
             session, and `verify` opens none without it"
        );
        let mut options = plain_runtime_options();
        options.extend_from_slice(SESSION_HEAP_OPTIONS);
        for option in options {
            if matches!(option[0], "--seeds" | "--timeout") {
                continue;
            }
            for words in [[verify, option].concat(), [option, verify].concat()] {
                let error = parse(&args(&words)).unwrap_err();
                assert!(
                    error.starts_with(&format!("`{}` needs `--fixpoint`: ", option[0])),
                    "{words:?}: {error}"
                );
            }
        }
        // The first given is named, before the command or after it.
        assert!(
            parse(&args(&["--seed", "3", "verify", "c", "k", "--parallel"]))
                .unwrap_err()
                .starts_with("`--seed` needs `--fixpoint`")
        );
        assert!(
            parse(&args(&[
                "verify",
                "c",
                "k",
                "--workers",
                "2",
                "--seed",
                "3"
            ]))
            .unwrap_err()
            .starts_with("`--workers` needs `--fixpoint`")
        );
        // `--package` without `--fixpoint` keeps its message.
        assert_eq!(
            parse(&args(&["verify", "c", "k", "--package", "P", "--parallel"])).unwrap_err(),
            "--package needs --fixpoint"
        );
        assert!(VERIFY_USAGE.contains("without --fixpoint each is a usage error"));
    }

    /// Slice WS-K25: `--seeds` and `--timeout` are `test`'s alone; given to `run`, `serve` or
    /// `verify`, with or without `--fixpoint`, before the command or after it, each is a usage
    /// error naming it and `test`.
    #[test]
    fn seeds_and_timeout_are_test_options_alone() {
        assert_eq!(
            parse(&args(&["run", "--eval", "3", "--seeds", "1..3"])).unwrap_err(),
            "`--seeds` is not a run option: it applies to `test` alone"
        );
        assert_eq!(
            parse(&args(&["--timeout", "5", "serve"])).unwrap_err(),
            "`--timeout` is not a serve option: it applies to `test` alone"
        );
        for (name, command) in [
            ("run", &["run", "--eval", "3"][..]),
            ("serve", &["serve", "--port", "0"][..]),
            (
                "verify",
                &["verify", "corpus", "k.mtimage", "--fixpoint"][..],
            ),
            ("verify", &["verify", "corpus", "k.mtimage"][..]),
        ] {
            for option in [&["--seeds", "1..3"][..], &["--timeout", "2.5"]] {
                for words in [[command, option].concat(), [option, command].concat()] {
                    assert_eq!(
                        parse(&args(&words)).unwrap_err(),
                        not_an_option(option[0], name),
                        "{words:?}"
                    );
                }
            }
        }
        assert!(USAGE.contains("`test` alone: run each selected test"));
        assert!(USAGE.contains("`test` alone: wall-clock limit of one test"));
    }

    /// Slice WS-K25: `test -o <file>` without `--coverage` wrote nothing; now a usage error naming
    /// the spelling given. (`--coverage` without `-o` stays `test::run`'s refusal, exit 2.)
    #[test]
    fn the_results_file_needs_coverage() {
        assert_eq!(
            parse(&args(&["test", "-o", "r.json"])).unwrap_err(),
            "`-o` needs `--coverage`: it names the results file `--coverage` writes, and `test` \
             writes none without it"
        );
        assert!(
            parse(&args(&["test", "--filter", "Safe", "--output", "r.json"]))
                .unwrap_err()
                .starts_with("`--output` needs `--coverage`: ")
        );
        assert!(
            parse(&args(&[
                "--parallel",
                "test",
                "-o",
                "r.json",
                "--seeds",
                "1..3"
            ]))
            .unwrap_err()
            .starts_with("`-o` needs `--coverage`: ")
        );
        assert!(TEST_USAGE.contains("-o alone is a usage error"));
    }

    /// Slice WS-K25: what each command accepted and used still parses — runtime options before
    /// and after `run`, `test`, `serve` and `verify --fixpoint`, `--seeds` and `--timeout` for
    /// `test`, `--coverage` with `-o` in either order, `--parallel` keeping an earlier
    /// `--workers N`, and the help forms after a runtime option.
    #[test]
    fn the_accepted_forms_still_parse() {
        let runtime_of = |words: &[&str]| match parse(&args(words)) {
            Ok(Command::Run(r)) => r.runtime,
            Ok(Command::Test(t)) => t.runtime,
            Ok(Command::Serve(s)) => s.runtime,
            Ok(Command::Verify {
                fixpoint: Some(f), ..
            }) => f.runtime,
            other => panic!("{words:?}: {other:?}"),
        };
        let mut options = plain_runtime_options();
        options.extend_from_slice(SESSION_HEAP_OPTIONS);
        for command in [
            &["run", "--eval", "3"][..],
            &["test"],
            &["serve"],
            &["verify", "corpus", "k.mtimage", "--fixpoint"],
        ] {
            for &option in &options {
                if matches!(option[0], "--seeds" | "--timeout") && command[0] != "test" {
                    continue;
                }
                for words in [[command, option].concat(), [option, command].concat()] {
                    let runtime = runtime_of(&words);
                    assert_ne!(
                        runtime,
                        runtime_of(command),
                        "{words:?} changes the session"
                    );
                }
            }
        }
        let test = runtime_of(&["--seeds", "1..3", "test", "--timeout", "2.5"]);
        assert_eq!(test.seeds, Some((1, 3)));
        assert_eq!(test.timeout, Some(Duration::from_secs_f64(2.5)));
        for words in [
            &["test", "--coverage", "-o", "r.json"][..],
            &["test", "-o", "r.json", "--coverage"],
            &["test", "--output", "r.json", "--coverage"],
        ] {
            assert!(
                matches!(
                    parse(&args(words)),
                    Ok(Command::Test(ref t))
                        if t.coverage && t.output == Some(PathBuf::from("r.json"))
                ),
                "{words:?}"
            );
        }
        // `--coverage` alone parses; `test::run` refuses it (exit 2).
        assert!(matches!(
            parse(&args(&["test", "--coverage"])),
            Ok(Command::Test(ref t)) if t.coverage && t.output.is_none()
        ));
        // `--parallel` keeps the count an earlier `--workers N` gave, before or after a command.
        for words in [
            &["--workers", "3", "--parallel", "test"][..],
            &["--workers", "3", "test", "--parallel"],
            &[
                "verify",
                "c",
                "k",
                "--fixpoint",
                "--workers",
                "3",
                "--parallel",
            ],
        ] {
            assert_eq!(
                runtime_of(words).executor,
                ExecutorMode::Parallel { workers: 3 },
                "{words:?}"
            );
        }
        // The help forms after a runtime option, where they worked before.
        for (words, help) in [
            (&["--seed", "7", "--help"][..], None),
            (&["--seed", "7", "-h", "build"][..], None),
            (&["--seed", "7", "help", "build"][..], Some("build")),
            (&["--seed", "7", "build", "--help"][..], Some("build")),
            (&["--parallel", "build", "corpus", "-h"][..], Some("build")),
            (&["--seed", "7", "inspect", "-h"][..], Some("inspect")),
            (&["--seed", "7", "convert", "--help"][..], Some("convert")),
            (&["--seed", "7", "lint", "-h"][..], Some("lint")),
            (&["--seed", "7", "verify", "--help"][..], Some("verify")),
            (
                &["verify", "c", "k", "--parallel", "--help"][..],
                Some("verify"),
            ),
            (&["--seeds", "1..3", "run", "--help"][..], Some("run")),
            (&["serve", "--timeout", "3", "-h"][..], Some("serve")),
            (&["test", "-o", "r.json", "--help"][..], Some("test")),
        ] {
            assert_eq!(
                parse(&args(words)).unwrap(),
                Command::Help(help.map(str::to_string)),
                "{words:?}"
            );
        }
        assert_eq!(
            parse(&args(&["--seed", "7", "--version"])).unwrap(),
            Command::Version
        );
        // A command without a session parses as before when no runtime option precedes it.
        assert!(matches!(
            parse(&args(&["build", "corpus", "-o", "k"])),
            Ok(Command::Build(_))
        ));
        assert!(matches!(
            parse(&args(&["inspect", "k"])),
            Ok(Command::Inspect(_))
        ));
        assert!(matches!(
            parse(&args(&["convert", "corpus"])),
            Ok(Command::Convert(_))
        ));
        assert!(matches!(
            parse(&args(&["lint", "corpus"])),
            Ok(Command::Lint(_))
        ));
        assert!(matches!(
            parse(&args(&["verify", "c", "k"])),
            Ok(Command::Verify { fixpoint: None, .. })
        ));
    }

    #[test]
    fn numbers_are_decimal_or_hex() {
        assert_eq!(parse_u64("42"), Ok(42));
        assert_eq!(parse_u64("0xff"), Ok(255));
        assert_eq!(parse_u64("0XFF"), Ok(255));
        assert!(parse_u64("-1").is_err());
        assert!(parse_u64("").is_err());
    }

    #[test]
    fn primitive_implementation_is_looked_up_in_the_table() {
        let registry = primitive_registry();
        assert!(primitive_is_implemented(&registry, "semanticEqual"));
        assert!(!primitive_is_implemented(&registry, "noSuchPrimitive"));
        assert!(primitive_effects().contains_key("semanticEqual"));
    }
}
