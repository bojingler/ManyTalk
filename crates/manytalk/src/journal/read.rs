//! Reading the change journal as untrusted data (ADR-035 J.3, J.4; slice WS-RJ1): every line of
//! `journal.jsonl` parsed and validated — its kind, its fields, their types and sizes —, the
//! reading stopped at the first line that fails and reported, a torn last line (no line feed: a
//! write the crash cut) dropped; then J.4's walk over the lines that passed: the methods
//! evaluations installed as of each unit, the files the image wrote after a unit, and the entries
//! offered after it.
//!
//! The walk follows the journal's history through its recoveries: a `recovered` line puts the
//! state back to the unit it recovered to, so that a second recovery after a first one reinstalls
//! what the image held at its target, and the entries of every branch stay offered, each replay
//! checked against its target (J.4 item 4).

use std::collections::{BTreeMap, BTreeSet};

use super::json::{self, Value};

/// The longest line the reader takes (the image's recorder writes none longer).
pub const MAX_LINE: usize = 16 << 20;
/// The longest source, definition, comment or prior state a line holds.
pub const MAX_TEXT: usize = 4 << 20;
/// The longest name: a class, a selector, a category, a package.
pub const MAX_NAME: usize = 255;

/// The kinds of the journal's lines (J.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A code change through the tools, in `PackageManager`'s apply order.
    CodeChange,
    /// The files the sources writer wrote for a code change (its second entry).
    FilesWritten,
    /// An evaluation, with its source and outcome.
    Evaluation,
    /// What somebody chose for an evaluation that waited at its error (D243).
    Choice,
    /// A test run, with its selection and counts.
    TestRun,
    /// A change record the tools did not make: a method an evaluation installed, a global.
    Installed,
    /// Change records the endpoint's feed missed.
    Gap,
    /// A unit's close, with its manifest's hash.
    UnitClosed,
    /// A recovery, to the unit it names.
    Recovered,
    /// A clean stop.
    Stop,
    /// The journal closed at its cap.
    JournalClosed,
    /// The latest writers a new session started from, carried from the session before (slice
    /// WS-MV7, its review's m1), so that the record outlives sessions that change nothing.
    Writers,
}

impl Kind {
    fn parse(text: &str) -> Option<Kind> {
        Some(match text {
            "codeChange" => Kind::CodeChange,
            "filesWritten" => Kind::FilesWritten,
            "evaluation" => Kind::Evaluation,
            "choice" => Kind::Choice,
            "testRun" => Kind::TestRun,
            "installed" => Kind::Installed,
            "gap" => Kind::Gap,
            "unitClosed" => Kind::UnitClosed,
            "recovered" => Kind::Recovered,
            "stop" => Kind::Stop,
            "journalClosed" => Kind::JournalClosed,
            "writers" => Kind::Writers,
            _ => return None,
        })
    }

    /// The kind as the journal writes it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::CodeChange => "codeChange",
            Kind::FilesWritten => "filesWritten",
            Kind::Evaluation => "evaluation",
            Kind::Choice => "choice",
            Kind::TestRun => "testRun",
            Kind::Installed => "installed",
            Kind::Gap => "gap",
            Kind::UnitClosed => "unitClosed",
            Kind::Recovered => "recovered",
            Kind::Stop => "stop",
            Kind::JournalClosed => "journalClosed",
            Kind::Writers => "writers",
        }
    }
}

/// One line that passed validation.
#[derive(Clone, Debug)]
pub struct Line {
    /// Its number in the file, from 1.
    pub number: usize,
    /// Its first byte's offset in the file.
    pub offset: u64,
    /// Its length in bytes, without the line feed.
    pub len: usize,
    /// Its sequence number (a files entry shares its code change's).
    pub seq: u64,
    /// The unit it belongs to.
    pub unit: u64,
    /// Its kind.
    pub kind: Kind,
    /// The code-modification epoch it carries, if any.
    pub epoch: Option<i64>,
    /// The whole line.
    pub value: Value,
}

/// What reading a journal found.
#[derive(Clone, Debug, Default)]
pub struct Reading {
    /// The lines that passed, in file order, up to the first that failed.
    pub lines: Vec<Line>,
    /// The line that failed, with the reason: the reading stopped there.
    pub stopped: Option<(usize, String)>,
    /// Whether the file ended in a torn line (no line feed), which was dropped.
    pub torn: bool,
    /// How many bytes the lines that passed take, line feeds included.
    pub valid_bytes: u64,
}

impl Reading {
    /// Whether the session ended cleanly: its last line a `stop`.
    pub fn ended_cleanly(&self) -> bool {
        self.lines
            .last()
            .is_some_and(|line| line.kind == Kind::Stop)
    }

    /// The session's id its lines carry (ADR-035 K.6), the first line's.
    pub fn session(&self) -> Option<String> {
        self.lines
            .iter()
            .find_map(|line| line.value.get("session").and_then(Value::as_str))
            .map(str::to_string)
    }

    /// The highest sequence number of the lines.
    pub fn last_seq(&self) -> u64 {
        self.lines.iter().map(|line| line.seq).max().unwrap_or(0)
    }

    /// The units closed, in file order.
    pub fn closed_units(&self) -> Vec<u64> {
        self.lines
            .iter()
            .filter(|line| line.kind == Kind::UnitClosed)
            .map(|line| line.unit)
            .collect()
    }

    /// The highest unit any line names, closed or open.
    pub fn last_unit(&self) -> Option<u64> {
        self.lines.iter().map(|line| line.unit).max()
    }

    /// The line closing `unit`.
    pub fn unit_line(&self, unit: u64) -> Option<&Line> {
        self.lines
            .iter()
            .find(|line| line.kind == Kind::UnitClosed && line.unit == unit)
    }

    /// The lines of `seq`, the code change and its files entry.
    pub fn lines_of(&self, seq: u64) -> Vec<&Line> {
        self.lines.iter().filter(|line| line.seq == seq).collect()
    }

    /// The unit a start that continues this session recovers to (J.4): the last closed unit —
    /// unless the journal ends with a recovery's start unit, the image having done nothing after
    /// it (its stop kept the recovery's offer, or it crashed before any call), when it is the unit
    /// that recovery recovered to, so that the same entries are offered again (slice WS-RJ2,
    /// WS-CC2's finding: the offer survives until a session's reply carries it). `None` when no
    /// unit is closed.
    pub fn recovery_target(&self) -> Option<u64> {
        let last = *self.closed_units().last()?;
        let tail = self.lines.last()?;
        let recovered_start = tail.kind == Kind::UnitClosed
            && tail.unit == last
            && tail
                .value
                .get("intents")
                .and_then(Value::as_array)
                .is_some_and(|intents| intents.iter().any(|i| i.as_str() == Some("recovered")));
        if recovered_start
            && let Some(to) = self
                .lines
                .iter()
                .rev()
                .find(|line| line.kind == Kind::Recovered)
                .and_then(|line| line.value.get("to"))
                .and_then(Value::as_int)
                .and_then(|to| u64::try_from(to).ok())
            && to != last
            && self.unit_line(to).is_some()
        {
            return Some(to);
        }
        Some(last)
    }
}

/// Reads `bytes`, a journal's contents.
pub fn read(bytes: &[u8]) -> Reading {
    let mut reading = Reading::default();
    let mut checker = Checker::default();
    let mut offset = 0usize;
    let mut number = 0usize;
    while offset < bytes.len() {
        number += 1;
        let Some(end) = bytes[offset..].iter().position(|b| *b == b'\n') else {
            // J.3: a torn last line, the write a crash cut, is recognised and dropped.
            reading.torn = true;
            break;
        };
        let text = &bytes[offset..offset + end];
        let checked = if text.len() > MAX_LINE {
            Err("the line is longer than the journal writes".to_string())
        } else {
            json::parse(text)
                .map_err(|error| format!("not JSON: {error}"))
                .and_then(|value| checker.check(value))
        };
        match checked {
            Ok((seq, unit, kind, epoch, value)) => {
                reading.lines.push(Line {
                    number,
                    offset: offset as u64,
                    len: end,
                    seq,
                    unit,
                    kind,
                    epoch,
                    value,
                });
                reading.valid_bytes = (offset + end + 1) as u64;
            }
            Err(reason) => {
                reading.stopped = Some((number, reason));
                break;
            }
        }
        offset += end + 1;
    }
    reading
}

/// Validates one line on its own (`journalEntry`'s second reading of an offered line).
pub fn check_alone(text: &[u8]) -> Result<Value, String> {
    if text.len() > MAX_LINE {
        return Err("the line is longer than the journal writes".to_string());
    }
    let value = json::parse(text).map_err(|error| format!("not JSON: {error}"))?;
    let mut checker = Checker {
        lenient_order: true,
        ..Checker::default()
    };
    checker.check(value).map(|(_, _, _, _, value)| value)
}

/// The order rules across lines: sequence numbers increase (a files entry repeats its code
/// change's), units never decrease, a unit closes once.
#[derive(Default)]
struct Checker {
    last_seq: u64,
    last_unit: u64,
    closed: BTreeSet<u64>,
    awaiting_files: BTreeSet<u64>,
    lenient_order: bool,
}

type Checked = (u64, u64, Kind, Option<i64>, Value);

impl Checker {
    fn check(&mut self, value: Value) -> Result<Checked, String> {
        let Some(members) = value.as_object() else {
            return Err("the line is no object".to_string());
        };
        let kind = text_field(&value, "kind", 32)?;
        let kind = Kind::parse(kind).ok_or_else(|| format!("an unknown kind {kind:?}"))?;
        let seq = count_field(&value, "seq")?;
        if seq == 0 {
            return Err("seq must be positive".to_string());
        }
        let unit = count_field(&value, "unit")?;
        count_field(&value, "time")?;
        match value.get("workspace") {
            None | Some(Value::Null) => {}
            Some(Value::Str(handle)) if is_handle(handle) => {}
            Some(_) => return Err("workspace is not a workspace handle".to_string()),
        }
        // Who made the entry (the administrator's decision D139): `workspace w…`, `browser
        // session 3`, `mcp`, `evaluation …`, `recovery` — a word for the eye, never trusted.
        optional_text(&value, "writer", 128)?;
        // The Claude Code session of the workspace the writer names (the administrator's decision
        // D144; slice WS-MV7): `open_workspace`'s `client`, the writer the conflict check compares,
        // which `last_writers` hands to the next start — visible ASCII, as the image keeps it.
        client_field(&value)?;
        match value.get("session") {
            None | Some(Value::Null) => {}
            Some(Value::Str(id)) if id.len() == 16 && is_hash_digits(id) => {}
            Some(_) => return Err("session is no session id".to_string()),
        }
        let epoch = match value.get("epoch") {
            None | Some(Value::Null) => None,
            Some(Value::Int(n)) if *n >= 0 => Some(*n),
            Some(_) => return Err("epoch is not a count".to_string()),
        };
        let allowed: &[&str] = match kind {
            Kind::CodeChange => &["change", "prior", "sequence", "files"],
            Kind::FilesWritten => &["sequence", "files"],
            Kind::Evaluation => &["source", "handles", "outcome", "printed", "since"],
            Kind::Choice => &["choice", "handles", "error"],
            Kind::TestRun => &["selection", "counts", "outcome"],
            Kind::Installed => &["change"],
            Kind::Gap => &["lost", "sequence", "files", "reason"],
            Kind::UnitClosed => &["manifest", "files", "intents", "label", "accepted"],
            Kind::Recovered => &["to", "reason", "report"],
            Kind::Stop => &[],
            Kind::JournalClosed => &["reason"],
            Kind::Writers => &["writers"],
        };
        for (key, _) in members {
            let common = matches!(
                key.as_str(),
                "kind"
                    | "seq"
                    | "unit"
                    | "time"
                    | "workspace"
                    | "epoch"
                    | "writer"
                    | "client"
                    | "session"
            );
            if !common && !allowed.contains(&key.as_str()) {
                return Err(format!("a {} line has no field {key:?}", kind.name()));
            }
        }
        match kind {
            Kind::CodeChange => {
                check_change(field(&value, "change")?)?;
                text_field(&value, "prior", MAX_TEXT)?;
                count_field(&value, "sequence")?;
                match field(&value, "files")? {
                    Value::Str(word) if word == "follow" => {}
                    Value::Array(items) if items.is_empty() => {}
                    _ => return Err("a code change's files is \"follow\" or []".to_string()),
                }
            }
            Kind::FilesWritten => {
                count_field(&value, "sequence")?;
                let files = field(&value, "files")?
                    .as_array()
                    .ok_or("files is no array")?;
                if files.len() > 1024 {
                    return Err("too many files".to_string());
                }
                for file in files {
                    let path = file
                        .get("path")
                        .and_then(Value::as_str)
                        .ok_or("a file without its path")?;
                    if !is_source_path(path) {
                        return Err(format!("{path:?} is no Tonel file of a package"));
                    }
                    match file.get("sha256") {
                        None | Some(Value::Null) => {}
                        Some(Value::Str(hash)) if is_hash(hash) => {}
                        Some(_) => return Err("a file's sha256 is no hash".to_string()),
                    }
                    if file.as_object().is_some_and(|m| m.len() > 2) {
                        return Err("a file has fields beyond path and sha256".to_string());
                    }
                }
            }
            Kind::Evaluation => {
                text_field(&value, "source", MAX_TEXT)?;
                count_field(&value, "handles")?;
                outcome_field(&value)?;
                optional_text(&value, "printed", 16 * 1024)?;
                optional_count(&value, "since")?;
            }
            Kind::Choice => {
                text_field(&value, "choice", 16 * 1024)?;
                count_field(&value, "handles")?;
                optional_text(&value, "error", 16 * 1024)?;
            }
            Kind::TestRun => {
                text_field(&value, "selection", 64 * 1024)?;
                match value.get("counts") {
                    None | Some(Value::Null) => {}
                    Some(Value::Array(items))
                        if items.len() == 4
                            && items.iter().all(|i| i.as_int().is_some_and(|n| n >= 0)) => {}
                    Some(_) => return Err("counts are four counts".to_string()),
                }
                outcome_field(&value)?;
            }
            Kind::Installed => check_installed(field(&value, "change")?)?,
            Kind::Gap => {
                count_field(&value, "lost")?;
                optional_count(&value, "sequence")?;
                optional_text(&value, "reason", 512)?;
                // The review's m4: a code change too large for a line is recorded as a gap of one
                // that still announces its files entry, so that the image's writes stay
                // attributed and the reading steps over it.
                match value.get("files") {
                    None | Some(Value::Null) => {}
                    Some(Value::Str(word)) if word == "follow" => {}
                    Some(_) => return Err("a gap's files is \"follow\" or absent".to_string()),
                }
            }
            Kind::UnitClosed => {
                let manifest = text_field(&value, "manifest", 64)?;
                if !is_hash(manifest) {
                    return Err("manifest is no hash".to_string());
                }
                count_field(&value, "files")?;
                let intents = field(&value, "intents")?
                    .as_array()
                    .ok_or("intents is no array")?;
                if intents.len() > 16
                    || !intents
                        .iter()
                        .all(|i| i.as_str().is_some_and(|t| !t.is_empty() && t.len() <= 64))
                {
                    return Err("intents are at most 16 short words".to_string());
                }
                optional_text(&value, "label", 320)?;
                // Files taken as they are on an accept (`checkpoint { accept: true }`), which the
                // image did not hold when the unit closed.
                match value.get("accepted") {
                    None | Some(Value::Null) => {}
                    Some(Value::Array(paths))
                        if paths.len() <= 100_000
                            && paths.iter().all(|p| p.as_str().is_some_and(is_listed_path)) => {}
                    Some(_) => {
                        return Err("accepted is a list of the sources root's files".to_string());
                    }
                }
            }
            Kind::Recovered => {
                count_field(&value, "to")?;
                let reason = text_field(&value, "reason", 16)?;
                if !matches!(reason, "crash" | "rewind") {
                    return Err("a recovery's reason is crash or rewind".to_string());
                }
                if !matches!(value.get("report"), None | Some(Value::Object(_))) {
                    return Err("a recovery's report is an object".to_string());
                }
            }
            Kind::Stop => {}
            Kind::JournalClosed => {
                text_field(&value, "reason", 512)?;
            }
            Kind::Writers => check_writers(field(&value, "writers")?)?,
        }
        if !self.lenient_order {
            self.order(kind, seq, unit, &value)?;
        }
        Ok((seq, unit, kind, epoch, value))
    }

    fn order(&mut self, kind: Kind, seq: u64, unit: u64, value: &Value) -> Result<(), String> {
        if unit < self.last_unit {
            return Err(format!(
                "unit {unit} after unit {}: units never decrease",
                self.last_unit
            ));
        }
        if kind == Kind::FilesWritten {
            if !self.awaiting_files.remove(&seq) {
                return Err(format!(
                    "a files entry of seq {seq}, which announced no files or has them already"
                ));
            }
        } else if seq <= self.last_seq {
            return Err(format!(
                "seq {seq} after seq {}: sequence numbers increase",
                self.last_seq
            ));
        } else {
            self.last_seq = seq;
        }
        if matches!(kind, Kind::CodeChange | Kind::Gap)
            && value.get("files").and_then(Value::as_str) == Some("follow")
        {
            self.awaiting_files.insert(seq);
        }
        if kind == Kind::UnitClosed && !self.closed.insert(unit) {
            return Err(format!("unit {unit} is closed twice"));
        }
        if kind != Kind::UnitClosed && self.closed.contains(&unit) {
            return Err(format!("a line of unit {unit}, which is closed"));
        }
        if kind == Kind::Recovered {
            let to = value.get("to").and_then(Value::as_int).unwrap_or(-1);
            if !u64::try_from(to).is_ok_and(|to| self.closed.contains(&to)) {
                return Err(format!("a recovery to unit {to}, which no line closed"));
            }
        }
        self.last_unit = unit;
        Ok(())
    }
}

fn field<'a>(value: &'a Value, key: &str) -> Result<&'a Value, String> {
    value.get(key).ok_or_else(|| format!("{key} is missing"))
}

fn text_field<'a>(value: &'a Value, key: &str, max: usize) -> Result<&'a str, String> {
    match value.get(key) {
        Some(Value::Str(text)) if text.len() <= max => Ok(text),
        Some(Value::Str(_)) => Err(format!("{key} is longer than the journal writes")),
        Some(_) => Err(format!("{key} is no string")),
        None => Err(format!("{key} is missing")),
    }
}

fn optional_text(value: &Value, key: &str, max: usize) -> Result<(), String> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(()),
        Some(Value::Str(text)) if text.len() <= max => Ok(()),
        Some(_) => Err(format!("{key} is no string of at most {max} bytes")),
    }
}

/// A `writers` line's entries (slice WS-MV7, its review's m1): objects of `last_writers`' fields —
/// `key` (`method <Class> <side> <selector>`, `class <Class>`, `package <name>`), `writer`,
/// `client`, `seq`, `time`, `kind` — and no other.
fn check_writers(writers: &Value) -> Result<(), String> {
    let Value::Array(entries) = writers else {
        return Err("writers is no array".to_string());
    };
    for entry in entries {
        allowed_keys(entry, &["key", "writer", "client", "seq", "time", "kind"])?;
        let key = text_field(entry, "key", 3 * MAX_NAME + 16)?;
        if key.chars().any(char::is_control) {
            return Err("a writer's key holds a control character".to_string());
        }
        optional_text(entry, "writer", 128)?;
        client_field(entry)?;
        optional_count(entry, "seq")?;
        optional_count(entry, "time")?;
        text_field(entry, "kind", 32)?;
    }
    Ok(())
}

/// The longest `client` the image keeps (`McpEndpoint class >> clientLimit`).
const CLIENT_LIMIT: usize = 128;

/// An optional `client`: visible ASCII, at most [`CLIENT_LIMIT`] bytes (slice WS-MV7).
fn client_field(value: &Value) -> Result<(), String> {
    match value.get("client") {
        None | Some(Value::Null) => Ok(()),
        Some(Value::Str(text))
            if !text.is_empty()
                && text.len() <= CLIENT_LIMIT
                && text.bytes().all(|b| (33..=126).contains(&b)) =>
        {
            Ok(())
        }
        Some(_) => Err("client is no client name".to_string()),
    }
}

fn count_field(value: &Value, key: &str) -> Result<u64, String> {
    match value.get(key) {
        Some(Value::Int(n)) if *n >= 0 => Ok(*n as u64),
        Some(_) => Err(format!("{key} is no count")),
        None => Err(format!("{key} is missing")),
    }
}

fn optional_count(value: &Value, key: &str) -> Result<(), String> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(()),
        Some(Value::Int(n)) if *n >= 0 => Ok(()),
        Some(_) => Err(format!("{key} is no count")),
    }
}

fn outcome_field(value: &Value) -> Result<(), String> {
    match text_field(value, "outcome", 16)? {
        "succeeded" | "failed" | "cancelled" => Ok(()),
        _ => Err("an outcome is succeeded, failed or cancelled".to_string()),
    }
}

fn side_field(value: &Value) -> Result<(), String> {
    match text_field(value, "side", 16)? {
        "instance" | "class" => Ok(()),
        _ => Err("a side is instance or class".to_string()),
    }
}

/// A class's or a package's name in a change: text the image will compile or look up under its
/// own rules when a replay makes the change again, so here a name without control characters.
fn name_field(value: &Value, key: &str) -> Result<(), String> {
    let name = text_field(value, key, MAX_NAME)?;
    if !name.is_empty() && !name.chars().any(char::is_control) {
        Ok(())
    } else {
        Err(format!("{key} {name:?} is no name"))
    }
}

fn class_field(value: &Value, key: &str) -> Result<(), String> {
    name_field(value, key)
}

fn package_field(value: &Value, key: &str) -> Result<(), String> {
    name_field(value, key)
}

fn allowed_keys(value: &Value, keys: &[&str]) -> Result<(), String> {
    for (key, _) in value.as_object().unwrap_or(&[]) {
        if !keys.contains(&key.as_str()) {
            return Err(format!("a change has no field {key:?}"));
        }
    }
    Ok(())
}

/// The methods that came with a class's definition or change: `{ side, source, category }` each. One that came
/// with the change of a class above its own (`classUpdate`) has its `class` too.
fn methods_field(value: &Value, of_other_classes: bool) -> Result<(), String> {
    let methods = value.as_array().ok_or("methods is no array")?;
    if methods.len() > 4096 {
        return Err("too many methods".to_string());
    }
    for method in methods {
        if of_other_classes && method.get("class").is_some() {
            allowed_keys(method, &["side", "source", "category", "class"])?;
            class_field(method, "class")?;
        } else {
            allowed_keys(method, &["side", "source", "category"])?;
        }
        side_field(method)?;
        text_field(method, "source", MAX_TEXT)?;
        optional_text(method, "category", MAX_NAME)?;
    }
    Ok(())
}

/// The instance variables that only got another name, `{ old: new }`.
fn renamed_field(value: &Value) -> Result<(), String> {
    let names = value.as_object().ok_or("renamed is no object")?;
    if names.len() > 4096 {
        return Err("too many names".to_string());
    }
    let is_name = |name: &str| {
        !name.is_empty() && name.len() <= MAX_NAME && !name.chars().any(char::is_control)
    };
    let pairs = |(old, new): &(String, Value)| is_name(old) && new.as_str().is_some_and(is_name);
    if names.iter().all(pairs) {
        Ok(())
    } else {
        Err("renamed gives names their new ones".to_string())
    }
}

/// A code change's request (`MethodSave` and its kin, ADR-021 C.1) as the journal writes it.
fn check_change(change: &Value) -> Result<(), String> {
    let kind = text_field(change, "kind", 32)?;
    match kind {
        "methodSave" => {
            allowed_keys(change, &["kind", "className", "side", "source", "category"])?;
            class_field(change, "className")?;
            side_field(change)?;
            text_field(change, "source", MAX_TEXT)?;
            optional_text(change, "category", MAX_NAME)
        }
        "methodRemoval" => {
            allowed_keys(change, &["kind", "className", "side", "selector"])?;
            class_field(change, "className")?;
            side_field(change)?;
            text_field(change, "selector", MAX_NAME).map(|_| ())
        }
        "classSave" => {
            allowed_keys(
                change,
                &[
                    "kind",
                    "package",
                    "definition",
                    "comment",
                    "newVersion",
                    "methods",
                ],
            )?;
            package_field(change, "package")?;
            text_field(change, "definition", MAX_TEXT)?;
            optional_text(change, "comment", MAX_TEXT)?;
            if !matches!(change.get("newVersion"), Some(Value::Bool(_))) {
                return Err("newVersion is true or false".to_string());
            }
            methods_field(field(change, "methods")?, false)
        }
        "classUpdate" => {
            // `methods`: those that came with other instance variables; `renamed`: which of these only
            // got another name. Absent for any other change.
            allowed_keys(
                change,
                &[
                    "kind",
                    "className",
                    "definition",
                    "comment",
                    "methods",
                    "renamed",
                ],
            )?;
            class_field(change, "className")?;
            text_field(change, "definition", MAX_TEXT)?;
            optional_text(change, "comment", MAX_TEXT)?;
            change
                .get("methods")
                .map_or(Ok(()), |methods| methods_field(methods, true))?;
            change.get("renamed").map_or(Ok(()), renamed_field)
        }
        "classRemoval" => {
            allowed_keys(change, &["kind", "className"])?;
            class_field(change, "className")
        }
        "packageDefinition" => {
            // `redefines` (slice WS-K42): present and true for a package redefined in place.
            allowed_keys(
                change,
                &["kind", "name", "requires", "comment", "redefines"],
            )?;
            package_field(change, "name")?;
            if !matches!(change.get("redefines"), None | Some(Value::Bool(true))) {
                return Err("redefines is true when present".to_string());
            }
            let requires = field(change, "requires")?
                .as_array()
                .ok_or("requires is no array")?;
            if requires.len() > 256
                || !requires.iter().all(|r| {
                    r.as_str().is_some_and(|n| {
                        !n.is_empty() && n.len() <= MAX_NAME && !n.chars().any(char::is_control)
                    })
                })
            {
                return Err("requires are package names".to_string());
            }
            optional_text(change, "comment", MAX_TEXT)
        }
        "packageRemoval" => {
            allowed_keys(change, &["kind", "name"])?;
            package_field(change, "name")
        }
        other => Err(format!("an unknown change {other:?}")),
    }
}

/// A change record the tools did not make (`SystemChange`, ADR-021 C.7).
fn check_installed(change: &Value) -> Result<(), String> {
    allowed_keys(
        change,
        &[
            "kind",
            "className",
            "side",
            "selector",
            "category",
            "source",
        ],
    )?;
    let kind = text_field(change, "kind", 32)?;
    const KINDS: [&str; 12] = [
        "methodAdded",
        "methodChanged",
        "methodRemoved",
        "classDeclared",
        "globalBound",
        "classDefined",
        "classChanged",
        "classVersioned",
        "classRemoved",
        "packageDefined",
        "packageChanged",
        "packageRemoved",
    ];
    if !KINDS.contains(&kind) {
        return Err(format!("an unknown change record {kind:?}"));
    }
    text_field(change, "className", MAX_NAME)?;
    match change.get("side") {
        None | Some(Value::Null) => {}
        Some(_) => side_field(change)?,
    }
    optional_text(change, "selector", MAX_NAME)?;
    optional_text(change, "category", MAX_NAME)?;
    optional_text(change, "source", MAX_TEXT)?;
    if kind.starts_with("method") && change.get("selector").and_then(Value::as_str).is_none() {
        return Err("a method change without its selector".to_string());
    }
    Ok(())
}

/// Whether `text` is a workspace handle: `w` and 16 hexadecimal digits (ADR-035 C.4).
pub fn is_handle(text: &str) -> bool {
    text.len() == 17 && text.starts_with('w') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether `text` is a SHA-256 in lower-case hexadecimal.
pub fn is_hash(text: &str) -> bool {
    text.len() == 64 && is_hash_digits(text)
}

/// Whether `text` is lower-case hexadecimal digits.
fn is_hash_digits(text: &str) -> bool {
    text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether `path` is a file a snapshot lists and a manifest takes (the review's m1): `<dir>/<file>`
/// relative to the sources root, as the build reads them — `<file>` ending in `.st` —, each part
/// without a separator or a control character, neither `.` nor `..`. A restoration still writes
/// only what `mt_net::sources`' rules admit, and reports the rest as failed.
pub fn is_listed_path(path: &str) -> bool {
    let Some((dir, file)) = path.split_once('/') else {
        return false;
    };
    let part = |name: &str| {
        !name.is_empty()
            && name.len() <= 255
            && name != "."
            && name != ".."
            && !name.contains(['/', '\\'])
            && !name.chars().any(char::is_control)
    };
    part(dir) && part(file) && file.ends_with(".st")
}

/// Whether `path` names a Tonel file of a package directory, relative: `<Package>/<file>.st`
/// under `mt_net::sources`' names.
pub fn is_source_path(path: &str) -> bool {
    let Some((package, file)) = path.split_once('/') else {
        return false;
    };
    mt_net::sources::is_package_name(package) && mt_net::sources::source_file_name(file).is_some()
}

/// A method's key: its class, side and selector.
pub type MethodKey = (String, String, String);

/// What an evaluation did to a method, as of a point of the walk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MethodState {
    /// Installed by an evaluation: the method to install again.
    Installed {
        /// The installed entry's sequence number.
        seq: u64,
        /// `methodAdded` or `methodChanged`.
        kind: String,
        /// The source the record carried.
        source: String,
        /// Its category.
        category: Option<String>,
    },
    /// Removed by an evaluation.
    Removed {
        /// The installed entry's sequence number.
        seq: u64,
    },
    /// Changed since through the tools, whose files hold it.
    Tools,
}

/// The walk's state: per method what an evaluation did, and the other change records no file
/// holds.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// The methods, by key.
    pub methods: BTreeMap<MethodKey, MethodState>,
    /// The change records of other kinds an evaluation made (`classDefined`, `globalBound`, …):
    /// not recovered, listed.
    pub others: Vec<(u64, Value)>,
}

/// J.4's walk to `unit`: the state as of its close, the files the image wrote after its line,
/// and the lines after it that are offered.
#[derive(Clone, Debug, Default)]
pub struct Walk {
    /// The state as of the unit's close.
    pub state: State,
    /// Per path, the hashes the sources writer recorded writing after the unit's line, and the
    /// files a recovery after it removed (the hash they had).
    pub written_after: BTreeMap<String, BTreeSet<String>>,
    /// The changes after the unit's line whose files were written, by the change's sequence number: the
    /// files of one change belong together.
    pub changes: Vec<(u64, Vec<String>)>,
    /// The paths a recovery after the unit's line removed.
    pub removed_after: BTreeSet<String>,
    /// The offered lines' indexes into the reading's lines.
    pub offered: Vec<usize>,
    /// The sequence numbers of evaluations whose epoch advanced with no change entry in their
    /// span: a code-modification primitive changed code that the journal does not itemize (J.9).
    pub untracked: BTreeSet<u64>,
}

/// The latest writer of each target the first `upto` lines changed — a code change of the tools'
/// or a change record an evaluation made —, for the MCP endpoint's record of latest writers (ADR-035
/// K.4 item 6; the review of slice WS-MV3, m5: it is no longer empty after a start or a rewind):
/// `{ key, writer, client, seq, time, kind }`, the key as the endpoint writes it (`method <Class>
/// <side> <selector>`, `class <Class>`, `package <name>`), the client the Claude Code session the
/// line names or null (slice WS-MV7: the session is the writer, D144), the kind a change record's
/// (`methodChanged`, `methodRemoved`, `classChanged`, `classRemoved`, `packageDefined`,
/// `packageChanged` — a package's record redefined in place, slice WS-K42 —, `packageRemoved`). The
/// methods that somebody corrected together with the class's instance variables are theirs as well. Those
/// that only got a variable's new name are not in the line, and stay the one's who wrote them.
pub fn last_writers(reading: &Reading, upto: usize) -> Vec<Value> {
    let mut latest: BTreeMap<String, Value> = BTreeMap::new();
    for line in reading.lines.iter().take(upto) {
        if line.kind == Kind::Writers {
            // The writers the session started from (its review's m1), under every later line's.
            for entry in line
                .value
                .get("writers")
                .and_then(Value::as_array)
                .unwrap_or(&[])
            {
                if let Some(key) = entry.get("key").and_then(Value::as_str) {
                    latest.insert(key.to_string(), writer_entry(entry));
                }
            }
            continue;
        }
        let Some(change) = line.value.get("change") else {
            continue;
        };
        let target = match line.kind {
            Kind::CodeChange => code_change_target(change),
            Kind::Installed => record_target(change),
            _ => None,
        };
        let Some(target) = target else { continue };
        let mut targets = vec![target];
        if line.kind == Kind::CodeChange {
            let methods = methods_of_class_change(change);
            targets.extend(methods.map(|key| (method_key(&key), "methodChanged")));
        }
        let writer = line
            .value
            .get("writer")
            .and_then(Value::as_str)
            .map_or(Value::Null, Value::str);
        let client = line
            .value
            .get("client")
            .and_then(Value::as_str)
            .map_or(Value::Null, Value::str);
        let time = line.value.get("time").cloned().unwrap_or(Value::Null);
        for (key, kind) in targets {
            let entry = Value::object([
                ("key", Value::str(key.clone())),
                ("writer", writer.clone()),
                ("client", client.clone()),
                ("seq", Value::count(line.seq)),
                ("time", time.clone()),
                ("kind", Value::str(kind)),
            ]);
            latest.insert(key, entry);
        }
    }
    latest.into_values().collect()
}

/// A `writers` line's entry as [`last_writers`] answers it: its six fields, null where absent.
fn writer_entry(entry: &Value) -> Value {
    let field = |key: &str| entry.get(key).cloned().unwrap_or(Value::Null);
    Value::object([
        ("key", field("key")),
        ("writer", field("writer")),
        ("client", field("client")),
        ("seq", field("seq")),
        ("time", field("time")),
        ("kind", field("kind")),
    ])
}

/// [`last_writers`] of every line of `before`, the session before's journal, and then of the first
/// `upto` lines of `reading`, this session's, the later where both name a target (slice WS-MV7, the
/// administrator's decision D144): a session a crash continued or a rewind recovered keeps the
/// writers of the session before its start, which its own journal does not repeat, so that the
/// same Claude Code session's code is its own after the restart and another writer's stays
/// another's.
pub fn last_writers_after(before: &Reading, reading: &Reading, upto: usize) -> Vec<Value> {
    let mut latest: BTreeMap<String, Value> = BTreeMap::new();
    for value in last_writers(before, before.lines.len())
        .into_iter()
        .chain(last_writers(reading, upto))
    {
        if let Some(key) = value.get("key").and_then(Value::as_str) {
            latest.insert(key.to_string(), value);
        }
    }
    latest.into_values().collect()
}

/// A tools' code change's target key and its change record's kind.
fn code_change_target(change: &Value) -> Option<(String, &'static str)> {
    match change.get("kind").and_then(Value::as_str)? {
        "methodSave" => key_of(change).map(|k| (method_key(&k), "methodChanged")),
        "methodRemoval" => key_of(change).map(|k| (method_key(&k), "methodRemoved")),
        "classSave" | "classUpdate" => {
            class_of_change(change).map(|c| (format!("class {c}"), "classChanged"))
        }
        "classRemoval" => class_of_change(change).map(|c| (format!("class {c}"), "classRemoved")),
        "packageDefinition" => {
            let kind = if change.get("redefines") == Some(&Value::Bool(true)) {
                "packageChanged"
            } else {
                "packageDefined"
            };
            package_of(change).map(|p| (format!("package {p}"), kind))
        }
        "packageRemoval" => package_of(change).map(|p| (format!("package {p}"), "packageRemoved")),
        _ => None,
    }
}

/// A change record's (an installed entry's) target key and kind.
fn record_target(change: &Value) -> Option<(String, &'static str)> {
    let kind = change.get("kind").and_then(Value::as_str)?;
    let name = change.get("className").and_then(Value::as_str)?;
    match kind {
        "methodAdded" | "methodChanged" => {
            key_of(change).map(|k| (method_key(&k), "methodChanged"))
        }
        "methodRemoved" => key_of(change).map(|k| (method_key(&k), "methodRemoved")),
        "classDefined" | "classChanged" | "classVersioned" | "classDeclared" => {
            Some((format!("class {name}"), "classChanged"))
        }
        "classRemoved" => Some((format!("class {name}"), "classRemoved")),
        "packageDefined" => Some((format!("package {name}"), "packageDefined")),
        "packageChanged" => Some((format!("package {name}"), "packageChanged")),
        "packageRemoved" => Some((format!("package {name}"), "packageRemoved")),
        _ => None,
    }
}

fn method_key((class, side, selector): &MethodKey) -> String {
    format!("method {class} {side} {selector}")
}

fn package_of(change: &Value) -> Option<String> {
    change
        .get("name")
        .or_else(|| change.get("className"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// The selector a method's source defines, read by the compiler's parser.
pub fn selector_of(source: &str) -> Option<String> {
    mt_syntax::parse_method(source)
        .ok()
        .map(|m| m.selector.clone())
}

fn key_of(change: &Value) -> Option<MethodKey> {
    let class = change.get("className")?.as_str()?.to_string();
    let side = change.get("side")?.as_str()?.to_string();
    let selector = match change.get("selector").and_then(Value::as_str) {
        Some(selector) => selector.to_string(),
        None => selector_of(change.get("source")?.as_str()?)?,
    };
    Some((class, side, selector))
}

/// The side and the selector of a method that came with a class's change.
fn side_and_selector(method: &Value) -> Option<(String, String)> {
    let side = method.get("side")?.as_str()?.to_string();
    Some((side, selector_of(method.get("source")?.as_str()?)?))
}

/// The methods that came with a change of a class's instance variables (`classUpdate`), with its definition or with a
/// new version of it (`classSave`): whoever sent them wrote them. One of a class below the changed one names its own.
fn methods_of_class_change(change: &Value) -> impl Iterator<Item = MethodKey> {
    let kind = change.get("kind").and_then(Value::as_str);
    let brings = matches!(kind, Some("classUpdate" | "classSave"));
    let methods = change.get("methods").filter(|_| brings);
    let methods = methods.and_then(Value::as_array).unwrap_or(&[]);
    let changed = class_of_change(change);
    methods.iter().filter_map(move |method| {
        let own = method.get("class").and_then(Value::as_str);
        let class = own.map(str::to_string).or_else(|| changed.clone())?;
        let (side, selector) = side_and_selector(method)?;
        Some((class, side, selector))
    })
}

/// The class a class change names: its `className`, or the name in a `ClassSave`'s header.
fn class_of_change(change: &Value) -> Option<String> {
    if let Some(name) = change.get("className").and_then(Value::as_str) {
        return Some(name.to_string());
    }
    let definition = change.get("definition")?.as_str()?;
    mt_syntax::tonel::parse_class(std::path::Path::new("journal"), definition)
        .ok()
        .map(|class| class.name)
}

impl State {
    fn forget_class(&mut self, class: &str) {
        self.methods.retain(|(c, _, _), _| c != class);
    }

    fn take(&mut self, line: &Line) {
        let change = line.value.get("change");
        match (line.kind, change) {
            (Kind::CodeChange, Some(change)) => match change.get("kind").and_then(Value::as_str) {
                Some("methodSave" | "methodRemoval") => {
                    if let Some(key) = key_of(change) {
                        self.methods.insert(key, MethodState::Tools);
                    }
                }
                Some("classRemoval") => {
                    if let Some(class) = class_of_change(change) {
                        self.forget_class(&class);
                    }
                }
                // Methods that came with a class or its new instance variables: in the files, as a method's own
                // save is, whatever an evaluation had installed under their selectors before.
                Some("classUpdate" | "classSave") => {
                    for key in methods_of_class_change(change) {
                        self.methods.insert(key, MethodState::Tools);
                    }
                }
                _ => {}
            },
            (Kind::Installed, Some(change)) => {
                let kind = change.get("kind").and_then(Value::as_str).unwrap_or("");
                match kind {
                    "methodAdded" | "methodChanged" => {
                        let source = change.get("source").and_then(Value::as_str);
                        if let (Some(key), Some(source)) = (key_of(change), source) {
                            self.methods.insert(
                                key,
                                MethodState::Installed {
                                    seq: line.seq,
                                    kind: kind.to_string(),
                                    source: source.to_string(),
                                    category: change
                                        .get("category")
                                        .and_then(Value::as_str)
                                        .map(str::to_string),
                                },
                            );
                        }
                    }
                    "methodRemoved" => {
                        if let Some(key) = key_of(change) {
                            self.methods
                                .insert(key, MethodState::Removed { seq: line.seq });
                        }
                    }
                    _ => {
                        if kind == "classRemoved"
                            && let Some(class) = change.get("className").and_then(Value::as_str)
                        {
                            self.forget_class(class);
                        }
                        self.others.push((line.seq, change.clone()));
                    }
                }
            }
            _ => {}
        }
    }
}

/// The units whose lines are a recovery's start: closed with the intent `start` or `recovered`,
/// whose entries are the recovery's own reinstalls.
fn start_units(reading: &Reading) -> BTreeSet<u64> {
    reading
        .lines
        .iter()
        .filter(|line| line.kind == Kind::UnitClosed)
        .filter(|line| {
            line.value
                .get("intents")
                .and_then(Value::as_array)
                .is_some_and(|intents| {
                    intents
                        .iter()
                        .any(|i| matches!(i.as_str(), Some("start" | "recovered")))
                })
        })
        .map(|line| line.unit)
        .collect()
}

/// Walks `reading` to `unit` (J.4): `None` when no line closes it.
pub fn walk(reading: &Reading, unit: u64) -> Option<Walk> {
    let target = reading
        .lines
        .iter()
        .position(|line| line.kind == Kind::UnitClosed && line.unit == unit)?;
    let mut state = State::default();
    let mut at_unit: BTreeMap<u64, State> = BTreeMap::new();
    let mut walk = Walk::default();
    let starts = start_units(reading);
    for (index, line) in reading.lines.iter().enumerate() {
        match line.kind {
            Kind::UnitClosed => {
                at_unit.insert(line.unit, state.clone());
            }
            Kind::Recovered => {
                let to = line.value.get("to").and_then(Value::as_int).unwrap_or(-1);
                if let Some(earlier) = u64::try_from(to).ok().and_then(|to| at_unit.get(&to)) {
                    state = earlier.clone();
                }
            }
            _ => state.take(line),
        }
        if index == target {
            walk.state = state.clone();
        }
        if index <= target {
            continue;
        }
        match line.kind {
            Kind::FilesWritten => {
                let mut paths = Vec::new();
                for file in line
                    .value
                    .get("files")
                    .and_then(Value::as_array)
                    .unwrap_or(&[])
                {
                    if let (Some(path), Some(hash)) = (
                        file.get("path").and_then(Value::as_str),
                        file.get("sha256").and_then(Value::as_str),
                    ) {
                        paths.push(path.to_string());
                        walk.written_after
                            .entry(path.to_string())
                            .or_default()
                            .insert(hash.to_string());
                    }
                }
                walk.changes.push((line.seq, paths));
            }
            Kind::Recovered => {
                // What an earlier recovery after the unit restored or removed was the image's own
                // work: it is restored by the same rule (J.4 item 1).
                let files = line.value.get("report").and_then(|r| r.get("files"));
                let listed = |key: &str| {
                    files
                        .and_then(|f| f.get(key))
                        .and_then(Value::as_array)
                        .unwrap_or(&[])
                };
                for file in listed("restored") {
                    if let (Some(path), Some(hash)) = (
                        file.get("path").and_then(Value::as_str),
                        file.get("sha256").and_then(Value::as_str),
                    ) {
                        walk.written_after
                            .entry(path.to_string())
                            .or_default()
                            .insert(hash.to_string());
                    }
                }
                for file in listed("removed") {
                    if let Some(path) = file.get("path").and_then(Value::as_str) {
                        walk.removed_after.insert(path.to_string());
                    }
                }
            }
            Kind::CodeChange | Kind::Evaluation => {
                if !starts.contains(&line.unit) {
                    walk.offered.push(index);
                }
            }
            Kind::Installed => {
                let method = line
                    .value
                    .get("change")
                    .and_then(|c| c.get("kind"))
                    .and_then(Value::as_str)
                    .is_some_and(|k| k.starts_with("method"));
                if method && !starts.contains(&line.unit) {
                    walk.offered.push(index);
                }
            }
            _ => {}
        }
    }
    walk.untracked = untracked(reading);
    Some(walk)
}

/// J.9: the evaluations during which the code-modification epoch advanced with no change entry
/// in their span — a change through a code-modification primitive, which announces nothing.
/// Epochs are compared within one image's life, between two recoveries.
pub fn untracked(reading: &Reading) -> BTreeSet<u64> {
    let mut found = BTreeSet::new();
    let mut segments: Vec<Vec<&Line>> = vec![Vec::new()];
    for line in &reading.lines {
        if line.kind == Kind::Recovered {
            segments.push(Vec::new());
        }
        segments.last_mut().expect("one segment").push(line);
    }
    for segment in segments {
        let changes: Vec<i64> = segment
            .iter()
            .filter(|line| matches!(line.kind, Kind::CodeChange | Kind::Installed))
            .filter_map(|line| line.epoch)
            .collect();
        for line in segment.iter().filter(|line| line.kind == Kind::Evaluation) {
            let since = line.value.get("since").and_then(Value::as_int);
            if let (Some(since), Some(epoch)) = (since, line.epoch)
                && epoch > since
                && !changes.iter().any(|e| *e > since && *e <= epoch)
            {
                found.insert(line.seq);
            }
        }
    }
    found
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const H: &str = "w0123456789abcdef";

    /// A line of the journal as the image's recorder writes it.
    pub(crate) fn line(seq: u64, unit: u64, kind: &str, rest: &str) -> String {
        let rest = if rest.is_empty() {
            String::new()
        } else {
            format!(",{rest}")
        };
        format!(
            r#"{{"seq":{seq},"time":1,"unit":{unit},"kind":"{kind}","workspace":"{H}","epoch":{seq}{rest}}}"#
        )
    }

    /// D243: the choice for an evaluation that waited at its error is a line like the others: it is
    /// read, no recovery offers it again, and a field it does not have ends the reading there.
    #[test]
    fn a_choice_is_a_line_that_no_recovery_offers() {
        let choice = r#""choice":"restart use with 7","handles":0,"error":"division by zero""#;
        let evaluation =
            r#""source":"1 / 0","handles":0,"outcome":"succeeded","printed":"7","since":1"#;
        let mut lines = vec![
            closed(1, 0),
            line(2, 1, "choice", choice),
            line(3, 1, "evaluation", evaluation),
        ];
        let reading = read(&text(&lines));
        assert_eq!(
            reading.lines.iter().map(|l| l.kind).collect::<Vec<_>>(),
            [Kind::UnitClosed, Kind::Choice, Kind::Evaluation]
        );
        let walk = walk(&reading, 0).expect("the unit is closed");
        assert_eq!(walk.offered, [2], "the evaluation alone");
        lines.push(line(
            4,
            1,
            "choice",
            r#""choice":"giveUp","handles":0,"outcome":"failed""#,
        ));
        assert_eq!(read(&text(&lines)).lines.len(), 3);
    }

    /// Slice WS-RJ2 (WS-CC2's finding): a journal that ends with a recovery's start unit — the
    /// image did nothing after it — is recovered to the unit that recovery recovered to, so that
    /// its entries are offered again; anything after the start unit makes the last closed unit the
    /// target, as before.
    #[test]
    fn a_recovery_the_image_did_nothing_after_is_made_again_to_its_unit() {
        let start = |seq: u64, unit: u64| {
            line(
                seq,
                unit,
                "unitClosed",
                &format!(
                    r#""manifest":"{}","files":1,"intents":["recovered"]"#,
                    "a".repeat(64)
                ),
            )
        };
        let save = line(
            2,
            1,
            "evaluation",
            r#""source":"3 + 4","handles":0,"outcome":"succeeded","since":1"#,
        );
        let mut lines = vec![closed(1, 0), save, closed(3, 1)];
        let more = line(
            4,
            2,
            "evaluation",
            r#""source":"5","handles":0,"outcome":"succeeded","since":3"#,
        );
        lines.push(more);
        assert_eq!(
            read(&text(&lines)).recovery_target(),
            Some(1),
            "no recovery yet"
        );
        // The crash in unit 2; the recovery's lines are the next unit's, its start unit.
        lines.push(line(5, 3, "recovered", r#""to":1,"reason":"crash""#));
        lines.push(start(6, 3));
        assert_eq!(
            read(&text(&lines)).recovery_target(),
            Some(1),
            "the recovery's own unit, which did nothing: its target again"
        );
        let to1 = walk(&read(&text(&lines)), 1).unwrap();
        let offered: Vec<u64> = to1
            .offered
            .iter()
            .map(|i| read(&text(&lines)).lines[*i].seq)
            .collect();
        assert_eq!(offered, vec![4], "the entry after unit 1 is offered again");
        lines.push(line(
            7,
            4,
            "evaluation",
            r#""source":"6","handles":0,"outcome":"succeeded","since":3"#,
        ));
        assert_eq!(
            read(&text(&lines)).recovery_target(),
            Some(3),
            "work after the recovery: its start unit, as before"
        );
    }

    pub(crate) fn closed(seq: u64, unit: u64) -> String {
        line(
            seq,
            unit,
            "unitClosed",
            &format!(
                r#""manifest":"{}","files":1,"intents":["checkpoint"]"#,
                "a".repeat(64)
            ),
        )
    }

    fn text(lines: &[String]) -> Vec<u8> {
        let mut text = lines.join("\n");
        text.push('\n');
        text.into_bytes()
    }

    #[test]
    fn a_session_reads_and_its_order_holds() {
        let lines = vec![
            closed(1, 0),
            line(
                2,
                1,
                "codeChange",
                r#""change":{"kind":"methodSave","className":"Square","side":"instance","source":"area ^ 4","category":"accessing"},"prior":"absent","sequence":1,"files":"follow""#,
            ),
            line(
                2,
                1,
                "filesWritten",
                &format!(
                    r#""sequence":1,"files":[{{"path":"Shapes/Square.class.st","sha256":"{}"}}]"#,
                    "b".repeat(64)
                ),
            ),
            line(
                3,
                1,
                "evaluation",
                r#""source":"3 + 4","handles":0,"outcome":"succeeded","printed":"7","since":2"#,
            ),
            closed(4, 1),
            line(5, 2, "stop", ""),
        ];
        let reading = read(&text(&lines));
        assert!(reading.stopped.is_none(), "{:?}", reading.stopped);
        assert!(!reading.torn);
        assert_eq!(reading.lines.len(), 6);
        assert!(reading.ended_cleanly());
        assert_eq!(reading.last_seq(), 5);
        assert_eq!(reading.closed_units(), vec![0, 1]);
        assert_eq!(reading.lines_of(2).len(), 2);
    }

    #[test]
    fn a_torn_last_line_is_dropped_and_a_bad_line_stops_the_reading() {
        let mut bytes = text(&[closed(1, 0)]);
        bytes.extend_from_slice(br#"{"seq":2,"ki"#);
        let reading = read(&bytes);
        assert!(reading.torn);
        assert_eq!(reading.lines.len(), 1);
        assert!(!reading.ended_cleanly());

        for (bad, why) in [
            (line(1, 0, "nonsense", ""), "unknown kind"),
            (line(1, 0, "stop", r#""extra":1"#), "no field"),
            (
                line(
                    1,
                    0,
                    "evaluation",
                    r#""source":3,"handles":0,"outcome":"succeeded""#,
                ),
                "source is no string",
            ),
            (
                line(
                    1,
                    0,
                    "evaluation",
                    r#""source":"x","handles":0,"outcome":"exploded""#,
                ),
                "outcome",
            ),
            (
                line(
                    1,
                    0,
                    "codeChange",
                    r#""change":{"kind":"methodSave","className":"a\u0000b","side":"instance","source":"x"},"prior":"absent","sequence":1,"files":[]"#,
                ),
                "is no name",
            ),
            (
                line(
                    1,
                    0,
                    "filesWritten",
                    r#""sequence":1,"files":[{"path":"../../etc/passwd"}]"#,
                ),
                "no Tonel file",
            ),
            (
                r#"{"seq":1,"time":1,"unit":0,"kind":"stop","workspace":"evil"}"#.to_string(),
                "workspace",
            ),
            ("[1,2]".to_string(), "no object"),
            ("{nope".to_string(), "not JSON"),
        ] {
            let reading = read(&text(&[
                closed(1, 0),
                bad.replace("\"seq\":1,", "\"seq\":2,"),
            ]));
            let (number, reason) = reading.stopped.clone().expect(why);
            assert_eq!(number, 2, "{why}");
            assert!(reason.contains(why), "{why}: {reason}");
            assert_eq!(reading.lines.len(), 1);
        }
        // The order: a seq that does not increase, a unit that goes back, a files entry with no
        // code change before it, a unit closed twice, a recovery to an unknown unit.
        for lines in [
            vec![closed(2, 0), line(1, 1, "stop", "")],
            vec![closed(1, 0), closed(2, 1), line(3, 0, "stop", "")],
            vec![
                closed(1, 0),
                line(1, 1, "filesWritten", r#""sequence":1,"files":[]"#),
            ],
            vec![closed(1, 0), closed(2, 0)],
            vec![
                closed(1, 0),
                line(2, 1, "recovered", r#""to":7,"reason":"crash""#),
            ],
        ] {
            let reading = read(&text(&lines));
            assert!(reading.stopped.is_some(), "{lines:?}");
        }
    }

    #[test]
    fn the_walk_follows_recoveries_and_offers_what_follows_the_unit() {
        let installed = |seq: u64, unit: u64, selector: &str, source: &str| {
            line(
                seq,
                unit,
                "installed",
                &format!(
                    r#""change":{{"kind":"methodAdded","className":"Integer","side":"instance","selector":"{selector}","category":"*Shapes","source":"{source}"}}"#
                ),
            )
        };
        let hash = "c".repeat(64);
        let lines = vec![
            closed(1, 0),
            installed(2, 1, "double", "double ^ self * 2"),
            closed(3, 1),
            installed(4, 2, "triple", "triple ^ self * 3"),
            line(
                5,
                2,
                "codeChange",
                r#""change":{"kind":"methodSave","className":"Integer","side":"instance","source":"double ^ self + self","category":"*Shapes"},"prior":"absent","sequence":1,"files":"follow""#,
            ),
            line(
                5,
                2,
                "filesWritten",
                &format!(
                    r#""sequence":1,"files":[{{"path":"Shapes/Integer.extension.st","sha256":"{hash}"}}]"#
                ),
            ),
            line(
                6,
                2,
                "evaluation",
                r#""source":"Integer compile: 'x ^ 1'","handles":0,"outcome":"succeeded","since":3"#,
            ),
            closed(7, 2),
            // A recovery back to unit 1, its start unit, and work on the new branch.
            line(8, 3, "recovered", r#""to":1,"reason":"rewind""#),
            installed(9, 3, "double", "double ^ self * 2"),
            line(
                10,
                3,
                "unitClosed",
                &format!(
                    r#""manifest":"{}","files":1,"intents":["recovered"]"#,
                    "a".repeat(64)
                ),
            ),
            installed(11, 4, "half", "half ^ self / 2"),
        ];
        let reading = read(&text(&lines));
        assert!(reading.stopped.is_none(), "{:?}", reading.stopped);

        let key = |s: &str| ("Integer".to_string(), "instance".to_string(), s.to_string());
        // At unit 2: double was saved through the tools after its evaluation installed it, triple
        // stays an evaluation's.
        let to2 = walk(&reading, 2).unwrap();
        assert_eq!(
            to2.state.methods.get(&key("double")),
            Some(&MethodState::Tools)
        );
        assert!(matches!(
            to2.state.methods.get(&key("triple")),
            Some(MethodState::Installed { seq: 4, .. })
        ));
        // At unit 1: double alone, as the evaluation installed it; what follows is offered — the
        // code change, the evaluation, the installs — but not the recovery's own reinstall.
        let to1 = walk(&reading, 1).unwrap();
        assert!(matches!(
            to1.state.methods.get(&key("double")),
            Some(MethodState::Installed { seq: 2, .. })
        ));
        assert!(!to1.state.methods.contains_key(&key("triple")));
        let offered: Vec<u64> = to1.offered.iter().map(|i| reading.lines[*i].seq).collect();
        assert_eq!(offered, vec![4, 5, 6, 11]);
        assert!(to1.written_after["Shapes/Integer.extension.st"].contains(&hash));
        // At unit 3, after the recovery: the state put back to unit 1's, then the reinstall.
        let to3 = walk(&reading, 3).unwrap();
        assert!(matches!(
            to3.state.methods.get(&key("double")),
            Some(MethodState::Installed { seq: 9, .. })
        ));
        assert!(!to3.state.methods.contains_key(&key("triple")));
        // The evaluation that advanced the epoch from 3 to 6 met the code change of epoch 5: it is
        // itemized.
        assert!(to1.untracked.is_empty());
        assert!(walk(&reading, 9).is_none());
    }

    #[test]
    fn an_oversized_code_change_is_a_gap_its_files_entry_pairs_with() {
        // The review's m4: the reader steps over the gap, and the files stay attributed.
        let hash = "d".repeat(64);
        let lines = vec![
            closed(1, 0),
            line(
                2,
                1,
                "gap",
                r#""lost":1,"reason":"a codeChange entry of 5000000 bytes","sequence":4,"files":"follow""#,
            ),
            line(
                2,
                1,
                "filesWritten",
                &format!(
                    r#""sequence":4,"files":[{{"path":"Shapes/Square.class.st","sha256":"{hash}"}}]"#
                ),
            ),
            closed(3, 1),
            line(4, 2, "stop", ""),
        ];
        let reading = read(&text(&lines));
        assert!(reading.stopped.is_none(), "{:?}", reading.stopped);
        assert!(walk(&reading, 0).unwrap().written_after["Shapes/Square.class.st"].contains(&hash));
        assert!(is_listed_path("My.Pkg/A.class.st"));
        for bad in [
            "A.st",
            "../A.st",
            "a/b/c.st",
            "P/x.txt",
            "./A.st",
            "P/a\u{1}.st",
        ] {
            assert!(!is_listed_path(bad), "{bad}");
        }
    }

    #[test]
    fn an_evaluation_whose_epoch_advanced_alone_is_untracked() {
        let lines = vec![
            closed(1, 0),
            line(
                2,
                1,
                "evaluation",
                r#""source":"Integer primAddSelector: #x withMethod: m","handles":0,"outcome":"succeeded","since":1"#,
            ),
            line(
                3,
                1,
                "evaluation",
                r#""source":"3 + 4","handles":0,"outcome":"succeeded","since":3"#,
            ),
        ];
        let reading = read(&text(&lines));
        assert_eq!(untracked(&reading), BTreeSet::from([2]));
    }

    /// The methods that came with a class are their sender's after a restart, as those saved by themselves are,
    /// whoever defined an earlier class of the name.
    #[test]
    fn the_methods_of_a_new_class_are_their_senders() {
        let save = |seq: u64, writer: &str, methods: &str| {
            line(
                seq,
                1,
                "codeChange",
                &format!(
                    r#""change":{{"kind":"classSave","package":"Shapes","definition":"Class {{ #name : #Tag, #superclass : #ValueObject }}","comment":null,"newVersion":{},"methods":[{methods}]}},"prior":"absent","sequence":{seq},"files":[],"writer":"{writer}""#,
                    seq > 2
                ),
            )
        };
        let area = r#"{"side":"instance","source":"area ^ 1","category":null}"#;
        let new = r#"{"side":"class","source":"new ^ 1","category":null}"#;
        let lines = [
            closed(1, 0),
            save(2, "browser session 3", &format!("{area},{new}")),
            save(3, &format!("workspace {H}"), new),
        ];
        let reading = read(&text(&lines));
        assert_eq!(reading.lines.len(), 3, "{:?}", reading.stopped);
        let writers = last_writers(&reading, reading.lines.len());
        let of = |key: &str| {
            let entry = |each: &&Value| each.get("key").and_then(Value::as_str) == Some(key);
            let writer = writers.iter().find(entry)?.get("writer")?;
            writer.as_str().map(str::to_string)
        };
        let claude = Some(format!("workspace {H}"));
        let user = Some("browser session 3".to_string());
        assert_eq!(of("method Tag instance area"), user);
        assert_eq!(of("method Tag class new"), claude);
        assert_eq!(of("class Tag"), claude);
    }

    /// Slice WS-MV7 (the administrator's decision D144): a line names the Claude Code session of
    /// its workspace (`client`), which `last_writers` hands to the next start beside the writer —
    /// null where the line names none —; a client that is no client name stops the reading there.
    #[test]
    fn the_last_writers_carry_the_claude_code_session_their_lines_name() {
        let save = |seq: u64, selector: &str, rest: &str| {
            line(
                seq,
                1,
                "codeChange",
                &format!(
                    r#""change":{{"kind":"methodSave","className":"Integer","side":"instance","source":"{selector} ^ 1","category":"*Shapes"}},"prior":"absent","sequence":{seq},"files":[]{rest}"#
                ),
            )
        };
        let session = "8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10";
        let lines = vec![
            closed(1, 0),
            save(
                2,
                "mine",
                &format!(r#","writer":"workspace {H}","client":"{session}""#),
            ),
            save(3, "plain", &format!(r#","writer":"workspace {H}""#)),
            save(4, "tabs", r#","writer":"browser session 3""#),
        ];
        let reading = read(&text(&lines));
        assert_eq!(reading.lines.len(), 4, "{:?}", reading.stopped);
        let writers = last_writers(&reading, reading.lines.len());
        let of = |key: &str| {
            writers
                .iter()
                .find(|each| each.get("key").and_then(Value::as_str) == Some(key))
                .cloned()
                .expect(key)
        };
        let mine = of("method Integer instance mine");
        assert_eq!(mine.get("client").and_then(Value::as_str), Some(session));
        assert_eq!(
            mine.get("writer").and_then(Value::as_str),
            Some(format!("workspace {H}").as_str())
        );
        assert_eq!(
            of("method Integer instance plain").get("client"),
            Some(&Value::Null)
        );
        assert_eq!(
            of("method Integer instance tabs").get("client"),
            Some(&Value::Null)
        );
        for bad in [
            r#""""#,
            r#""a b""#,
            "7",
            &format!("\"{}\"", "x".repeat(129)),
        ] {
            let lines = vec![
                closed(1, 0),
                save(
                    2,
                    "bad",
                    &format!(r#","writer":"workspace {H}","client":{bad}"#),
                ),
            ];
            let reading = read(&text(&lines));
            assert_eq!(reading.lines.len(), 1, "{bad}");
            assert!(reading.stopped.is_some(), "{bad}");
        }
    }

    /// The methods that came with other instance variables (§28.3) are read with the header change, as are
    /// the names of those that only got another one. The methods
    /// are the tools' from then on: a recovery does not install an evaluation's earlier version
    /// again. A method of another shape stops the reading.
    #[test]
    fn the_methods_of_a_header_change_are_the_tools() {
        let update = |seq: u64, methods: &str| {
            line(
                seq,
                1,
                "codeChange",
                &format!(
                    r#""change":{{"kind":"classUpdate","className":"Shape","definition":"Class {{ #name : #Shape }}","comment":null{methods}}},"prior":"absent","sequence":{seq},"files":[],"writer":"workspace {H}""#
                ),
            )
        };
        let installed = |seq: u64, class: &str, selector: &str| {
            line(
                seq,
                1,
                "installed",
                &format!(
                    r#""change":{{"kind":"methodAdded","className":"{class}","side":"instance","selector":"{selector}","source":"{selector} ^ 1","category":null}}"#
                ),
            )
        };
        let lines = vec![
            closed(1, 0),
            installed(2, "Shape", "area"),
            installed(3, "Shape", "other"),
            update(
                4,
                r#","methods":[{"side":"instance","source":"area ^ width","category":null}]"#,
            ),
            update(5, ""),
            update(6, r#","renamed":{"width":"breadth"}"#),
            update(7, r#","methods":[],"renamed":{}"#),
            installed(8, "Square", "area"),
            installed(9, "Square", "other"),
            // A method of a class below comes along: that one's, and none of the changed class.
            update(
                10,
                r#","methods":[{"side":"instance","source":"other ^ width","category":null,"class":"Square"}]"#,
            ),
            closed(11, 1),
        ];
        let reading = read(&text(&lines));
        assert_eq!(reading.lines.len(), 11, "{:?}", reading.stopped);
        let state = walk(&reading, 1).expect("the unit is closed").state;
        let of = |class: &str, selector: &str| {
            let key = (
                class.to_string(),
                "instance".to_string(),
                selector.to_string(),
            );
            state.methods.get(&key)
        };
        let installed =
            |state: Option<&MethodState>| matches!(state, Some(MethodState::Installed { .. }));
        assert!(matches!(of("Shape", "area"), Some(MethodState::Tools)));
        assert!(installed(of("Shape", "other")));
        assert!(matches!(of("Square", "other"), Some(MethodState::Tools)));
        assert!(installed(of("Square", "area")));
        // Who corrected a method there is its last writer after a restart. A renaming writes none.
        let seq_of = |key: &str| {
            let writers = last_writers(&reading, reading.lines.len());
            let entry = |each: &&Value| each.get("key").and_then(Value::as_str) == Some(key);
            let seq = writers.iter().find(entry).and_then(|each| each.get("seq"));
            seq.and_then(Value::as_int)
        };
        assert_eq!(seq_of("method Shape instance area"), Some(4));
        assert_eq!(seq_of("method Shape instance other"), Some(3));
        assert_eq!(seq_of("method Square instance other"), Some(10));
        assert_eq!(seq_of("method Square instance area"), Some(8));
        assert_eq!(seq_of("class Shape"), Some(10));
        for bad in [
            r#","methods":{}"#,
            r#","methods":[{"side":"both","source":"x ^ 1"}]"#,
            r#","methods":[{"side":"class","source":"x ^ 1","base":"b"}]"#,
            r#","methods":[{"side":"class","source":"x ^ 1","class":""}]"#,
            r#","methods":[{"side":"class","source":"x ^ 1","class":1}]"#,
            r#","renamed":["width","breadth"]"#,
            r#","renamed":{"width":1}"#,
            r#","renamed":{"width":""}"#,
            r#","renamed":{"wi\u0000dth":"breadth"}"#,
        ] {
            let reading = read(&text(&[closed(1, 0), update(2, bad)]));
            assert_eq!(reading.lines.len(), 1, "{bad}");
        }
        // The methods that come with a class of their own are all of that one.
        let save = line(
            2,
            1,
            "codeChange",
            &format!(
                r#""change":{{"kind":"classSave","package":"Shapes","definition":"Class {{ #name : #Shape }}","comment":null,"newVersion":false,"methods":[{{"side":"class","source":"x ^ 1","class":"Square"}}]}},"prior":"absent","sequence":2,"files":[],"writer":"workspace {H}""#
            ),
        );
        let reading = read(&text(&[closed(1, 0), save]));
        let (_, why) = reading.stopped.expect("no class there");
        assert!(why.contains("no field \"class\""), "{why}");
    }

    /// Slice WS-K42 (ADR-035 K.4 item 3): a package's redefinition is a `packageDefinition` code
    /// change with `redefines` true, whose latest writer's kind is `packageChanged`, as is an
    /// installed `packageChanged` record's; a definition without the key stays `packageDefined`,
    /// and `redefines` other than true stops the reading there.
    #[test]
    fn a_packages_redefinition_is_its_latest_change() {
        let package = |seq: u64, name: &str, rest: &str| {
            line(
                seq,
                1,
                "codeChange",
                &format!(
                    r#""change":{{"kind":"packageDefinition","name":"{name}","requires":["Kernel-Objects"],"comment":"c"{rest}}},"prior":"absent","sequence":{seq},"files":[],"writer":"workspace {H}""#
                ),
            )
        };
        let lines = vec![
            closed(1, 0),
            package(2, "Shapes", ""),
            package(3, "Shapes", r#","redefines":true"#),
            package(4, "Defined", ""),
            line(
                5,
                1,
                "installed",
                r#""change":{"kind":"packageChanged","className":"Other","side":null,"selector":null}"#,
            ),
        ];
        let reading = read(&text(&lines));
        assert_eq!(reading.lines.len(), 5, "{:?}", reading.stopped);
        let writers = last_writers(&reading, reading.lines.len());
        let kind_of = |key: &str| {
            writers
                .iter()
                .find(|each| each.get("key").and_then(Value::as_str) == Some(key))
                .and_then(|each| each.get("kind").and_then(Value::as_str))
                .map(str::to_string)
        };
        assert_eq!(kind_of("package Shapes").as_deref(), Some("packageChanged"));
        assert_eq!(
            kind_of("package Defined").as_deref(),
            Some("packageDefined")
        );
        assert_eq!(kind_of("package Other").as_deref(), Some("packageChanged"));
        for bad in [r#","redefines":false"#, r#","redefines":"yes""#] {
            let lines = vec![closed(1, 0), package(2, "Shapes", bad)];
            let reading = read(&text(&lines));
            assert_eq!(reading.lines.len(), 1, "{bad}");
            assert!(reading.stopped.is_some(), "{bad}");
        }
    }
}
