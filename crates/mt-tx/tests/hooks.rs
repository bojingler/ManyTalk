//! The transaction hooks' bodies (`mt_tx::export`; ADR-019 L.3–L.7, slice WS-X1.1) over the kernel
//! image built from `corpus/`: the reservation's reuse rule — the reservation held is reused by an
//! entry of the same receiving domain, which allocates nothing, and one of another domain is
//! replaced; it takes no non-resumable record (L.5, L.7) —, the delivery under exhaustion, which
//! fills the reserved instance without allocating and spends the reservation (§27.6.4), through
//! the executor an abort whose Reporting allocations fail one after the other — every run ends
//! with the rollback complete and the reserved `TransactionFailure`, `ResourceExhausted` before
//! effect when the entry's reservation is the one that fails, until the typed reconstruction, and
//! no collection clears a reference into the discarded chunks (B.7) —, and an export that answers
//! a retry (L.3, B.6: a read through the attempt's mode that cannot be made consistent), which
//! retries the attempt through WS-T1.2's transition, the next attempt's export delivering. The
//! image is built once per test binary.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use mt_authority::tm::Conflict;
use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::layout::transaction_failure as tf;
use mt_core::{AllocationClass, Oop, Tag};
use mt_facilities::failure::{Reason, minimal_failure};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::{
    Arming, CompletionFailure, Executor, Export, Interpreter, PrimitiveRegistry, ReservationSite,
    Run, TxHooks, ValueSemantics, VmError,
};
use mt_process::{Failed, Process};
use mt_sched::{Mode, Scheduler};
use mt_tx::{export, transfer};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

/// The registry `manytalk` assembles: the kernel table, the facilities, the transactions'.
fn registry() -> PrimitiveRegistry {
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ])
}

fn image_bytes() -> &'static [u8] {
    IMAGE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
        let options = BootOptions {
            primitive_effects: registry()
                .table()
                .into_iter()
                .map(|(name, effect)| (name.to_string(), effect))
                .collect(),
            ..BootOptions::default()
        };
        let plan = plan_corpus(&root, &options).expect("the corpus plans");
        let (bytes, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new()))
            .expect("the corpus lowers into an image");
        bytes
    })
}

struct Semantics(Arc<Values>);

impl ValueSemantics for Semantics {
    fn semantic_equal(
        &self,
        heap: &Heap,
        a: Oop,
        b: Oop,
    ) -> Result<bool, mt_values::ComparisonExhausted> {
        self.0.semantic_equal(heap, a, b)
    }

    fn semantic_hash(&self, heap: &Heap, value: Oop) -> u32 {
        self.0.semantic_hash(heap, value)
    }

    fn complete(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        self.0
            .complete(heap, value)
            .map_err(|_| CompletionFailure::Invalid)
    }

    fn complete_bytes(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        self.0
            .complete_bytes(heap, value)
            .map_err(|_| CompletionFailure::Invalid)
    }
}

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
}

impl Session {
    /// A session over the image wired as `manytalk` wires it: the registry, the facilities and the
    /// transaction hooks, the reference executor's scheduler.
    fn open(seed: u64) -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed }).with_quantum(64));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        mt_tx::install(&mut interp);
        interp.set_scheduler(sched);
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        interp
            .restore_actors(&heap, &persisted)
            .expect("the image's actors restore");
        Session {
            heap,
            interp,
            values,
        }
    }

    /// Compiles `source`, admits a process running it on `nil` and runs it to its end.
    fn eval(&mut self, source: &str) -> Run {
        let effects = registry()
            .table()
            .into_iter()
            .map(|(name, effect)| (name.to_string(), effect))
            .collect();
        let receiver = self.interp.nil();
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            source,
            receiver,
            None,
            &effects,
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        // `nil` read after the compilation, which may collect.
        let nil = self.interp.nil();
        let process = self
            .interp
            .spawn(&mut self.heap, nil, method, &[])
            .expect("spawn");
        let mut executor = Executor::new(&mut self.interp, &mut self.heap);
        let pid = executor.admit(process).expect("admitted");
        executor.run_until(pid, Some(50_000_000), None)
    }

    /// The text of a String or Symbol, `None` for anything else.
    fn text(&self, oop: Oop) -> Option<String> {
        (oop.is_reference() && self.heap.format(oop) == mt_core::Format::Bytes)
            .then(|| String::from_utf8_lossy(self.heap.bytes(oop)).into_owned())
    }

    fn symbol(&self, name: &str) -> Oop {
        mt_interp::runtime::find_symbol(&self.heap, &self.interp, name).expect("interned")
    }

    /// Collects with the interpreter's roots and answers the references into discarded chunks
    /// the session's collections cleared (ADR-019 B.7: zero).
    fn collect(&mut self) -> u64 {
        let mut roots: [&mut dyn Roots; 1] = [&mut self.interp];
        self.heap.collect(&mut roots);
        self.heap.stats().discarded_refs_cleared
    }
}

#[test]
fn an_entry_reuses_the_reservation_of_its_domain_and_reserves_anew_for_another() {
    // ADR-019 L.7, B.4 step 1: the reservation is a TransactionFailure with the tag runtime_tag
    // answers, outside any non-resumable record — `exceptionResume` takes its class for the
    // boundary kind (L.5), so its delivery allocates nothing —; an entry whose runtime_tag answers
    // that tag reuses it without allocating — the steady state —, and one of another receiving
    // domain reserves anew.
    let mut s = Session::open(1);
    let mut process = s.interp.new_process(&mut s.heap).expect("a process");
    let records = s.interp.non_resumable_count();
    // ADR-020 F.5 (slice M6.0): the hook answers the reservation; the entry keeps it in
    // `Process.reserved_failure`, as `atomicRun`'s does.
    let reserve = |s: &mut Session, process: &mut Process| {
        let held = process.reserved_failure;
        let reserved = export::reserve_failure(
            &mut s.interp,
            &mut s.heap,
            process,
            ReservationSite::Entry,
            held,
        );
        if let Ok(Some(reservation)) = reserved {
            process.reserved_failure = reservation;
        }
        reserved.map(|r| r.is_some())
    };
    assert_eq!(reserve(&mut s, &mut process), Ok(true));
    let first = process.reserved_failure;
    assert_eq!(s.interp.class_name_of(&s.heap, first), "TransactionFailure");
    let tag = s.interp.runtime_tag(&mut process).expect("the home region");
    assert_eq!(s.heap.tag(first), tag);
    assert_eq!(s.interp.non_resumable_kind(first), None);
    assert_eq!(s.interp.non_resumable_count(), records, "no record");
    let counts = s.heap.alloc_stats().count;
    assert_eq!(reserve(&mut s, &mut process), Ok(true));
    assert_eq!(process.reserved_failure, first, "reused");
    assert_eq!(s.heap.alloc_stats().count, counts, "nothing allocated");
    // A reservation of another receiving domain (another tag) is not reused.
    s.heap.set_tag(first, Tag::RUNTIME);
    let mark = s.interp.pinned().len();
    s.interp.pinned().push(first);
    assert_eq!(reserve(&mut s, &mut process), Ok(true));
    let first = s.interp.pinned_roots()[mark];
    s.interp.pinned().truncate(mark);
    let second = process.reserved_failure;
    assert_ne!(second, first, "reserved anew");
    assert_eq!(s.heap.tag(second), tag);
}

#[test]
fn an_exhausted_delivery_fills_the_reservation_without_allocating() {
    // ADR-019 L.7 (§27.6.4, §27.6.8): the encoding's minimal record delivers the reserved
    // TransactionFailure, finished inside a NoAllocZone — whose guard panics on an allocation in
    // debug builds — with the reason and the packed record, no description; the reservation is
    // spent, and a second delivery without one is a layout error rather than an invention.
    let mut s = Session::open(1);
    let mut process = s.interp.new_process(&mut s.heap).expect("a process");
    let reserved = export::reserve_failure(
        &mut s.interp,
        &mut s.heap,
        &mut process,
        ReservationSite::Entry,
        mt_core::Oop::NULL,
    )
    .expect("reserved")
    .expect("a reservation");
    process.reserved_failure = reserved;
    let minimal = minimal_failure(Reason::EncodingExhaustion, process.pid);
    // ADR-020 F.5 (slice WS-X2.1): nothing is armed before the delivery, which writes the tag,
    // the message text and the origin the export answered with the reason and the record.
    for slot in [
        tf::TAG,
        tf::MESSAGE_TEXT,
        tf::ORIGIN,
        tf::REASON,
        tf::MINIMAL,
    ] {
        assert_eq!(s.heap.slot(reserved, slot), s.interp.nil(), "unarmed");
    }
    let arming = Arming {
        tag: s.symbol("Error"),
        origin: s.symbol("nonError"),
    };
    let counts = s.heap.alloc_stats().count;
    // ADR-020 F.5 (slice M6.0): the boundary passes the reservation it holds, and forgets it when
    // the hook delivers that very object — it is spent.
    let delivered = export::reconstruct(
        &mut s.interp,
        &mut s.heap,
        &mut process,
        Export::Minimal { minimal, arming },
        reserved,
    )
    .expect("delivered");
    assert_eq!(s.heap.alloc_stats().count, counts, "nothing allocated");
    assert_eq!(delivered, reserved);
    if delivered == process.reserved_failure {
        process.reserved_failure = mt_core::Oop::NULL;
    }
    assert!(process.reserved_failure.is_null(), "spent");
    assert_eq!(
        s.heap.slot(delivered, tf::REASON),
        s.symbol("encodingExhaustion")
    );
    assert_eq!(
        s.heap.slot(delivered, tf::MINIMAL),
        Oop::small_integer(minimal.pack()).unwrap()
    );
    assert_eq!(s.heap.slot(delivered, tf::DESCRIPTION), s.interp.nil());
    assert_eq!(s.heap.slot(delivered, tf::TAG), s.symbol("Error"));
    assert_eq!(s.heap.slot(delivered, tf::MESSAGE_TEXT), s.symbol("Error"));
    assert_eq!(s.heap.slot(delivered, tf::ORIGIN), s.symbol("nonError"));
    let spent = process.reserved_failure;
    assert!(
        export::reconstruct(
            &mut s.interp,
            &mut s.heap,
            &mut process,
            Export::Minimal { minimal, arming },
            spent
        )
        .is_err()
    );
}

/// An abort of a typed failure whose payload and text the attempt built, answering `{ the class
/// name of what the outside handler received. its reason if a TransactionFailure. the owned
/// slot. the payload's innermost text if typed }` after a collection.
const ABORT: &str = "| owned result | owned := Array with: #entry. \
    result := [ Transaction atomic: [ owned at: 1 put: #tentative. \
        (TransactionValueFailureFixture new setPayload: 1 -> (2 -> ('tw' , 'o')); yourself) signal: 'bo' , 'om' ] ] \
      on: Error do: [ :e | e ]. \
    RuntimeDiagnostics collectGarbage. \
    { result class name. \
      (result isKindOf: TransactionFailure) ifTrue: [ result reason ] ifFalse: [ nil ]. \
      owned at: 1. \
      (result isKindOf: TransactionValueFailureFixture) ifTrue: [ result payload value value ] ifFalse: [ nil ] }";

#[test]
fn every_reporting_allocation_of_an_abort_failing_in_turn_delivers_the_reserved_failure() {
    // ADR-019 L.7 (§27.6.10 row 3; X-27.6.10-03's mechanism, without the cell its row test also
    // writes): the k-th Reporting allocation of the run fails, for k from 0 on. The first is the
    // entry's reservation: ResourceExhausted before effect. Every later one — a copy out of the
    // attempt, a description, the typed reconstruction — ends in the reserved TransactionFailure,
    // #encodingExhaustion or #reconstructionExhaustion; every run leaves the owned slot at its
    // entry value and no reference into the discarded chunks for a collection to clear; once k
    // passes the last, the typed reconstruction arrives with its payload copied out.
    let mut s = Session::open(5);
    let mut outcomes = BTreeSet::new();
    let mut typed = false;
    for k in 0..400 {
        s.heap
            .inject_allocation_failure(AllocationClass::Reporting, k);
        let answer = match s.eval(ABORT) {
            Run::Done(answer) => answer,
            other => panic!("k {k}: {other:?}"),
        };
        let field = |i| s.text(s.heap.slot(answer, i));
        let (class, reason, owned, payload) = (field(0), field(1), field(2), field(3));
        assert_eq!(owned.as_deref(), Some("entry"), "k {k}: rolled back");
        match class.as_deref() {
            Some("ResourceExhausted") => assert_eq!(k, 0, "only the reservation refuses the entry"),
            Some("TransactionFailure") => assert!(
                matches!(
                    reason.as_deref(),
                    Some("encodingExhaustion" | "reconstructionExhaustion")
                ),
                "k {k}: {reason:?}"
            ),
            Some("TransactionValueFailureFixture") => {
                assert_eq!(payload.as_deref(), Some("two"), "copied out");
                typed = true;
            }
            other => panic!("k {k}: {other:?}"),
        }
        outcomes.insert((class, reason));
        assert_eq!(s.collect(), 0, "k {k}: a reference into discarded chunks");
        if typed {
            break;
        }
    }
    // Disarm: a Settlement allocation never happens.
    s.heap
        .inject_allocation_failure(AllocationClass::Settlement, 0);
    assert!(typed, "the abort never completed its delivery");
    for expected in [
        (Some("ResourceExhausted".to_string()), None),
        (
            Some("TransactionFailure".to_string()),
            Some("encodingExhaustion".to_string()),
        ),
        (
            Some("TransactionFailure".to_string()),
            Some("reconstructionExhaustion".to_string()),
        ),
    ] {
        assert!(outcomes.contains(&expected), "{expected:?} in {outcomes:?}");
    }
}

/// The exports [`retrying_export`] still answers with a retry.
static RETRIES_LEFT: AtomicUsize = AtomicUsize::new(0);
/// The exports [`retrying_export`] was asked for.
static EXPORTS: AtomicUsize = AtomicUsize::new(0);

/// `TxHooks::export` answering `Export::Retry` while [`RETRIES_LEFT`] lasts — what the trusted
/// encoder answers when a read through the attempt's mode cannot be made consistent (ADR-019 L.3,
/// §19.2) — and the real export afterwards.
fn retrying_export(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    failed: Failed,
) -> Result<Export, VmError> {
    EXPORTS.fetch_add(1, Ordering::SeqCst);
    let mut left = RETRIES_LEFT.load(Ordering::SeqCst);
    while left > 0 {
        match RETRIES_LEFT.compare_exchange(left, left - 1, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return Ok(Export::Retry(Conflict::ReadInvalidated)),
            Err(now) => left = now,
        }
    }
    export::export(interp, heap, process, failed)
}

#[test]
fn an_export_that_answers_a_retry_retries_the_attempt_and_the_next_one_delivers() {
    // ADR-019 L.3, B.6 (§19.2: "internal conflict retries do not export application failure
    // descriptions"): an abort whose export answers Export::Retry — as a read through the
    // attempt's mode that cannot be made consistent makes it answer — exports nothing: WS-T1.2's
    // transition drops the attempt, rolls it back and runs the block again, and the second
    // attempt's abort exports and delivers its reconstruction; the owned slot is at its entry
    // value, no attempt is left open, and no collection clears a reference into the two
    // attempts' discarded chunks. (The export's own reads through the mode are of a region-0
    // exception's fields — under their stripes since WS-T2.2 —, which the kernel image does not
    // hold after the boot phase, so the hook stands in for the conflict.)
    let mut s = Session::open(7);
    s.interp.set_tx_hooks(TxHooks {
        reserve_failure: export::reserve_failure,
        export: retrying_export,
        reconstruct: export::reconstruct,
        value_lost: export::value_lost,
        extract: transfer::extract,
    });
    RETRIES_LEFT.store(1, Ordering::SeqCst);
    EXPORTS.store(0, Ordering::SeqCst);
    let answer = match s.eval(
        "| owned text | owned := Array with: #entry. \
         text := [ Transaction atomic: [ owned at: 1 put: #tentative. \
                (TransactionValueFailureFixture new setPayload: 1 -> ('tw' , 'o'); yourself) signal: 'retr' , 'ied' ] ] \
            on: TransactionValueFailureFixture do: [ :e | e messageText , ' ' , e payload value ]. \
         { text. owned at: 1 }",
    ) {
        Run::Done(answer) => answer,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        s.text(s.heap.slot(answer, 0)).as_deref(),
        Some("retried two")
    );
    assert_eq!(s.text(s.heap.slot(answer, 1)).as_deref(), Some("entry"));
    assert_eq!(EXPORTS.load(Ordering::SeqCst), 2, "the body ran twice");
    assert_eq!(RETRIES_LEFT.load(Ordering::SeqCst), 0);
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}

/// The exports [`unarming_export`] still answers with a retry, after running the real export.
static UNARMED_RETRIES_LEFT: AtomicUsize = AtomicUsize::new(0);
/// The real exports [`unarming_export`] found to have armed the process's reservation.
static ARMED_BY_AN_EXPORT: AtomicUsize = AtomicUsize::new(0);
/// The real exports [`unarming_export`] ran.
static REAL_EXPORTS: AtomicUsize = AtomicUsize::new(0);

/// `TxHooks::export` that runs the real export — the encoder and all —, notes whether it wrote
/// anything into `Process.reserved_failure`, and then answers `Export::Retry` while
/// [`UNARMED_RETRIES_LEFT`] lasts, as a read that could not be made consistent makes the export
/// answer after the encoder ran (ADR-019 L.3), and the real export's answer afterwards.
fn unarming_export(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    failed: Failed,
) -> Result<Export, VmError> {
    let answer = export::export(interp, heap, process, failed)?;
    REAL_EXPORTS.fetch_add(1, Ordering::SeqCst);
    let reserved = process.reserved_failure;
    let nil = interp.nil();
    if reserved.is_reference()
        && [
            tf::TAG,
            tf::MESSAGE_TEXT,
            tf::ORIGIN,
            tf::REASON,
            tf::MINIMAL,
        ]
        .into_iter()
        .any(|slot| heap.slot(reserved, slot) != nil)
    {
        ARMED_BY_AN_EXPORT.fetch_add(1, Ordering::SeqCst);
    }
    let mut left = UNARMED_RETRIES_LEFT.load(Ordering::SeqCst);
    while left > 0 {
        match UNARMED_RETRIES_LEFT.compare_exchange(
            left,
            left - 1,
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => return Ok(Export::Retry(Conflict::ReadInvalidated)),
            Err(now) => left = now,
        }
    }
    Ok(answer)
}

#[test]
fn an_export_that_retries_leaves_the_reservation_unarmed() {
    // ADR-020 F.5, the arming at delivery (slice WS-X2.1; WS-X1.2's armed reservation fixed): an
    // abort whose export ran the encoder and then answered a retry wrote nothing into the
    // transaction's reservation — no tag, no message text, no origin, no reason, no record —, so
    // no delivery after the retry can read a retried attempt's tag or origin; the last attempt's
    // export arms nothing either, and its typed reconstruction arrives.
    let mut s = Session::open(9);
    s.interp.set_tx_hooks(TxHooks {
        reserve_failure: export::reserve_failure,
        export: unarming_export,
        reconstruct: export::reconstruct,
        value_lost: export::value_lost,
        extract: transfer::extract,
    });
    UNARMED_RETRIES_LEFT.store(2, Ordering::SeqCst);
    ARMED_BY_AN_EXPORT.store(0, Ordering::SeqCst);
    REAL_EXPORTS.store(0, Ordering::SeqCst);
    let answer = match s.eval(
        "| owned text | owned := Array with: #entry. \
         text := [ Transaction atomic: [ owned at: 1 put: #tentative. \
                (TransactionValueFailureFixture new setPayload: 1 -> ('un' , 'armed'); yourself) signal: 'ret' , 'ried' ] ] \
            on: TransactionValueFailureFixture do: [ :e | e messageText , ' ' , e payload value ]. \
         { text. owned at: 1 }",
    ) {
        Run::Done(answer) => answer,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        s.text(s.heap.slot(answer, 0)).as_deref(),
        Some("retried unarmed")
    );
    assert_eq!(s.text(s.heap.slot(answer, 1)).as_deref(), Some("entry"));
    assert_eq!(
        REAL_EXPORTS.load(Ordering::SeqCst),
        3,
        "two retries, then the delivery"
    );
    assert_eq!(UNARMED_RETRIES_LEFT.load(Ordering::SeqCst), 0);
    assert_eq!(
        ARMED_BY_AN_EXPORT.load(Ordering::SeqCst),
        0,
        "an export armed the reservation"
    );
    assert_eq!(s.heap.open_attempt(), None);
    assert_eq!(s.collect(), 0);
}
