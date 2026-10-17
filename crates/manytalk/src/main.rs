//! The ManyTalk command-line interface.
//!
//! Subcommands (see `docs/development.md`):
//!
//! | Command | Milestone |
//! |---|---|
//! | `build <corpus-dir> -o <image> [--no-sources] [--salt N] [--id-key N]` | M1b |
//! | `inspect <image>` | M1b |
//! | `verify <corpus-dir> <image>` | M1b |
//! | `run --eval <expression>` / `run <image>` | M1c |
//! | `serve [--assets-dir <dir>]` | M1c |
//! | `test [--coverage] [--reference]` | M1c |
//! | `pack` | M10 |
//!
//! `build` compiles a Tonel corpus with `mt-boot` and writes an `.mtimage`; `inspect` reads
//! one back; `verify` recompiles the corpus and compares the content hash and the versions
//! with the image header. The commands of later milestones report that they are not
//! implemented and exit with status 2, so scripts fail loudly rather than silently.
//!
//! Values in a built image are completed by a [`mt_boot::ValueCompleter`]. Until the
//! integrator wires `mt-values`, the binary uses [`mt_boot::TestCompleter`], a deterministic
//! placeholder whose hashes are not the semantic hashes of §1.7.5; `build` says so.

mod cli;

use std::process::ExitCode;

use mt_boot::TestCompleter;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse(&args) {
        Ok(command) => {
            // The placeholder completer; the integrator replaces it with mt-values'.
            let completer = Box::new(TestCompleter::new());
            cli::run(command, completer)
        }
        Err(message) => {
            eprintln!("manytalk: {message}\n");
            eprint!("{}", cli::USAGE);
            ExitCode::from(2)
        }
    }
}
