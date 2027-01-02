//! The ManyTalk command-line interface.
//!
//! Subcommands (see `docs/maintain/development.md`):
//!
//! | Command | Milestone |
//! |---|---|
//! | `build <corpus-dir> -o <image> [--no-sources] [--no-boot] [--salt N] [--id-key N]` | M1 |
//! | `inspect <image>` / `inspect <corpus-dir>` | M1b / ADR-012 |
//! | `verify <corpus-dir> <image> [--fixpoint [--package <name>]]` | M1b; `--fixpoint` M7 (ADR-021 B.4) |
//! | `run --eval <expression> [--image <image>]` / `run <image>` | M1; `--no-step-limit` and `--project <dir> --build-dir <dir>` ADR-T01 F row H12, `--connect <port>` decision T32 (TESSERA) |
//! | `serve [--image <image>] [--port <n>] [--assets-dir <dir>] [--sources-dir <dir>] [--open]` | M1; `--sources-dir` and `--open` M7 (ADR-021 D.6, G.4) |
//! | `mcp [--project <dir> [--kernel <dir>] \| --image <image>] [--web-port <n>] [--token-file <file>] [--open] [--browser on\|off] [--trace-file <file>] [--list-tools]` | ADR-035 C.3 (slice WS-MC1b); `--open`, `--browser` slice WS-CC3 |
//! | `test [--image <image>] [--filter <substring>] [--coverage -o <results.json>]` | M1 |
//! | `convert <dir> [--in-place \| --out <dir>] [--to-classic] [--initialised]` | ADR-012 |
//! | `lint <corpus-dir> [--fix]` | ADR-012 / ADR-013; the checks of the sources M7 (ADR-021 C.2, F.6) |
//! | `version` (also `--version`, `-V`) | M7 (ADR-021 G.2) |
//! | `pack` | M10 |
//!
//! `build` compiles a Tonel corpus with `mt-boot`, runs the in-image boot phase (`Smalltalk
//! bootstrap`, ADR-009) and writes an `.mtimage`; `inspect` reads one back; `verify` recompiles the
//! corpus and compares the content hash and the versions with the image header, and with
//! `--fixpoint` runs the bootstrap fixpoint, the in-image compiler recompiling every method of the
//! image ([`fixpoint`], ADR-021 B.4); `run` loads the image — found as [`session::ensure_image`]
//! resolves it: `--image`, `$MANYTALK_IMAGE`, the working directory's `build/kernel.mtimage`, the
//! executable's own `kernel.mtimage` (ADR-021 G.1) — into `mt-interp` with the `mt-values` adapters
//! ([`services`]) and the CLI host ([`host`]) and evaluates an expression or the entry point
//! ([`run`]); `serve` starts the image's own web server and prints the URL of the browser tools
//! ([`serve`], ADR-008), with `--sources-dir` grants the browser's changes one directory of Tonel
//! files to rewrite and with `--open` hands the URL to the default browser; `mcp` serves the
//! image's MCP endpoint over standard input and output to Claude Code or another MCP client
//! ([`mcp`], ADR-035 C.3); `test` runs the image's
//! SUnit tests ([`mod@test`]); `convert` and `lint` work on Tonel sources ([`convert`], [`lint`],
//! [`packages`], ADR-012); `new` makes the folder of a new project ([`new_project`]). The commands of later milestones report that they are not implemented
//! and exit with status 2, so scripts fail loudly rather than silently.
//!
//! Values in a built image are completed and value classes declared by
//! [`mt_boot::ValuesCompleter`], the [`mt_boot::ValueCompleter`] over `mt_values::Values`
//! (§1.7–1.9); the image persists the value-domain state as its first root.
//!
//! Every command prints through [`output`]'s macros, so a reader that closes early — `manytalk
//! inspect <image> | head` — ends the command quietly with exit status 141 instead of a panic
//! (slice WS-K7); `println!` and its kin are denied in the crate.

// Slice WS-K7: `println!` panics when the reader of standard output is gone; `output`'s macros end
// the command quietly instead, and these lints keep the std macros out.
#![deny(clippy::print_stdout, clippy::print_stderr)]

#[macro_use]
mod output;

mod build;
mod channel;
mod cli;
mod convert;
mod fixpoint;
mod host;
mod journal;
mod lint;
mod mcp;
mod new_project;
mod packages;
mod paste;
#[cfg(feature = "placement")]
mod placement;
mod project;
mod run;
mod serve;
mod services;
mod session;
mod sources;
mod supervisor;
mod takeover;
mod test;
mod token_holders;
mod trust;

use std::process::ExitCode;

fn main() -> ExitCode {
    // The measuring build `timer-period` (ADR-025 V3; never shipped): a 1 ms system timer asked of
    // Windows for the process's life, ended as `main` returns.
    #[cfg(all(windows, feature = "timer-period"))]
    let _timer_period = match mt_platform::TimerPeriod::begin(1) {
        Ok(period) => Some(period),
        Err(error) => {
            errln!("manytalk: the measuring build's timer period was refused: {error}");
            None
        }
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The measuring build `level0-trace` (ADR-028 K.2; never shipped): the log opened before the
    // command runs, finished as it returns.
    #[cfg(feature = "level0-trace")]
    mt_interp::level0_trace::begin(&args.join(" "));
    // ADR-036 E.5's "read beside" (slice WS-J1b): `MANYTALK_JIT_STATS` collects the JIT's counts
    // from the start.
    mt_interp::jit::stats_from_env();
    let code = match cli::parse(&args) {
        Ok(command) => {
            // Before the first thread. `run` too, for a TESSERA node is one; of the others none
            // holds many connections.
            if matches!(
                command,
                cli::Command::Run(_) | cli::Command::Serve(_) | cli::Command::Mcp(_)
            ) {
                mt_platform::make_room_for_descriptors();
            }
            cli::run(command)
        }
        Err(message) => {
            errln!("manytalk: {message}\n");
            if args.is_empty() {
                err!("{}", cli::BEGIN);
                return ExitCode::from(2);
            }
            err!("{}", cli::USAGE);
            #[cfg(windows)]
            err!("{}", cli::ZEROED_SEMISPACES_USAGE);
            ExitCode::from(2)
        }
    };
    // The measuring builds' reports as the command returns, never shipped: the barrier counters
    // (ADR-021 E.4 a), Level 0's attribution (WS-L1.5), the placement (ADR-025 H.4), the
    // per-collection log (ADR-031 I.1; slice WS-P8.0).
    #[cfg(feature = "barrier-stats")]
    mt_authority::barrier_stats::report_from_env(&args.join(" "));
    #[cfg(feature = "level0-stats")]
    mt_interp::level0_stats::report_from_env(&args.join(" "));
    #[cfg(feature = "placement")]
    placement::report_from_env(&args.join(" "));
    #[cfg(feature = "level0-trace")]
    mt_interp::level0_trace::finish();
    #[cfg(feature = "level0-bound")]
    mt_interp::level0_bound::report_from_env(&args.join(" "));
    #[cfg(feature = "gc-log")]
    mt_heap::gc_log::report_from_env(&args.join(" "));
    #[cfg(feature = "gc-census")]
    mt_heap::gc_census::report_from_env(&args.join(" "));
    // The engine plan's J0 (the measuring build `interp-stats`; slice WS-J0A): the interpreter's
    // counts.
    #[cfg(feature = "interp-stats")]
    mt_interp::interp_stats::report_from_env(&args.join(" "));
    // ADR-033 stage C, H.2 (the measuring build `frozen-knobs`): the frozen region's report.
    #[cfg(feature = "frozen-knobs")]
    mt_heap::frozen_report_from_env(&args.join(" "));
    // ADR-036 E.5 (slice WS-J1b): the JIT's counts, exits by cause among them, where
    // `MANYTALK_JIT_STATS` asks.
    mt_interp::jit::report_from_env(&args.join(" "));
    // ADR-037 (slice WS-Y3): the local space's counters, where `MANYTALK_LOCAL_REPORT` asks.
    mt_heap::local_report_from_env(&args.join(" "));
    // ADR-033 B.8 (test build `barrier-verify`): what the bypass test verified, on standard error
    // (a failure aborted the process at the collection that found it).
    #[cfg(feature = "barrier-verify")]
    mt_heap::barrier_verify::report_to_stderr();
    // ADR-033 G.8 (test build `frozen-verify`; WS-FC4's review, m1): what the region verifier
    // checked, or that it checked nothing.
    #[cfg(feature = "frozen-verify")]
    mt_heap::frozen_verify_report_to_stderr();
    code
}
