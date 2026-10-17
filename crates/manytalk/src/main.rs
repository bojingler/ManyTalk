//! The ManyTalk command-line interface.
//!
//! Subcommands (see `docs/development.md`):
//!
//! | Command | Milestone |
//! |---|---|
//! | `build <corpus-dir> -o <image>` | M1 |
//! | `run --eval <expression>` / `run <image>` | M1 |
//! | `serve [--assets-dir <dir>]` | M1 |
//! | `test [--coverage] [--reference]` | M1 |
//! | `verify` | M1 |
//! | `pack` | M10 |
//! | `inspect <image>` | M1 |
//!
//! Milestone M0 ships the argument skeleton only; every subcommand reports that it is not yet
//! implemented and exits with status 2, so scripts fail loudly rather than silently.

use std::process::ExitCode;

const USAGE: &str = "\
manytalk — a parallel Smalltalk (milestone M0 skeleton)

Usage: manytalk [--reference] <command> [args]

Commands:
  build <corpus-dir> -o <image>   compile the corpus into an image            (from M1)
  run --eval <expression>         evaluate an expression headlessly           (from M1)
  serve [--assets-dir <dir>]      serve the web tools on 127.0.0.1            (from M1)
  test [--coverage] [--reference] run the conformance suite                   (from M1)
  verify                          recompile the corpus and compare the image  (from M1)
  pack                            build a parcel                              (from M10)
  inspect <image>                 describe an image                           (from M1)
  version                         print the version
  help                            print this text

Global options:
  --reference   deterministic single-worker reference executor (Level 0 off, serialized transactions)
";

/// The subcommands the CLI knows about, in the order they become available.
const COMMANDS: &[&str] = &["build", "run", "serve", "test", "verify", "pack", "inspect"];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut reference = false;
    let mut rest = args.iter().peekable();
    while let Some(arg) = rest.peek() {
        match arg.as_str() {
            "--reference" => {
                reference = true;
                rest.next();
            }
            _ => break,
        }
    }
    let Some(command) = rest.next() else {
        print!("{USAGE}");
        return ExitCode::from(2);
    };
    match command.as_str() {
        "help" | "--help" | "-h" => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        "version" | "--version" | "-V" => {
            println!("manytalk {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        c if COMMANDS.contains(&c) => {
            let mode = if reference { " (reference mode)" } else { "" };
            eprintln!(
                "manytalk {c}{mode}: not implemented yet in milestone M0; see docs/roadmap.md"
            );
            ExitCode::from(2)
        }
        other => {
            eprintln!("manytalk: unknown command `{other}`\n");
            print!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::COMMANDS;

    #[test]
    fn every_documented_command_is_known() {
        for c in ["build", "run", "serve", "test", "verify", "pack", "inspect"] {
            assert!(COMMANDS.contains(&c), "{c} missing from COMMANDS");
        }
    }
}
