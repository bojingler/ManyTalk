//! The trusted encoder at a transaction's abort boundary (ADR-019 L.3; slice WS-X1.1), over the
//! kernel image built from `corpus/`, against the chunks of an attempt opened on the heap by hand:
//! the recipient's verdicts against the chunks (an identity object the attempt allocated refused
//! whatever its class, also embedded in a value; the receiving domain's own storage from before
//! surviving), values the attempt built copied out with their class, fields and hash, the
//! description and everything it holds allocated outside the chunks, and the descriptive
//! delivery of a violation — then the attempt discarded and the heap collected, which clears no
//! reference into its chunks (ADR-019 B.7) and leaves every description whole. The image is built
//! once per test binary.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use mt_authority::Domain;
use mt_authority::boundary::Recipient;
use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::layout::{IMAGE_SHARED_TAG, failure_description as fd};
use mt_core::{AttemptId, Branch, Oop, Tag, WorkerId};
use mt_facilities::failure::{Encoded, Limits, encode};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::{CompletionFailure, Interpreter, PrimitiveRegistry, ValueSemantics};
use mt_process::Process;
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
    fn semantic_equal(&self, heap: &Heap, a: Oop, b: Oop) -> bool {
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
    s.heap.set_slot(exception, 4, before_oop);
    s.heap.set_slot(exception, 3, free);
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
    // The fixture's `payload`, after `messageText`, `signalContext` and `cause`.
    let original = s.heap.slot(s.pin(typed), 3);
    assert_eq!(s.heap.attempt_of(original), Some(attempt));
    assert_eq!(
        s.values.semantic_hash(&s.heap, payload),
        s.values.semantic_hash(&s.heap, original)
    );
    assert!(s.values.semantic_equal(&s.heap, payload, original));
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
