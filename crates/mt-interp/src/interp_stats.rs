//! The measuring build `interp-stats` (the engine plan's step J0, the administrator's decision
//! D163; slice WS-J0A; never shipped): the counts beside which J0 divides an average interpreter
//! step's time among dispatch, sends, returns, barriers and access checks, primitives,
//! allocation, polls and the method cache (`crates/mt-conformance/benches/RESULTS.md`, "Where the
//! interpreter's time goes (J0; WS-J0A)").
//!
//! # What counts
//!
//! - **The events** of `mt_heap::interp_stats::Counter`: bytecodes and native steps; the special
//!   selectors' fast paths and fallbacks; sends — those of a `send` or `superSend` bytecode and
//!   every send that reaches `Interpreter::send_at` —, the method cache's hits and misses,
//!   `doesNotUnderstand:`; method and block activations, local returns and unwinds; primitive
//!   calls, failures and parks; contexts materialised and closures created; the objects and
//!   words allocated and the store site's calls (ADR-033 B.1), both counted in `mt-heap`; the
//!   attention polls, the safepoints' cancellation checks and the quanta; the step's locates of
//!   its frame's bytecodes object (`fetch::CodePlaces`' misses; slice WS-T0); and the barrier's
//!   accesses an instruction makes itself (instance variables, globals).
//! - **The bytecodes by opcode** (`bytecode`), by their mnemonic.
//! - **The primitives by name** (`primitive`): calls, failures (the body ran instead).
//! - **The send sites** (`site`): every `send`, `superSend` and special-selector fallback by its
//!   site — the identity hash of the frame's bytecodes object (`H1`, given at its allocation, so
//!   the same wherever a collection moves it) and the instruction's `pc` — and the receiver's
//!   class index. Per site the distinct classes (up to [`SITE_CLASSES`]), the sends, and two
//!   simulated inline caches: a monomorphic one (the last class seen hits) and a polymorphic one of
//!   [`PIC_ENTRIES`] entries filled in order (a class among them hits; a miss adds the class while
//!   there is room). The report gives the sites and their sends by degree (1, 2, 3–4, 5–8, more)
//!   and both caches' hits. Two sites whose bytecodes share an identity hash would be merged; the
//!   hash's 32 bits make that rare enough for a census.
//! - **The access barrier's checks** (ADR-002): the feature turns on `mt-authority/barrier-stats`,
//!   whose counters the report copies (`barrier`), every dispatch one of `value_read`,
//!   `value_write`, `runtime`, `region0_read`, `region0_write`, `probe_read`, `probe_write`.
//!
//! # The report
//!
//! [`report_from_env`], which `manytalk`'s `main` calls as its command returns, writes one JSON
//! object on one line — the command line, the counters, the barrier's counters, the opcodes, the
//! primitives and the sites' summary — to standard error when `MANYTALK_INTERP_STATS` is `1` or
//! `stderr`, appended to the file it names otherwise, nothing when it is unset. **Timing is never
//! read from this build**: every hook is an atomic add, the sites' table takes a lock per send.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use mt_bytecode::Opcode;
use mt_core::Oop;
use mt_heap::Heap;

pub use mt_heap::interp_stats::{COUNTERS, Counter, NAMES, add, count, totals};

/// Opcodes: one counter per byte value.
const OPCODES: usize = 256;

/// Primitives: one counter per primitive id below this many (the registry holds fewer).
const PRIMITIVES: usize = 4096;

/// The distinct receiver classes a site remembers; a site that met more is "more than 8".
pub const SITE_CLASSES: usize = 8;

/// The entries of the simulated polymorphic inline cache.
pub const PIC_ENTRIES: usize = 4;

static OPCODE_COUNTS: [AtomicU64; OPCODES] = [const { AtomicU64::new(0) }; OPCODES];
static PRIMITIVE_CALLS: [AtomicU64; PRIMITIVES] = [const { AtomicU64::new(0) }; PRIMITIVES];
static PRIMITIVE_FAILURES: [AtomicU64; PRIMITIVES] = [const { AtomicU64::new(0) }; PRIMITIVES];
static PRIMITIVE_NAMES: Mutex<Vec<Option<&'static str>>> = Mutex::new(Vec::new());

/// One send site's record.
#[derive(Clone, Debug, Default)]
struct Site {
    /// The distinct classes met, in the order met (the first [`SITE_CLASSES`]).
    classes: Vec<u32>,
    /// Whether a class beyond those was met.
    overflow: bool,
    /// Sends from the site.
    sends: u64,
    /// The monomorphic cache's class: the last class met.
    last: Option<u32>,
    /// Sends the monomorphic cache answered.
    mono_hits: u64,
    /// The polymorphic cache's entries.
    pic: Vec<u32>,
    /// Sends the polymorphic cache answered.
    pic_hits: u64,
}

static SITES: Mutex<Option<HashMap<u64, Site>>> = Mutex::new(None);

/// A bytecode of opcode `op` executed.
#[inline]
pub(crate) fn bytecode(op: Opcode) {
    count(Counter::Bytecodes);
    OPCODE_COUNTS[op as u8 as usize].fetch_add(1, Ordering::Relaxed);
}

/// Primitive `id` (named `name`) called by a send.
pub(crate) fn primitive(id: u16, name: &'static str) {
    count(Counter::PrimitiveCalls);
    let k = usize::from(id);
    if k >= PRIMITIVES {
        return;
    }
    if PRIMITIVE_CALLS[k].fetch_add(1, Ordering::Relaxed) == 0 {
        let mut names = PRIMITIVE_NAMES.lock().unwrap_or_else(|e| e.into_inner());
        if names.len() <= k {
            names.resize(k + 1, None);
        }
        names[k] = Some(name);
    }
}

/// Primitive `id` failed: the method's body runs.
pub(crate) fn primitive_failed(id: u16) {
    count(Counter::PrimitiveFailures);
    if let Some(c) = PRIMITIVE_FAILURES.get(usize::from(id)) {
        c.fetch_add(1, Ordering::Relaxed);
    }
}

/// A send from the instruction at `pc` of the frame running `bytecodes`, to `receiver`.
pub(crate) fn site(heap: &Heap, bytecodes: Oop, pc: usize, receiver: Oop) {
    let hash = if bytecodes.is_reference() {
        heap.ident_hash_inline(bytecodes)
    } else {
        0
    };
    let key = (u64::from(hash) << 32) | (pc as u64 & 0xFFFF_FFFF);
    // The class index, `0` for a receiver without one (a deferred reference, null).
    let class = heap.class_index_of(receiver).map_or(0, |c| c.get());
    let mut sites = SITES.lock().unwrap_or_else(|e| e.into_inner());
    let site = sites
        .get_or_insert_with(HashMap::new)
        .entry(key)
        .or_default();
    site.sends += 1;
    if !site.classes.contains(&class) {
        if site.classes.len() < SITE_CLASSES {
            site.classes.push(class);
        } else {
            site.overflow = true;
        }
    }
    if site.last == Some(class) {
        site.mono_hits += 1;
    }
    site.last = Some(class);
    if site.pic.contains(&class) {
        site.pic_hits += 1;
    } else if site.pic.len() < PIC_ENTRIES {
        site.pic.push(class);
    }
}

/// Escapes `text` for a JSON string.
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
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
    out
}

/// `{"name": value, …}` of `pairs`.
fn json_object<'a>(pairs: impl Iterator<Item = (&'a str, u64)>) -> String {
    let fields: Vec<String> = pairs
        .map(|(name, value)| format!("{}:{value}", json_string(name)))
        .collect();
    format!("{{{}}}", fields.join(","))
}

/// The sites' summary: per degree (`1`, `2`, `3-4`, `5-8`, `more`) the sites and their sends, and
/// the simulated caches' hits.
fn sites_summary() -> String {
    let sites = SITES.lock().unwrap_or_else(|e| e.into_inner());
    let labels = ["1", "2", "3-4", "5-8", "more"];
    let mut by_degree = [(0u64, 0u64); 5];
    let (mut sends, mut mono, mut pic) = (0u64, 0u64, 0u64);
    if let Some(sites) = sites.as_ref() {
        for site in sites.values() {
            let degree = match (site.overflow, site.classes.len()) {
                (true, _) => 4,
                (false, 0..=1) => 0,
                (false, 2) => 1,
                (false, 3..=4) => 2,
                (false, _) => 3,
            };
            by_degree[degree].0 += 1;
            by_degree[degree].1 += site.sends;
            sends += site.sends;
            mono += site.mono_hits;
            pic += site.pic_hits;
        }
    }
    let degrees: Vec<String> = labels
        .iter()
        .zip(by_degree)
        .map(|(label, (n, s))| format!("{}:{{\"sites\":{n},\"sends\":{s}}}", json_string(label)))
        .collect();
    format!(
        "{{\"sends\":{sends},\"mono_hits\":{mono},\"pic_hits\":{pic},\"pic_entries\":{PIC_ENTRIES},\"by_degree\":{{{}}}}}",
        degrees.join(",")
    )
}

/// The report: one JSON object, the command line `label` first.
pub fn report(label: &str) -> String {
    let counters = totals();
    let counters = json_object(NAMES.iter().copied().zip(counters));
    let barrier = mt_authority::barrier_stats::totals();
    let barrier = json_object(
        mt_authority::barrier_stats::NAMES
            .iter()
            .copied()
            .zip(barrier),
    );
    let opcodes = json_object((0..OPCODES).filter_map(|k| {
        let n = OPCODE_COUNTS[k].load(Ordering::Relaxed);
        let op = Opcode::from_byte(k as u8)?;
        (n > 0).then_some((op.mnemonic(), n))
    }));
    let names = PRIMITIVE_NAMES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let primitives: Vec<String> = names
        .iter()
        .enumerate()
        .filter_map(|(k, name)| {
            let name = (*name)?;
            let calls = PRIMITIVE_CALLS[k].load(Ordering::Relaxed);
            let failures = PRIMITIVE_FAILURES[k].load(Ordering::Relaxed);
            Some(format!(
                "{}:{{\"calls\":{calls},\"failures\":{failures}}}",
                json_string(name)
            ))
        })
        .collect();
    format!(
        "{{\"interp_stats\":1,\"command\":{},\"counters\":{counters},\"barrier\":{barrier},\"opcodes\":{opcodes},\"primitives\":{{{}}},\"sites\":{}}}\n",
        json_string(label),
        primitives.join(","),
        sites_summary()
    )
}

/// Writes [`report`] where `MANYTALK_INTERP_STATS` says: `1` or `stderr` standard error, any
/// other value a file it is appended to; nothing when unset.
pub fn report_from_env(label: &str) {
    use std::io::Write as _;
    let Some(target) = std::env::var_os("MANYTALK_INTERP_STATS") else {
        return;
    };
    let text = report(label);
    let target = target.to_string_lossy();
    if target == "1" || target == "stderr" {
        eprint!("{text}");
    } else if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(target.as_ref())
    {
        let _ = file.write_all(text.as_bytes());
    } else {
        eprintln!("interp-stats: cannot append to {target}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_is_escaped_for_json() {
        assert_eq!(json_string("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
        assert_eq!(
            json_object([("x", 1), ("y", 2)].into_iter()),
            "{\"x\":1,\"y\":2}"
        );
    }

    #[test]
    fn the_report_is_one_line_of_json_with_every_part() {
        // The last id the table counts, which no registry reaches, so that no earlier call in
        // this process (another test's) named it first.
        let id = (PRIMITIVES - 1) as u16;
        bytecode(Opcode::PushSelf);
        primitive(id, "primitiveForTheTest");
        primitive_failed(id);
        let text = report("run --eval 3");
        assert!(text.ends_with('\n') && text.matches('\n').count() == 1);
        for part in [
            "\"command\":\"run --eval 3\"",
            "\"counters\":{",
            "\"bytecodes\":",
            "\"barrier\":{",
            "\"opcodes\":{",
            "\"pushSelf\":",
            "\"primitiveForTheTest\":{\"calls\":",
            "\"sites\":{",
        ] {
            assert!(text.contains(part), "{part} missing from {text}");
        }
    }
}
