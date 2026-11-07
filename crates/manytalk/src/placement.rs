//! The measuring feature `placement` (ADR-025's amendment "placement", H.4 and H.5; slice WS-P3.7;
//! never shipped): run options that move the data and the stack of one `manytalk` process, read once
//! from `MT_PLACEMENT`, and a report of what the run found, one line as the command returns.
//!
//! # The options (`MT_PLACEMENT`)
//!
//! Comma-separated fields, written at a fixed width by the study's tools so that every
//! configuration's environment has one size (ADR-021 E.2's trap; V6's filler):
//! `shift=00,offset=none,pad=0000`, every field's default, is a set's default.
//!
//! - `shift=K`, the virtual layout: the image is opened at `HeapConfig::default().base` plus 8 × K
//!   bytes ([`open_image`]), which resamples the method cache's slots — it indexes by the selector's
//!   virtual address — and nothing else (Found 1): K = 0, 1, 2, 3, 5 and 8 words are one pattern on
//!   every machine.
//! - `offset=B` (or `none`), the real placement: each semispace's words begin B bytes past a 2 MiB
//!   boundary (`mt_heap::Heap::set_placement_offset`; on Windows the platform crate's reservation), which
//!   changes the hardware's view and nothing the cache sees; `none` keeps the system's own
//!   placement (Found 2).
//! - `pad=P`, the stack: on each thread that runs an executor — worker 0 on the main thread under
//!   either executor, each spawned worker — the run loop is entered P bytes deeper, through frames of
//!   one size recursed until the depth is reached ([`Executor`]; stable Rust has no `alloca`): the
//!   interpreter's frames move against all else — the session and the `Interpreter` above the entry,
//!   the heap and the code — the same way on every system.
//!
//! Neither option adds work to a word access or a send: the base and the offset are set once, when
//! the heap is made, and the pad once per entry of an executor's loop.
//!
//! # The report (`MANYTALK_PLACEMENT_REPORT`)
//!
//! As `barrier-stats` and `level0-stats` report: `1` or `stderr` prints the line to standard error
//! as the command returns, any other value names a file it is appended to. The line,
//! `placement: key=value … -- <command line>`, holds the options as read, the image's virtual base,
//! the collections, the two semispaces' real addresses, two hot functions' addresses, the page size,
//! and per worker (`w0.…`, `w1.…`): the method cache's hits, misses, evictions and clears
//! (`mt_interp::send::placement`), the executor's entries, and at the first entry the stack pointer
//! (`sp`), where the run loop was entered (`run`), the pad's depth reached and its frames and frame
//! size, the `Interpreter`'s address and the cache's entries'. Every address is hexadecimal; within
//! its page it is `address % page`. Under `MT_CACHE_SIMS=on` (ADR-026 B.5, B.6 item 5; slice
//! WS-P4.1) each worker's field `w0.sims` adds B.5's simulated caches, `NAME:HITS/MISSES/EVICTIONS`
//! each, comma-separated (`mt_interp::send::placement`), and `w0.unhashed` the lookups whose
//! selector's identity hash was not read; the image's heap is attached for that as it opens.
//!
//! # Why the shadows
//!
//! The default build is S's byte for byte (ADR-025 H.7's D.1): `session.rs` names [`Executor`] and
//! [`open_image`] through imports at the end of the file, which the feature points here and the
//! default build at `mt_interp` and `mt_boot`, so that no line of the default build moves (a panic's
//! location carries its line).

use std::collections::BTreeMap;
use std::io::Write;
use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

#[cfg(not(windows))]
use mt_boot::open_image_bytes;
#[cfg(windows)]
use mt_boot::open_image_bytes_with;
use mt_boot::{InspectError, OpenedImage};
use mt_core::Pid;
use mt_heap::{Heap, HeapConfig};
use mt_interp::send::placement::{CacheCounts, SimReport, attach_heap, hot_functions};
use mt_interp::{Interpreter, Run};

/// The environment variable the options are read from.
pub const OPTIONS: &str = "MT_PLACEMENT";

/// The environment variable that names where the report goes.
pub const REPORT: &str = "MANYTALK_PLACEMENT_REPORT";

/// The run options of one process ([module documentation](self)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placement {
    /// The virtual layout: the image opened 8 × `shift` bytes above the default base.
    pub shift: u64,
    /// The real placement: each semispace `offset` bytes past a 2 MiB boundary; `None` keeps the
    /// system's own placement.
    pub offset: Option<usize>,
    /// The stack: the run loop entered `pad` bytes deeper.
    pub pad: usize,
}

impl Placement {
    /// The options of `text` (`shift=K,offset=B|none,pad=P`, any field omitted at its default, an
    /// empty text all defaults); a field it does not know, a value that is not a number, or an
    /// offset that is no multiple of 8 below 2 MiB is an error.
    pub fn parse(text: &str) -> Result<Placement, String> {
        let mut placement = Placement::default();
        for field in text.split(',').map(str::trim).filter(|f| !f.is_empty()) {
            let (key, value) = field
                .split_once('=')
                .ok_or_else(|| format!("{OPTIONS}: `{field}` is no key=value field"))?;
            let number = |what: &str| {
                value.parse::<u64>().map_err(|_| {
                    format!("{OPTIONS}: {what} takes a number of bytes, not `{value}`")
                })
            };
            match key {
                "shift" => placement.shift = number("shift (words)")?,
                "offset" if value == "none" => placement.offset = None,
                "offset" => {
                    let b = number("offset")? as usize;
                    if !b.is_multiple_of(8) || b >= mt_heap::Heap::PLACEMENT_BOUNDARY {
                        return Err(format!(
                            "{OPTIONS}: offset is a multiple of 8 below 2 MiB, not {b}"
                        ));
                    }
                    placement.offset = Some(b);
                }
                "pad" => placement.pad = number("pad")? as usize,
                _ => {
                    return Err(format!(
                        "{OPTIONS}: no field `{key}` (shift, offset and pad)"
                    ));
                }
            }
        }
        if placement.shift > 1 << 20 || placement.pad > 1 << 20 {
            return Err(format!("{OPTIONS}: shift and pad stay below 2^20"));
        }
        Ok(placement)
    }

    /// The options at the fixed width the study's tools write (`shift=03,offset=0016,pad=0128`).
    pub fn render(&self) -> String {
        let offset = self
            .offset
            .map_or_else(|| "none".to_string(), |b| format!("{b:04}"));
        format!(
            "shift={:02},offset={offset},pad={:04}",
            self.shift, self.pad
        )
    }
}

/// The options, read from [`OPTIONS`] once (the first ask).
pub fn options() -> &'static Result<Placement, String> {
    static OPTIONS_READ: OnceLock<Result<Placement, String>> = OnceLock::new();
    OPTIONS_READ.get_or_init(|| match std::env::var(OPTIONS) {
        Ok(text) => Placement::parse(&text),
        Err(std::env::VarError::NotPresent) => Ok(Placement::default()),
        Err(error) => Err(format!("{OPTIONS}: {error}")),
    })
}

/// `mt_boot::open_image` in the measuring build: the options read, the heap's offset set before the
/// heap is made, and the image opened at the default base plus 8 × `shift` bytes, where the loader
/// relocates it (`Heap::load_with`: any base that is a non-zero multiple of 8). Malformed options
/// fail the open, so that no run measures what it was not asked to.
#[cfg(not(windows))]
pub fn open_image(path: &Path) -> Result<OpenedImage, InspectError> {
    let refused = |message: String| InspectError::Io {
        path: path.to_path_buf(),
        message: format!("{message} (the measuring build `placement`)"),
    };
    let placement = (*options()).clone().map_err(refused)?;
    mt_heap::Heap::set_placement_offset(placement.offset).map_err(refused)?;
    let bytes = std::fs::read(path).map_err(|e| InspectError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    let base = HeapConfig::default().base + 8 * placement.shift;
    let opened = open_image_bytes(&bytes, base)?;
    // The simulations' identity index reads the selectors' hashes from this heap (ADR-026 B.5).
    attach_heap(std::sync::Arc::clone(opened.heap.shared()));
    let mut record = lock();
    record.base = Some(base);
    record.spaces = Some(opened.heap.shared().placement_addresses());
    Ok(opened)
}

/// `mt_boot::open_image_with` in the measuring build on Windows (ADR-027 B.2; the resolution of
/// `measure/n3.1-d`, WS-N3.1's): as `open_image` elsewhere, the image opened into the heap
/// `config` describes at its base plus 8 × `shift` bytes (`Heap::load_configured`). With
/// `config`'s `zeroed_semispaces` (D62) the semispaces are the switch's zeroed allocations, lent
/// from their allocation's start, the offset there left out.
#[cfg(windows)]
pub fn open_image_with(path: &Path, config: HeapConfig) -> Result<OpenedImage, InspectError> {
    let refused = |message: String| InspectError::Io {
        path: path.to_path_buf(),
        message: format!("{message} (the measuring build `placement`)"),
    };
    let placement = (*options()).clone().map_err(refused)?;
    mt_heap::Heap::set_placement_offset(placement.offset).map_err(refused)?;
    let bytes = std::fs::read(path).map_err(|e| InspectError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    let base = config.base + 8 * placement.shift;
    let opened = open_image_bytes_with(&bytes, HeapConfig { base, ..config })?;
    // The simulations' identity index reads the selectors' hashes from this heap (ADR-026 B.5).
    attach_heap(std::sync::Arc::clone(opened.heap.shared()));
    let mut record = lock();
    record.base = Some(base);
    record.spaces = Some(opened.heap.shared().placement_addresses());
    Ok(opened)
}

/// The executor of the measuring build: `mt_interp::Executor` itself (`Deref`) but for the loops'
/// entries — [`run_until`](Self::run_until), [`run_all`](Self::run_all),
/// [`run_all_until`](Self::run_all_until) and [`run_worker`](Self::run_worker) —, each entered
/// `pad` bytes deeper and recorded for the report.
pub struct Executor<'vm> {
    inner: mt_interp::Executor<'vm>,
}

impl<'vm> Executor<'vm> {
    /// `mt_interp::Executor::new`.
    pub fn new(interp: &'vm mut Interpreter, heap: &'vm mut Heap) -> Executor<'vm> {
        Executor {
            inner: mt_interp::Executor::new(interp, heap),
        }
    }

    /// `mt_interp::Executor::pool_worker`.
    pub fn pool_worker(interp: &'vm mut Interpreter, heap: &'vm mut Heap) -> Executor<'vm> {
        Executor {
            inner: mt_interp::Executor::pool_worker(interp, heap),
        }
    }

    /// `mt_interp::Executor::run_until`, entered `pad` bytes deeper.
    pub fn run_until(
        &mut self,
        target: Pid,
        budget: Option<u64>,
        deadline: Option<Instant>,
    ) -> Run {
        self.entered(|inner| inner.run_until(target, budget, deadline))
    }

    /// `mt_interp::Executor::run_all`, entered `pad` bytes deeper.
    pub fn run_all(&mut self, budget: Option<u64>) -> Run {
        self.entered(|inner| inner.run_all(budget))
    }

    /// `mt_interp::Executor::run_all_until`, entered `pad` bytes deeper.
    pub fn run_all_until(&mut self, budget: Option<u64>, deadline: Option<Instant>) -> Run {
        self.entered(|inner| inner.run_all_until(budget, deadline))
    }

    /// `mt_interp::Executor::run_worker`, entered `pad` bytes deeper; the worker's counts recorded
    /// when it stops.
    pub fn run_worker(&mut self) {
        self.entered(|inner| inner.run_worker());
    }

    /// Runs `f` on the inner executor with the stack `pad` bytes deeper, then records the entry —
    /// its addresses at the worker's first, the counts at every one.
    fn entered<R>(&mut self, f: impl FnOnce(&mut mt_interp::Executor<'vm>) -> R) -> R {
        let pad = options().as_ref().map_or(0, |p| p.pad);
        let interp = std::ptr::from_ref::<Interpreter>(self.inner.interp) as usize;
        let inner = &mut self.inner;
        let (result, descent) = padded(pad, || f(inner));
        let worker = self.inner.heap.worker().0;
        let counts = self.inner.interp.placement_cache_counts();
        let sims = self.inner.interp.placement_cache_sims();
        let collections = self.inner.heap.shared().collections();
        let mut record = lock();
        record.collections = record.collections.max(collections);
        let entry = record.workers.entry(worker).or_default();
        entry.entries += 1;
        entry.counts = counts;
        entry.sims = sims;
        entry.first.get_or_insert(First { descent, interp });
        result
    }
}

impl<'vm> Deref for Executor<'vm> {
    type Target = mt_interp::Executor<'vm>;

    fn deref(&self) -> &mt_interp::Executor<'vm> {
        &self.inner
    }
}

impl DerefMut for Executor<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

/// Where an entry ran its loop: the stack pointer at the entry (`top`, a local's address), the
/// pad's first frame (`first`), the frame that entered the loop (`run`), the frames below the first
/// and their size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Descent {
    /// A local's address at the entry: the stack pointer there, within a few words.
    pub top: usize,
    /// The pad's first frame's local: pad 0 enters the loop from it.
    pub first: usize,
    /// The local of the frame that entered the loop.
    pub run: usize,
    /// The frames below the first.
    pub frames: usize,
    /// One frame's size, read back from two of them (0 below two).
    pub frame: usize,
}

impl Descent {
    /// The pad reached: `first − run`, within a frame of the pad asked.
    pub fn reached(&self) -> usize {
        self.first.saturating_sub(self.run)
    }

    /// The distance from the entry to the frame that entered the loop: `top − run`.
    pub fn depth(&self) -> usize {
        self.top.saturating_sub(self.run)
    }
}

/// Runs `f` from frames of one size recursed until they reach `pad` bytes below the first of them,
/// and answers its result and the descent. Every pad, 0 among them, enters the loop the same way —
/// from the deepest frame, through a call `f` is not inlined into —, so that the pads differ in
/// their depth alone.
fn padded<R>(pad: usize, f: impl FnOnce() -> R) -> (R, Descent) {
    let marker = 0u8;
    let top = std::hint::black_box(&marker) as *const u8 as usize;
    let mut f = Some(f);
    let mut out = None;
    let mut descent = Descent {
        top,
        ..Descent::default()
    };
    descend(pad, 0, 0, 0, &mut |run, first, frames, frame| {
        descent.run = run;
        descent.first = first;
        descent.frames = frames;
        descent.frame = frame;
        if let Some(f) = f.take() {
            out = Some(f());
        }
    });
    (out.expect("the deepest frame ran the loop"), descent)
}

/// One frame of the pad: deeper while this frame lies less than `pad` bytes below the first
/// (`first`, 0 at the first), then `call` with this frame's address, the first's, the frames below
/// the first and a frame's size. The array keeps the frame's size fixed and, read after the call,
/// keeps the call from becoming a jump.
#[inline(never)]
fn descend(
    pad: usize,
    first: usize,
    level: usize,
    previous: usize,
    call: &mut dyn FnMut(usize, usize, usize, usize),
) {
    let frame = [0u8; 16];
    let here = std::hint::black_box(&frame).as_ptr() as usize;
    let first = if level == 0 { here } else { first };
    let size = if level == 0 {
        0
    } else {
        previous.saturating_sub(here)
    };
    if first.saturating_sub(here) >= pad {
        call(here, first, level, size);
    } else {
        descend(pad, first, level + 1, here, call);
    }
    std::hint::black_box(&frame);
}

/// A worker's first entry: its descent and its interpreter's address.
#[derive(Clone, Copy, Debug, Default)]
struct First {
    descent: Descent,
    interp: usize,
}

/// A worker's entries: how many, the first's addresses, the latest counts and simulations.
#[derive(Clone, Debug, Default)]
struct WorkerRecord {
    entries: u64,
    first: Option<First>,
    counts: CacheCounts,
    sims: Option<SimReport>,
}

/// What the run found, for the report.
#[derive(Debug, Default)]
struct Record {
    base: Option<u64>,
    spaces: Option<[(u64, usize, usize); 2]>,
    collections: u64,
    workers: BTreeMap<u32, WorkerRecord>,
}

fn lock() -> std::sync::MutexGuard<'static, Record> {
    static RECORD: Mutex<Record> = Mutex::new(Record {
        base: None,
        spaces: None,
        collections: 0,
        workers: BTreeMap::new(),
    });
    RECORD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The page size the report's offsets are read against: 16 KiB on Apple's ARM64, 4 KiB elsewhere.
fn page() -> usize {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        16 << 10
    } else {
        4 << 10
    }
}

/// The report's line for `label` ([module documentation](self)).
pub fn report_line(label: &str) -> String {
    let record = lock();
    let mut fields = Vec::new();
    match options() {
        Ok(p) => {
            fields.push(format!("options={}", p.render()));
        }
        Err(e) => fields.push(format!("options=error({})", e.replace(' ', "_"))),
    }
    if let Some(base) = record.base {
        fields.push(format!("base={base:#x}"));
    }
    fields.push(format!("collections={}", record.collections));
    if let Some(spaces) = record.spaces {
        for (k, space) in spaces.iter().enumerate() {
            fields.push(format!("space{k}={:#x}", space.1));
        }
    }
    for (name, address) in hot_functions() {
        fields.push(format!("{name}={address:#x}"));
    }
    fields.push(format!("page={}", page()));
    fields.push(format!("workers={}", record.workers.len()));
    for (worker, w) in &record.workers {
        let c = &w.counts;
        fields.push(format!(
            "w{worker}.hits={} w{worker}.misses={} w{worker}.evictions={} w{worker}.clears={} w{worker}.entries={} w{worker}.cache={:#x}",
            c.hits, c.misses, c.evictions, c.clears, w.entries, c.entries
        ));
        if let Some(sims) = &w.sims {
            fields.push(format!(
                "w{worker}.sims={} w{worker}.unhashed={}",
                sims.rendered(),
                sims.unhashed
            ));
        }
        if let Some(first) = w.first {
            let d = first.descent;
            fields.push(format!(
                "w{worker}.sp={:#x} w{worker}.run={:#x} w{worker}.depth={} w{worker}.pad={} w{worker}.frames={} w{worker}.frame={} w{worker}.interp={:#x}",
                d.top,
                d.run,
                d.depth(),
                d.reached(),
                d.frames,
                d.frame,
                first.interp
            ));
        }
    }
    format!("placement: {} -- {label}\n", fields.join(" "))
}

/// Reports the run when [`REPORT`] names where: `1` or `stderr` standard error, else a file the
/// line is appended to.
pub fn report_from_env(label: &str) {
    let Some(target) = std::env::var_os(REPORT) else {
        return;
    };
    let line = report_line(label);
    if target == "1" || target == "stderr" {
        err!("{line}");
        return;
    }
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&target)
        .and_then(|mut file| file.write_all(line.as_bytes()));
    if let Err(e) = written {
        errln!(
            "placement: cannot append to {}: {e}",
            Path::new(&target).display()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_parse_at_any_width_and_render_at_one() {
        let zero = Placement::parse("").unwrap();
        assert_eq!(zero, Placement::default());
        assert_eq!(zero.render(), "shift=00,offset=none,pad=0000");
        let p = Placement::parse("shift=03,offset=0016,pad=0128").unwrap();
        assert_eq!(
            p,
            Placement {
                shift: 3,
                offset: Some(16),
                pad: 128
            }
        );
        assert_eq!(p.render(), "shift=03,offset=0016,pad=0128");
        assert_eq!(
            Placement::parse("pad=3968").unwrap().render(),
            "shift=00,offset=none,pad=3968"
        );
        assert_eq!(Placement::parse("offset=0").unwrap().offset, Some(0));
        assert_eq!(Placement::parse("offset=none").unwrap().offset, None);
        for bad in ["shift", "depth=1", "pad=x", "offset=12", "offset=2097152"] {
            assert!(Placement::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_pad_enters_the_loop_that_much_deeper_within_a_frame() {
        let (value, flat) = padded(0, || 7);
        assert_eq!((value, flat.reached(), flat.frames), (7, 0, 0));
        assert!(flat.depth() > 0, "the first frame lies below the entry");
        let mut frame = 0;
        for pad in [128usize, 1000, 3968] {
            let (value, d) = padded(pad, || pad + 1);
            assert_eq!(value, pad + 1);
            // A frame is 48 bytes in a release build here and some 270 in a debug build, so a
            // small pad may be reached in one.
            assert!(d.frames >= 1 && d.reached() >= pad, "{pad}: {d:?}");
            assert!(
                d.frames >= 2 || d.frame >= pad,
                "one frame only when it spans the pad: {d:?}"
            );
            assert!(d.frame >= 16, "a frame holds its array: {d:?}");
            assert!(d.reached() < pad + d.frame, "within a frame: {d:?}");
            assert_eq!(d.reached(), d.frames * d.frame, "frames of one size: {d:?}");
            assert!(frame == 0 || frame == d.frame, "one size at every pad");
            frame = d.frame;
        }
    }
}
