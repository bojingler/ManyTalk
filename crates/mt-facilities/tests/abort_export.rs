//! The trusted encoder at a transaction's abort boundary (ADR-019 L.3; slice WS-X1.1), over the
//! kernel image built from `corpus/`, against the chunks of an attempt opened on the heap by hand:
//! the recipient's verdicts against the chunks (an identity object the attempt allocated refused
//! whatever its class, also embedded in a value; the receiving domain's own storage from before
//! surviving), values the attempt built copied out with their class, fields and hash, the
//! description and everything it holds allocated outside the chunks, and the descriptive
//! delivery of a violation — then the attempt discarded and the heap collected, which clears no
//! reference into its chunks (ADR-019 B.7) and leaves every description whole.
//!
//! Slice WS-X1.2 (L.3, D.3): the reads in the attempt's view, against an attempt record a test
//! installs in `Process.attempt` as `atomicRun` does, over region-0 objects (the test plays the boot
//! process and retags them, D.7): a projection's reads of shared slots and 64-bit units join the
//! read set, the attempt's own redo entries answer first, a read past the read version extends
//! when nothing the attempt read changed, and one whose extension finds an earlier read changed
//! makes the export a retry — a projection's, the exception's own field's, inside a
//! `FailureDescription of:` too — after which the export reads nothing more, while outside an
//! attempt every read is the committed value; an identity the attempt wrote into a shared slot is
//! read from its redo buffer and described, never kept. The image is built once per test binary.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use mt_authority::Domain;
use mt_authority::boundary::Recipient;
use mt_authority::tm::{Conflict, Location, read_version};
use mt_authority::{AccessMode, shared};
use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::layout::{
    IMAGE_SHARED_TAG, exception_object, failure_description as fd, projected_description as pd,
};
use mt_core::{AttemptId, Branch, Oop, Tag, WorkerId};
use mt_facilities::failure::{Encoded, Limits, encode};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::transactions::AttemptAccess;
use mt_interp::{CompletionFailure, Interpreter, PrimitiveRegistry, ValueSemantics};
use mt_process::attempt::{Census, EntryCheckpoint};
use mt_process::{Attempt, FrameRef, Process};
use mt_sched::{Mode, Scheduler};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

fn registry() -> PrimitiveRegistry {
    PrimitiveRegistry::with(&[mt_interp::primitives::PRIMITIVES, mt_facilities::PRIMITIVES])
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
    fn open() -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed: 1 }).with_quantum(64));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        interp.set_scheduler(sched);
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        Session {
            heap,
            interp,
            values,
        }
    }

    /// Runs the doit `source` in `process`, stepped by hand on this worker, and pins its answer.
    fn build_in(&mut self, process: &mut Process, source: &str) -> usize {
        self.build(process, source, None)
    }

    /// [`build_in`](Self::build_in) with the allocations of the run in `attempt`'s chunks: the
    /// doit is compiled first — compilation interns Symbols into the shared table, and never runs
    /// inside an attempt —, then the attempt is opened on this worker for the run.
    fn build_inside(&mut self, process: &mut Process, source: &str, attempt: AttemptId) -> usize {
        self.build(process, source, Some(attempt))
    }

    fn build(&mut self, process: &mut Process, source: &str, attempt: Option<AttemptId>) -> usize {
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
        self.interp
            .continue_with(&self.heap, process, nil, method, &[])
            .expect("the doit activates");
        if let Some(attempt) = attempt {
            self.heap.begin_attempt(WorkerId(0), attempt);
        }
        let step = self.interp.run(&mut self.heap, process);
        if let Some(attempt) = attempt {
            self.heap
                .end_attempt(WorkerId(0), attempt)
                .expect("current");
        }
        match step {
            mt_interp::Step::Done(value) => {
                self.interp.pinned().push(value);
                self.interp.pinned_roots().len() - 1
            }
            other => panic!("{source}: {other:?}"),
        }
    }

    fn pin(&self, handle: usize) -> Oop {
        self.interp.pinned_roots()[handle]
    }

    /// Drops the pin `handle` (an object of the attempt, which its discard takes away).
    fn unpin(&mut self, handle: usize) {
        let nil = self.interp.nil();
        self.interp.pinned()[handle] = nil;
    }

    /// The encoder at the abort boundary of `attempt` with `process`'s domain receiving; the
    /// description is pinned.
    fn export(&mut self, process: &mut Process, exception: usize, attempt: AttemptId) -> usize {
        let exception = self.pin(exception);
        let recipient = Recipient::AbortBoundary {
            attempt,
            receiving: Domain::Process(process.pid),
        };
        match encode(
            &mut self.interp,
            &mut self.heap,
            process,
            exception,
            recipient,
            &Limits::default(),
        )
        .expect("the layouts are intact")
        {
            Encoded::Description(description) => {
                self.interp.pinned().push(description);
                self.interp.pinned_roots().len() - 1
            }
            other => panic!("a description was expected: {other:?}"),
        }
    }

    fn text(&self, bytes_object: Oop) -> String {
        String::from_utf8(self.heap.bytes(bytes_object).to_vec()).expect("UTF-8")
    }

    fn field(&self, description: Oop, name: &str) -> Option<Oop> {
        let fields = self.heap.slot(description, fd::FIELDS);
        if fields == self.interp.nil() {
            return None;
        }
        (0..self.heap.len(fields)).find_map(|i| {
            let pair = self.heap.slot(fields, i);
            (self.text(self.heap.slot(pair, 0)) == name).then(|| self.heap.slot(pair, 1))
        })
    }

    fn class_name(&self, oop: Oop) -> String {
        self.interp.class_name_of(&self.heap, oop)
    }

    /// Whether anything reachable from `root` — not looking behind class objects and region 0,
    /// which the boot built — lies in `attempt`'s chunks.
    fn reaches_into(&self, root: Oop, attempt: AttemptId) -> bool {
        let mut stack = vec![root];
        let mut seen = HashSet::new();
        while let Some(oop) = stack.pop() {
            if !oop.is_reference() || !seen.insert(oop.raw()) {
                continue;
            }
            if self.heap.attempt_of(oop) == Some(attempt) {
                return true;
            }
            let tag = self.heap.tag(oop);
            if tag == Tag::RUNTIME || tag.0 == IMAGE_SHARED_TAG {
                continue;
            }
            if self.heap.format(oop).holds_oops() {
                stack.extend((0..self.heap.len(oop)).map(|i| self.heap.slot(oop, i)));
            }
            assert!(seen.len() < 100_000, "a bounded description");
        }
        false
    }

    /// Discards `attempt`'s chunks and collects with the interpreter's roots: the references into
    /// discarded chunks the session's collections cleared (ADR-019 B.7: zero when no reference
    /// survived the export).
    fn discard_and_collect(&mut self, attempt: AttemptId) -> u64 {
        self.heap
            .discard_attempt(attempt)
            .expect("closed on every worker");
        let mut roots: [&mut dyn Roots; 1] = [&mut self.interp];
        self.heap.collect(&mut roots);
        self.heap.stats().discarded_refs_cleared
    }
}

#[test]
fn an_abort_boundarys_export_copies_the_attempts_values_and_refuses_its_identities() {
    // ADR-019 L.3 (§19.3–19.5, §19.11.6): exceptions built inside an attempt opened by hand, owned
    // by the receiving process. A value payload the attempt built crosses as a copy outside its
    // chunks — its class, its fields, its hash —, the message text too (F-34.3-055); a value
    // embedding an Array of the attempt makes the delivery descriptive with the field omitted
    // (F-34.3-056, F-34.3-180); an Array allocated inside as a surviving reference is refused
    // (F-34.3-181), one from before the attempt survives as itself. Nothing a description holds
    // lies in the chunks, so discarding them and collecting clears no reference and leaves every
    // description whole.
    let mut s = Session::open();
    let mut owner = s.interp.new_process(&mut s.heap).expect("a process");
    let before = s.build_in(&mut owner, "Array with: #entry");
    let reference_free = s.build_in(&mut owner, "3 -> 4");
    let attempt = AttemptId(1 << 40);
    let typed = s.build_inside(
        &mut owner,
        "(TransactionValueFailureFixture new setPayload: 1 -> (2 -> ('tw' , 'o')); yourself) messageText: 'bo' , 'om'; yourself",
        attempt,
    );
    let embedding = s.build_inside(
        &mut owner,
        "ConformancePayloadFailure new setPayload: 1 -> (Array with: #discarded) reference: nil items: #(); yourself",
        attempt,
    );
    let inside_reference = s.build_inside(
        &mut owner,
        "ConformancePayloadFailure new setPayload: nil reference: (Array with: #inside) items: #(); yourself",
        attempt,
    );
    let outside_reference = s.build_inside(
        &mut owner,
        "ConformancePayloadFailure new setPayload: nil reference: nil items: #(); yourself",
        attempt,
    );
    // The surviving reference and a value from before the attempt, stored as a tentative write
    // would store them (the undo log's to undo; the export keeps their identity).
    let (exception, before_oop, free) = (
        s.pin(outside_reference),
        s.pin(before),
        s.pin(reference_free),
    );
    let payload = exception_object::SLOT_COUNT;
    s.heap.set_slot(exception, payload + 1, before_oop);
    s.heap.set_slot(exception, payload, free);
    for handle in [typed, embedding, inside_reference] {
        assert_eq!(
            s.heap.attempt_of(s.pin(handle)),
            Some(attempt),
            "built inside"
        );
    }
    let typed_d = s.export(&mut owner, typed, attempt);
    let embedding_d = s.export(&mut owner, embedding, attempt);
    let inside_d = s.export(&mut owner, inside_reference, attempt);
    let outside_d = s.export(&mut owner, outside_reference, attempt);
    for (handle, delivery, omitted) in [
        (typed_d, "typed", false),
        (embedding_d, "descriptive", true),
        (inside_d, "descriptive", true),
        (outside_d, "typed", false),
    ] {
        let d = s.pin(handle);
        assert_eq!(s.text(s.heap.slot(d, fd::DELIVERY)), delivery);
        assert_eq!(
            s.heap.slot(d, fd::OMITTED) == s.interp.true_object(),
            omitted
        );
        assert!(!s.reaches_into(d, attempt), "no reference into the chunks");
    }
    // The copied value: its class, its fields, its hash; the text copied out.
    let d = s.pin(typed_d);
    let payload = s.field(d, "payload").expect("encoded");
    assert_eq!(s.class_name(payload), "Association");
    assert_eq!(s.heap.attempt_of(payload), None, "copied out");
    assert!(s.heap.branch(payload) == Branch::Value && s.heap.is_completed(payload));
    assert_eq!(s.heap.slot(payload, 0), Oop::small_integer(1).unwrap());
    let inner = s.heap.slot(payload, 1);
    assert_eq!(s.class_name(inner), "Association");
    assert_eq!(s.text(s.heap.slot(inner, 1)), "two");
    // The fixture's `payload`, after the slots of `Exception`.
    let original = s.heap.slot(s.pin(typed), exception_object::SLOT_COUNT);
    assert_eq!(s.heap.attempt_of(original), Some(attempt));
    assert_eq!(
        s.values.semantic_hash(&s.heap, payload),
        s.values.semantic_hash(&s.heap, original)
    );
    assert!(s.values.semantic_equal(&s.heap, payload, original).unwrap());
    assert_eq!(s.text(s.heap.slot(d, fd::MESSAGE_TEXT)), "boom");
    // The violations: the field is omitted, never kept.
    assert_eq!(s.field(s.pin(embedding_d), "payload"), None);
    assert_eq!(s.field(s.pin(inside_d), "reference"), None);
    // From before the attempt: the very objects.
    let d = s.pin(outside_d);
    assert_eq!(s.field(d, "reference"), Some(s.pin(before)));
    assert_eq!(s.field(d, "payload"), Some(s.pin(reference_free)));
    // The attempt's chunks go with the exceptions built inside, whose pins go first; the
    // collection clears nothing and moves the descriptions whole.
    for handle in [typed, embedding, inside_reference, outside_reference] {
        s.unpin(handle);
    }
    assert_eq!(s.discard_and_collect(attempt), 0);
    let d = s.pin(typed_d);
    let payload = s.field(d, "payload").expect("still encoded");
    assert_eq!(s.text(s.heap.slot(s.heap.slot(payload, 1), 1)), "two");
    assert_eq!(s.text(s.heap.slot(d, fd::MESSAGE_TEXT)), "boom");
    assert_eq!(s.field(s.pin(outside_d), "reference"), Some(s.pin(before)));
}

#[test]
fn a_projection_of_the_attempts_graph_is_described_outside_its_chunks() {
    // ADR-019 L.3 with ADR-016 §3: a #projection field whose identity graph the attempt built is
    // described by fresh ProjectedDescriptions, their texts copied out; nothing they hold lies in
    // the chunks, and after the discard and a collection the description is whole.
    let mut s = Session::open();
    let mut owner = s.interp.new_process(&mut s.heap).expect("a process");
    let attempt = AttemptId((1 << 40) + 1);
    let failure = s.build_inside(
        &mut owner,
        "ProjectionFailureFixture report: (ProjectionReportFixture \
            source: 'x := ' , '1 +' \
            errors: (OrderedCollection new add: 'missing ' , 'argument'; yourself) \
            tree: (ProjectionNodeFixture chainOf: 3))",
        attempt,
    );
    assert_eq!(s.heap.attempt_of(s.pin(failure)), Some(attempt));
    let d = s.export(&mut owner, failure, attempt);
    assert_eq!(s.text(s.heap.slot(s.pin(d), fd::DELIVERY)), "typed");
    assert!(!s.reaches_into(s.pin(d), attempt));
    s.unpin(failure);
    assert_eq!(s.discard_and_collect(attempt), 0);
    let report = s.field(s.pin(d), "report").expect("described");
    assert_eq!(s.class_name(report), "ProjectedDescription");
    assert!(!s.reaches_into(s.pin(d), attempt));
}

// ---------------------------------------------------------------------------------------------
// WS-X1.2: the export's reads in the attempt's view (ADR-019 L.3, D.3)
// ---------------------------------------------------------------------------------------------

/// `ProjectionFailureFixture`'s `report`, after the slots of `Exception`.
const REPORT: usize = exception_object::SLOT_COUNT;
/// `ProjectionReportFixture`'s `source` and `errors`.
const SOURCE: usize = 0;
const ERRORS: usize = 1;

impl Session {
    /// Installs a fresh attempt record `id` in `process` as `atomicRun` makes one (ADR-019 B.4
    /// step 2), its read version sampled now, without a boundary frame or chunks: the encoder
    /// reads through `Process.attempt` (`Encoder::field`), and nothing runs in the process while
    /// the record is there.
    fn open_record(&self, process: &mut Process, id: AttemptId) {
        let checkpoint = EntryCheckpoint::capture(process, 0, self.interp.nil());
        process.attempt = Some(Box::new(Attempt::new(
            id,
            FrameRef {
                index: 0,
                generation: 0,
            },
            process.epoch,
            read_version(),
            self.interp.code_epoch(),
            checkpoint,
        )));
    }

    /// The census of `process`'s record (ADR-019 C.10).
    fn census(process: &Process) -> Census {
        process.attempt.as_ref().expect("a record").census()
    }

    /// The trusted encoder for `recipient` over the pinned `exception`, its answer as it is; a
    /// description is pinned and answered as `Ok(handle)`.
    fn encode_for(
        &mut self,
        process: &mut Process,
        exception: usize,
        recipient: Recipient,
    ) -> Result<usize, Encoded> {
        let exception = self.pin(exception);
        match encode(
            &mut self.interp,
            &mut self.heap,
            process,
            exception,
            recipient,
            &Limits::default(),
        )
        .expect("the layouts are intact")
        {
            Encoded::Description(description) => {
                self.interp.pinned().push(description);
                Ok(self.interp.pinned_roots().len() - 1)
            }
            other => Err(other),
        }
    }

    /// The value of the field `name` of the `ProjectedDescription` `description`.
    fn projected(&self, description: Oop, name: &str) -> Option<Oop> {
        let names = self.heap.slot(description, pd::FIELD_NAMES);
        if names == self.interp.nil() {
            return None;
        }
        let values = self.heap.slot(description, pd::FIELD_VALUES);
        (0..self.heap.len(names)).find_map(|i| {
            (self.text(self.heap.slot(names, i)) == name).then(|| self.heap.slot(values, i))
        })
    }

    /// The `source` the description pinned at `d` reports of the failure's report.
    fn reported_source(&self, d: usize) -> String {
        let report = self.field(self.pin(d), "report").expect("described");
        self.text(self.projected(report, "source").expect("a source"))
    }

    /// The location of slot `slot` of the pinned `holder` itself (`None`), or of the object in its
    /// slot `inner`.
    fn slot_of(&self, holder: usize, inner: Option<usize>, slot: usize) -> Location {
        let mut object = self.pin(holder);
        if let Some(inner) = inner {
            object = self.heap.slot(object, inner);
        }
        Location::Slot { object, slot }
    }
}

#[test]
fn a_projection_reads_region_zero_in_the_attempts_view_and_joins_its_read_set() {
    // ADR-019 L.3, D.3, D.7 (§19.2, §19.11.5; ADR-016 §3; WS-X1.2): a failure built outside any
    // attempt whose `#projection` field holds a report the boot process allocated — region 0, its
    // slots shared locations under their stripes. At an abort boundary the projection's reads are
    // the attempt's: one read-set entry of a stripe for each of `source`, `errors` and `tree` (the
    // failure's own fields are owner-only, read plainly, without one); the attempt's own redo entry
    // for `source` answers first, takes no entry and publishes nothing; a read past the read
    // version extends when nothing the attempt read changed; and outside an attempt the committed
    // value is read, never an attempt's tentative one.
    let mut s = Session::open();
    let mut owner = s.interp.new_process(&mut s.heap).expect("a process");
    let mut other = s.interp.new_process(&mut s.heap).expect("a process");
    let failure = s.build_in(
        &mut owner,
        "ProjectionFailureFixture report: (ProjectionReportFixture source: 'committed' errors: nil tree: nil)",
    );
    let texts = s.build_in(&mut owner, "#('tentative' 'concurrent')");
    let report = s.heap.slot(s.pin(failure), REPORT);
    // The other process fails with an exception of its own about the same report (§19.11.5: it may not
    // read this one).
    let theirs = s.build_in(&mut other, "ProjectionFailureFixture report: nil");
    s.heap.set_slot(s.pin(theirs), REPORT, report);
    assert_eq!(s.text(s.heap.slot(report, SOURCE)), "committed");
    // The test plays the boot process (D.7): the report in region 0.
    s.heap.set_tag(report, Tag(IMAGE_SHARED_TAG));
    let tables = Arc::clone(&s.interp.authority);
    // 1. In the attempt's view, one entry per projected slot.
    let first = AttemptId((1 << 41) + 1);
    s.open_record(&mut owner, first);
    let d = s.export(&mut owner, failure, first);
    assert_eq!(s.reported_source(d), "committed");
    let census = Session::census(&owner);
    assert_eq!(
        (census.reads.stripes, census.redo.slots),
        (3, 0),
        "the projection's reads join the read set: {census:?}"
    );
    // 2. The attempt's own write first: from its redo buffer, no read-set entry for the slot, the
    // heap untouched.
    let second = AttemptId((1 << 41) + 2);
    s.open_record(&mut owner, second);
    let tentative = s.heap.slot(s.pin(texts), 0);
    let source = s.slot_of(failure, Some(REPORT), SOURCE);
    AttemptAccess::of(owner.attempt.as_deref_mut().expect("a record"))
        .write_shared(&tables, &s.heap, source, tentative)
        .expect("buffered (D.4)");
    let d = s.export(&mut owner, failure, second);
    assert_eq!(s.reported_source(d), "tentative", "its own redo first");
    let census = Session::census(&owner);
    assert_eq!(
        (census.reads.stripes, census.redo.slots),
        (2, 1),
        "the redo answered `source`: {census:?}"
    );
    let report = s.heap.slot(s.pin(failure), REPORT);
    assert_eq!(
        s.text(s.heap.slot(report, SOURCE)),
        "committed",
        "nothing published"
    );
    // 3. Outside an attempt (another process, no record): `Plain`'s read, the committed value.
    let d = s
        .encode_for(&mut other, theirs, Recipient::Repeated)
        .expect("a description");
    assert_eq!(s.reported_source(d), "committed");
    // 4. A commit after the record's read version — here an ordinary write — and before the
    // export: the projection's read extends the attempt's view (D.3 step 4), nothing it read
    // having changed, and the export delivers the new value.
    let third = AttemptId((1 << 41) + 3);
    s.open_record(&mut owner, third);
    let concurrent = s.heap.slot(s.pin(texts), 1);
    let source = s.slot_of(failure, Some(REPORT), SOURCE);
    shared::plain_write(&tables, &s.heap, source, concurrent).expect("an ordinary write (D.2)");
    let d = s.export(&mut owner, failure, third);
    assert_eq!(s.reported_source(d), "concurrent");
    let census = Session::census(&owner);
    assert_eq!(census.reads.stripes, 3, "{census:?}");
    owner.attempt = None;
    let d = s
        .encode_for(&mut other, theirs, Recipient::Repeated)
        .expect("a description");
    assert_eq!(s.reported_source(d), "concurrent");
}

#[test]
fn a_read_the_attempt_cannot_keep_makes_the_export_a_retry() {
    // ADR-019 L.3, D.3, B.6 (§19.2: "internal conflict retries do not export application failure
    // descriptions"; WS-X1.2): an attempt that read a region-0 slot before an ordinary write
    // changed it cannot extend its view past that write, its own read being no longer current, so
    // the export's read of the slot answers `Encoded::Retry` and nothing is delivered — a
    // projection's read at the abort boundary and in a `FailureDescription of:` the attempt runs
    // (the recipient `Repeated`), and the read of the exception's own field when the exception is
    // a region-0 object. Outside an attempt the same exports read the committed values.
    let mut s = Session::open();
    let mut owner = s.interp.new_process(&mut s.heap).expect("a process");
    let mut other = s.interp.new_process(&mut s.heap).expect("a process");
    let failure = s.build_in(
        &mut owner,
        "(ProjectionFailureFixture report: (ProjectionReportFixture source: 'committed' errors: nil tree: nil)) messageText: 'parse failed'; yourself",
    );
    let texts = s.build_in(&mut owner, "#('concurrent' 'rewritten')");
    let theirs = s.build_in(&mut other, "ProjectionFailureFixture report: nil");
    let report = s.heap.slot(s.pin(failure), REPORT);
    s.heap.set_slot(s.pin(theirs), REPORT, report);
    s.heap.set_tag(report, Tag(IMAGE_SHARED_TAG));
    let tables = Arc::clone(&s.interp.authority);
    let receiving = Domain::Process(owner.pid);
    // A projection's read.
    let attempt = AttemptId((1 << 41) + 11);
    s.open_record(&mut owner, attempt);
    let source = s.slot_of(failure, Some(REPORT), SOURCE);
    let read = AttemptAccess::of(owner.attempt.as_deref_mut().expect("a record"))
        .read_shared(&tables, &s.heap, source)
        .expect("in the attempt's view");
    assert_eq!(s.text(read), "committed");
    let concurrent = s.heap.slot(s.pin(texts), 0);
    shared::plain_write(&tables, &s.heap, source, concurrent).expect("an ordinary write (D.2)");
    let at_boundary = Recipient::AbortBoundary { attempt, receiving };
    assert_eq!(
        s.encode_for(&mut owner, failure, at_boundary),
        Err(Encoded::Retry(Conflict::ReadInvalidated)),
        "the projection's read at the abort boundary"
    );
    assert_eq!(
        s.encode_for(&mut owner, failure, Recipient::Repeated),
        Err(Encoded::Retry(Conflict::ReadInvalidated)),
        "the projection's read in a FailureDescription of: the attempt runs"
    );
    // The export read nothing after the read it could not keep: the read set holds the record's
    // own read alone, not the report's other slots.
    let census = Session::census(&owner);
    assert_eq!(census.reads.stripes, 1, "{census:?}");
    let d = s
        .encode_for(&mut other, theirs, Recipient::Repeated)
        .expect("outside an attempt: a description");
    assert_eq!(s.reported_source(d), "concurrent");
    owner.attempt = None;
    // The exception's own field: the failure in region 0 too (its fields hold a literal text and
    // the region-0 report, both shareable).
    s.heap.set_tag(s.pin(failure), Tag(IMAGE_SHARED_TAG));
    let attempt = AttemptId((1 << 41) + 12);
    s.open_record(&mut owner, attempt);
    let message = s.slot_of(failure, None, exception_object::MESSAGE_TEXT);
    let read = AttemptAccess::of(owner.attempt.as_deref_mut().expect("a record"))
        .read_shared(&tables, &s.heap, message)
        .expect("in the attempt's view");
    assert_eq!(s.text(read), "parse failed");
    let rewritten = s.heap.slot(s.pin(texts), 1);
    shared::plain_write(&tables, &s.heap, message, rewritten).expect("an ordinary write");
    assert_eq!(
        s.encode_for(
            &mut owner,
            failure,
            Recipient::AbortBoundary { attempt, receiving }
        ),
        Err(Encoded::Retry(Conflict::ReadInvalidated)),
        "the exception's own region-0 field"
    );
    let census = Session::census(&owner);
    assert_eq!(census.reads.stripes, 1, "nothing read after it: {census:?}");
    // A fresh attempt reads the exception's fields and the projected slots in its view — one
    // entry for each of `messageText` (read twice, recorded once), `report`, `cause` and the
    // report's three slots — and delivers the new text.
    let attempt = AttemptId((1 << 41) + 13);
    s.open_record(&mut owner, attempt);
    let d = s.export(&mut owner, failure, attempt);
    assert_eq!(s.text(s.heap.slot(s.pin(d), fd::MESSAGE_TEXT)), "rewritten");
    assert_eq!(s.reported_source(d), "concurrent");
    let census = Session::census(&owner);
    assert_eq!(census.reads.stripes, 6, "{census:?}");
    owner.attempt = None;
    let d = s
        .encode_for(&mut other, failure, Recipient::Repeated)
        .expect("outside an attempt: a description");
    assert_eq!(s.text(s.heap.slot(s.pin(d), fd::MESSAGE_TEXT)), "rewritten");
}

#[test]
fn a_projections_bytes_are_read_unit_by_unit_in_the_attempts_view() {
    // ADR-019 L.3, D.1, J.3 (WS-X1.2): a kernel projection of a region-0 `ByteBuffer` reads its
    // bytes through the mode unit by unit (`Encoder::bytes_of`): the attempt's own redo entry of a
    // unit answers first — the description's contents show the attempt's byte, the heap the
    // committed one —, the other unit joins the read set, and a commit that changed a unit the
    // attempt read makes the export a retry.
    let mut s = Session::open();
    let mut owner = s.interp.new_process(&mut s.heap).expect("a process");
    let failure = s.build_in(
        &mut owner,
        "| bytes | bytes := ByteBuffer new: 10. 1 to: 10 do: [ :i | bytes at: i put: i ]. \
         ProjectionFailureFixture report: (ProjectionReportFixture source: 'bytes' errors: bytes tree: nil)",
    );
    let report = s.heap.slot(s.pin(failure), REPORT);
    let bytes = s.heap.slot(report, ERRORS);
    assert_eq!(s.heap.bytes(bytes)[..3], [1, 2, 3]);
    s.heap.set_tag(report, Tag(IMAGE_SHARED_TAG));
    s.heap.set_tag(bytes, Tag(IMAGE_SHARED_TAG));
    let tables = Arc::clone(&s.interp.authority);
    let unit = |s: &Session, unit: usize| Location::Slot {
        object: s.heap.slot(s.heap.slot(s.pin(failure), REPORT), ERRORS),
        slot: unit,
    };
    let attempt = AttemptId((1 << 41) + 21);
    s.open_record(&mut owner, attempt);
    AttemptAccess::of(owner.attempt.as_deref_mut().expect("a record"))
        .write_shared_unit(&tables, &s.heap, unit(&s, 0), 0xFF, 42)
        .expect("buffered whole (D.1, D.4)");
    let d = s.export(&mut owner, failure, attempt);
    let report_d = s.field(s.pin(d), "report").expect("described");
    let errors_d = s
        .projected(report_d, "errors")
        .expect("the buffer described");
    let contents = s.projected(errors_d, "contents").expect("its contents");
    assert_eq!(
        s.heap.bytes(contents)[..3],
        [42, 2, 3],
        "its own unit first"
    );
    let bytes = s.heap.slot(s.heap.slot(s.pin(failure), REPORT), ERRORS);
    assert_eq!(s.heap.bytes(bytes)[..3], [1, 2, 3], "nothing published");
    let census = Session::census(&owner);
    // `source`, `errors` and `tree`; unit 0, which the write read before it buffered the unit
    // whole; unit 1.
    assert_eq!(census.reads.stripes, 5, "{census:?}");
    // An ordinary write of unit 1, which the export read: the next export retries.
    shared::plain_write_unit(&tables, &s.heap, unit(&s, 1), 0xFF, 99).expect("an ordinary write");
    let receiving = Domain::Process(owner.pid);
    assert_eq!(
        s.encode_for(
            &mut owner,
            failure,
            Recipient::AbortBoundary { attempt, receiving }
        ),
        Err(Encoded::Retry(Conflict::ReadInvalidated))
    );
}

#[test]
fn an_identity_the_attempt_wrote_into_a_shared_slot_is_described_not_kept() {
    // ADR-019 L.3 (§19.5; WS-X1.2): a reference the export reads out of a shared location — here
    // out of the attempt's own redo buffer — is validated like every other. The attempt stored a
    // node it allocated into the region-0 report's `tree` (the test stores it through the mode,
    // where a program's store would pass `Recipient::Shared` first): the projection reads it from
    // the redo buffer and describes it — a fresh description outside the chunks, never the node —,
    // so after the discard and a collection nothing referred into the chunks.
    let mut s = Session::open();
    let mut owner = s.interp.new_process(&mut s.heap).expect("a process");
    let failure = s.build_in(
        &mut owner,
        "ProjectionFailureFixture report: (ProjectionReportFixture source: 'src' errors: nil tree: nil)",
    );
    let report = s.heap.slot(s.pin(failure), REPORT);
    s.heap.set_tag(report, Tag(IMAGE_SHARED_TAG));
    let attempt = AttemptId((1 << 41) + 41);
    let node = s.build_inside(&mut owner, "ProjectionNodeFixture label: 'fresh'", attempt);
    assert_eq!(s.heap.attempt_of(s.pin(node)), Some(attempt));
    s.open_record(&mut owner, attempt);
    let tables = Arc::clone(&s.interp.authority);
    let tree = s.slot_of(failure, Some(REPORT), 2);
    AttemptAccess::of(owner.attempt.as_deref_mut().expect("a record"))
        .write_shared(&tables, &s.heap, tree, s.pin(node))
        .expect("buffered");
    let d = s.export(&mut owner, failure, attempt);
    let report_d = s.field(s.pin(d), "report").expect("described");
    let tree_d = s
        .projected(report_d, "tree")
        .expect("the node read from the redo buffer");
    assert_eq!(s.class_name(tree_d), "ProjectedDescription");
    assert_eq!(
        s.text(s.projected(tree_d, "label").expect("its label")),
        "fresh"
    );
    assert!(
        !s.reaches_into(s.pin(d), attempt),
        "no reference into the chunks"
    );
    owner.attempt = None;
    s.unpin(node);
    assert_eq!(s.discard_and_collect(attempt), 0);
    let report_d = s.field(s.pin(d), "report").expect("still described");
    assert_eq!(s.class_name(report_d), "ProjectedDescription");
}

#[test]
fn the_export_reads_nothing_after_a_read_it_cannot_keep() {
    // ADR-019 L.3, B.9 (WS-X1.2): once a read marked the export a retry, the encoder makes no
    // further shared read — it would act on a view the attempt cannot keep. A region-0
    // `OrderedCollection` described through its kernel layout reads `array`, `firstIndex` and
    // `lastIndex` one after the other: the attempt read `array` before an ordinary write changed
    // it, so the projection's read of `array` fails its extension, and neither `firstIndex`,
    // `lastIndex` nor the report's `tree` is read after it. The read set holds the attempt's own
    // read of `array` and the report's `source` and `errors`, read before the conflict.
    let mut s = Session::open();
    let mut owner = s.interp.new_process(&mut s.heap).expect("a process");
    let failure = s.build_in(
        &mut owner,
        "ProjectionFailureFixture report: (ProjectionReportFixture source: 'src' \
            errors: (OrderedCollection new add: 'e1'; add: 'e2'; yourself) tree: nil)",
    );
    let report = s.heap.slot(s.pin(failure), REPORT);
    let errors = s.heap.slot(report, ERRORS);
    let elements = s.heap.slot(errors, 0);
    assert_eq!(
        s.class_name(elements),
        "Array",
        "OrderedCollection's `array`"
    );
    for object in [report, errors, elements] {
        s.heap.set_tag(object, Tag(IMAGE_SHARED_TAG));
    }
    let tables = Arc::clone(&s.interp.authority);
    let attempt = AttemptId((1 << 41) + 31);
    s.open_record(&mut owner, attempt);
    let array = s.slot_of(failure, Some(REPORT), ERRORS);
    let array = match array {
        Location::Slot { object, .. } => Location::Slot {
            object: s.heap.slot(object, ERRORS),
            slot: 0,
        },
        other => other,
    };
    let read = AttemptAccess::of(owner.attempt.as_deref_mut().expect("a record"))
        .read_shared(&tables, &s.heap, array)
        .expect("in the attempt's view");
    shared::plain_write(&tables, &s.heap, array, read).expect("an ordinary write");
    let receiving = Domain::Process(owner.pid);
    assert_eq!(
        s.encode_for(
            &mut owner,
            failure,
            Recipient::AbortBoundary { attempt, receiving }
        ),
        Err(Encoded::Retry(Conflict::ReadInvalidated))
    );
    let census = Session::census(&owner);
    assert_eq!(
        census.reads.stripes, 3,
        "`array` (the attempt's), `source`, `errors`: {census:?}"
    );
}
