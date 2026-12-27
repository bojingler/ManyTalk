//! The stand-in of a remote object at the interpreter's level (ADR-T01 D.1–D.4, F row H1; the
//! decision T10; slice tessera-hood-standin), over the kernel image built
//! from `corpus/` and booted: `standInNew`'s object — the fixture's class in its header with H0's
//! `REMOTE`, identity branch, `Bytes` of 24, tag 1, the OID's hash, the OID and the big-endian
//! timeline its body — and the send path's two outcomes in every mode a doit reaches: ordinary
//! execution, a transaction's attempt (`Transaction atomic:`), and restricted and broader Level 0
//! (`--level0`, `--level0=broad`), whose continuation and chain send as ordinary execution does
//! and whose speculative attempts drop at a forward and re-execute it inline. A hit runs the
//! stand-ins' protocol (`RemoteStandIn`'s own methods), a miss arrives at the class side's
//! `remoteForward:arguments:to:` with the selector, the arguments and the stand-in — never an
//! inherited method, whatever `Object` defines. Every answer is the same in every mode. The image
//! is built once per test binary.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_core::layout::{class_object, stand_in};
use mt_core::{Branch, Format, Oop, Tag};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::Level0Form;
use mt_interp::{
    AllocContext, BigIntegerOps, CompareOp, CompileRequest, CompletionFailure, Executor, Host,
    HostError, IntegerOp, Interpreter, PrimitiveRegistry, Run, ValueSemantics,
};
use mt_sched::{Mode, Scheduler};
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

/// The kernel image as `manytalk build` makes it (ADR-009): lowered, booted, its actors drained,
/// saved — `RemoteStandInFixture`'s class side holding the stand-in its `initialize` made.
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
        let (lowered, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new()))
            .expect("the corpus lowers into an image");
        let mut s = Session::over(&lowered, None);
        let bootstrap = mt_interp::runtime::find_symbol(&s.heap, &s.interp, "bootstrap")
            .expect("SystemDictionary>>bootstrap is in the image");
        let mut boot = s
            .interp
            .new_shared_process(&mut s.heap)
            .expect("a boot process");
        // Read after the process's creation, which may collect.
        let smalltalk = s.heap.slot(
            s.heap.image_root(),
            mt_core::layout::special_objects::SMALLTALK,
        );
        s.interp
            .start_send(&mut s.heap, &mut boot, smalltalk, bootstrap, &[])
            .expect("the boot starts");
        let pid = Executor::new(&mut s.interp, &mut s.heap)
            .admit(boot)
            .expect("admitted");
        match Executor::new(&mut s.interp, &mut s.heap).run_until(pid, Some(2_000_000_000), None) {
            Run::Done(_) => {}
            other => panic!(
                "Smalltalk bootstrap: {other:?}\n{}",
                s.transcript.lock().unwrap()
            ),
        }
        let nil = s.interp.nil();
        assert_eq!(
            Executor::new(&mut s.interp, &mut s.heap).run_all(Some(2_000_000_000)),
            Run::Done(nil),
            "the boot's actors drain"
        );
        let roots = s
            .interp
            .persist_actors(&mut s.heap)
            .expect("every actor is idle");
        let mut meta = mt_boot::read_header(&lowered).expect("a header").meta;
        meta.flags |= mt_boot::image_flags::IMAGE_FLAG_BOOTED;
        let byte_array = s
            .interp
            .well_known_class(mt_core::layout::well_known_classes::BYTE_ARRAY)
            .expect("ByteArray");
        let state = s.values.state().to_bytes();
        let values = Arc::clone(&s.values);
        let Session { mut heap, .. } = s;
        mt_boot::save_heap(
            &mut heap,
            byte_array,
            &state,
            &mut |heap, oop| {
                values
                    .complete_bytes(heap, oop)
                    .map_err(mt_boot::CompleterError::Values)
            },
            &meta,
            roots.as_ref().map_or(&[], |roots| roots.as_slice()),
        )
        .expect("the heap saves")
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

/// `BigIntegerOps` over `mt_values`, as `manytalk` installs it.
struct BigInts(Values);

fn map_op(op: IntegerOp) -> mt_values::IntegerOp {
    use mt_values::IntegerOp as V;
    match op {
        IntegerOp::Add => V::Add,
        IntegerOp::Sub => V::Sub,
        IntegerOp::Mul => V::Mul,
        IntegerOp::FloorDiv => V::FloorDiv,
        IntegerOp::FloorMod => V::FloorMod,
        IntegerOp::Quo => V::Quo,
        IntegerOp::Rem => V::Rem,
        IntegerOp::BitAnd => V::BitAnd,
        IntegerOp::BitOr => V::BitOr,
        IntegerOp::BitXor => V::BitXor,
        IntegerOp::BitShift => V::BitShift,
    }
}

impl BigIntegerOps for BigInts {
    fn arithmetic(
        &self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        alloc: AllocContext,
        op: IntegerOp,
        a: Oop,
        b: Oop,
    ) -> Option<Oop> {
        let (x, y) = (self.0.integer_of(heap, a)?, self.0.integer_of(heap, b)?);
        let r = mt_values::integer_arithmetic(map_op(op), &x, &y).ok()?;
        self.0.alloc_integer(heap, alloc.worker, roots, &r).ok()
    }

    fn compare(&self, heap: &Heap, op: CompareOp, a: Oop, b: Oop) -> Option<bool> {
        let (x, y) = (self.0.integer_of(heap, a)?, self.0.integer_of(heap, b)?);
        let ordering = mt_values::integer_compare(&x, &y);
        Some(match op {
            CompareOp::Less => ordering.is_lt(),
            CompareOp::Greater => ordering.is_gt(),
            CompareOp::LessOrEqual => ordering.is_le(),
            CompareOp::GreaterOrEqual => ordering.is_ge(),
        })
    }
}

/// A host that keeps the transcript and the unhandled-exception reports.
struct TestHost {
    transcript: Arc<Mutex<String>>,
}

impl Host for TestHost {
    fn transcript_write(&mut self, bytes: &[u8]) {
        self.transcript
            .lock()
            .unwrap()
            .push_str(&String::from_utf8_lossy(bytes));
    }

    fn compile_and_install(
        &mut self,
        _heap: &mut Heap,
        _roots: &mut dyn Roots,
        _source: &str,
        _request: CompileRequest,
    ) -> Result<Oop, HostError> {
        Err(HostError::Unsupported)
    }

    fn net_operation(
        &mut self,
        _heap: &mut Heap,
        _roots: &mut dyn Roots,
        _op: &str,
        _args: &[Oop],
    ) -> Result<Oop, HostError> {
        Err(HostError::Unsupported)
    }
}

struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
    transcript: Arc<Mutex<String>>,
}

/// The stand-in every doit makes: the fixture's class, an OID whose last four bytes are
/// `0C 0D 0E 0F`, timeline 7.
const STAND_IN: &str = "(RemoteStandIn for: RemoteStandInFixture oid: #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] timeline: 7)";

impl Session {
    /// A session over the booted image under the reference executor, Level 0 in `form` when one
    /// is given (`--level0`, `--level0=broad`; ADR-022 A.1, ADR-028 A.2).
    fn open(form: Option<Level0Form>) -> Session {
        Session::over(image_bytes(), form)
    }

    fn over(bytes: &[u8], form: Option<Level0Form>) -> Session {
        let opened = open_image_bytes(bytes, HeapConfig::default().base).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed: 1 }).with_quantum(64));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        mt_tx::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        interp.set_big_integers(Box::new(BigInts(Values::new(&heap, *values.known()))));
        let transcript = Arc::new(Mutex::new(String::new()));
        interp.set_host(Box::new(TestHost {
            transcript: Arc::clone(&transcript),
        }));
        interp
            .restore_actors(&heap, &persisted)
            .expect("the image's actors restore");
        if let Some(form) = form {
            interp.world.set_level0_form(form);
        }
        Session {
            heap,
            interp,
            values,
            transcript,
        }
    }

    /// Runs `source` in a process of its own and answers its value, pinned.
    fn run(&mut self, source: &str) -> Oop {
        self.run_on(None, source)
    }

    /// [`run`](Self::run) with the value at `pinned` as `self`, in a method of its class.
    fn run_on(&mut self, pinned: Option<usize>, source: &str) -> Oop {
        let nil = self.interp.nil();
        let receiver = pinned.map_or(nil, |at| self.interp.pinned_roots()[at]);
        let effects = registry()
            .table()
            .into_iter()
            .map(|(name, effect)| (name.to_string(), effect))
            .collect();
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            &format!("[ {source} ] value"),
            receiver,
            None,
            &effects,
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        let receiver = pinned.map_or(nil, |at| self.interp.pinned_roots()[at]);
        let process = self
            .interp
            .spawn(&mut self.heap, receiver, method, &[])
            .expect("spawn");
        let pid = Executor::new(&mut self.interp, &mut self.heap)
            .admit(process)
            .expect("admitted");
        match Executor::new(&mut self.interp, &mut self.heap).run_until(
            pid,
            Some(200_000_000),
            None,
        ) {
            Run::Done(v) => {
                self.interp.pinned().push(v);
                v
            }
            other => panic!("{source}: {other:?}\n{}", self.transcript.lock().unwrap()),
        }
    }

    /// The `printString` of `source`'s value.
    fn eval(&mut self, source: &str) -> String {
        let v = self.run(&format!("[ {source} ] value printString"));
        String::from_utf8_lossy(self.heap.bytes(v)).into()
    }
}

#[test]
fn a_stand_in_is_its_class_its_bit_its_hash_and_its_body() {
    // ADR-T01 D.1 (T10): the header names the fixture's class and has REMOTE; identity branch,
    // Bytes of 24, tag 1 (immutable contents), the identity hash the OID's last four bytes
    // big-endian modulo 2^30 (TESSERA edition 18 R5.4); the body the OID, then the timeline.
    let mut s = Session::open(None);
    let oop = s.run(
        "RemoteStandIn for: RemoteStandInFixture oid: #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 255] \
         timeline: 16r0102030405060708",
    );
    let fixture = s
        .interp
        .global(&s.heap, "RemoteStandInFixture")
        .expect("the fixture class");
    let index = s.heap.slot(fixture, class_object::CLASS_INDEX);
    let h0 = s.heap.header0(oop);
    let h1 = s.heap.header1(oop);
    assert!(h0.remote(), "{h0:?}");
    assert_eq!(
        Oop::small_integer(i64::from(h0.class_index().get())).unwrap(),
        index
    );
    assert_eq!(
        (h0.format(), h0.branch(), h0.completed(), h0.size()),
        (Some(Format::Bytes), Branch::Identity, false, 24)
    );
    assert_eq!(h1.tag(), Tag::VALUE);
    assert_eq!(h1.ident_hash(), 0x0C0D_0EFF & stand_in::HASH_MASK);
    let mut expected: Vec<u8> = (0..15).collect();
    expected.push(255);
    expected.extend_from_slice(&0x0102_0304_0506_0708u64.to_be_bytes());
    assert_eq!(s.heap.bytes(oop), expected.as_slice());
    // basicNew of the same class: an ordinary resident, no bit, its class's shape.
    let resident = s.run("RemoteStandInFixture basicNew");
    let h0 = s.heap.header0(resident);
    assert!(!h0.remote());
    assert_eq!(h0.format(), Some(Format::Pointers));
    // The boot phase's stand-in travelled in the image with its header (ADR-T01 D.1).
    let persisted = s.run("RemoteStandInFixture persisted");
    assert!(s.heap.header0(persisted).remote());
    assert_eq!(s.heap.header1(persisted).tag(), Tag::VALUE);
}

#[test]
fn a_send_to_a_stand_in_hits_the_protocol_or_forwards_in_every_mode() {
    let modes = [None, Some(Level0Form::Restricted), Some(Level0Form::Broad)];
    let cases: Vec<(String, &str)> = vec![
        // Hits: the stand-ins' protocol, with the stand-in as receiver.
        (format!("{STAND_IN} class name"), "#RemoteStandInFixture"),
        (format!("{STAND_IN} yourself isRemote"), "true"),
        (format!("{STAND_IN} timeline"), "7"),
        (format!("{STAND_IN} identityHash"), "202182159"),
        (format!("{STAND_IN} == {STAND_IN}"), "true"),
        (
            format!(
                "{STAND_IN} == (RemoteStandIn for: RemoteStandInFixture oid: \
                 #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] timeline: 8)"
            ),
            "false",
        ),
        (format!("{STAND_IN} ~~ {STAND_IN}"), "false"),
        (format!("({STAND_IN} isKindOf: RemoteObject)"), "true"),
        (format!("({STAND_IN} respondsTo: #balance)"), "true"),
        (
            format!("{STAND_IN} printString"),
            "'a RemoteStandInFixture (remote 000102030405060708090a0b0c0d0e0f)'",
        ),
        // Misses: forwarded to the class side with the selector and the arguments.
        (format!("({STAND_IN} deposit: 5) first"), "#deposit:"),
        (format!("(({STAND_IN} deposit: 5) at: 2) first"), "5"),
        (
            format!("| s | s := {STAND_IN}. ((s deposit: 5) at: 3) == s"),
            "true",
        ),
        // What `Object` defines is no part of the protocol: never an inherited method.
        (format!("({STAND_IN} shallowCopy) first"), "#shallowCopy"),
        (format!("({STAND_IN} instVarAt: 1) first"), "#instVarAt:"),
        // `perform:` is the stand-ins' own (ADR-T01 D.3, ADR-004's note for TESSERA's merge): it
        // sends its selector again, so `==` is the runtime's (D190) and a miss is forwarded as
        // itself, never as `perform:`.
        (format!("({STAND_IN} perform: #balance) first"), "#balance"),
        (format!("{STAND_IN} perform: #== with: {STAND_IN}"), "true"),
        (format!("{STAND_IN} perform: #~~ with: 3"), "true"),
        (
            format!("({STAND_IN} perform: #class) name"),
            "#RemoteStandInFixture",
        ),
        // `=` with a value is the runtime's and sends nothing, on either side (§1.7.4).
        (format!("{STAND_IN} = 3"), "false"),
        (format!("3 = {STAND_IN}"), "false"),
        (format!("{STAND_IN} ~= #(3)"), "true"),
        (format!("{STAND_IN} hash = {STAND_IN} identityHash"), "true"),
        // Inside a transaction's attempt.
        (
            format!("Transaction atomic: [ ({STAND_IN} deposit: 5) first ]"),
            "#deposit:",
        ),
        (
            format!("Transaction atomic: [ {STAND_IN} class name ]"),
            "#RemoteStandInFixture",
        ),
        // Repeated, so that Level 0 considers the loop's sends and the attempts it issues meet
        // hits and forwards.
        (
            format!(
                "| s | s := {STAND_IN}. (1 to: 200) inject: 0 into: [ :sum :i | \
                 sum + ((s deposit: i) at: 2) first + (s timeline) ]"
            ),
            "21500",
        ),
        (
            format!(
                "| s | s := {STAND_IN}. (1 to: 200) inject: 0 into: [ :sum :i | \
                 (s yourself == s) ifTrue: [ sum + 1 ] ifFalse: [ sum ] ]"
            ),
            "200",
        ),
        // An unrouted class: RemoteObject's default.
        (
            "[ (RemoteStandIn for: RemoteStandInUnroutedFixture oid: \
             #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] timeline: 1) reserve: 3 ] \
             on: RemoteRouteMissing do: [ :e | e return: e selector ]"
                .to_string(),
            "#reserve:",
        ),
    ];
    for form in modes {
        let mut s = Session::open(form);
        for (source, expected) in &cases {
            assert_eq!(s.eval(source), *expected, "{form:?}: {source}");
        }
        // Under Level 0 the loops' sends were attempted: some accepted, some dropped by a guard —
        // a forward, a stand-in made or read — and re-executed inline, with the same answers.
        let counts = s.interp.world.level0_counters().snapshot();
        let (attempts, accepted, by_guard) = (counts[1], counts[2], counts[4]);
        if form.is_some() {
            assert!(
                attempts > 0 && accepted > 0 && by_guard > 0,
                "{form:?}: {counts:?}"
            );
        } else {
            assert_eq!(attempts, 0);
        }
    }
}

/// §1.12 (ADR-T01 D.3 as amended): where `a` or `b` is a stand-in, `a = b` is `a == b` and `~=` its
/// negation. The runtime answers them whatever sends them. So a class whose `=` agrees with everything is
/// not asked, the stand-in's or the other object's, and nothing goes to a home, for which
/// `RemoteAgreeingFixture` and the unrouted fixture have no route: a forward would signal
/// `RemoteRouteMissing`.
#[test]
fn equality_with_a_stand_in_is_identity_in_every_mode() {
    let oid = "#[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15]";
    let made = |class: &str, timeline: u32| {
        format!("(RemoteStandIn for: {class} oid: {oid} timeline: {timeline})")
    };
    for form in [None, Some(Level0Form::Restricted), Some(Level0Form::Broad)] {
        let mut s = Session::open(form);
        let mut check = |source: &str, expected: &str| {
            assert_eq!(s.eval(source), expected, "{form:?}: {source}");
        };
        for class in [
            "RemoteStandInFixture",
            "RemoteAgreeingFixture",
            "RemoteStandInUnroutedFixture",
        ] {
            let (one, same, other) = (made(class, 7), made(class, 7), made(class, 8));
            let resident = format!("{class} basicNew");
            for (receiver, argument, equal) in [
                (&*same, true),
                (&*other, false),
                (&*resident, false),
                ("RemoteAgreeingFixture basicNew", false),
                ("ConformanceWrapper new", false),
                ("(OrderedCollection with: 3)", false),
            ]
            .into_iter()
            .flat_map(|(other, equal)| [(&*one, other, equal), (other, &*one, equal)])
            {
                let pair = format!("| a b | a := {receiver}. b := {argument}. ");
                for sent in [
                    "a = b",
                    "(a ~= b) not",
                    "a perform: #= with: b",
                    "a perform: #= withArguments: (Array with: b)",
                    "(a perform: #~= with: b) not",
                    "Transaction atomic: [ a = b ]",
                    "Transaction atomic: [ (a ~= b) not ]",
                    // Repeated, so that Level 0 considers the loop's sends.
                    "((1 to: 200) inject: 0 into: [ :sum :i | (a = b) == (a ~= b) not \
                     ifTrue: [ sum + ((a = b) ifTrue: [ 1 ] ifFalse: [ 0 ]) ] ifFalse: [ -1 ] ]) = 200",
                ] {
                    check(&format!("{pair}{sent}"), &equal.to_string());
                }
            }
            check(
                &format!(
                    "| a b c | a := {one}. b := {same}. c := {other}. \
                     [ (a = b) & (a ~= c) & (a = c) not & (a ~= b) not ] future value"
                ),
                "true",
            );
            // What `Set` and `includes:` ask agrees with the hash.
            check(
                &format!("(Set new add: {one}; add: {same}; add: {other}; yourself) size"),
                "2",
            );
            check(
                &format!("(OrderedCollection with: {one}) includes: {same}"),
                "true",
            );
            // `hash` is `identityHash`, whatever the class's own answers (`RemoteAgreeingFixture`'s 0).
            for sent in [
                "s hash",
                "s perform: #hash",
                "s perform: #hash withArguments: #()",
                "Transaction atomic: [ s hash ]",
                "(1 to: 200) inject: 0 into: [ :hash :i | s hash ]",
            ] {
                let source = format!("| s | s := {one}. {{ s identityHash. {sent} }}");
                check(&source, "#(202182159 202182159)");
            }
            // `super =` in a method, and in a class's own `=`: the inherited one, which would answer true, is
            // not activated.
            check(
                &format!(
                    "| s w t | s := {one}. w := ConformanceTaggedWrapper tag: true answering: true. \
                     t := ConformanceTargetWrapper on: s. \
                     {{ (1 to: 200) anySatisfy: [ :i | w superEquals: s ]. t = w. t ~= w. w activations. \
                     t activations }}"
                ),
                "#(false false true 0 0)",
            );
            // The other object's `=`, which would answer true, is never activated.
            check(
                &format!(
                    "| w s | w := ConformanceWrapper new. s := {one}. 1 to: 200 do: [ :i | \
                     (w = s) | (s = w) | (w ~= s) not | (s ~= w) not ifTrue: [ w = w ] ]. w activations"
                ),
                "0",
            );
        }
        // Through `super`, in a method that runs with a stand-in as its receiver.
        for class in ["RemoteStandInFixture", "RemoteAgreeingFixture"] {
            for (timeline, expected) in [(7, "true"), (8, "false")] {
                for sent in ["super = other", "(super ~= other) not"] {
                    s.run(&made(class, 7));
                    let receiver = s.interp.pinned_roots().len() - 1;
                    let other = made(class, timeline);
                    let source = format!("| other | other := {other}. ({sent}) printString");
                    let answer = s.run_on(Some(receiver), &source);
                    let answer = String::from_utf8_lossy(s.heap.bytes(answer)).into_owned();
                    assert_eq!(answer, expected, "{form:?}: {class}, {source}");
                }
            }
        }
    }
}

#[test]
fn the_maker_refuses_before_any_effect() {
    let mut s = Session::open(None);
    for (class, oid, timeline) in [
        ("Object", "#[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15]", "1"),
        (
            "RemoteObject",
            "#[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15]",
            "1",
        ),
        (
            "RemoteStandIn",
            "#[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15]",
            "1",
        ),
        ("RemoteStandInFixture", "#[0 1 2]", "1"),
        (
            "RemoteStandInFixture",
            "#[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15]",
            "-1",
        ),
        (
            "RemoteStandInFixture",
            "#[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15]",
            "(2 raisedTo: 64)",
        ),
    ] {
        let source = format!(
            "[ RemoteStandIn for: {class} oid: {oid} timeline: {timeline}. #made ] \
             on: InvalidArgument do: [ :e | e return: #refused ]"
        );
        assert_eq!(s.eval(&source), "#refused", "{source}");
    }
    assert_eq!(
        s.eval(
            "(RemoteStandIn for: RemoteStandInFixture oid: #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] \
             timeline: (2 raisedTo: 64) - 1) timeline = ((2 raisedTo: 64) - 1)"
        ),
        "true"
    );
}
