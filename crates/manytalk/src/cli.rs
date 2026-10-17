//! Argument parsing (hand-written, ADR-007: no dependencies) and the commands.
//!
//! Exit codes: 0 success, 1 the command ran and failed (compile errors, a mismatch, an
//! unreadable image), 2 usage error or a command that is not implemented yet.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use mt_boot::{
    BootOptions, ValueCompleter, build_image, inspect_image, meta_is_compatible, plan_corpus,
    read_header,
};
use mt_core::layout::RUNTIME_LAYOUT_VERSION;

/// The general help text.
pub const USAGE: &str = "\
manytalk — a parallel Smalltalk (milestone M1b: build, inspect and verify images)

Usage: manytalk [--reference] <command> [args]

Commands:
  build <corpus-dir> -o <image>   compile the corpus into an image
  inspect <image>                 describe an image
  verify <corpus-dir> <image>     recompile the corpus and compare with the image
  run --eval <expression>         evaluate an expression headlessly           (from M1c)
  serve [--assets-dir <dir>]      serve the web tools on 127.0.0.1            (from M1c)
  test [--coverage] [--reference] run the conformance suite                   (from M1c)
  pack                            build a parcel                              (from M10)
  version                         print the version
  help [command]                  print this text, or the help of one command

Global options:
  --reference   deterministic single-worker reference executor (Level 0 off, serialized transactions)
";

/// Help of `manytalk build`.
pub const BUILD_USAGE: &str = "\
Usage: manytalk build <corpus-dir> -o <image> [options]

Reads the Tonel packages under <corpus-dir>, compiles every method, lowers the result into a
heap and writes the image. Compile errors are reported as file:line:column: message and no
image is written.

Options:
  -o, --output <image>       the image file to write (required)
  --no-sources               do not keep method sources in the image
  --salt <n>                 hash salt of the image (decimal or 0x hex)
  --id-key <n>               object-ID bijection key (decimal or 0x hex)
  --extra-global <name>      declare a global defined outside the corpus (repeatable)
";

/// Help of `manytalk inspect`.
pub const INSPECT_USAGE: &str = "\
Usage: manytalk inspect <image>

Prints the header (format, bytecode and layout versions, salt, corpus hash, flags), the
segments, the counts of classes, methods, symbols, globals and objects, and which well-known
classes the image has.
";

/// Help of `manytalk verify`.
pub const VERIFY_USAGE: &str = "\
Usage: manytalk verify <corpus-dir> <image>

Recompiles the corpus and compares its content hash, the bytecode version and the runtime
layout version with the image header. Exit status 1 on any mismatch.
";

/// The subcommands the CLI knows about, in the order they become available.
pub const COMMANDS: &[&str] = &["build", "inspect", "verify", "run", "serve", "test", "pack"];

/// Arguments of `manytalk build`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildArgs {
    /// The corpus directory.
    pub corpus: PathBuf,
    /// The image to write.
    pub output: PathBuf,
    /// Planner and builder options.
    pub options: BootOptions,
}

/// A parsed command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// `help` or `help <command>`.
    Help(Option<String>),
    /// `version`.
    Version,
    /// `build`.
    Build(BuildArgs),
    /// `inspect <image>`.
    Inspect(PathBuf),
    /// `verify <corpus-dir> <image>`.
    Verify {
        /// The corpus directory.
        corpus: PathBuf,
        /// The image.
        image: PathBuf,
    },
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

/// Parses the arguments after the program name.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let mut rest = args.iter();
    let mut reference = false;
    let mut command = None;
    for arg in rest.by_ref() {
        match arg.as_str() {
            "--reference" => reference = true,
            "--help" | "-h" => return Ok(Command::Help(None)),
            "--version" | "-V" => return Ok(Command::Version),
            other if other.starts_with('-') => {
                return Err(format!("unknown global option `{other}`"));
            }
            _ => {
                command = Some(arg.clone());
                break;
            }
        }
    }
    let Some(command) = command else {
        return Err("a command is required".to_string());
    };
    let rest: Vec<&String> = rest.collect();
    match command.as_str() {
        "help" => Ok(Command::Help(rest.first().map(|s| s.to_string()))),
        "version" => Ok(Command::Version),
        "build" => parse_build(&rest),
        "inspect" => match rest.as_slice() {
            [image] if !image.starts_with('-') => Ok(Command::Inspect(PathBuf::from(image))),
            [flag] if is_help(flag) => Ok(Command::Help(Some("inspect".into()))),
            _ => Err("inspect takes exactly one image path".to_string()),
        },
        "verify" => match rest.as_slice() {
            [corpus, image] if !corpus.starts_with('-') && !image.starts_with('-') => {
                Ok(Command::Verify {
                    corpus: PathBuf::from(corpus),
                    image: PathBuf::from(image),
                })
            }
            [flag] if is_help(flag) => Ok(Command::Help(Some("verify".into()))),
            _ => Err("verify takes a corpus directory and an image path".to_string()),
        },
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

fn parse_build(args: &[&String]) -> Result<Command, String> {
    let mut corpus = None;
    let mut output = None;
    let mut options = BootOptions::default();
    let mut i = 0;
    let value = |i: &mut usize, flag: &str| -> Result<String, String> {
        *i += 1;
        args.get(*i)
            .map(|s| s.to_string())
            .ok_or_else(|| format!("{flag} needs a value"))
    };
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => output = Some(PathBuf::from(value(&mut i, "-o")?)),
            "--no-sources" => options.include_sources = false,
            "--salt" => options.hash_salt = parse_u64(&value(&mut i, "--salt")?)?,
            "--id-key" => options.id_key = parse_u64(&value(&mut i, "--id-key")?)?,
            "--extra-global" => options.extra_globals.push(value(&mut i, "--extra-global")?),
            flag if is_help(flag) => return Ok(Command::Help(Some("build".into()))),
            flag if flag.starts_with('-') => {
                return Err(format!("unknown build option `{flag}`"));
            }
            path => {
                if corpus.is_some() {
                    return Err(format!("unexpected argument `{path}`"));
                }
                corpus = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }
    let corpus = corpus.ok_or_else(|| "build needs a corpus directory".to_string())?;
    let output = output.ok_or_else(|| "build needs -o <image>".to_string())?;
    Ok(Command::Build(BuildArgs {
        corpus,
        output,
        options,
    }))
}

/// Runs a parsed command. `completer` completes the values of a built image (`mt-values`
/// once wired; a deterministic placeholder until then).
pub fn run(command: Command, completer: Box<dyn ValueCompleter>) -> ExitCode {
    match command {
        Command::Help(None) => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Command::Help(Some(name)) => match name.as_str() {
            "build" => {
                print!("{BUILD_USAGE}");
                ExitCode::SUCCESS
            }
            "inspect" => {
                print!("{INSPECT_USAGE}");
                ExitCode::SUCCESS
            }
            "verify" => {
                print!("{VERIFY_USAGE}");
                ExitCode::SUCCESS
            }
            other if COMMANDS.contains(&other) => {
                println!("manytalk {other}: not implemented yet; see docs/roadmap.md");
                ExitCode::SUCCESS
            }
            other => {
                eprintln!("manytalk: unknown command `{other}`\n");
                print!("{USAGE}");
                ExitCode::from(2)
            }
        },
        Command::Version => {
            println!("manytalk {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Command::Build(args) => build(&args, completer),
        Command::Inspect(image) => inspect(&image),
        Command::Verify { corpus, image } => verify(&corpus, &image),
        Command::NotImplemented { name, reference } => {
            let mode = if reference { " (reference mode)" } else { "" };
            eprintln!("manytalk {name}{mode}: not implemented yet; see docs/roadmap.md");
            ExitCode::from(2)
        }
    }
}

fn build(args: &BuildArgs, completer: Box<dyn ValueCompleter>) -> ExitCode {
    let started = Instant::now();
    let plan = match plan_corpus(&args.corpus, &args.options) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("{error}");
            eprintln!("manytalk build: cannot read the corpus; no image written");
            return ExitCode::from(1);
        }
    };
    println!("{}", plan.summary);
    if !plan.is_ok() {
        for error in &plan.errors {
            eprintln!("{error}");
        }
        eprintln!(
            "manytalk build: {} error{}; no image written",
            plan.errors.len(),
            if plan.errors.len() == 1 { "" } else { "s" }
        );
        return ExitCode::from(1);
    }
    match build_image(&plan, &args.options, completer, &args.output) {
        Ok(report) => {
            println!(
                "{}: {} bytes ({} heap words, {} objects allocated), {}",
                args.output.display(),
                report.image_bytes,
                report.heap_words,
                report.objects_allocated,
                report.stats
            );
            println!(
                "corpus hash {}; built in {:.3} s",
                plan.corpus_hash_hex(),
                started.elapsed().as_secs_f64()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("manytalk build: {error}");
            ExitCode::from(1)
        }
    }
}

fn read_image(path: &Path) -> Result<Vec<u8>, ExitCode> {
    std::fs::read(path).map_err(|error| {
        eprintln!("manytalk: cannot read {}: {error}", path.display());
        ExitCode::from(1)
    })
}

fn inspect(image: &Path) -> ExitCode {
    let bytes = match read_image(image) {
        Ok(bytes) => bytes,
        Err(code) => return code,
    };
    match inspect_image(&bytes) {
        Ok(report) => {
            println!("{}:", image.display());
            print!("{report}");
            if !meta_is_compatible(&report.header.meta) {
                println!(
                    "note: this build expects bytecode version {} and layout version {}",
                    mt_bytecode::BYTECODE_VERSION,
                    RUNTIME_LAYOUT_VERSION
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("manytalk inspect: {}: {error}", image.display());
            ExitCode::from(1)
        }
    }
}

fn verify(corpus: &Path, image: &Path) -> ExitCode {
    let bytes = match read_image(image) {
        Ok(bytes) => bytes,
        Err(code) => return code,
    };
    let header = match read_header(&bytes) {
        Ok(header) => header,
        Err(error) => {
            eprintln!("manytalk verify: {}: {error}", image.display());
            return ExitCode::from(1);
        }
    };
    let plan = match plan_corpus(corpus, &BootOptions::default()) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };
    let mut ok = true;
    for error in &plan.errors {
        eprintln!("{error}");
        ok = false;
    }
    let corpus_hash = plan.corpus_hash_hex();
    let image_hash = header.corpus_hash_hex();
    println!("corpus hash: {corpus_hash}");
    println!("image hash:  {image_hash}");
    if corpus_hash != image_hash {
        println!("mismatch: the corpus sources differ from the ones the image was built from");
        ok = false;
    }
    println!(
        "bytecode version: image {}, this build {}",
        header.meta.bytecode_version,
        mt_bytecode::BYTECODE_VERSION
    );
    if header.meta.bytecode_version != mt_bytecode::BYTECODE_VERSION {
        println!("mismatch: bytecode version");
        ok = false;
    }
    println!(
        "layout version:   image {}, this build {}",
        header.layout_version(),
        RUNTIME_LAYOUT_VERSION
    );
    if header.layout_version() != RUNTIME_LAYOUT_VERSION {
        println!("mismatch: runtime layout version");
        ok = false;
    }
    if ok {
        println!("ok: {} matches {}", image.display(), corpus.display());
        ExitCode::SUCCESS
    } else {
        println!("verify failed");
        ExitCode::from(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(build.corpus, PathBuf::from("corpus"));
        assert_eq!(build.output, PathBuf::from("out.mtimage"));
        assert!(!build.options.include_sources);
        assert_eq!(build.options.hash_salt, 16);
        assert_eq!(build.options.id_key, 7);
        assert_eq!(build.options.extra_globals, ["Zork"]);
        let command = parse(&args(&["build", "--output", "x", "corpus"])).unwrap();
        assert!(matches!(command, Command::Build(b) if b.options == BootOptions::default()));
        assert_eq!(
            parse(&args(&["build", "corpus"])).unwrap_err(),
            "build needs -o <image>"
        );
        assert_eq!(
            parse(&args(&["build", "-o", "x"])).unwrap_err(),
            "build needs a corpus directory"
        );
        assert_eq!(
            parse(&args(&["build", "a", "b", "-o", "x"])).unwrap_err(),
            "unexpected argument `b`"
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
                corpus: PathBuf::from("corpus"),
                image: PathBuf::from("k.mtimage"),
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
        assert_eq!(
            parse(&args(&["--reference", "run", "--eval", "3+4"])).unwrap(),
            Command::NotImplemented {
                name: "run".into(),
                reference: true,
            }
        );
        assert_eq!(
            parse(&args(&["serve"])).unwrap(),
            Command::NotImplemented {
                name: "serve".into(),
                reference: false,
            }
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
    fn numbers_are_decimal_or_hex() {
        assert_eq!(parse_u64("42"), Ok(42));
        assert_eq!(parse_u64("0xff"), Ok(255));
        assert_eq!(parse_u64("0XFF"), Ok(255));
        assert!(parse_u64("-1").is_err());
        assert!(parse_u64("").is_err());
    }
}
