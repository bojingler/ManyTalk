//! The kernel image's runner for the benches of the §34.4 baseline that drive Smalltalk programs
//! through the release `manytalk run` (slice WS-P1.1; ADR-021 E.1, E.2): `sched_costs` and
//! `gc_costs`. `family_costs` and `tx_costs` keep their own runners, of the same shape.
//!
//! Every doit times itself with `SystemClock monotonicMillis`, so process start and image load stay
//! outside its numbers, checks its own result (signalling an `Error`, which fails the run and the
//! bench, when it is wrong) and answers an Array of Integers, which [`Cli::run`] reads from the last
//! line `manytalk run` prints. A doit that reads a counter A11.1's diagnostics add is gated on
//! `RuntimeDiagnostics respondsTo:` ([`Cli::responds`]), so the benches run on a tree without them.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Args, inherited_pad, median};

/// The release binary's file name: `manytalk`, `manytalk.exe` on Windows (ADR-024 B.14, F.3).
pub fn binary_name() -> String {
    format!("manytalk{}", std::env::consts::EXE_SUFFIX)
}

/// The release binary next to the running bench, `target/release/manytalk` (`manytalk.exe` on
/// Windows), or `None` where the bench's own path cannot be read; every bench that runs `manytalk`
/// looks for it here unless `--manytalk` names it.
pub fn beside_bench() -> Option<PathBuf> {
    Some(
        std::env::current_exe()
            .ok()?
            .parent()?
            .parent()?
            .join(binary_name()),
    )
}

/// The release `manytalk` and the image it runs the doits on.
pub struct Cli {
    /// The binary.
    pub manytalk: PathBuf,
    /// The image, built from `corpus/` beside the binary unless `--image` names one.
    pub image: PathBuf,
}

impl Cli {
    /// The binary next to this bench (`target/release/manytalk`, [`beside_bench`]) or
    /// `--manytalk PATH`, and an image built from `corpus/` into the binary's directory as `name`,
    /// or `--image PATH`.
    pub fn locate(args: &Args, name: &str) -> Option<Cli> {
        let manytalk = match args.option("manytalk") {
            Some(path) => PathBuf::from(path),
            None => beside_bench()?,
        };
        if !manytalk.exists() {
            println!(
                "_{} not found: `cargo build --release -p manytalk` first, or pass --manytalk PATH_",
                manytalk.display()
            );
            return None;
        }
        let image = match args.option("image") {
            Some(path) => PathBuf::from(path),
            None => {
                let image = manytalk.with_file_name(name);
                let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
                let built = Command::new(&manytalk)
                    .arg("build")
                    .arg(&corpus)
                    .arg("-o")
                    .arg(&image)
                    .output()
                    .ok()?;
                if !built.status.success() {
                    println!(
                        "_the image did not build: {}_",
                        String::from_utf8_lossy(&built.stderr)
                    );
                    return None;
                }
                image
            }
        };
        Some(Cli { manytalk, image })
    }

    /// Runs `doit` with the `run` options `flags` and answers the integers of the Array it
    /// printed; a failed run fails the bench with the doit and what it printed. The doit's
    /// environment is grown as this bench's own was (`MT_PAD`, [`inherited_pad`]: none unless the
    /// platform study's driver grew it; ADR-025 D.6).
    pub fn run(&self, flags: &[String], doit: &str) -> Vec<f64> {
        self.try_run_padded(flags, doit, inherited_pad())
            .unwrap_or_else(|report| panic!("{flags:?} {doit}\n{report}"))
    }

    /// [`run`](Self::run) with the environment grown by `pad` bytes (one variable, `MT_PAD`),
    /// which moves the process's stack (`RESULTS.md`, "Threats to validity": the environment's
    /// size).
    pub fn run_padded(&self, flags: &[String], doit: &str, pad: usize) -> Vec<f64> {
        self.try_run_padded(flags, doit, pad)
            .unwrap_or_else(|report| panic!("{flags:?} {doit}\n{report}"))
    }

    /// [`run`](Self::run), answering what the run printed instead of failing the bench.
    pub fn try_run(&self, flags: &[String], doit: &str) -> Result<Vec<f64>, String> {
        self.try_run_padded(flags, doit, inherited_pad())
    }

    fn try_run_padded(&self, flags: &[String], doit: &str, pad: usize) -> Result<Vec<f64>, String> {
        let out = Command::new(&self.manytalk)
            .arg("run")
            .arg("--image")
            .arg(&self.image)
            .args(flags)
            .arg("--eval")
            .arg(doit)
            .env("MT_PAD", "x".repeat(pad))
            .output()
            .map_err(|e| format!("manytalk did not start: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout);
        let values = integers(text.lines().last().unwrap_or(""));
        if out.status.success() && !values.is_empty() {
            Ok(values)
        } else {
            Err(format!(
                "answered: {text}{}",
                String::from_utf8_lossy(&out.stderr)
            ))
        }
    }

    /// Whether `RuntimeDiagnostics` answers the class-side message `selector` in this image —
    /// how a doit reading A11.1's counters (`collections`, `tagBudget`) is gated.
    pub fn responds(&self, selector: &str) -> bool {
        self.try_run(
            &[],
            &format!("(RuntimeDiagnostics respondsTo: #{selector}) ifTrue: [ 1 ] ifFalse: [ 0 ]"),
        )
        .is_ok_and(|v| v.first() == Some(&1.0))
    }
}

/// The integers of a printed line: `#(12 -3 4)` answers 12, −3 and 4. Symbols and words carry no
/// digits; a doit answers Integers only (a Float would split at its point).
pub fn integers(line: &str) -> Vec<f64> {
    line.split(|c: char| !(c.is_ascii_digit() || c == '-'))
        .filter_map(|w| w.parse::<i64>().ok())
        .map(|v| v as f64)
        .collect()
}

/// `manytalk run`'s options: `--workers n` (the parallel executor) when given, the reference
/// executor otherwise, and `extra` as they are.
pub fn flags(workers: Option<u32>, extra: &[&str]) -> Vec<String> {
    let mut flags = Vec::new();
    if let Some(n) = workers {
        flags.extend(["--workers".to_string(), n.to_string()]);
    }
    flags.extend(extra.iter().map(|s| s.to_string()));
    flags
}

/// The executor's name for a table: `reference`, or `n workers`.
pub fn executor(workers: Option<u32>) -> String {
    match workers {
        None => "reference".to_string(),
        Some(1) => "1 worker".to_string(),
        Some(n) => format!("{n} workers"),
    }
}

/// The worker counts of a scaling section: `--workers a,b,…` or `default`.
pub fn worker_counts(args: &Args, default: &[u32]) -> Vec<u32> {
    args.option("workers")
        .map(|list| list.split(',').filter_map(|w| w.parse().ok()).collect())
        .unwrap_or_else(|| default.to_vec())
}

/// One warm-up run of every doit, then `runs` rounds that run each once in turn (so that they
/// share the machine's state); answers per doit, per value it answers, the median over the rounds.
pub fn rounds(cli: &Cli, runs: usize, doits: &[(Vec<String>, String)]) -> Vec<Vec<f64>> {
    for (flags, doit) in doits {
        let _ = cli.run(flags, doit);
    }
    let mut samples: Vec<Vec<Vec<f64>>> = vec![Vec::new(); doits.len()];
    for _ in 0..runs {
        for (k, (flags, doit)) in doits.iter().enumerate() {
            samples[k].push(cli.run(flags, doit));
        }
    }
    medians(&samples)
}

/// Per doit, per value, the median over its samples.
pub fn medians(samples: &[Vec<Vec<f64>>]) -> Vec<Vec<f64>> {
    samples
        .iter()
        .map(|runs| {
            let width = runs.iter().map(Vec::len).min().unwrap_or(0);
            (0..width)
                .map(|i| median(&mut runs.iter().map(|r| r[i]).collect::<Vec<_>>()))
                .collect()
        })
        .collect()
}

/// A Smalltalk literal Array of `n` zeros, `#(0 0 …)`.
pub fn zeros(n: usize) -> String {
    format!("#({})", vec!["0"; n].join(" "))
}

/// The filters of the stage-6 soak's selection, read from `scripts/stage6-gate.sh`'s
/// `soak_filters=( … )` (the gate's own list, so the benches follow it; `sched_costs`' horizon,
/// `gc_costs`' soak).
pub fn soak_filters() -> Vec<String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/stage6-gate.sh");
    let Ok(text) = std::fs::read_to_string(script) else {
        return Vec::new();
    };
    let Some(start) = text.find("soak_filters=(") else {
        return Vec::new();
    };
    let body = &text[start + "soak_filters=(".len()..];
    let body = &body[..body.find("\n)").unwrap_or(body.len())];
    let words = body
        .split_whitespace()
        .map(|w| w.trim_matches('\'').trim_matches('"').to_string());
    let mut filters = Vec::new();
    let mut take = false;
    for word in words {
        if take {
            filters.push(word);
            take = false;
        } else if word == "--filter" {
            take = true;
        }
    }
    filters
}

/// The statements that bind `selection`: the selection's test classes, sorted by name, each with
/// its selected selectors, `{ class. selectors }` — computed in the image as `manytalk test` names
/// a test, `Package.Class>>selector`, and matched by substring as its `--filter` does. The doit
/// declares `filters` and `selection`.
pub fn selection_statements(filters: &[String]) -> String {
    let literal = filters
        .iter()
        .map(|f| format!("'{}'", f.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "filters := #({literal}). \
         selection := (((TestCase allSubclasses reject: [ :c | c isAbstract ]) asArray sorted: [ :a :b | a name <= b name ]) \
             collect: [ :c | {{ c. (c testSelectors select: [ :s | | name | name := c package , '.' , c name , '>>' , s. \
                 filters anySatisfy: [ :f | name includesSubstring: f ] ]) asArray sorted: [ :a :b | a <= b ] }} ]) \
             select: [ :pair | (pair at: 2) notEmpty ]."
    )
}
