//! The ManyTalk command-line interface.
//!
//! Subcommands (see `docs/development.md`):
//!
//! | Command | Milestone |
//! |---|---|
//! | `build <corpus-dir> -o <image> [--no-sources] [--no-boot] [--salt N] [--id-key N]` | M1 |
//! | `inspect <image>` / `inspect <corpus-dir>` | M1b / ADR-012 |
//! | `verify <corpus-dir> <image>` | M1b |
//! | `run --eval <expression> [--image <image>]` / `run <image>` | M1 |
//! | `serve [--image <image>] [--port <n>] [--assets-dir <dir>]` | M1 |
//! | `test [--image <image>] [--filter <substring>] [--coverage -o <results.json>]` | M1 |
//! | `convert <dir> [--in-place \| --out <dir>] [--to-classic] [--initialised]` | ADR-012 |
//! | `lint <corpus-dir> [--fix]` | ADR-012 / ADR-013 |
//! | `pack` | M10 |
//!
//! `build` compiles a Tonel corpus with `mt-boot`, runs the in-image boot phase
//! (`Smalltalk bootstrap`, ADR-009) and writes an `.mtimage`; `inspect` reads
//! one back; `verify` recompiles the corpus and compares the content hash and the versions
//! with the image header; `run` loads the image into `mt-interp` with the `mt-values`
//! adapters ([`services`]) and the CLI host ([`host`]) and evaluates an expression or the
//! entry point ([`run`]); `serve` starts the image's own web server and prints the URL of the
//! browser tools ([`serve`], ADR-008); `test` runs the image's SUnit tests ([`mod@test`]);
//! `convert` and `lint` work on Tonel sources ([`convert`], [`lint`], [`packages`], ADR-012). The
//! commands of later milestones report that they are not implemented and exit with status 2,
//! so scripts fail loudly rather than silently.
//!
//! Values in a built image are completed and value classes declared by
//! [`mt_boot::ValuesCompleter`], the [`mt_boot::ValueCompleter`] over `mt_values::Values`
//! (§1.7–1.9); the image persists the value-domain state as its first root.

mod build;
mod cli;
mod convert;
mod fixpoint;
mod host;
mod lint;
mod packages;
mod run;
mod serve;
mod services;
mod session;
mod test;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse(&args) {
        Ok(command) => cli::run(command),
        Err(message) => {
            eprintln!("manytalk: {message}\n");
            eprint!("{}", cli::USAGE);
            ExitCode::from(2)
        }
    }
}
