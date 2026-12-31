//! The `cargo test` adapter of the conformance matrix (ADR-011 I, harness requirement 13;
//! `docs/maintain/conformance.md` "VM-internal tests").
//!
//! A Rust test that covers a matrix row (a `rust-harness` row of the stage-2 plan) names the
//! row in a `// conforms: ID` comment and runs its body through [`RowTest::run`]. When the
//! environment variable `MT_RESULTS` names a file, the run writes one entry of the version-1
//! results schema — `{"test": "mt-conformance::<module>::<test>", "status": ..., ...}` — into
//! that file, merging into whatever the file already holds (a `manytalk test --coverage` run,
//! or the entries of the other Rust tests of the same `cargo test` invocation), so that
//! `tools/conformance_results.py` ingests Rust and corpus results alike. The matrix lists the
//! Rust test names by hand (`tools/conformance_sync.py` keeps them across `--sync`). Without
//! `MT_RESULTS` the adapter is inert and the test is an ordinary `cargo test`. A relative
//! `MT_RESULTS` is resolved against the repository root (`cargo test` runs the binary from the
//! crate directory), so the gate's `MT_RESULTS=build/rust.json cargo test ...` writes `build/`
//! at the root.
//!
//! Entries: `status` is `passed` when the body returns and `failed` when it panics (the panic
//! message becomes `message`; the panic is re-raised so `cargo test` still fails); `seeds_run`
//! records the seed count of a seeded test ([`RowTest::over_seeds`]), `seed` a single seed;
//! `orders` is empty (no schedule script runs in a Rust test). The file's `run` metadata is
//! created when the file is new — `tool`, `mode` (`MT_RESULTS_MODE`, default `reference`: the
//! Rust rows are deterministic per seed like the reference executor) and `started` — and left
//! alone when the file exists, so the stage-2 gate can merge the Rust entries into the corpus
//! run's file or keep a second file; `conformance_results.py` accepts both.
//!
//! The soak (the second half of the stage-2 gate, `--require-soak 1000` of
//! `tools/conformance_results.py`): with `MT_SOAK_SEEDS=N` set, every row test that runs its body
//! through [`RowTest::run_seeds`] runs it once per seed `1..=N` and records `seeds_run: N` — a
//! seeded body uses the seed, a deterministic one is repeated (as a parallel `manytalk test`
//! seed is a repetition, ADR-011 A.2). `MT_RESULTS=build/results-soak.json MT_SOAK_SEEDS=1000
//! cargo test -p mt-conformance --test ledger_rows` merges the Rust rows into the soak file of
//! `manytalk test --parallel --seeds 1..1000`.
//!
//! The JSON reader and writer are the small subset the schema needs (objects, arrays, strings,
//! numbers, booleans, null); numbers round-trip as their source text, so no value is reformatted.

use std::any::Any;
use std::collections::BTreeMap;
use std::env;
use std::fmt;
use std::fs;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The environment variable naming the results file.
pub const RESULTS_ENV: &str = "MT_RESULTS";
/// The environment variable overriding `run.mode` of a file this adapter creates.
pub const MODE_ENV: &str = "MT_RESULTS_MODE";
/// The crate name every entry is prefixed with (`mt-conformance::<module>::<test>`).
pub const CRATE: &str = "mt-conformance";
/// `run.tool` of a file this adapter creates.
pub const TOOL: &str = "cargo test -p mt-conformance";
/// The environment variable that turns the row tests into a soak of that many seeds.
pub const SOAK_ENV: &str = "MT_SOAK_SEEDS";

/// The seed count of a soak (`MT_SOAK_SEEDS`, a positive integer), if one is asked for.
pub fn soak_seeds() -> Option<u64> {
    env::var(SOAK_ENV)
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .filter(|&count| count > 0)
}

/// The outcome of one entry (the results schema's `status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The body returned.
    Passed,
    /// The body panicked (an assertion).
    Failed,
    /// Reserved for a harness error outside the body.
    Error,
    /// Not run (for example a feature the build lacks).
    Skipped,
}

impl Status {
    /// The schema's spelling.
    pub const fn label(self) -> &'static str {
        match self {
            Status::Passed => "passed",
            Status::Failed => "failed",
            Status::Error => "error",
            Status::Skipped => "skipped",
        }
    }
}

/// One results entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// `mt-conformance::<module>::<test>`.
    pub test: String,
    /// The outcome.
    pub status: Status,
    /// The failure reason (empty for a pass).
    pub message: String,
    /// A single seed.
    pub seed: Option<u64>,
    /// How many seeds a seeded test ran (the soak key of `--require-soak`).
    pub seeds_run: Option<u64>,
}

impl Entry {
    fn to_json(&self) -> Json {
        let mut fields = BTreeMap::new();
        fields.insert("test".to_string(), Json::String(self.test.clone()));
        fields.insert(
            "status".to_string(),
            Json::String(self.status.label().to_string()),
        );
        if !self.message.is_empty() {
            fields.insert("message".to_string(), Json::String(self.message.clone()));
        }
        if let Some(seed) = self.seed {
            fields.insert("seed".to_string(), Json::Number(seed.to_string()));
        }
        if let Some(seeds) = self.seeds_run {
            fields.insert("seeds_run".to_string(), Json::Number(seeds.to_string()));
        }
        fields.insert("orders".to_string(), Json::Array(Vec::new()));
        Json::Object(fields)
    }
}

/// The name of a row test: `mt-conformance::<module>::<test>`.
pub fn test_name(module: &str, test: &str) -> String {
    format!("{CRATE}::{module}::{test}")
}

/// The results file named by `MT_RESULTS`, if any. A relative path is taken from the repository
/// root — `cargo test` runs a test binary from its package directory, so
/// `MT_RESULTS=build/rust.json cargo test -p mt-conformance` from the root lands in the root's
/// `build/`, next to the corpus run's file, as the gate of `docs/maintain/conformance.md` expects.
pub fn results_path() -> Option<PathBuf> {
    let path = env::var_os(RESULTS_ENV)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)?;
    Some(if path.is_absolute() {
        path
    } else {
        workspace_root().join(path)
    })
}

/// The repository root: the grandparent of this crate's manifest directory (`crates/<name>`).
pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// A matrix row's Rust test: the name it reports under and how it ran.
#[derive(Clone, Debug)]
pub struct RowTest {
    name: String,
    seed: Option<u64>,
    seeds_run: Option<u64>,
}

impl RowTest {
    /// A test `test` of module `module` (the integration-test file or the `src` module).
    pub fn new(module: &str, test: &str) -> RowTest {
        RowTest {
            name: test_name(module, test),
            seed: None,
            seeds_run: None,
        }
    }

    /// Records that the body ran every seed of `1..=count`.
    pub fn over_seeds(mut self, count: u64) -> RowTest {
        self.seeds_run = Some(count);
        self.seed = None;
        self
    }

    /// Records the one seed the body used.
    pub fn with_seed(mut self, seed: u64) -> RowTest {
        self.seed = Some(seed);
        self.seeds_run = None;
        self
    }

    /// Runs `body` once per seed `1..=count` and records the count, where `count` is
    /// `MT_SOAK_SEEDS` when a soak asks for one and `default` otherwise. A test of one
    /// deterministic scenario passes `default` 1 and records no seed outside a soak (an ordinary
    /// single run); a seeded one passes its own seed count.
    pub fn run_seeds(self, default: u64, body: impl Fn(u64)) {
        let soak = soak_seeds();
        let count = soak.unwrap_or(default).max(1);
        let test = if soak.is_some() || count > 1 {
            self.over_seeds(count)
        } else {
            self
        };
        test.run(|| {
            for seed in 1..=count {
                body(seed);
            }
        });
    }

    /// The results name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Runs `body`, records its outcome into `MT_RESULTS` (when set) and answers its result; a
    /// panic is recorded as `failed` with its message and re-raised.
    pub fn run<R>(self, body: impl FnOnce() -> R) -> R {
        match panic::catch_unwind(AssertUnwindSafe(body)) {
            Ok(value) => {
                self.record(Status::Passed, String::new());
                value
            }
            Err(payload) => {
                self.record(Status::Failed, panic_message(&payload));
                panic::resume_unwind(payload)
            }
        }
    }

    /// Writes an entry with `status` and `message` for this test (a skip, for example).
    pub fn record(&self, status: Status, message: String) {
        let entry = Entry {
            test: self.name.clone(),
            status,
            message,
            seed: self.seed,
            seeds_run: self.seeds_run,
        };
        if let Err(error) = record(&entry) {
            eprintln!("mt-conformance results adapter: {error}");
        }
    }
}

fn panic_message(payload: &Box<dyn Any + Send>) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "panic".to_string()
    }
}

static FILE_LOCK: Mutex<()> = Mutex::new(());

/// Merges `entry` into the file `MT_RESULTS` names; `Ok(None)` when the variable is unset.
pub fn record(entry: &Entry) -> Result<Option<PathBuf>, ResultsError> {
    let Some(path) = results_path() else {
        return Ok(None);
    };
    record_into(&path, entry)?;
    Ok(Some(path))
}

/// Merges `entry` into the results file at `path`, creating the file (with `run` metadata)
/// when it does not exist and replacing an existing entry of the same test name otherwise.
pub fn record_into(path: &Path, entry: &Entry) -> Result<(), ResultsError> {
    let _guard = FILE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut document = match fs::read_to_string(path) {
        Ok(text) if !text.trim().is_empty() => parse(&text)?,
        Ok(_) => new_document(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => new_document(),
        Err(error) => return Err(ResultsError::Io(error)),
    };
    let Json::Object(fields) = &mut document else {
        return Err(ResultsError::Shape("top level is not an object"));
    };
    if !fields.contains_key("run") {
        fields.insert("run".to_string(), run_metadata());
    }
    let results = fields
        .entry("results".to_string())
        .or_insert_with(|| Json::Array(Vec::new()));
    let Json::Array(entries) = results else {
        return Err(ResultsError::Shape("'results' is not an array"));
    };
    entries.retain(|existing| match existing {
        Json::Object(fields) => fields.get("test") != Some(&Json::String(entry.test.clone())),
        _ => true,
    });
    entries.push(entry.to_json());
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(ResultsError::Io)?;
    }
    let mut text = String::new();
    document.render(&mut text, 0);
    text.push('\n');
    fs::write(path, text).map_err(ResultsError::Io)
}

fn new_document() -> Json {
    let mut fields = BTreeMap::new();
    fields.insert("version".to_string(), Json::Number("1".to_string()));
    fields.insert("run".to_string(), run_metadata());
    fields.insert("results".to_string(), Json::Array(Vec::new()));
    Json::Object(fields)
}

fn run_metadata() -> Json {
    let mode = env::var(MODE_ENV)
        .ok()
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| "reference".to_string());
    let mut run = BTreeMap::new();
    run.insert("tool".to_string(), Json::String(TOOL.to_string()));
    run.insert("mode".to_string(), Json::String(mode));
    run.insert("started".to_string(), Json::String(iso8601_now()));
    Json::Object(run)
}

/// The current time as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn iso8601_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    iso8601(secs)
}

/// `secs` since the Unix epoch as `YYYY-MM-DDTHH:MM:SSZ` (civil-from-days, proleptic Gregorian).
pub fn iso8601(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        (rem % 3_600) / 60,
        rem % 60
    )
}

/// Why a results file could not be updated.
#[derive(Debug)]
pub enum ResultsError {
    /// Reading or writing the file failed.
    Io(io::Error),
    /// The file is not JSON of the expected subset (position and reason).
    Parse(usize, &'static str),
    /// The file parses but is not a results document.
    Shape(&'static str),
}

impl fmt::Display for ResultsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResultsError::Io(error) => write!(f, "results file: {error}"),
            ResultsError::Parse(at, why) => {
                write!(f, "results file is not valid JSON at byte {at}: {why}")
            }
            ResultsError::Shape(why) => write!(f, "results file is not a results document: {why}"),
        }
    }
}

impl std::error::Error for ResultsError {}

/// The JSON subset of the results schema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number, kept as its source text.
    Number(String),
    /// A string (unescaped).
    String(String),
    /// An array.
    Array(Vec<Json>),
    /// An object (keys sorted; the schema does not depend on key order).
    Object(BTreeMap<String, Json>),
}

impl Json {
    /// Pretty-prints the value with two-space indentation at `depth`.
    pub fn render(&self, out: &mut String, depth: usize) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Number(n) => out.push_str(n),
            Json::String(s) => render_string(s, out),
            Json::Array(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    out.push_str(if i == 0 { "\n" } else { ",\n" });
                    indent(out, depth + 1);
                    item.render(out, depth + 1);
                }
                out.push('\n');
                indent(out, depth);
                out.push(']');
            }
            Json::Object(fields) => {
                if fields.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push('{');
                for (i, (key, value)) in fields.iter().enumerate() {
                    out.push_str(if i == 0 { "\n" } else { ",\n" });
                    indent(out, depth + 1);
                    render_string(key, out);
                    out.push_str(": ");
                    value.render(out, depth + 1);
                }
                out.push('\n');
                indent(out, depth);
                out.push('}');
            }
        }
    }
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn render_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Parses `text` as JSON (the subset above; every standard construct is accepted).
pub fn parse(text: &str) -> Result<Json, ResultsError> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        at: 0,
    };
    let value = parser.value()?;
    parser.skip_ws();
    if parser.at != parser.bytes.len() {
        return Err(ResultsError::Parse(parser.at, "trailing characters"));
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn skip_ws(&mut self) {
        while self.at < self.bytes.len()
            && matches!(self.bytes[self.at], b' ' | b'\n' | b'\r' | b'\t')
        {
            self.at += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn expect(&mut self, literal: &str, value: Json) -> Result<Json, ResultsError> {
        if self.bytes[self.at..].starts_with(literal.as_bytes()) {
            self.at += literal.len();
            Ok(value)
        } else {
            Err(ResultsError::Parse(self.at, "unexpected token"))
        }
    }

    fn value(&mut self) -> Result<Json, ResultsError> {
        self.skip_ws();
        match self.peek() {
            None => Err(ResultsError::Parse(self.at, "unexpected end")),
            Some(b'n') => self.expect("null", Json::Null),
            Some(b't') => self.expect("true", Json::Bool(true)),
            Some(b'f') => self.expect("false", Json::Bool(false)),
            Some(b'"') => Ok(Json::String(self.string()?)),
            Some(b'[') => self.array(),
            Some(b'{') => self.object(),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => Err(ResultsError::Parse(self.at, "unexpected character")),
        }
    }

    fn number(&mut self) -> Result<Json, ResultsError> {
        let start = self.at;
        while self.at < self.bytes.len()
            && matches!(
                self.bytes[self.at],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.at += 1;
        }
        let text = std::str::from_utf8(&self.bytes[start..self.at])
            .map_err(|_| ResultsError::Parse(start, "bad number"))?;
        if text.parse::<f64>().is_err() {
            return Err(ResultsError::Parse(start, "bad number"));
        }
        Ok(Json::Number(text.to_string()))
    }

    fn string(&mut self) -> Result<String, ResultsError> {
        let start = self.at;
        self.at += 1; // the opening quote
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(ResultsError::Parse(start, "unterminated string"));
            };
            self.at += 1;
            match c {
                b'"' => return Ok(out),
                b'\\' => {
                    let Some(escaped) = self.peek() else {
                        return Err(ResultsError::Parse(start, "unterminated escape"));
                    };
                    self.at += 1;
                    match escaped {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.hex4()?;
                            let c = if (0xD800..0xDC00).contains(&code) {
                                // A surrogate pair: expect the low half.
                                if !self.bytes[self.at..].starts_with(b"\\u") {
                                    return Err(ResultsError::Parse(self.at, "lone surrogate"));
                                }
                                self.at += 2;
                                let low = self.hex4()?;
                                let combined = 0x10000
                                    + ((code - 0xD800) << 10)
                                    + (low.wrapping_sub(0xDC00) & 0x3FF);
                                char::from_u32(combined)
                            } else {
                                char::from_u32(code)
                            };
                            out.push(c.ok_or(ResultsError::Parse(self.at, "bad escape"))?);
                        }
                        _ => return Err(ResultsError::Parse(self.at, "bad escape")),
                    }
                }
                _ => {
                    // Copy one UTF-8 sequence: the byte we consumed starts it.
                    let seq_start = self.at - 1;
                    let len = utf8_len(c);
                    let end = (seq_start + len).min(self.bytes.len());
                    let piece = std::str::from_utf8(&self.bytes[seq_start..end])
                        .map_err(|_| ResultsError::Parse(seq_start, "bad UTF-8"))?;
                    out.push_str(piece);
                    self.at = end;
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, ResultsError> {
        let end = self.at + 4;
        if end > self.bytes.len() {
            return Err(ResultsError::Parse(self.at, "short \\u escape"));
        }
        let text = std::str::from_utf8(&self.bytes[self.at..end])
            .map_err(|_| ResultsError::Parse(self.at, "bad \\u escape"))?;
        let code = u32::from_str_radix(text, 16)
            .map_err(|_| ResultsError::Parse(self.at, "bad \\u escape"))?;
        self.at = end;
        Ok(code)
    }

    fn array(&mut self) -> Result<Json, ResultsError> {
        self.at += 1; // [
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(ResultsError::Parse(self.at, "expected ',' or ']'")),
            }
        }
    }

    fn object(&mut self) -> Result<Json, ResultsError> {
        self.at += 1; // {
        let mut fields = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(ResultsError::Parse(self.at, "expected a key"));
            }
            let key = self.string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(ResultsError::Parse(self.at, "expected ':'"));
            }
            self.at += 1;
            let value = self.value()?;
            fields.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    return Ok(Json::Object(fields));
                }
                _ => return Err(ResultsError::Parse(self.at, "expected ',' or '}'")),
            }
        }
    }
}

fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("mt-conformance-results-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    fn entry(test: &str, status: Status) -> Entry {
        Entry {
            test: test.to_string(),
            status,
            message: String::new(),
            seed: None,
            seeds_run: None,
        }
    }

    #[test]
    fn json_round_trips_the_schema_subset() {
        let text = r#"{"version": 1, "run": {"tool": "x", "mode": "reference", "seed": 7, "ok": true, "none": null},
                      "results": [{"test": "a\"b\\c\né😀", "status": "passed", "duration_ms": 12.5, "orders": []}]}"#;
        let parsed = parse(text).unwrap();
        let mut rendered = String::new();
        parsed.render(&mut rendered, 0);
        assert_eq!(parse(&rendered).unwrap(), parsed);
        let Json::Object(fields) = &parsed else {
            panic!("object expected")
        };
        assert_eq!(fields["version"], Json::Number("1".to_string()));
        let Json::Array(results) = &fields["results"] else {
            panic!("array expected")
        };
        let Json::Object(first) = &results[0] else {
            panic!("object expected")
        };
        assert_eq!(
            first["test"],
            Json::String("a\"b\\c\n\u{e9}\u{1F600}".to_string())
        );
        assert_eq!(first["duration_ms"], Json::Number("12.5".to_string()));
        assert!(parse("{\"a\": }").is_err());
        assert!(parse("[1, 2").is_err());
        assert!(parse("{} x").is_err());
        assert_eq!(parse("  [ ]  ").unwrap(), Json::Array(Vec::new()));
    }

    #[test]
    fn a_new_file_gets_run_metadata_and_entries_merge_by_name() {
        let path = scratch("merge.json");
        let _ = fs::remove_file(&path);
        record_into(&path, &entry("mt-conformance::m::a", Status::Passed)).unwrap();
        let mut seeded = entry("mt-conformance::m::b", Status::Failed);
        seeded.message = "seed 3: boom".to_string();
        seeded.seeds_run = Some(64);
        record_into(&path, &seeded).unwrap();
        // The same name again replaces the earlier entry.
        record_into(&path, &entry("mt-conformance::m::b", Status::Passed)).unwrap();
        let doc = parse(&fs::read_to_string(&path).unwrap()).unwrap();
        let Json::Object(fields) = doc else {
            panic!("object expected")
        };
        assert_eq!(fields["version"], Json::Number("1".to_string()));
        let Json::Object(run) = &fields["run"] else {
            panic!("run object expected")
        };
        assert_eq!(run["tool"], Json::String(TOOL.to_string()));
        assert_eq!(run["mode"], Json::String("reference".to_string()));
        assert!(matches!(&run["started"], Json::String(s) if s.ends_with('Z') && s.len() == 20));
        let Json::Array(results) = &fields["results"] else {
            panic!("array expected")
        };
        assert_eq!(results.len(), 2);
        let Json::Object(b) = &results[1] else {
            panic!("object expected")
        };
        assert_eq!(b["test"], Json::String("mt-conformance::m::b".to_string()));
        assert_eq!(b["status"], Json::String("passed".to_string()));
        assert!(!b.contains_key("message"));
        assert_eq!(b["orders"], Json::Array(Vec::new()));
    }

    #[test]
    fn an_existing_corpus_file_keeps_its_run_and_gains_the_rust_entries() {
        let path = scratch("corpus.json");
        fs::write(
            &path,
            r#"{"version": 1, "run": {"tool": "manytalk test --coverage", "mode": "reference", "seed": 1},
                "results": [{"test": "Conformance-Values.ValueEqualityTest>>testX", "status": "passed", "seed": 1, "orders": []}]}"#,
        )
        .unwrap();
        let mut rust = entry("mt-conformance::ledger_rows::claim", Status::Passed);
        rust.seeds_run = Some(32);
        record_into(&path, &rust).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let Json::Object(fields) = parse(&text).unwrap() else {
            panic!("object expected")
        };
        let Json::Object(run) = &fields["run"] else {
            panic!("run object expected")
        };
        assert_eq!(
            run["tool"],
            Json::String("manytalk test --coverage".to_string())
        );
        assert_eq!(run["seed"], Json::Number("1".to_string()));
        let Json::Array(results) = &fields["results"] else {
            panic!("array expected")
        };
        assert_eq!(results.len(), 2);
        assert!(text.contains("\"seeds_run\": 32"));
        // A file that is not a results document is refused, not overwritten.
        fs::write(&path, "[1, 2, 3]").unwrap();
        assert!(matches!(
            record_into(&path, &rust),
            Err(ResultsError::Shape(_))
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "[1, 2, 3]");
        fs::write(&path, "{not json").unwrap();
        assert!(matches!(
            record_into(&path, &rust),
            Err(ResultsError::Parse(..))
        ));
    }

    #[test]
    fn a_relative_results_path_is_taken_from_the_repository_root() {
        let root = workspace_root();
        assert!(root.join("Cargo.toml").is_file(), "{}", root.display());
        assert!(root.join("crates").join("mt-conformance").is_dir());
    }

    #[test]
    fn row_test_names_and_runs_without_a_file() {
        let row = RowTest::new("ledger_rows", "claim_racing_abandonment").over_seeds(16);
        assert_eq!(
            row.name(),
            "mt-conformance::ledger_rows::claim_racing_abandonment"
        );
        assert_eq!(row.seeds_run, Some(16));
        assert_eq!(RowTest::new("m", "t").with_seed(7).seed, Some(7));
        // Without MT_RESULTS (the tests never set it) the run is inert and answers the body.
        assert_eq!(RowTest::new("m", "t").run(|| 42), 42);
        // `run_seeds` runs the body once per seed: its default count, or MT_SOAK_SEEDS in a soak.
        let runs = std::cell::Cell::new(0u64);
        RowTest::new("m", "seeded").run_seeds(3, |seed| {
            assert_eq!(seed, runs.get() + 1);
            runs.set(seed);
        });
        assert_eq!(runs.get(), soak_seeds().unwrap_or(3));
        let caught =
            panic::catch_unwind(|| RowTest::new("m", "panics").run(|| panic!("seed 3: boom")));
        assert_eq!(panic_message(&caught.unwrap_err()), "seed 3: boom");
        let formatted: Box<dyn Any + Send> = Box::new(format!("{} {}", "a", 1));
        assert_eq!(panic_message(&formatted), "a 1");
        let other: Box<dyn Any + Send> = Box::new(5u8);
        assert_eq!(panic_message(&other), "panic");
    }

    #[test]
    fn timestamps_are_iso8601_utc() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso8601(1_792_229_400), "2026-10-17T09:30:00Z");
    }
}
