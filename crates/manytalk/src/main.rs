//! The ManyTalk command-line interface.
//!
//! Subcommands (see `docs/development.md`):
//!
//! | Command | Milestone |
//! |---|---|
//! | `build <corpus-dir> -o <image> [--no-sources] [--salt N] [--id-key N]` | M1b |
//! | `inspect <image>` | M1b |
//! | `verify <corpus-dir> <image>` | M1b |
//! | `run --eval <expression> [--image <image>]` / `run <image>` | M1 |
//! | `serve [--assets-dir <dir>]` | M1c |
//! | `test [--coverage] [--reference]` | M1c |
//! | `pack` | M10 |
//!
//! `build` compiles a Tonel corpus with `mt-boot` and writes an `.mtimage`; `inspect` reads
//! one back; `verify` recompiles the corpus and compares the content hash and the versions
//! with the image header; `run` loads the image into `mt-interp` with the `mt-values`
//! adapters ([`services`]) and the CLI host ([`host`]) and evaluates an expression or the
//! entry point ([`run`]). The commands of later milestones report that they are not
//! implemented and exit with status 2, so scripts fail loudly rather than silently.
//!
//! Values in a built image are completed and value classes declared by
//! [`mt_boot::ValuesCompleter`], the [`mt_boot::ValueCompleter`] over `mt_values::Values`
//! (§1.7–1.9); the image persists the value-domain state as its first root.

mod cli;
mod host;
mod run;
mod services;

use std::process::ExitCode;

use mt_boot::ValuesCompleter;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse(&args) {
        Ok(command) => cli::run(command, Box::new(ValuesCompleter::new())),
        Err(message) => {
            eprintln!("manytalk: {message}\n");
            eprint!("{}", cli::USAGE);
            ExitCode::from(2)
        }
    }
}
