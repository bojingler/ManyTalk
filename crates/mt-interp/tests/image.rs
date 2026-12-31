//! Runs corpus methods from a kernel image built from `corpus/` with `mt-boot` (a
//! dev-dependency): the real classes, symbols, globals and compiled methods, through the same
//! interpreter the hand-built tests use. The image is built once per test binary.

use std::path::Path;
use std::sync::OnceLock;
use std::sync::{Arc, Mutex};

use mt_boot::{
    BootOptions, RuntimeClassSpec, ValuesCompleter, build_image_bytes, open_image_bytes_with,
    plan_corpus,
};
use mt_core::{Oop, WorkerId};
use mt_heap::method_dictionary::MethodDictionary;
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::declarations::satisfies;
use mt_interp::{
    AllocContext, BigIntegerOps, ClassDefinitionSpec, ClassSideBinding, CompareOp, CompileRequest,
    CompletionFailure, DeclaredBindingsUpdate, Host, HostError, IntegerOp, Interpreter,
    PrimitiveRegistry, Step, ValueSemantics,
};
use mt_process::Process;
use mt_syntax::tonel::{ClassKind, InstanceShape};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

/// The registry `manytalk` assembles (ADR-011 C.4): the kernel table, then the facilities
/// (shared storage, the encoder), which the corpus's class-side initialisers use at boot.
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

/// `ValueSemantics` over `mt_values::Values`: the straight mapping the host glue uses.
struct Semantics(Values);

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

/// `BigIntegerOps` over `mt_values`.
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

/// A host that keeps the transcript (unhandled-exception reports included) and regenerates a
/// class's declared bindings for `classUpdate`, as `manytalk`'s does.
struct ReportHost(Arc<Mutex<String>>, Values);

impl Host for ReportHost {
    fn transcript_write(&mut self, bytes: &[u8]) {
        self.0
            .lock()
            .unwrap()
            .push_str(&String::from_utf8_lossy(bytes));
    }

    fn update_declared_bindings(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        class: Oop,
        additions: &[ClassSideBinding],
    ) -> Result<DeclaredBindingsUpdate, HostError> {
        let additions: Vec<_> = additions
            .iter()
            .map(|a| {
                mt_boot::runtime_declaration(a.form.marker(), &a.name, a.rule.as_deref()).unwrap()
            })
            .collect();
        mt_boot::update_declared_bindings(heap, roots, &self.1, class, &additions)
            .map(|updated| DeclaredBindingsUpdate {
                method: updated.method,
                bindings: updated.bindings,
            })
            .map_err(|e| HostError::Compilation(e.to_string()))
    }

    fn define_class(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        spec: &ClassDefinitionSpec,
    ) -> Result<Oop, HostError> {
        let declarations = |list: &[ClassSideBinding]| {
            list.iter()
                .map(|d| {
                    mt_boot::runtime_declaration(d.form.marker(), &d.name, d.rule.as_deref())
                        .unwrap()
                })
                .collect::<Vec<_>>()
        };
        let spec = RuntimeClassSpec {
            name: spec.name.clone(),
            superclass: spec.superclass,
            kind: ClassKind::Identity,
            shape: InstanceShape::Normal,
            instance_variables: spec.instance_variables.clone(),
            equality_key: None,
            constraints: Vec::new(),
            class_variables: declarations(&spec.class_variables),
            class_instance_variables: declarations(&spec.class_instance_variables),
            category: spec.category.clone(),
            package: spec.package.clone(),
            comment: spec.comment.clone(),
            escape_schema: None,
            export_projection: None,
            seal: false,
        };
        mt_boot::define_class(heap, roots, &self.1, &spec)
            .map_err(|e| HostError::Compilation(e.to_string()))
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
    known: mt_values::KnownClasses,
    transcript: Arc<Mutex<String>>,
    /// The one process every expression of the session runs in (objects it creates are its
    /// own; a second process would meet `OwnershipError` reading them).
    process: Process,
}

/// The interpreter's roots and the process's, as `Interpreter::alloc` hands them, for the
/// allocations of `mt-values`.
struct BothRoots<'a>(&'a mut Interpreter, &'a mut Process);

impl Roots for BothRoots<'_> {
    fn trace(&mut self, visit: mt_heap::Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.0.trace(visit, visitor);
        self.1.trace(visit, visitor);
    }
}

impl Session {
    fn open() -> Session {
        Session::open_with(HeapConfig::default())
    }

    fn open_with(config: HeapConfig) -> Session {
        let opened = open_image_bytes_with(image_bytes(), config).expect("the image opens");
        let known = *opened.values.known();
        let heap = opened.heap;
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        interp.set_value_semantics(Box::new(Semantics(opened.values)));
        interp.set_big_integers(Box::new(BigInts(Values::new(&heap, known))));
        let transcript = Arc::new(Mutex::new(String::new()));
        interp.set_host(Box::new(ReportHost(
            transcript.clone(),
            Values::new(&heap, known),
        )));
        let mut heap = heap;
        // The in-image boot phase (ADR-009), as `manytalk build` runs it: `Smalltalk bootstrap`
        // in a shared process initialises the `#globals` instances and the class-side state
        // that must live in shared storage (ADR-011 E.3).
        let smalltalk = heap.slot(
            heap.image_root(),
            mt_core::layout::special_objects::SMALLTALK,
        );
        let bootstrap = mt_interp::runtime::find_symbol(&heap, &interp, "bootstrap")
            .expect("SystemDictionary>>bootstrap is in the image");
        let mut boot = interp.new_shared_process(&mut heap).unwrap();
        interp
            .start_send(&mut heap, &mut boot, smalltalk, bootstrap, &[])
            .unwrap();
        loop {
            match interp.step(&mut heap, &mut boot) {
                // A yield offers the worker to other processes — the turns of the actor the
                // boot spawns (ADR-017 H), which these tests never run: the boot goes on.
                Step::Continue | Step::Yield => {}
                Step::Done(_) => break,
                other => panic!(
                    "Smalltalk bootstrap: {other:?}\n{}",
                    transcript.lock().unwrap()
                ),
            }
        }
        let process = interp.new_process(&mut heap).unwrap();
        Session {
            heap,
            interp,
            known,
            transcript,
            process,
        }
    }

    fn symbol(&self, name: &str) -> Oop {
        mt_interp::runtime::find_symbol(&self.heap, &self.interp, name)
            .unwrap_or_else(|| panic!("symbol #{name} is not in the image"))
    }

    fn global(&self, name: &str) -> Oop {
        self.interp
            .global(&self.heap, name)
            .unwrap_or_else(|| panic!("global {name} is not in the image"))
    }

    fn string(&mut self, text: &str) -> Oop {
        let s = self
            .interp
            .new_string(&mut self.heap, &mut self.process, text)
            .unwrap();
        self.interp.pinned().push(s);
        s
    }

    /// A completed ByteArray of `bytes`, pinned.
    fn byte_array(&mut self, bytes: &[u8]) -> Oop {
        let b = self
            .interp
            .new_byte_value(
                &mut self.heap,
                &mut self.process,
                mt_core::layout::well_known_classes::BYTE_ARRAY,
                bytes,
            )
            .unwrap();
        self.interp.pinned().push(b);
        b
    }

    fn float(&mut self, value: f64) -> Oop {
        let values = Values::new(&self.heap, self.known);
        let f = values
            .alloc_float(
                &mut self.heap,
                WorkerId(0),
                &mut BothRoots(&mut self.interp, &mut self.process),
                value,
            )
            .unwrap();
        self.interp.pinned().push(f);
        f
    }

    fn float_of(&self, oop: Oop) -> Option<f64> {
        Values::new(&self.heap, self.known).float_of(&self.heap, oop)
    }

    /// Sends `selector` to `receiver` in a fresh process (ordinary dispatch) and runs it to
    /// completion.
    fn send(&mut self, receiver: Oop, selector: &str, args: &[Oop]) -> Step {
        let sel = self.symbol(selector);
        self.interp
            .start_send(&mut self.heap, &mut self.process, receiver, sel, args)
            .unwrap();
        // A bounded run: an interpreted loop that never ends is reported with its frames. A
        // yield offers the worker to other processes — the turns of the system services a code
        // modification notifies (ADR-017 J), which these tests never run: the send goes on.
        for _ in 0..50_000_000u64 {
            match self.interp.step(&mut self.heap, &mut self.process) {
                Step::Continue | Step::Yield => {}
                other => return other,
            }
        }
        panic!(
            "{selector}: step budget exhausted
{}
transcript:
{}",
            describe(self),
            self.transcript.lock().unwrap()
        )
    }

    /// The interpreter's steps of [`eval`](Self::eval)'s send, its answer pinned.
    fn steps(&mut self, receiver: Oop, selector: &str, args: &[Oop]) -> u64 {
        let sel = self.symbol(selector);
        self.interp
            .start_send(&mut self.heap, &mut self.process, receiver, sel, args)
            .unwrap();
        for steps in 1..=50_000_000 {
            match self.interp.step(&mut self.heap, &mut self.process) {
                Step::Continue | Step::Yield => {}
                Step::Done(v) => {
                    self.interp.pinned().push(v);
                    return steps;
                }
                other => panic!("{selector}: {other:?}\n{}", describe(self)),
            }
        }
        panic!("{selector}: step budget exhausted")
    }

    fn eval(&mut self, receiver: Oop, selector: &str, args: &[Oop]) -> Oop {
        match self.send(receiver, selector, args) {
            Step::Done(v) => {
                self.interp.pinned().push(v);
                v
            }
            other => panic!(
                "{selector}: {other:?}
{}
transcript:
{}",
                describe(self),
                self.transcript.lock().unwrap()
            ),
        }
    }

    fn text(&self, oop: Oop) -> String {
        String::from_utf8_lossy(self.heap.bytes(oop)).into_owned()
    }

    fn int(&self, oop: Oop) -> i64 {
        oop.small_integer_value()
            .unwrap_or_else(|| panic!("not a SmallInteger: {oop:?}"))
    }
}

fn describe(s: &Session) -> String {
    s.process
        .frames
        .iter()
        .rev()
        .map(|f| {
            format!(
                "  {:?} {}>>{} pc {}",
                f.kind,
                s.interp.class_name_of(&s.heap, f.receiver),
                s.interp.code_name(&s.heap, f.code),
                f.pc
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The `test*` selectors a test class defines itself, in method-dictionary order.
fn test_selectors(s: &Session, class: Oop) -> Vec<String> {
    MethodDictionary::of_class(&s.heap, class)
        .expect("a method dictionary")
        .expect("a class with one")
        .entries(&s.heap)
        .map(|(selector, _)| s.text(selector))
        .filter(|name| name.starts_with("test") && !name.contains(':'))
        .collect()
}

/// What running one test method produced.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Passed,
    /// A `TestFailure` or an `Error` escaped `runCase`: the exception's class and message.
    Raised(String),
    /// The step budget ran out (an interpreted loop that never ends).
    Looped,
    /// A fatal interpreter error.
    Fatal(String),
}

/// Runs `aTestClass selector: #sel` → `runCase` with a step budget and classifies the outcome.
fn run_case(s: &mut Session, class: Oop, selector: &str) -> Outcome {
    let sel = s.symbol(selector);
    let case = s.eval(class, "selector:", &[sel]);
    let run_case = s.symbol("runCase");
    s.interp
        .start_send(&mut s.heap, &mut s.process, case, run_case, &[])
        .unwrap();
    for _ in 0..5_000_000u64 {
        match s.interp.step(&mut s.heap, &mut s.process) {
            Step::Continue => {}
            Step::Done(_) => return Outcome::Passed,
            Step::Terminated(mt_process::Termination::Unhandled(mt_process::Failed {
                exception: e,
                ..
            })) => {
                let class_name = s.interp.class_name_of(&s.heap, e);
                let text = s
                    .heap
                    .slot(e, mt_core::layout::exception_object::MESSAGE_TEXT);
                let message =
                    if text.is_reference() && s.heap.format(text) == mt_core::Format::Bytes {
                        s.text(text)
                    } else {
                        String::new()
                    };
                return Outcome::Raised(format!("{class_name}: {message}"));
            }
            Step::Terminated(t) => return Outcome::Raised(format!("{t:?}")),
            // `Interpreter::step` absorbs a mode switch (ADR-019 C.1): never answered here.
            Step::Yield | Step::ModeSwitch => {}
            // A process stepped outside the scheduler cannot be woken: a park is a fatal
            // outcome here (the suites below never park; the executor tests cover waits).
            Step::Parked(reason) => {
                return Outcome::Fatal(format!("parked on {reason:?} at\n{}", describe(s)));
            }
            Step::Error(e) => return Outcome::Fatal(format!("{e} at\n{}", describe(s))),
        }
    }
    Outcome::Looped
}

#[test]
fn arithmetic_text_and_floats_from_the_kernel_image() {
    let mut s = Session::open();
    let seven = s.eval(
        Oop::small_integer(3).unwrap(),
        "+",
        &[Oop::small_integer(4).unwrap()],
    );
    assert_eq!(s.int(seven), 7);
    let hello = s.string("hello");
    let size = s.eval(hello, "size", &[]);
    assert_eq!(s.int(size), 5);
    let shout = s.eval(hello, "asUppercase", &[]);
    assert_eq!(s.text(shout), "HELLO");
    let interval = s.eval(
        Oop::small_integer(1).unwrap(),
        "to:",
        &[Oop::small_integer(5).unwrap()],
    );
    let array = s.eval(interval, "asArray", &[]);
    let size = s.eval(array, "size", &[]);
    assert_eq!(s.int(size), 5);
    let includes = s.eval(interval, "includes:", &[Oop::small_integer(3).unwrap()]);
    assert_eq!(
        includes,
        s.interp.true_object(),
        "includes: runs do: with a block and a non-local return"
    );
    let printed = s.eval(interval, "printString", &[]);
    assert_eq!(s.text(printed), "(1 to: 5)");
    let collection = s.eval(array, "asOrderedCollection", &[]);
    let size = s.eval(collection, "size", &[]);
    assert_eq!(s.int(size), 5);
    let two_and_half = s.float(2.5);
    let product = s.eval(two_and_half, "*", &[Oop::small_integer(2).unwrap()]);
    assert_eq!(s.float_of(product), Some(5.0));
    let three75 = s.float(3.75);
    let printed = s.eval(three75, "printString", &[]);
    assert_eq!(s.text(printed), "3.75");
    let big = s.eval(
        Oop::small_integer(2).unwrap(),
        "raisedTo:",
        &[Oop::small_integer(70).unwrap()],
    );
    let back = s.eval(big, "printString", &[]);
    assert_eq!(s.text(back), "1180591620717411303424");
}

#[test]
fn a_floats_ieee_bytes_round_trip_through_the_kernel_image() {
    // ADR-T01 E.2, F row H9 (TESSERA's decision T12; slice tessera-hood-tx-float):
    // `Float >> ieeeBytes` answers a fresh completed ByteArray of the binary64 most significant
    // byte first, and `Float class >> fromIeeeBytes:` builds the Float back, bit for bit; the
    // canonical NaN's bytes are 7ff8000000000000, and the bytes of a negative signalling NaN with
    // a payload build it.
    let mut s = Session::open();
    let float_class = s.global("Float");
    for (value, bits) in [
        (0.0, 0x0000_0000_0000_0000_u64),
        (-0.0, 0x8000_0000_0000_0000),
        (1.5, 0x3FF8_0000_0000_0000),
        (f64::MAX, 0x7FEF_FFFF_FFFF_FFFF),
        (f64::MIN_POSITIVE, 0x0010_0000_0000_0000),
        (f64::from_bits(1), 0x0000_0000_0000_0001),
        (f64::INFINITY, 0x7FF0_0000_0000_0000),
        (f64::NEG_INFINITY, 0xFFF0_0000_0000_0000),
        (f64::NAN, 0x7FF8_0000_0000_0000),
    ] {
        let float = s.float(value);
        let bytes = s.eval(float, "ieeeBytes", &[]);
        assert_eq!(s.heap.bytes(bytes), bits.to_be_bytes(), "{value}");
        assert!(s.heap.is_completed(bytes), "{value}: a completed ByteArray");
        let back = s.eval(float_class, "fromIeeeBytes:", &[bytes]);
        assert_eq!(s.float_of(back).map(f64::to_bits), Some(bits), "{value}");
    }
    let payload = s
        .interp
        .new_byte_value(
            &mut s.heap,
            &mut s.process,
            mt_core::layout::well_known_classes::BYTE_ARRAY,
            &0xFFF0_0000_0000_0001_u64.to_be_bytes(),
        )
        .unwrap();
    s.interp.pinned().push(payload);
    let nan = s.eval(float_class, "fromIeeeBytes:", &[payload]);
    assert_eq!(
        s.float_of(nan).map(f64::to_bits),
        Some(0x7FF8_0000_0000_0000),
        "the canonical NaN"
    );
}

#[test]
fn sha384_digests_a_byte_array_through_the_kernel_image() {
    // ADR-T01 F row H6 (slice tessera-hood-sha384): `Sha384 class >> digest:` answers FIPS
    // 180-4's SHA-384 digest of a completed ByteArray as a fresh completed ByteArray of 48 bytes
    // (`sha384Digest`), a new object at every call; `hexDigest:` spells it in lowercase hex; a
    // mebibyte, the largest entry a turn hands it, hashes in one call; anything but a ByteArray
    // fails into the body, which signals `InvalidArgument`.
    let mut s = Session::open();
    let sha384 = s.global("Sha384");
    let abc = s.byte_array(b"abc");
    let abc_digest = "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded163\
                      1a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7";
    let first = s.eval(sha384, "digest:", &[abc]);
    let second = s.eval(sha384, "digest:", &[abc]);
    for digest in [first, second] {
        assert_eq!(s.interp.class_name_of(&s.heap, digest), "ByteArray");
        assert!(s.heap.is_completed(digest), "a completed ByteArray");
        assert_eq!(hex(s.heap.bytes(digest)), abc_digest);
    }
    assert_ne!(first, second, "every call answers a fresh ByteArray");
    let spelled = s.eval(sha384, "hexDigest:", &[abc]);
    assert_eq!(s.text(spelled), abc_digest);
    let empty = s.byte_array(b"");
    let digest = s.eval(sha384, "digest:", &[empty]);
    assert_eq!(
        hex(s.heap.bytes(digest)),
        "38b060a751ac96384cd9327eb1b1e36a21fdb71114be0743\
         4c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b"
    );
    let mebibyte = s.byte_array(&vec![0; 1 << 20]);
    let digest = s.eval(sha384, "digest:", &[mebibyte]);
    assert_eq!(
        hex(s.heap.bytes(digest)),
        "3164673a8ac27576ab5fc06b9adc4ce0aca5bd3025384b1c\
         f2128a8795e747c431e882785a0bf8dc70b42995db388575",
        "2^20 zero bytes, against Python's hashlib.sha384"
    );
    let text = s.string("abc");
    match s.send(sha384, "digest:", &[text]) {
        Step::Terminated(mt_process::Termination::Unhandled(failed)) => {
            let name = s.interp.class_name_of(&s.heap, failed.exception);
            assert_eq!(name, "InvalidArgument");
        }
        other => panic!("a String is refused with InvalidArgument: {other:?}"),
    }
}

#[test]
fn a_host_without_the_trust_suite_checks_no_signature() {
    // ADR-T01 F row H8 (slice tessera-hood-trust): the algorithms are the host's
    // (`Host::trust_verify`), and this one has none, so `trustVerify` fails into its body, which
    // signals: a check nobody can make is not a signature found wrong. `manytalk`'s host has them;
    // `SystemTrustTest` runs there.
    let mut s = Session::open();
    let trust = s.global("SystemTrust");
    let bytes = s.byte_array(b"abc");
    let scheme = s.symbol("composite");
    match s.send(
        trust,
        "verify:of:context:key:scheme:",
        &[bytes, bytes, bytes, bytes, scheme],
    ) {
        Step::Terminated(mt_process::Termination::Unhandled(failed)) => {
            let name = s.interp.class_name_of(&s.heap, failed.exception);
            assert_eq!(name, "SystemTrustError");
        }
        other => panic!("no answer without the suite: {other:?}"),
    }
}

/// A fresh ByteBuffer of the session's process holding `bytes` (`ByteBuffer new:`, then filled
/// by the test's own heap store, not by the primitive under test), pinned: answers its index
/// among the pinned oops, which every collection updates in place.
fn pinned_buffer(s: &mut Session, bytes: &[u8]) -> usize {
    let class = s.global("ByteBuffer");
    let size = Oop::small_integer(bytes.len() as i64).unwrap();
    let buffer = s.eval(class, "new:", &[size]);
    s.heap.set_bytes(buffer, bytes);
    s.interp.pinned().len() - 1
}

#[test]
fn byte_copies_store_what_the_loop_stores_through_the_kernel_image() {
    // ADR-T01 F row H11 (slice tessera-hood-bytes): `ByteBuffer >>
    // replaceFrom:to:with:startingAt:` (`byteBufferReplaceFrom`) stores what the inherited loop
    // stores — forward, index by index — from a ByteArray, another ByteBuffer or the receiver
    // itself, overlapping either way, for every range of a 13-byte buffer (two 64-bit units, the
    // second in part) and every start of the source, and answers the receiver; an empty range
    // changes nothing; an Array of bytes, a kind the primitive refuses, is copied by the
    // method's loop. `ByteArray >> copyFrom:to:` (`byteArrayCopyFrom`) answers a fresh
    // completed ByteArray of every range, the empty one at each end. A range past the receiver's
    // end runs the loop, which stores up to it and signals `SubscriptOutOfBounds`.
    let mut s = Session::open();
    let small = |v: usize| Oop::small_integer(v as i64).unwrap();
    let original: Vec<u8> = (0..13u8).map(|i| i * 17 + 3).collect();
    let other: Vec<u8> = (0..13u8).map(|i| 200 + i).collect();
    let receiver_slot = pinned_buffer(&mut s, &original);
    let buffer_slot = pinned_buffer(&mut s, &other);
    s.byte_array(&other);
    let array_slot = s.interp.pinned().len() - 1;
    for count in 0..=13usize {
        for to in 0..=13 - count {
            for from in 0..=13 - count {
                for kind in ["a ByteArray", "a ByteBuffer", "the receiver"] {
                    let receiver = s.interp.pinned()[receiver_slot];
                    s.heap.set_bytes(receiver, &original);
                    let source = match kind {
                        "a ByteArray" => s.interp.pinned()[array_slot],
                        "a ByteBuffer" => s.interp.pinned()[buffer_slot],
                        _ => receiver,
                    };
                    let mut expected = original.clone();
                    for i in 0..count {
                        expected[to + i] = if source == receiver {
                            expected[from + i]
                        } else {
                            other[from + i]
                        };
                    }
                    let answer = s.eval(
                        receiver,
                        "replaceFrom:to:with:startingAt:",
                        &[small(to + 1), small(to + count), source, small(from + 1)],
                    );
                    let receiver = s.interp.pinned()[receiver_slot];
                    assert_eq!(answer, receiver, "the receiver is answered");
                    assert_eq!(
                        s.heap.bytes(receiver),
                        &expected[..],
                        "{count} bytes from {kind} at {} to {}",
                        from + 1,
                        to + 1
                    );
                }
            }
        }
    }
    let buffer = s.interp.pinned()[buffer_slot];
    assert_eq!(s.heap.bytes(buffer), &other[..], "a source is only read");
    // A source of another kind, an Array of bytes: the primitive fails, and the loop copies it.
    let array_class = s.global("Array");
    s.eval(array_class, "new:", &[small(3)]);
    let elements_slot = s.interp.pinned().len() - 1;
    for (i, byte) in [7, 8, 9].into_iter().enumerate() {
        let elements = s.interp.pinned()[elements_slot];
        s.eval(elements, "at:put:", &[small(i + 1), small(byte)]);
    }
    let receiver = s.interp.pinned()[receiver_slot];
    s.heap.set_bytes(receiver, &original);
    let elements = s.interp.pinned()[elements_slot];
    s.eval(
        receiver,
        "replaceFrom:to:with:startingAt:",
        &[small(11), small(13), elements, small(1)],
    );
    let mut expected = original.clone();
    expected[10..13].copy_from_slice(&[7, 8, 9]);
    let receiver = s.interp.pinned()[receiver_slot];
    assert_eq!(
        s.heap.bytes(receiver),
        &expected[..],
        "an Array's bytes, by the loop"
    );
    for start in 1..=14usize {
        for stop in start - 1..=13 {
            let array = s.interp.pinned()[array_slot];
            let copy = s.eval(array, "copyFrom:to:", &[small(start), small(stop)]);
            assert_eq!(s.interp.class_name_of(&s.heap, copy), "ByteArray");
            assert!(s.heap.is_completed(copy), "a completed ByteArray");
            assert_eq!(
                s.heap.bytes(copy),
                &other[start - 1..stop],
                "{start} to {stop}"
            );
        }
    }
    let receiver = s.interp.pinned()[receiver_slot];
    s.heap.set_bytes(receiver, &original);
    let array = s.interp.pinned()[array_slot];
    match s.send(
        receiver,
        "replaceFrom:to:with:startingAt:",
        &[small(12), small(14), array, small(1)],
    ) {
        Step::Terminated(mt_process::Termination::Unhandled(failed)) => {
            let name = s.interp.class_name_of(&s.heap, failed.exception);
            assert_eq!(name, "SubscriptOutOfBounds");
        }
        step => panic!("a range past the end is the loop's: {step:?}"),
    }
    let mut expected = original.clone();
    expected[11..13].copy_from_slice(&other[..2]);
    let receiver = s.interp.pinned()[receiver_slot];
    assert_eq!(
        s.heap.bytes(receiver),
        &expected[..],
        "the loop's stores before its error"
    );
}

/// Lowercase hexadecimal digits, two per byte.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn conformance_suites_run_from_the_kernel_image() {
    let mut s = Session::open();
    let mut summary = String::new();
    let mut passed_names = Vec::new();
    for class_name in [
        "ConformanceOwnershipTest",
        "SafeCallableTest",
        "ValueEqualityTest",
    ] {
        let class = s.global(class_name);
        for selector in test_selectors(&s, class) {
            let outcome = run_case(&mut s, class, &selector);
            if outcome == Outcome::Passed {
                passed_names.push(format!("{class_name}>>{selector}"));
            }
            summary.push_str(&format!("{class_name}>>{selector}: {outcome:?}\n"));
        }
    }
    summary.push_str("transcript:\n");
    summary.push_str(&s.transcript.lock().unwrap());
    eprintln!("{summary}");
    std::fs::write(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/image-suite-summary.txt"),
        &summary,
    )
    .ok();
    // Every stage-1 row of the ownership and safe-callable suites passes from the image;
    // ValueEqualityTest's declaration tests need `Host::define_value_class` (WS-B2) and
    // `testNumericRepresentationsAgree` loops in the corpus's Fraction coercion
    // (`Fraction numerator: n denominator: 1` answers an Integer, so
    // `Integer>>adaptToFraction:andSend:` never produces a Fraction).
    for expected in [
        "ConformanceOwnershipTest>>testRegionCreationEstablishesDescriptorAndControl",
        "ConformanceOwnershipTest>>testDisjointRangesAllOrNone",
        "ConformanceOwnershipTest>>testStaleRangeDescriptorAfterStructuralMutation",
        "ConformanceOwnershipTest>>testAllocationDomainRestoredOnException",
        "ConformanceOwnershipTest>>testAllocationDomainRestoredOnNonLocalReturn",
        "ConformanceOwnershipTest>>testAllocationDomainRestoredOnNormalReturnAndNesting",
        "SafeCallableTest>>testImmutableBindingsDoNotBypassValidation",
        "SafeCallableTest>>testMutableCapturesRequireExplicitSnapshots",
        "SafeCallableTest>>testEachInvocationReceivesPrivateCells",
        "SafeCallableTest>>testRepeatedInvocationStartsFromTemplate",
        "SafeCallableTest>>testSynchronousInvocationPreservesProcessIdentity",
        "SafeCallableTest>>testInvocationUsesCallerDynamicBindingsHandlersAndAllocationDomain",
        "SafeCallableTest>>testLexicalNonLocalReturnRejectedBeforeConstruction",
        "SafeCallableTest>>testReflectionCannotRecoverSourceCellsOrOmittedBindings",
        "SafeCallableTest>>testInvocationArityIsChecked",
        "ValueEqualityTest>>testEqualValuesEqualHashes",
        "ValueEqualityTest>>testMutableContentsDoNotChangeEnclosingValue",
        "ValueEqualityTest>>testReplacementLeavesSemanticKeysUnchanged",
        "ValueEqualityTest>>testProtectedEqualityNotReplaceable",
        "ValueEqualityTest>>testConstructionRejections",
    ] {
        assert!(
            passed_names.iter().any(|n| n == expected),
            "{expected} did not pass:
{summary}"
        );
    }
}

#[test]
fn rebinding_a_global_is_code_modification() {
    // ADR-014 §3, §28.3: the boot phase sealed every global binding; `Smalltalk at:put:` rebinds
    // one as code modification. Inside a transaction it is refused before any effect with
    // TransactionEffectError (M5 sets `Process::txn`; the test sets it by hand); otherwise the
    // binding takes the value, stays sealed and the code-modification epoch advances.
    let mut s = Session::open();
    let smalltalk = s.global("Smalltalk");
    let fixture = s.global("ClassSideStateFixture");
    let key = s.symbol("ClassSideStateFixture");
    let sealed = |s: &Session| {
        let binding = s
            .interp
            .global_binding(&s.heap, "ClassSideStateFixture")
            .unwrap();
        s.heap.tag(binding) == mt_core::Tag::IMMUTABLE
    };
    assert!(sealed(&s), "the boot phase sealed the global bindings");
    let epoch = s.interp.code_epoch();
    let three = Oop::small_integer(3).unwrap();
    // Sent through `perform:with:with:`, so that the primitive runs below a method activation
    // that the exception can be signalled in.
    let at_put = s.symbol("at:put:");
    s.process.txn = Some(mt_core::AttemptId(1));
    let refused = s.send(smalltalk, "perform:with:with:", &[at_put, key, three]);
    s.process.txn = None;
    match refused {
        Step::Terminated(mt_process::Termination::Unhandled(mt_process::Failed {
            exception: e,
            ..
        })) => {
            assert_eq!(s.interp.class_name_of(&s.heap, e), "TransactionEffectError")
        }
        other => panic!("{other:?}\n{}", s.transcript.lock().unwrap()),
    }
    assert_eq!(s.global("ClassSideStateFixture"), fixture);
    assert_eq!(s.interp.code_epoch(), epoch, "refused before any effect");
    // The unhandled exception ended the session's process; the rest runs in a fresh one.
    s.process = s.interp.new_process(&mut s.heap).unwrap();
    assert_eq!(s.eval(smalltalk, "at:put:", &[key, three]), three);
    assert_eq!(s.global("ClassSideStateFixture"), three);
    assert!(s.interp.code_epoch() > epoch);
    assert!(sealed(&s), "rebinding leaves the binding sealed");
}

/// The globals table's entries in its order: each key's name, the key and its binding's value,
/// read afresh (a send may move them).
fn globals_in_table(s: &Session) -> Vec<(String, Oop, Oop)> {
    use mt_core::layout::{global_binding, globals_table, special_objects};
    let globals = s.heap.slot(s.heap.image_root(), special_objects::GLOBALS);
    let keys = s.heap.slot(globals, globals_table::KEYS);
    let bindings = s.heap.slot(globals, globals_table::BINDINGS);
    let size = s
        .heap
        .slot(globals, globals_table::SIZE)
        .small_integer_value()
        .unwrap() as usize;
    (0..size)
        .map(|i| {
            let key = s.heap.slot(keys, i);
            let binding = s.heap.slot(bindings, i);
            (
                s.text(key),
                key,
                s.heap.slot(binding, global_binding::VALUE),
            )
        })
        .collect()
}

/// The Symbol `name`, interned at run time if the image has none.
fn interned(s: &mut Session, name: &str) -> Oop {
    let string = s.string(name);
    s.eval(string, "asSymbol", &[])
}

/// A Symbol of `name` as a program makes it, in its own storage and not interned; completed on request.
fn made(s: &mut Session, name: &str, complete: bool) -> Oop {
    let symbols = s.global("Symbol");
    let size = Oop::small_integer(name.len() as i64).unwrap();
    let symbol = s.eval(symbols, "basicNew:", &[size]);
    s.interp.pinned().push(symbol);
    s.heap.set_bytes(symbol, name.as_bytes());
    if complete {
        assert_eq!(s.eval(symbol, "complete", &[]), symbol);
    }
    symbol
}

#[test]
fn a_symbol_that_a_program_made_has_its_interned_one() {
    // §1.1: a program cannot tell the two apart. Of a name that the image has and of a new one, the
    // answer is the Symbol of the table, the same each time; it is no other object's.
    let mut s = Session::open();
    for name in ["Object", "notInTheImageYet"] {
        let own = made(&mut s, name, true);
        let first = s.interp.interned_symbol(&mut s.heap, &mut s.process, own);
        let interned = first.unwrap().expect(name);
        assert_ne!(interned.raw(), own.raw(), "{name}");
        assert_eq!(interned, s.symbol(name));
        assert_eq!(s.heap.bytes(interned), name.as_bytes());
        let again = s
            .interp
            .interned_symbol(&mut s.heap, &mut s.process, interned);
        assert_eq!(again.unwrap(), Some(interned), "{name}");
    }
    let unfinished = made(&mut s, "Object", false);
    let string = s.string("Object");
    for other in [
        unfinished,
        string,
        s.global("Object"),
        Oop::small_integer(7).unwrap(),
    ] {
        let none = s.interp.interned_symbol(&mut s.heap, &mut s.process, other);
        assert_eq!(none.unwrap(), None);
    }
    // The characters decide, not the hash in the header: with the hash of another Symbol, which only the
    // runtime could store, the answer is the same.
    let hash = s.heap.ident_hash(s.symbol("yourself"));
    s.heap.complete_value(unfinished, hash).unwrap();
    let found = s
        .interp
        .interned_symbol(&mut s.heap, &mut s.process, unfinished);
    assert_eq!(found.unwrap(), Some(s.symbol("Object")));
}

#[test]
fn the_globals_table_is_sorted_and_searched_by_name() {
    // Slice WS-K76 (the size audit's F7): the lookups are a binary search of the globals table,
    // which the builder sorts by name in byte order and the runtime's insertion keeps sorted.
    // Every key — the first and the last among them — is found by `includesKey:`, `at:` and the
    // runtime's lookup by name, with the value its entry holds; a name that sorts before the
    // first key (`+`), between two (`Object class`, right after `Object`) or after the last
    // (`yourself`) is no global. Bound at run time, each goes to its sorted place, and every key
    // is found again.
    let mut s = Session::open();
    let smalltalk = s.global("Smalltalk");
    let check = |s: &mut Session| {
        let table = globals_in_table(s);
        assert!(table.len() > 100, "{} globals", table.len());
        assert!(
            table
                .windows(2)
                .all(|w| w[0].0.as_bytes() < w[1].0.as_bytes()),
            "the table is sorted by name, each name once"
        );
        for i in 0..table.len() {
            let (name, _, value) = globals_in_table(s).swap_remove(i);
            assert_eq!(s.interp.global(&s.heap, &name), Some(value), "{name}");
            let key = globals_in_table(s)[i].1;
            let found = s.eval(smalltalk, "includesKey:", &[key]);
            assert_eq!(found, s.interp.boolean(true), "{name}");
            let key = globals_in_table(s)[i].1;
            let value = s.eval(smalltalk, "at:", &[key]);
            assert_eq!(value, globals_in_table(s)[i].2, "{name}");
        }
        table
            .into_iter()
            .map(|(name, _, _)| name)
            .collect::<Vec<_>>()
    };
    let names = check(&mut s);
    let absent = ["+", "Object class", "yourself"];
    assert!(absent[0].as_bytes() < names[0].as_bytes());
    assert!(absent[2].as_bytes() > names[names.len() - 1].as_bytes());
    for name in absent {
        let key = interned(&mut s, name);
        assert_eq!(s.interp.global(&s.heap, name), None, "{name}");
        let found = s.eval(smalltalk, "includesKey:", &[key]);
        assert_eq!(found, s.interp.boolean(false), "{name}");
    }
    let three = Oop::small_integer(3).unwrap();
    for name in absent {
        let key = interned(&mut s, name);
        assert_eq!(s.eval(smalltalk, "at:put:", &[key, three]), three);
    }
    let names = check(&mut s);
    assert_eq!(names[0], "+");
    assert_eq!(names[names.len() - 1], "yourself");
    let object = names.iter().position(|n| n == "Object").unwrap();
    assert_eq!(names[object + 1], "Object class");
    for name in absent {
        assert_eq!(s.interp.global(&s.heap, name), Some(three), "{name}");
    }
}

#[test]
fn the_class_list_is_the_runtimes_and_follows_the_epoch() {
    // Slice WS-K76 (the size audit's F17): `Smalltalk allClasses` answers the runtime's list,
    // not its failure body's sort — the image is what the walk expects —, and the list is kept
    // per code-modification epoch and class-table length: the same list while neither moves, a
    // new one when the epoch moves alone (a global rebound: no class table entry).
    use mt_interp::class_order::sorted_linked_classes;
    let mut s = Session::open();
    let order = sorted_linked_classes(&s.interp, &s.heap)
        .unwrap()
        .expect("the corpus image is what the walk expects");
    let smalltalk = s.global("Smalltalk");
    let all = s.eval(smalltalk, "allClasses", &[]);
    assert_eq!(s.heap.len(all), order.classes.len());
    for (i, &index) in order.classes.iter().enumerate() {
        let class = s.heap.classes().get(index).unwrap().class_object;
        assert_eq!(s.heap.slot(all, i), class, "class {i}");
    }
    let names: Vec<String> = order
        .classes
        .iter()
        .map(|&index| {
            let class = s.heap.classes().get(index).unwrap().class_object;
            s.text(s.heap.slot(class, mt_core::layout::class_object::NAME))
        })
        .collect();
    assert!(names.len() > 500, "{} classes", names.len());
    assert!(names.windows(2).all(|w| w[0].as_bytes() <= w[1].as_bytes()));
    assert!(names.iter().any(|n| n == "Object"));
    assert!(!names.iter().any(|n| n.ends_with(" class")), "no metaclass");
    let again = sorted_linked_classes(&s.interp, &s.heap).unwrap().unwrap();
    assert!(
        std::sync::Arc::ptr_eq(&order.classes, &again.classes),
        "kept while the key holds"
    );
    let key = interned(&mut s, "ClassOrderFixtureGlobal");
    let three = Oop::small_integer(3).unwrap();
    let table = s.heap.classes().len();
    assert_eq!(s.eval(smalltalk, "at:put:", &[key, three]), three);
    assert_eq!(s.heap.classes().len(), table, "a rebinding adds no class");
    let after = sorted_linked_classes(&s.interp, &s.heap).unwrap().unwrap();
    assert!(
        !std::sync::Arc::ptr_eq(&order.classes, &after.classes),
        "computed again"
    );
    assert_eq!(
        &*order.classes, &*after.classes,
        "a global of no class lists the same"
    );
    // A class bound at run time is in the list the primitive answers from: `manytalk run`'s
    // `the_class_list_primitive_answers_a_class_bound_at_run_time` (this session's host defines
    // no class), and SystemDictionaryTest through the primitive's own selector.
}

/// A Symbol spelled `name` made by `Symbol basicNew:` — no interned Symbol —, completed when
/// `complete` is true: its place among the pinned oops, which every collection updates.
fn copied_symbol(s: &mut Session, name: &str, complete: bool) -> usize {
    let small = |n: usize| Oop::small_integer(n as i64).unwrap();
    let symbol_class = s.global("Symbol");
    s.eval(symbol_class, "basicNew:", &[small(name.len())]);
    let at = s.interp.pinned_roots().len() - 1;
    for (i, byte) in name.bytes().enumerate() {
        let copy = s.interp.pinned_roots()[at];
        s.eval(copy, "basicAt:put:", &[small(i + 1), small(byte as usize)]);
    }
    if complete {
        let copy = s.interp.pinned_roots()[at];
        s.eval(copy, "complete", &[]);
    }
    at
}

/// Every global of the table is found by the runtime's lookup by name, with the value its entry
/// holds, and the table is sorted by name, one key a name.
fn assert_every_global_is_found(s: &Session) {
    let table = globals_in_table(s);
    assert!(
        table
            .windows(2)
            .all(|w| w[0].0.as_bytes() < w[1].0.as_bytes()),
        "the table is sorted by name, each name once"
    );
    for (name, _, value) in &table {
        assert_eq!(s.interp.global(&s.heap, name), Some(*value), "{name}");
    }
}

#[test]
fn a_copied_symbol_binds_the_interned_one_and_a_mutable_one_is_refused() {
    // Slice WS-K76's review. A completed Symbol made by `Symbol basicNew:` is `==` to the interned
    // Symbol of its spelling (§1.1): `Smalltalk at:put:` binds that one, interned if no Symbol had
    // the spelling, so the name keeps one key and the binary search finds every global — before
    // the fix a copy of `Array`'s name added a second key and hid `Array`, and a copy of
    // `TransactionEffectError`'s made the runtime's own signal of it fatal. A Symbol not completed
    // could change its bytes once bound, out of the table's order: refused before any effect.
    let mut s = Session::open();
    let smalltalk = s.global("Smalltalk");
    let (one, three) = (
        Oop::small_integer(1).unwrap(),
        Oop::small_integer(3).unwrap(),
    );
    let size = globals_in_table(&s).len();
    let name = interned(&mut s, "WsK76CopiedKey");
    assert_eq!(s.eval(smalltalk, "at:put:", &[name, one]), one);
    let copy = copied_symbol(&mut s, "WsK76CopiedKey", true);
    let key = s.interp.pinned_roots()[copy];
    assert_eq!(s.eval(smalltalk, "at:put:", &[key, three]), three);
    assert_eq!(
        globals_in_table(&s).len(),
        size + 1,
        "the name keeps one key"
    );
    assert_eq!(s.interp.global(&s.heap, "WsK76CopiedKey"), Some(three));
    let key = s.interp.pinned_roots()[copy];
    assert_eq!(s.eval(smalltalk, "at:", &[key]), three, "found by the copy");
    let fresh = copied_symbol(&mut s, "WsK76NeverInterned", true);
    let key = s.interp.pinned_roots()[fresh];
    assert_eq!(s.eval(smalltalk, "at:put:", &[key, three]), three);
    let interned_key = mt_interp::runtime::find_symbol(&s.heap, &s.interp, "WsK76NeverInterned")
        .expect("interned by the binding");
    assert_ne!(interned_key, s.interp.pinned_roots()[fresh]);
    assert!(
        globals_in_table(&s)
            .iter()
            .any(|(_, key, _)| *key == interned_key),
        "the key is the interned Symbol"
    );
    assert_every_global_is_found(&s);
    let mutable = copied_symbol(&mut s, "WsK76Mutable", false);
    let size = globals_in_table(&s).len();
    let key = s.interp.pinned_roots()[mutable];
    assert!(
        !matches!(s.send(smalltalk, "at:put:", &[key, three]), Step::Done(_)),
        "an uncompleted Symbol is refused"
    );
    assert_eq!(
        globals_in_table(&s).len(),
        size,
        "refused before any effect"
    );
    // Its bytes changed after the refusal (as `basicAt:put:` changes an uncompleted Symbol's)
    // move nothing.
    let copy = s.interp.pinned_roots()[mutable];
    for i in 0.."WsK76Mutable".len() {
        s.heap.set_byte(copy, i, b'~');
    }
    assert_every_global_is_found(&s);
    for name in ["Array", "Object", "TransactionEffectError", "KeyNotFound"] {
        assert!(s.interp.global(&s.heap, name).is_some(), "{name}");
    }
}

// ----- the hashed method dictionaries (ADR-039 F; slice WS-M1) ------------------------------

/// The interned Symbol spelled `name`, made where the image has none: what a method dictionary holds as
/// its selector, and what a send looks for. Its place among the pinned oops.
fn fresh_symbol(s: &mut Session, name: &str) -> usize {
    // Both roots, here and wherever a session allocates: a collection that does not trace the
    // process leaves its object and its frames stale.
    let symbol = s
        .interp
        .intern(&mut s.heap, &mut s.process, name.as_bytes())
        .expect("a Symbol");
    s.interp.pinned().push(symbol);
    s.interp.pinned_roots().len() - 1
}

/// The method dictionary of the class at place `class` of the pinned oops.
fn dictionary_at(s: &Session, class: usize) -> MethodDictionary {
    MethodDictionary::of_class(&s.heap, s.interp.pinned_roots()[class])
        .expect("a method dictionary")
        .expect("a class with one")
}

/// Installs the method at place `method` of the pinned oops under the selector at `selector` in
/// the class at `class`, through `Behavior`'s primitive (the load step's right: no announcement).
fn install_pinned(s: &mut Session, class: usize, selector: usize, method: usize) {
    let mark = s.interp.pinned_roots().len();
    let [class, selector, method] = [class, selector, method].map(|i| s.interp.pinned_roots()[i]);
    s.eval(class, "privateAddSelector:withMethod:", &[selector, method]);
    s.interp.pinned().truncate(mark);
}

fn remove_pinned(s: &mut Session, class: usize, selector: usize) {
    let mark = s.interp.pinned_roots().len();
    let [class, selector] = [class, selector].map(|i| s.interp.pinned_roots()[i]);
    s.eval(class, "privateRemoveSelector:", &[selector]);
    s.interp.pinned().truncate(mark);
}

/// Defines a subclass of `IdentityObject` with the class variables `forms` declares, neither
/// sealed nor bound (`classDefine`), and answers its place among the pinned oops.
fn define_class(s: &mut Session, name: &str, forms: &[&str]) -> usize {
    let name = fresh_symbol(s, name);
    let name = s.interp.pinned_roots()[name];
    let superclass = s.global("IdentityObject");
    let empty = s.eval(s.global("Array"), "new:", &[Oop::small_integer(0).unwrap()]);
    let forms = forms.iter().fold(empty, |list, form| {
        let form = s.string(form);
        s.eval(list, "copyWith:", &[form])
    });
    let mut definition = empty;
    for (key, value) in [
        ("name", name),
        ("superclass", superclass),
        ("classVars", forms),
    ] {
        let key = s.symbol(key);
        let pair = s.eval(s.global("Association"), "key:value:", &[key, value]);
        definition = s.eval(definition, "copyWith:", &[pair]);
    }
    let class = s.eval(s.global("Behavior"), "privateDefine:", &[definition]);
    pin(s, class)
}

/// What the runtime's uncached lookup finds in the class at `class` for the selector at
/// `selector`.
fn looked_up(s: &Session, class: usize, selector: usize) -> Option<Oop> {
    let roots = s.interp.pinned_roots();
    s.interp
        .lookup_method(&s.heap, roots[class], roots[selector])
        .unwrap()
}

/// Pins `oop` and answers its place.
fn pin(s: &mut Session, oop: Oop) -> usize {
    s.interp.pinned().push(oop);
    s.interp.pinned_roots().len() - 1
}

/// A session in the load step, with the class `ClassSideStateFixture` and `Object >> yourself`
/// pinned.
fn dictionary_session() -> (Session, usize, usize) {
    dictionary_session_with(HeapConfig::default())
}

fn dictionary_session_with(config: HeapConfig) -> (Session, usize, usize) {
    let mut s = Session::open_with(config);
    s.interp.set_load_step(true);
    let class = s.global("ClassSideStateFixture");
    let class = pin(&mut s, class);
    let yourself = s.symbol("yourself");
    let method = s
        .interp
        .lookup_method(&s.heap, s.interp.pinned_roots()[class], yourself)
        .unwrap()
        .expect("Object >> yourself");
    let method = pin(&mut s, method);
    (s, class, method)
}

#[test]
fn a_class_of_seventy_thousand_methods_is_installed_looked_up_and_emptied_by_probes() {
    // ADR-039 F through the runtime's own primitives: 20 000 and then 70 000 methods installed
    // into one class, every selector found by `lookup_method`, the slots its probe reads bounded
    // whatever the class's size — where the linear dictionary compared half of the class at a
    // lookup and all of it at an installation —, half of them removed in a mixed order and every
    // other one still found, at most four slots an entry left; then all but a hundred removed.
    let (mut s, class, method) = dictionary_session();
    let own = dictionary_at(&s, class).size();
    let mut selectors: Vec<usize> = Vec::new();
    let found = |s: &Session, selectors: &[usize], own: usize| {
        let dictionary = dictionary_at(s, class);
        assert_eq!(dictionary.size(), own + selectors.len());
        assert!(dictionary.capacity() <= 4 * dictionary.size());
        let expected = Some(s.interp.pinned_roots()[method]);
        let mut reads = 0;
        for &selector in selectors {
            assert_eq!(looked_up(s, class, selector), expected);
            let oop = s.interp.pinned_roots()[selector];
            reads += dictionary.probe(&s.heap, oop).unwrap().reads;
        }
        let bound = 3 * selectors.len();
        assert!(
            reads < bound,
            "{reads} slots read by {} lookups",
            selectors.len()
        );
    };
    for n in [20_000, 70_000] {
        while selectors.len() < n {
            let selector = fresh_symbol(&mut s, &format!("wsM1Selector{}", selectors.len()));
            install_pinned(&mut s, class, selector, method);
            selectors.push(selector);
        }
        found(&s, &selectors, own);
    }
    // A fixed permutation: 48 271 is prime to 70 000.
    let mixed: Vec<usize> = (0..70_000)
        .map(|i| selectors[i * 48_271 % 70_000])
        .collect();
    let (gone, kept) = mixed.split_at(35_000);
    for &selector in gone {
        remove_pinned(&mut s, class, selector);
    }
    found(&s, kept, own);
    let (gone_too, kept) = kept.split_at(34_900);
    for &selector in gone_too {
        remove_pinned(&mut s, class, selector);
    }
    found(&s, kept, own);
    for &selector in gone.iter().chain(gone_too) {
        assert_eq!(looked_up(&s, class, selector), None);
    }
}

#[test]
fn a_lookup_through_a_deep_hierarchy_costs_probes_by_the_classes_not_by_their_sizes() {
    // ADR-039 F: hierarchies 40 and 200 deep above `Object`, each class with 50 selectors, and
    // with 85, the most its 128 slots hold; a selector of `Object` looked up from the leaf reads
    // at most a bound times the classes it passes, where the linear scan compares every selector
    // on the way, counted over the same dictionaries.
    use mt_core::layout::{class_object, method_dictionary};
    use mt_heap::AllocRequest;
    use mt_heap::method_dictionary::capacity_for;
    for (depth, each) in [(40, 50), (200, 50), (40, 85)] {
        let (mut s, _, method) = dictionary_session();
        let object = s.global("Object");
        let array_class = s
            .interp
            .well_known_class(mt_core::layout::well_known_classes::ARRAY)
            .unwrap();
        let slots = |s: &mut Session, n: usize| {
            let request = AllocRequest::pointers(array_class, n).with_tag(mt_core::Tag::RUNTIME);
            let oop = s
                .interp
                .alloc(&mut s.heap, &mut s.process, request)
                .unwrap();
            pin(s, oop)
        };
        let mut leaf = pin(&mut s, object);
        for level in 0..depth {
            // What a lookup reads of a class: its superclass and its dictionary.
            let class = slots(&mut s, class_object::SLOT_COUNT);
            let dictionary = slots(&mut s, method_dictionary::SLOT_COUNT);
            let selectors = slots(&mut s, capacity_for(each));
            let methods = slots(&mut s, capacity_for(each));
            let at = |s: &Session, i: usize| s.interp.pinned_roots()[i];
            for (holder, slot, value) in [
                (class, class_object::SUPERCLASS, at(&s, leaf)),
                (class, class_object::METHOD_DICTIONARY, at(&s, dictionary)),
                (dictionary, method_dictionary::SELECTORS, at(&s, selectors)),
                (dictionary, method_dictionary::METHODS, at(&s, methods)),
                (
                    dictionary,
                    method_dictionary::SIZE,
                    Oop::small_integer(0).unwrap(),
                ),
            ] {
                s.heap.set_slot(at(&s, holder), slot, value);
            }
            for i in 0..each {
                let selector = fresh_symbol(&mut s, &format!("wsM1Level{level}Selector{i}"));
                let inserted =
                    dictionary_at(&s, class).insert(&s.heap, at(&s, selector), at(&s, method));
                assert_eq!(inserted, Ok(mt_heap::method_dictionary::Inserted::Added));
            }
            leaf = class;
        }
        let selector = s.symbol("yourself");
        let selector = pin(&mut s, selector);
        assert_eq!(
            looked_up(&s, leaf, selector),
            Some(s.interp.pinned_roots()[method])
        );
        let (mut reads, mut compared, mut passed) = (0, 0, 0);
        let mut class = s.interp.pinned_roots()[leaf];
        while class != object_of(&s) {
            let dictionary = MethodDictionary::of_class(&s.heap, class).unwrap().unwrap();
            let at = dictionary
                .probe(&s.heap, s.interp.pinned_roots()[selector])
                .unwrap();
            assert!(!at.found);
            reads += at.reads;
            compared += dictionary.size();
            passed += 1;
            class = s.heap.slot(class, class_object::SUPERCLASS);
        }
        assert_eq!((passed, compared), (depth, depth * each));
        assert!(
            reads <= 6 * passed,
            "{reads} slots read over {passed} classes of {each}, {compared} compared before"
        );
    }
}

fn object_of(s: &Session) -> Oop {
    s.global("Object")
}

#[test]
fn selectors_that_share_a_home_slot_or_a_hash_answer_their_own_methods() {
    // ADR-039 F, colliding selectors: Symbols whose identity hashes, computed by their completion,
    // are equal in all 32 bits, and Symbols that share a home slot at every capacity up to 256,
    // both found at test time; each answers its own method through the runtime's lookup and a
    // send, and a removal from the middle leaves every other one.
    let (mut s, class, _) = dictionary_session();
    let mark = s.interp.pinned_roots().len();
    let mut by_hash = std::collections::HashMap::new();
    let mut names: Vec<String> = Vec::new();
    for i in 0..2_000_000 {
        let name = format!("wsM1Name{i}");
        let at = fresh_symbol(&mut s, &name);
        let hash = s.heap.ident_hash(s.interp.pinned_roots()[at]);
        s.interp.pinned().truncate(mark);
        if let Some(other) = by_hash.insert(hash, name.clone()) {
            names = vec![other, name];
            // Six more of the same low eight bits.
            names.extend(
                by_hash
                    .iter()
                    .filter(|(h, _)| **h != hash && (**h ^ hash) & 0xFF == 0)
                    .map(|(_, name)| name.clone())
                    .take(6),
            );
            break;
        }
    }
    assert_eq!(names.len(), 8, "two of one hash and six of one home");
    let answers = ["yourself", "isNil", "notNil", "isString"];
    let methods: Vec<usize> = answers
        .iter()
        .map(|name| {
            let selector = s.symbol(name);
            let found = s
                .interp
                .lookup_method(&s.heap, object_of(&s), selector)
                .unwrap()
                .unwrap();
            pin(&mut s, found)
        })
        .collect();
    // Installed in the metaclass, so that the class answers.
    let metaclass = s
        .interp
        .class_of(&s.heap, s.interp.pinned_roots()[class])
        .unwrap();
    let metaclass = pin(&mut s, metaclass);
    let selectors: Vec<usize> = names
        .iter()
        .map(|name| fresh_symbol(&mut s, name))
        .collect();
    for (i, &selector) in selectors.iter().enumerate() {
        install_pinned(&mut s, metaclass, selector, methods[i % 4]);
    }
    let oop = |s: &Session, i: usize| s.interp.pinned_roots()[i];
    let homes: Vec<usize> = selectors
        .iter()
        .map(|&i| s.heap.ident_hash(oop(&s, i)) as usize % dictionary_at(&s, metaclass).capacity())
        .collect();
    assert!(homes.iter().all(|home| *home == homes[0]), "{homes:?}");
    assert_eq!(
        s.heap.ident_hash(oop(&s, selectors[0])),
        s.heap.ident_hash(oop(&s, selectors[1]))
    );
    let check = |s: &mut Session, removed: &[usize]| {
        for (i, &selector) in selectors.iter().enumerate() {
            let expected = (!removed.contains(&i)).then(|| oop(s, methods[i % 4]));
            assert_eq!(looked_up(s, metaclass, selector), expected, "{}", names[i]);
            if expected.is_none() {
                continue;
            }
            let (receiver, selector) = (oop(s, class), oop(s, selector));
            s.interp
                .start_send(&mut s.heap, &mut s.process, receiver, selector, &[])
                .unwrap();
            let answer = loop {
                match s.interp.step(&mut s.heap, &mut s.process) {
                    Step::Continue | Step::Yield => {}
                    Step::Done(answer) => break answer,
                    other => panic!("{}: {other:?}", names[i]),
                }
            };
            let expected = match i % 4 {
                0 => oop(s, class),
                2 => s.interp.boolean(true),
                _ => s.interp.boolean(false),
            };
            assert_eq!(answer, expected, "{} answers #{}", names[i], answers[i % 4]);
        }
    };
    check(&mut s, &[]);
    let mut removed = Vec::new();
    for i in [3, 0, 5, 7, 1] {
        remove_pinned(&mut s, metaclass, selectors[i]);
        removed.push(i);
        check(&mut s, &removed);
    }
}

#[test]
fn a_method_installed_under_a_made_selector_is_found_by_the_literals_symbol() {
    // §1.1, §28.3: a completed Symbol that is not the table's own is `==` to the one that is, which the
    // compiler puts into every send. The dictionary holds that one, whichever a program has given.
    let (mut s, class, method) = dictionary_session();
    let made = copied_symbol(&mut s, "wsM1MadeSelector", true);
    let size = dictionary_at(&s, class).size();
    install_pinned(&mut s, class, made, method);
    let interned = s.symbol("wsM1MadeSelector");
    let interned = pin(&mut s, interned);
    let at = |s: &Session, i: usize| s.interp.pinned_roots()[i];
    assert_ne!(at(&s, interned).raw(), at(&s, made).raw());
    assert_eq!(looked_up(&s, class, interned), Some(at(&s, method)));
    let entries: Vec<Oop> = dictionary_at(&s, class)
        .entries(&s.heap)
        .map(|(selector, _)| selector)
        .collect();
    assert_eq!(entries.len(), size + 1);
    assert!(entries.contains(&at(&s, interned)) && !entries.contains(&at(&s, made)));
    // The method is Object's `yourself`: performed and found by reflection under either.
    let receiver = at(&s, class);
    let instance = s.eval(receiver, "basicNew", &[]);
    let instance = pin(&mut s, instance);
    for selector in [interned, made] {
        let (receiver, name) = (at(&s, instance), at(&s, selector));
        let answer = s.eval(receiver, "perform:", &[name]);
        assert_eq!(answer, at(&s, instance));
        let (receiver, name) = (at(&s, class), at(&s, selector));
        let found = s.eval(receiver, "primMethodAt:", &[name]);
        assert_eq!(found, at(&s, method));
    }
    // Replaced and removed under either too: one entry throughout.
    install_pinned(&mut s, class, interned, method);
    assert_eq!(dictionary_at(&s, class).size(), size + 1);
    remove_pinned(&mut s, class, made);
    assert_eq!(dictionary_at(&s, class).size(), size);
    assert_eq!(looked_up(&s, class, interned), None);
}

#[test]
fn a_hosts_entry_send_of_a_chain_answers() {
    // ADR-011's amendment on a send that a primitive makes: `perform:withArguments:` that comes to a
    // primitive after n others. From the sixteenth on the run loop makes the send, and no activation is there
    // to take the value: the process ends with it.
    let mut s = Session::open();
    let perform = s.symbol("perform:withArguments:");
    let small = |n: i64| Oop::small_integer(n).unwrap();
    for sends in [0, 1, 13, 14, 15, 16, 17, 31, 32, 40] {
        let plus = s.symbol("+");
        let four = s.eval(s.global("Array"), "with:", &[small(4)]);
        let mut arguments = s.eval(s.global("Array"), "with:with:", &[plus, four]);
        for _ in 0..sends {
            arguments = s.eval(s.global("Array"), "with:with:", &[perform, arguments]);
        }
        let answer = s.send(small(3), "perform:withArguments:", &[perform, arguments]);
        assert_eq!(answer, Step::Done(small(7)), "{sends} sends");
    }
}

#[test]
fn a_selector_under_construction_is_not_installed() {
    // Slice WS-M1: a Symbol `Symbol basicNew:` made and nothing completed has another hash, and
    // may have other bytes, once it is completed: installed, its entry would be lost at that
    // moment. Refused before any effect. Completed, it installs the method under the interned Symbol of
    // its characters, by which a send looks it up (§1.1).
    let (mut s, class, method) = dictionary_session();
    let symbol = copied_symbol(&mut s, "wsM1Mutable", false);
    let before = dictionary_at(&s, class);
    let epoch = s.interp.code_epoch();
    let [receiver, selector, new_method] =
        [class, symbol, method].map(|i| s.interp.pinned_roots()[i]);
    let refused = s.send(
        receiver,
        "privateAddSelector:withMethod:",
        &[selector, new_method],
    );
    assert!(!matches!(refused, Step::Done(_)), "{refused:?}");
    assert_eq!(dictionary_at(&s, class).size(), before.size());
    assert_eq!(s.interp.code_epoch(), epoch, "refused before any effect");
    assert_eq!(looked_up(&s, class, symbol), None);
    // The unhandled exception ended the session's process.
    s.process = s.interp.new_process(&mut s.heap).unwrap();
    let symbol = copied_symbol(&mut s, "wsM1Mutable", true);
    install_pinned(&mut s, class, symbol, method);
    let interned = s.symbol("wsM1Mutable");
    let interned = pin(&mut s, interned);
    assert_eq!(
        looked_up(&s, class, interned),
        Some(s.interp.pinned_roots()[method])
    );
}

#[test]
fn a_dictionarys_snapshot_holds_every_entry_wherever_it_lies() {
    // `Behavior >> methodDictionary` over a dictionary with free slots between its entries, before
    // and after removals (ADR-021 L.12; ADR-039 D): every selector with its method, nothing else.
    let (mut s, class, method) = dictionary_session();
    let own = dictionary_at(&s, class).size();
    let selectors: Vec<usize> = (0..300)
        .map(|i| {
            let selector = fresh_symbol(&mut s, &format!("wsM1Snapshot{i}"));
            install_pinned(&mut s, class, selector, method);
            selector
        })
        .collect();
    for removed in [0, 200, 300] {
        for &selector in &selectors[if removed == 300 { 200 } else { 0 }..removed] {
            remove_pinned(&mut s, class, selector);
        }
        let receiver = s.interp.pinned_roots()[class];
        let snapshot = s.eval(receiver, "methodDictionary", &[]);
        let snapshot = pin(&mut s, snapshot);
        let size = s.eval(s.interp.pinned_roots()[snapshot], "size", &[]);
        assert_eq!(s.int(size) as usize, own + 300 - removed);
        for (i, &selector) in selectors.iter().enumerate() {
            let [held, selector] = [snapshot, selector].map(|i| s.interp.pinned_roots()[i]);
            let present = s.eval(held, "includesKey:", &[selector]);
            assert_eq!(present, s.interp.boolean(i >= removed), "{i} of {removed}");
        }
        for &selector in &selectors[removed..] {
            let [held, selector] = [snapshot, selector].map(|i| s.interp.pinned_roots()[i]);
            let answered = s.eval(held, "at:", &[selector]);
            assert_eq!(answered, s.interp.pinned_roots()[method]);
        }
    }
}

#[test]
fn a_dictionarys_snapshot_costs_steps_by_its_entries_not_by_their_square() {
    // ADR-039 D, the review of slice WS-M1: the snapshot's copy follows the slots, the order of
    // the hashes' low bits, and an `IdentityDictionary` that grew while it took them in that order
    // laid them in one run — 640 steps a method of 1 000, 7 900 of 20 000. Made at its full size
    // it reads as many slots whatever the order: the steps a method costs are bounded for classes
    // of a hundred methods as for one of 20 000, and for the counts at which the copied table is
    // fullest (2^k + 2^k / 3) and emptiest (the entry that doubled it), and at a power of two,
    // where the new table's home slots order the entries as the copy does.
    let (mut s, class, method) = dictionary_session();
    let own = dictionary_at(&s, class).size();
    let mut installed = own;
    for methods in [100, 1_000, 2_730, 2_731, 16_384, 20_000] {
        while installed < methods {
            let selector = fresh_symbol(&mut s, &format!("wsM1Steps{installed}"));
            install_pinned(&mut s, class, selector, method);
            s.interp.pinned().truncate(selector);
            installed += 1;
        }
        let receiver = s.interp.pinned_roots()[class];
        let steps = s.steps(receiver, "methodDictionary", &[]);
        let snapshot = s.interp.pinned().pop().unwrap();
        let size = s.eval(snapshot, "size", &[]);
        assert_eq!(s.int(size) as usize, methods);
        println!(
            "{methods} methods: {steps} steps, {} a method",
            steps / methods as u64
        );
        assert!(
            steps <= 200 * methods as u64,
            "{steps} steps for the snapshot of {methods} methods"
        );
    }
}

#[test]
fn a_removal_keeps_its_arrays_where_the_heap_refuses_smaller_ones() {
    // Slice WS-M1: a removal that leaves fewer than a quarter of the slots taken allocates smaller
    // arrays before its stop; a heap filled up to less than one of them refuses it, and the removal
    // is made all the same, in the arrays the dictionary has. With room again, the next one shrinks
    // them.
    let (mut s, class, method) = dictionary_session_with(HeapConfig {
        max_words: 6 << 20,
        ..HeapConfig::default()
    });
    let mut selectors: Vec<usize> = Vec::new();
    while dictionary_at(&s, class).capacity() < 1 << 14 {
        let selector = fresh_symbol(&mut s, &format!("wsM1Tight{}", selectors.len()));
        install_pinned(&mut s, class, selector, method);
        selectors.push(selector);
    }
    while dictionary_at(&s, class).size() > 1 << 12 {
        let selector = selectors.pop().unwrap();
        remove_pinned(&mut s, class, selector);
    }
    let full = dictionary_at(&s, class);
    assert_eq!((full.size(), full.capacity()), (1 << 12, 1 << 14));
    // The heap filled, from large arrays to small ones, until 2^10 slots — an eighth of one of the
    // two arrays the shrinking asks for — are refused.
    let array_class = s
        .interp
        .well_known_class(mt_core::layout::well_known_classes::ARRAY)
        .unwrap();
    let filled = s.interp.pinned_roots().len();
    for slots in [1 << 17, 1 << 13, 1 << 10] {
        // Both roots: a collection without the process's leaves its object and frames stale.
        while let Ok(filler) = s.interp.alloc(
            &mut s.heap,
            &mut s.process,
            mt_heap::AllocRequest::pointers(array_class, slots),
        ) {
            s.interp.pinned().push(filler);
        }
    }
    let check = |s: &Session, gone: usize, selectors: &[usize]| {
        assert_eq!(looked_up(s, class, gone), None);
        let expected = Some(s.interp.pinned_roots()[method]);
        assert!(
            selectors
                .iter()
                .all(|i| looked_up(s, class, *i) == expected)
        );
    };
    let gone = selectors.pop().unwrap();
    remove_pinned(&mut s, class, gone);
    let kept = dictionary_at(&s, class);
    assert_eq!((kept.size(), kept.capacity()), ((1 << 12) - 1, 1 << 14));
    check(&s, gone, &selectors);
    s.interp.pinned().truncate(filled);
    let gone = selectors.pop().unwrap();
    remove_pinned(&mut s, class, gone);
    let shrunk = dictionary_at(&s, class);
    assert_eq!((shrunk.size(), shrunk.capacity()), ((1 << 12) - 2, 1 << 13));
    check(&s, gone, &selectors);
}

/// What another worker's installations do to the class at place `class` of the pinned oops: the
/// method at `method` under each of `selectors`, the dictionary grown where it has no room.
#[cfg(debug_assertions)]
fn install_elsewhere(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    class: usize,
    selectors: &[usize],
    method: usize,
) {
    use mt_heap::method_dictionary::{Inserted, capacity_for};
    let array_class = interp
        .well_known_class(mt_core::layout::well_known_classes::ARRAY)
        .unwrap();
    let dictionary = |interp: &Interpreter, heap: &Heap| {
        MethodDictionary::of_class(heap, interp.pinned_roots()[class])
            .unwrap()
            .unwrap()
    };
    for &selector in selectors {
        let insert = |interp: &Interpreter, heap: &Heap| {
            let [selector, method] = [selector, method].map(|i| interp.pinned_roots()[i]);
            dictionary(interp, heap).insert(heap, selector, method)
        };
        if insert(interp, heap) != Ok(Inserted::Full) {
            continue;
        }
        let mark = interp.pinned_roots().len();
        let capacity = capacity_for(dictionary(interp, heap).size() + 1);
        for _ in 0..2 {
            let request = mt_heap::AllocRequest::pointers(array_class, capacity)
                .with_tag(mt_core::Tag::RUNTIME);
            let array = interp.alloc(heap, process, request).unwrap();
            interp.pinned().push(array);
        }
        let [selectors, methods] = [mark, mark + 1].map(|i| interp.pinned_roots()[i]);
        dictionary(interp, heap)
            .move_into(heap, selectors, methods)
            .unwrap();
        interp.pinned().truncate(mark);
        assert_eq!(insert(interp, heap), Ok(Inserted::Added));
    }
}

/// Makes `change`, then answers the world stops it entered, the class at `class` changed before the
/// first of them, after the preparation, as another worker would: `others` installed, or, for
/// `None`, its dictionary taken away.
#[cfg(debug_assertions)]
fn stops_beside_another_worker(
    s: &mut Session,
    class: usize,
    others: Option<&[usize]>,
    method: usize,
    change: impl FnOnce(&mut Session),
) -> usize {
    use mt_interp::primitives::before_code_stops;
    let stops = std::rc::Rc::new(std::cell::Cell::new(0));
    let (counted, others) = (stops.clone(), others.map(<[usize]>::to_vec));
    before_code_stops(Some(Box::new(move |interp, heap, process| {
        counted.set(counted.get() + 1);
        match &others {
            _ if counted.get() > 1 => {}
            Some(others) => install_elsewhere(interp, heap, process, class, others, method),
            None => heap.set_slot(
                interp.pinned_roots()[class],
                mt_core::layout::class_object::METHOD_DICTIONARY,
                heap.nil(),
            ),
        }
    })));
    change(s);
    before_code_stops(None);
    stops.get()
}

/// Installs fresh selectors into the class at `class` until its dictionary has room for exactly
/// `room` more: their places.
#[cfg(debug_assertions)]
fn fill_dictionary(s: &mut Session, class: usize, method: usize, room: usize) -> Vec<usize> {
    use mt_heap::method_dictionary::has_room;
    let mut selectors = Vec::new();
    loop {
        let d = dictionary_at(s, class);
        if has_room(d.size() + room, d.capacity()) && !has_room(d.size() + room + 1, d.capacity()) {
            return selectors;
        }
        let name = format!("wsM1Fill{}", s.interp.pinned_roots().len());
        let selector = fresh_symbol(s, &name);
        install_pinned(s, class, selector, method);
        selectors.push(selector);
    }
}

#[cfg(debug_assertions)]
#[test]
fn a_change_prepared_before_another_workers_is_prepared_again_or_made_in_what_is_there() {
    // The re-check inside the stop (ADR-039 D; ADR-015 H7), the review of slice WS-M1: another
    // worker's change between the preparation and the stop, made there by `before_code_stops`
    // rather than by a race. An installation whose preparation is stale writes nothing and is
    // prepared again; answered as made, its method would be lost without a word.
    use mt_heap::method_dictionary::{has_room, shrunk_capacity};
    let fresh = |s: &mut Session, n: usize| -> Vec<usize> {
        (0..n)
            .map(|_| {
                let name = format!("wsM1Other{}", s.interp.pinned_roots().len());
                fresh_symbol(s, &name)
            })
            .collect()
    };
    let (mut s, class, method) = dictionary_session();
    let own = dictionary_at(&s, class).size();
    let mut installed: Vec<usize> = Vec::new();
    let all_found = |s: &Session, installed: &[usize]| {
        assert_eq!(dictionary_at(s, class).size(), own + installed.len());
        let expected = Some(s.interp.pinned_roots()[method]);
        assert!(
            installed
                .iter()
                .all(|i| looked_up(s, class, *i) == expected)
        );
    };
    // The last room taken; the larger arrays, twice the slots, outgrown by as many as fill four
    // times the slots; the same selector installed, the larger arrays not needed any more.
    for (case, room, stops) in [("taken", 1, 2), ("outgrown", 0, 2), ("the same", 0, 1)] {
        installed.extend(fill_dictionary(&mut s, class, method, room));
        let before = dictionary_at(&s, class);
        let others = match case {
            "outgrown" => {
                let slots = 4 * before.capacity();
                let most = (1..).take_while(|n| has_room(*n, slots)).count();
                fresh(&mut s, most - before.size())
            }
            _ => fresh(&mut s, 1),
        };
        let selector = match case {
            "the same" => others[0],
            _ => fresh(&mut s, 1)[0],
        };
        let epoch = s.interp.code_epoch();
        let made = stops_beside_another_worker(&mut s, class, Some(&others), method, |s| {
            install_pinned(s, class, selector, method);
        });
        assert_eq!(made, stops, "{case}");
        assert_eq!(s.interp.code_epoch(), epoch + 1, "{case}: one change");
        installed.extend(others);
        if case != "the same" {
            installed.push(selector);
        }
        all_found(&s, &installed);
    }
    // A removal whose smaller arrays no longer hold the entries is made in the arrays there are:
    // never prepared again, never refused.
    let smaller = loop {
        let d = dictionary_at(&s, class);
        if let Some(smaller) = shrunk_capacity(d.size() - 1, d.capacity()) {
            break smaller;
        }
        let gone = installed.pop().unwrap();
        remove_pinned(&mut s, class, gone);
    };
    let before = dictionary_at(&s, class);
    let others = fresh(&mut s, smaller / 2);
    assert!(!has_room(before.size() - 1 + others.len(), smaller));
    let gone = installed.pop().unwrap();
    let made = stops_beside_another_worker(&mut s, class, Some(&others), method, |s| {
        remove_pinned(s, class, gone);
    });
    assert_eq!(made, 1, "a removal is never prepared again");
    installed.extend(others);
    assert_eq!(dictionary_at(&s, class).capacity(), before.capacity());
    assert_eq!(looked_up(&s, class, gone), None);
    all_found(&s, &installed);
    // A dictionary gone altogether, which no primitive does: none was prepared for a class that
    // had one.
    let selector = fresh(&mut s, 1)[0];
    let made = stops_beside_another_worker(&mut s, class, None, method, |s| {
        install_pinned(s, class, selector, method);
    });
    assert_eq!(made, 2, "no dictionary: prepared again");
    assert_eq!(dictionary_at(&s, class).size(), 1);
    assert_eq!(
        looked_up(&s, class, selector),
        Some(s.interp.pinned_roots()[method])
    );
}

#[cfg(debug_assertions)]
#[test]
fn a_class_update_prepared_before_another_workers_installation_is_prepared_again() {
    // `classUpdate`'s regenerated `initializeDeclaredBindings` (ADR-021 C.8) goes into the
    // metaclass's dictionary through the installation's module (ADR-039 D): another worker takes
    // the last room between the preparation and the stop, and the update is prepared again, its
    // method and its binding installed together (the review of slice WS-M1: without the second
    // round the binding came without the method, and no test said so).
    let (mut s, class, method) = dictionary_session();
    let metaclass = s.eval(s.interp.pinned_roots()[class], "class", &[]);
    let metaclass = pin(&mut s, metaclass);
    let generated = s.symbol("initializeDeclaredBindings");
    let generated = pin(&mut s, generated);
    assert_eq!(looked_up(&s, metaclass, generated), None);
    let filled = fill_dictionary(&mut s, metaclass, method, 1);
    let size = dictionary_at(&s, metaclass).size();
    let other = fresh_symbol(&mut s, "wsM1BesideTheUpdate");
    let entry = s.string("dynamic WsM1Mode := #off");
    let entries = s.eval(s.global("Array"), "with:", &[entry]);
    let key = s.symbol("classVars");
    let pair = s.eval(s.global("Association"), "key:value:", &[key, entries]);
    let update = s.eval(s.global("Array"), "with:", &[pair]);
    let update = pin(&mut s, update);
    let epoch = s.interp.code_epoch();
    let made = stops_beside_another_worker(&mut s, metaclass, Some(&[other]), method, |s| {
        let [class, update] = [class, update].map(|i| s.interp.pinned_roots()[i]);
        s.eval(class, "privateUpdate:", &[update]);
    });
    assert_eq!(made, 2, "prepared again");
    assert_eq!(s.interp.code_epoch(), epoch + 1, "one change");
    assert_eq!(dictionary_at(&s, metaclass).size(), size + 2);
    assert!(looked_up(&s, metaclass, generated).is_some_and(|m| m != s.heap.nil()));
    let expected = Some(s.interp.pinned_roots()[method]);
    for selector in filled.into_iter().chain([other]) {
        assert_eq!(looked_up(&s, metaclass, selector), expected);
    }
    let names = s.eval(s.interp.pinned_roots()[class], "classVariableNames", &[]);
    let names: Vec<String> = (0..s.heap.len(names))
        .map(|i| s.text(s.heap.slot(names, i)))
        .collect();
    assert_eq!(
        names,
        ["Limit", "Hits", "WsM1Mode"],
        "the binding came with it"
    );
}

#[test]
fn a_frozen_method_replaced_or_removed_is_counted_as_the_regions_garbage() {
    // ADR-033 H.9 (the batch review's m4): the estimate a ceiling's collection reads grows by the
    // method an installation replaces and by the one a removal takes out, where the load put them
    // into the frozen region; a new entry adds nothing. The review of slice WS-M1: dropping either
    // call failed no test.
    let (mut s, class, method) = dictionary_session_with(HeapConfig {
        frozen: true,
        ..HeapConfig::default()
    });
    assert!(s.heap.frozen_code().formed);
    let metaclass = s.eval(s.interp.pinned_roots()[class], "class", &[]);
    let metaclass = pin(&mut s, metaclass);
    let [replaced, removed] = ["limit", "hits"].map(|name| {
        let selector = s.symbol(name);
        pin(&mut s, selector)
    });
    // An object's words: its two headers and its slots.
    let words = |s: &Session, selector: usize| {
        let held = looked_up(s, metaclass, selector).expect("the fixture's own method");
        2 + s.heap.len(held) as u64
    };
    let expected = [words(&s, replaced), words(&s, removed)];
    assert_eq!(s.heap.code_replaced_words(), 0);
    let new = fresh_symbol(&mut s, "wsM1NewBesideTheFrozen");
    install_pinned(&mut s, metaclass, new, method);
    assert_eq!(s.heap.code_replaced_words(), 0, "nothing replaced");
    install_pinned(&mut s, metaclass, replaced, method);
    assert_eq!(s.heap.code_replaced_words(), expected[0], "replaced");
    remove_pinned(&mut s, metaclass, removed);
    assert_eq!(
        s.heap.code_replaced_words(),
        expected[0] + expected[1],
        "removed"
    );
}

/// A session that fills hashed collections from each other through the corpus's
/// `HashedFillFixture` and counts the interpreter's steps (slice WS-K100, the size audit's F25).
/// Everything is named by the index of its pin, since a filling collects.
struct Fills {
    s: Session,
    fixture: usize,
}

/// The sizes a filling is counted at: a table that grew is 49 % and 61 % full. The audit has the
/// counts to 100 000; past 10 000 a test takes long and catches no other defect.
const FILL_SIZES: [i64; 2] = [1_000, 10_000];

/// The most steps an element may cost a Set or a Dictionary that grows while it is filled: about
/// 330 to 520 whatever the source is, the rehashes of the growing included.
const FILL_STEPS: u64 = 600;

impl Fills {
    fn open() -> Fills {
        let mut s = Session::open();
        let fixture = s.global("HashedFillFixture");
        let fixture = pin(&mut s, fixture);
        Fills { s, fixture }
    }

    /// Sends `selector` and pins the answer: its pin and the steps, or `None` once they pass
    /// `most` — a filling gone quadratic would run for minutes.
    fn count(
        &mut self,
        receiver: usize,
        selector: &str,
        args: &[usize],
        most: u64,
    ) -> Option<(usize, u64)> {
        let sel = self.s.symbol(selector);
        let roots = self.s.interp.pinned_roots();
        let args: Vec<Oop> = args.iter().map(|&arg| roots[arg]).collect();
        let receiver = roots[receiver];
        self.s
            .interp
            .start_send(&mut self.s.heap, &mut self.s.process, receiver, sel, &args)
            .unwrap();
        for steps in 1..=most {
            match self.s.interp.step(&mut self.s.heap, &mut self.s.process) {
                Step::Continue | Step::Yield => {}
                Step::Done(value) => return Some((pin(&mut self.s, value), steps)),
                other => panic!("{selector}: {other:?}\n{}", describe(&self.s)),
            }
        }
        None
    }

    fn send(&mut self, receiver: usize, selector: &str, args: &[usize]) -> usize {
        self.count(receiver, selector, args, 1_000_000_000)
            .unwrap()
            .0
    }

    fn integer(&mut self, value: i64) -> usize {
        pin(&mut self.s, Oop::small_integer(value).unwrap())
    }

    /// An `Array` of the Integers from `start` to `stop`.
    fn integers(&mut self, start: i64, stop: i64) -> usize {
        let (start, stop) = (self.integer(start), self.integer(stop));
        self.send(self.fixture, "integersFrom:to:", &[start, stop])
    }

    fn new_of(&mut self, class: &str) -> usize {
        let class = self.s.global(class);
        let class = pin(&mut self.s, class);
        self.send(class, "new", &[])
    }

    /// A `class` of `size` elements, which `fill` puts there from the pinned `list`, in a table
    /// of the slots it would have grown to, made at once: a cheap source.
    fn filled(&mut self, class: &str, fill: &str, list: usize, size: i64) -> usize {
        let mut slots = 16;
        while size * 4 > slots * 3 {
            slots *= 2;
        }
        let class = self.s.global(class);
        let class = pin(&mut self.s, class);
        let capacity = self.integer(slots / 2);
        let collection = self.send(class, "new:", &[capacity]);
        self.send(self.fixture, fill, &[list, collection])
    }

    /// `selector` costs at most `each` steps for each of `count` elements; its answer's pin.
    fn within(
        &mut self,
        what: &str,
        count: i64,
        each: u64,
        (receiver, selector, args): (usize, &str, &[usize]),
    ) -> usize {
        match self.count(receiver, selector, args, each * count as u64) {
            Some((answer, _)) => answer,
            None => panic!("{what}, {count} elements: more than {each} steps for each"),
        }
    }

    /// The pinned `collection` holds `size` elements: a walk that left slots out would be cheap.
    fn holds(&mut self, what: &str, collection: usize, size: i64) {
        let held = self.send(collection, "size", &[]);
        let held = self.s.interp.pinned_roots()[held].small_integer_value();
        assert_eq!(held, Some(size), "{what}: the size");
    }

    /// At every one of [`FILL_SIZES`] a new collection that grows takes what a filled one of its
    /// class holds within `each` steps for each: by the program's own loop `copy` and, where the
    /// class has it, by `addAll:`.
    fn fills_from_its_own_kind(&mut self, class: &str, each: u64) {
        let weak = class.starts_with("Weak");
        let (fill, copy) = match class.ends_with("Dictionary") {
            true => ("put:in:", "store:in:"),
            false => ("add:to:", "add:to:"),
        };
        for size in FILL_SIZES {
            let pins = self.s.interp.pinned_roots().len();
            let list = if weak {
                let count = self.integer(size);
                self.send(self.fixture, "objects:", &[count])
            } else {
                self.integers(1, size)
            };
            let source = self.filled(class, fill, list, size);
            let target = self.new_of(class);
            let what = format!("a {class} filled from a {class} by a loop");
            let args = [source, target];
            self.within(&what, size, each, (self.fixture, copy, &args));
            self.holds(&what, target, size);
            if !weak {
                let target = self.new_of(class);
                let what = format!("a {class} filled from a {class} by addAll:");
                self.within(&what, size, each, (target, "addAll:", &[source]));
                self.holds(&what, target, size);
            }
            self.s.interp.pinned().truncate(pins);
        }
    }
}

/// Slice WS-K100 (the size audit's F25): a table's slots are in the order of the hashes'
/// remainders, so a collection that grew while it took another's elements in that order filled
/// from its start, in one run that every probe walked: 4 146 steps for each of 10 000 elements,
/// 10 261 for each of 90 000, 349 and 341 from a list. The one walk goes through a table in
/// seven lanes, and a filling costs what it costs from a list whatever the source's load.
#[test]
fn a_set_fills_from_a_set_in_linear_steps() {
    Fills::open().fills_from_its_own_kind("Set", FILL_STEPS);
}

#[test]
fn an_identity_set_fills_from_an_identity_set_in_linear_steps() {
    Fills::open().fills_from_its_own_kind("IdentitySet", FILL_STEPS);
}

#[test]
fn a_dictionary_fills_from_a_dictionary_in_linear_steps() {
    Fills::open().fills_from_its_own_kind("Dictionary", FILL_STEPS);
}

#[test]
fn an_identity_dictionary_fills_from_an_identity_dictionary_in_linear_steps() {
    Fills::open().fills_from_its_own_kind("IdentityDictionary", FILL_STEPS);
}

/// A Bag counts in a Dictionary, two lookups for each element added.
#[test]
fn a_bag_fills_from_a_bag_in_linear_steps() {
    Fills::open().fills_from_its_own_kind("Bag", 1_100);
}

/// The weak collections have tables of their own; the pinned list holds what they hold weakly.
#[test]
fn a_weak_identity_set_fills_from_a_weak_identity_set_in_linear_steps() {
    Fills::open().fills_from_its_own_kind("WeakIdentitySet", 1_000);
}

#[test]
fn a_weak_identity_key_dictionary_fills_from_its_own_kind_in_linear_steps() {
    Fills::open().fills_from_its_own_kind("WeakIdentityKeyDictionary", 1_100);
}

/// select: grows its answer while the receiver is walked: all of the elements, half and one.
#[test]
fn select_from_a_set_or_a_dictionary_takes_linear_steps() {
    let mut fills = Fills::open();
    for size in FILL_SIZES {
        let pins = fills.s.interp.pinned_roots().len();
        let list = fills.integers(1, size);
        for (class, fill) in [("Set", "add:to:"), ("Dictionary", "put:in:")] {
            let source = fills.filled(class, fill, list, size);
            for (step, each) in [(1, FILL_STEPS), (2, 400), (size, 120)] {
                let divisor = fills.integer(step);
                let what = format!("{class} >> select: of one element in {step}");
                let args = [divisor, source];
                let hits = fills.within(&what, size, each, (fills.fixture, "select:from:", &args));
                fills.holds(&what, hits, size / step);
            }
        }
        fills.s.interp.pinned().truncate(pins);
    }
}

/// A collection taken into another whose table has as many slots, which a probe start that
/// depends on the capacity would not cure, and the forcing case for the number of lanes: in one
/// lane each pair costs thousands of steps an element, in two the second pair 2 942 — half of the
/// second collection, taken into every second slot, overfills the half of the table it has
/// reached —, in seven at most 341 (docs/maintain/archive/size-sensitivity-audit.md, F25). The steps bound the
/// number of lanes from below only: that there are seven the image's `HashedWalkTest` holds.
#[test]
fn a_set_takes_a_set_of_its_capacity_in_linear_steps() {
    let mut fills = Fills::open();
    for (held, taken) in [(3_200, 6_000), (49_300, 90_000)] {
        let pins = fills.s.interp.pinned_roots().len();
        let first = fills.integers(1, held);
        let first = fills.filled("Set", "add:to:", first, held);
        let second = fills.integers(held + 1, held + taken);
        let second = fills.filled("Set", "add:to:", second, taken);
        let what = format!("a Set of {held} taking a Set");
        let args = [second, first];
        fills.within(&what, taken, FILL_STEPS, (fills.fixture, "add:to:", &args));
        fills.holds(&what, first, held + taken);
        fills.s.interp.pinned().truncate(pins);
    }
}

/// Every method's class and selector, pinned: their places among the pinned oops.
fn methods_of_the_image(s: &mut Session) -> Vec<(usize, usize)> {
    let classes: Vec<Oop> = s
        .heap
        .classes()
        .iter()
        .map(|(_, record)| record.class_object)
        .collect();
    let mut methods = Vec::new();
    for class in classes {
        let Ok(Some(dictionary)) = MethodDictionary::of_class(&s.heap, class) else {
            continue;
        };
        let selectors: Vec<Oop> = dictionary.entries(&s.heap).map(|(sel, _)| sel).collect();
        let class = pin(s, class);
        for selector in selectors {
            let selector = pin(s, selector);
            methods.push((class, selector));
        }
    }
    methods
}

#[test]
fn a_send_finds_what_the_lookup_finds_at_every_size_of_the_method_cache() {
    // ADR-039 F, thrash, epoch and stamp over the image's own classes: 200 000 sends' lookups
    // through the method cache answer what the uncached lookup answers — a method, or none —, half
    // of them of forty methods, a quarter of any method and a quarter of any class and any
    // selector, at the switch's smallest size, whose every set they fill hundreds of times over,
    // at the image's own and at the largest, with collections, epochs and the clears' full one
    // between.
    for sets in [Some(64), None, Some(1 << 16)] {
        let mut s = Session::open();
        if let Some(sets) = sets {
            s.interp.set_method_cache_sets(sets);
        }
        let in_force = s.interp.method_cache().sets();
        if let Some(sets) = sets {
            assert_eq!(in_force, sets);
        }
        let methods = methods_of_the_image(&mut s);
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let (mut found, mut collections, mut protocol_sends) = (0, 0, 0);
        for step in 0..200_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let any = methods[(x >> 8) as usize % methods.len()];
            let (class, selector) = match x >> 62 {
                0 | 1 => methods[(x >> 8) as usize % 40],
                2 => any,
                _ => (any.0, methods[(x >> 32) as usize % methods.len()].1),
            };
            let roots = s.interp.pinned_roots();
            let (class, selector) = (roots[class], roots[selector]);
            // ADR-T01 D.2: the stand-ins' protocol inherits nothing, so what is
            // cached under `RemoteStandIn`'s class index is its own method or none, where the
            // uncached lookup walks to `Object`.
            let protocol = s
                .interp
                .well_known_class(mt_core::layout::well_known_classes::REMOTE_STAND_IN)
                .and_then(|index| s.interp.class_object(&s.heap, index).ok());
            let expected = if Some(class) == protocol {
                protocol_sends += 1;
                s.interp.own_method(&s.heap, class, selector).unwrap()
            } else {
                s.interp.lookup_method(&s.heap, class, selector).unwrap()
            };
            let answered = s
                .interp
                .lookup_through_cache(&s.heap, class, selector)
                .unwrap();
            assert_eq!(answered, expected, "{sets:?}, step {step}");
            found += usize::from(expected.is_some());
            match step % 20_000 {
                5_000 => {
                    if step == 105_000 {
                        // The clears' full one falls into the next collections.
                        s.interp.method_cache_mut().clear_until_full(1);
                    }
                    s.heap.collect(&mut [&mut s.interp, &mut s.process]);
                    collections += 1;
                }
                15_000 => s.interp.bump_code_epoch(),
                _ => {}
            }
        }
        assert!(collections == 10 && found > 150_000, "{found} found");
        assert!(protocol_sends > 0, "no lookup in the stand-ins' protocol");
        let (hits, misses) = s.interp.cache_stats();
        assert!(
            hits > 10_000 && misses > 10_000,
            "{hits} hits, {misses} misses"
        );
        assert_eq!(s.interp.method_cache().sets(), in_force);
    }
}

#[test]
fn no_method_cache_answers_from_before_a_collection_or_another_workers_change() {
    // ADR-039 F, stamp and epoch, where the answer would be wrong: a class of 2 000 methods, one
    // of two under every selector, their selectors of one length, half of the methods new each
    // round. Every one is in two workers' caches when the one worker exchanges the methods of a
    // third, which empties its own cache alone: the other's entries are the last epoch's. Then
    // collections, which empty every worker's cache, exchange the selectors' addresses, no code
    // changed: a stale entry's address is another selector's, half of them with the other method.
    let (mut s, class, one) = dictionary_session();
    let selector = s.symbol("isNil");
    let own = s.interp.pinned_roots()[class];
    let other = s.interp.lookup_method(&s.heap, own, selector).unwrap();
    let other = pin(&mut s, other.expect("Object >> isNil"));
    for sets in [64, 2048, 1 << 16] {
        s.interp.set_method_cache_sets(sets);
        let mut methods: Vec<(usize, usize)> = Vec::new();
        for round in 0..6 {
            let mut gone = Vec::new();
            for i in (0..methods.len()).rev().step_by(2) {
                gone.push(methods.swap_remove(i).0);
            }
            for &selector in &gone {
                remove_pinned(&mut s, class, selector);
            }
            while methods.len() < 2000 {
                // A name that no other round and no other size has: the same name is the same Symbol.
                let n = 10_000_000 + sets * 1000 + round * 10_000 + methods.len();
                let selector = fresh_symbol(&mut s, &format!("wsM2At{n}"));
                let method = if methods.len().is_multiple_of(2) {
                    one
                } else {
                    other
                };
                install_pinned(&mut s, class, selector, method);
                methods.push((selector, method));
            }
            s.heap.collect(&mut [&mut s.interp, &mut s.process]);
            let known = s.known;
            let mut worker = s.interp.sibling(
                &s.heap,
                Box::new(Semantics(Values::new(&s.heap, known))),
                Box::new(BigInts(Values::new(&s.heap, known))),
                Box::new(ReportHost(
                    s.transcript.clone(),
                    Values::new(&s.heap, known),
                )),
            );
            let oop = |s: &Session, at: usize| s.interp.pinned_roots()[at];
            let find = |s: &mut Session, worker: &mut Interpreter, methods: &[_]| {
                let mut interps = [&mut s.interp, worker];
                for &(selector, method) in methods.iter().chain(methods) {
                    let roots = interps[0].pinned_roots();
                    let (class, selector, method) = (roots[class], roots[selector], roots[method]);
                    for interp in &mut interps {
                        let found = interp.lookup_through_cache(&s.heap, class, selector);
                        assert_eq!(found.unwrap(), Some(method), "{sets} sets, round {round}");
                    }
                }
            };
            let collections = s.heap.collections();
            find(&mut s, &mut worker, &methods);
            for (selector, method) in methods.iter_mut().step_by(3) {
                *method = if *method == one { other } else { one };
                install_pinned(&mut s, class, *selector, *method);
            }
            find(&mut s, &mut worker, &methods);
            assert_eq!(s.heap.collections(), collections, "none without the worker");
            // The selectors' places among the roots exchanged two by two, and with them, two
            // collections on in the semispace of before, their addresses, no code changed since the
            // lookups. The set is the hash's, so a stale entry answers for the selector at its
            // address now where the two share a set: the last ones looked up before, and first the
            // ones in their places after.
            let half = methods.len() / 2;
            for _ in 0..8 {
                find(&mut s, &mut worker, &methods[half..]);
                let before: Vec<u64> = methods[..half].iter().map(|m| oop(&s, m.0).raw()).collect();
                for at in 0..half {
                    let (a, b) = (methods[at].0, methods[at + half].0);
                    s.interp.pinned().swap(a, b);
                    (methods[at].0, methods[at + half].0) = (b, a);
                }
                for _ in 0..2 {
                    s.heap
                        .collect(&mut [&mut s.interp, &mut worker, &mut s.process]);
                }
                let exchanged = (0..half)
                    .filter(|&at| oop(&s, methods[at + half].0).raw() == before[at])
                    .count();
                assert!(exchanged > half / 2, "{exchanged} addresses exchanged");
                let last: Vec<_> = methods[..half].iter().rev().copied().collect();
                find(&mut s, &mut worker, &last);
            }
        }
        for (selector, _) in methods {
            remove_pinned(&mut s, class, selector);
        }
    }
}

#[test]
fn the_method_cache_follows_the_images_methods_at_a_collection() {
    // ADR-039 C.2 through the runtime's own primitives, whatever the corpus's size: the session
    // counts the image's methods at its start and at every class definition, installation and
    // removal; the cache is sized from the count at the start; F's 30 000 methods loaded, twice as many at least, and a
    // collection give it the size of the count then, and no removal a smaller one.
    use mt_interp::level0_predictor::image_methods;
    use mt_interp::method_cache_sets_for;
    let (mut s, class, method) = dictionary_session();
    let counted = |s: &Session| {
        let methods = image_methods(&s.heap);
        assert_eq!(s.interp.world.image_methods(), methods);
        methods
    };
    let start = counted(&s);
    let sets = s.interp.method_cache().sets();
    assert_eq!(sets, method_cache_sets_for(start));
    assert!(!s.interp.method_cache().is_fixed());
    // A class defined with forms brings its generated `initializeDeclaredBindings` (ADR-021 C.8),
    // which no installation makes and whose removal counts as any other's; one without them brings
    // no method.
    let generated = s.symbol("initializeDeclaredBindings");
    let generated = pin(&mut s, generated);
    for (name, forms, methods) in [
        ("WsM2Plain", vec!["Limit"], 0),
        (
            "WsM2Forms",
            vec!["local Cache := 7", "dynamic Mode := #off"],
            1,
        ),
        ("WsM2Once", vec!["once Table := [ 7 ]"], 1),
    ] {
        let defined = define_class(&mut s, name, &forms);
        let metaclass = s.eval(s.interp.pinned_roots()[defined], "class", &[]);
        let metaclass = pin(&mut s, metaclass);
        assert_eq!(dictionary_at(&s, metaclass).size(), methods, "{name}");
        assert_eq!(counted(&s), start + methods, "{name}");
        if methods > 0 {
            remove_pinned(&mut s, metaclass, generated);
        }
        assert_eq!(counted(&s), start, "{name}");
    }
    let mut selectors: Vec<usize> = Vec::new();
    // Past 8 times the sets, so that the rule's size is another one; from the largest size on there
    // is nothing to follow.
    let enough = (start + 30_000).max(2 * start).max(8 * sets + 1);
    while s.interp.world.image_methods() < enough {
        let selector = fresh_symbol(&mut s, &format!("wsM2Selector{}", selectors.len()));
        install_pinned(&mut s, class, selector, method);
        selectors.push(selector);
    }
    // A replacement is no other method.
    install_pinned(&mut s, class, selectors[0], method);
    assert_eq!(counted(&s), enough);
    s.heap.collect(&mut [&mut s.interp, &mut s.process]);
    let some = selectors[selectors.len() / 2];
    let cached = |s: &mut Session, selector: usize| {
        let roots = s.interp.pinned_roots();
        let (class, selector) = (roots[class], roots[selector]);
        s.interp
            .lookup_through_cache(&s.heap, class, selector)
            .unwrap()
    };
    let expected = Some(s.interp.pinned_roots()[method]);
    assert_eq!(cached(&mut s, some), expected);
    let grown = s.interp.method_cache().sets();
    assert_eq!(grown, method_cache_sets_for(enough));
    assert!(grown > sets || sets == method_cache_sets_for(usize::MAX));
    for &selector in &selectors {
        assert_eq!(cached(&mut s, selector), expected);
        assert_eq!(cached(&mut s, selector), expected);
    }
    for &selector in &selectors {
        remove_pinned(&mut s, class, selector);
    }
    assert_eq!(counted(&s), start);
    s.heap.collect(&mut [&mut s.interp, &mut s.process]);
    assert_eq!(cached(&mut s, some), None);
    assert_eq!(s.interp.method_cache().sets(), grown, "never smaller");
}

/// §19.12.2, ADR-041 D: `nil`, `true` and `false` are scalars and values, no text and no
/// reference, and `nil` satisfies every `optional`; a number of any class is a scalar.
#[test]
fn nil_the_booleans_and_every_number_as_arguments_of_a_restart() {
    let mut s = Session::open();
    let nil = s.interp.nil();
    let (yes, no) = (s.interp.true_object(), s.interp.false_object());
    let two = Oop::small_integer(2).unwrap();
    let scaled = s.eval(two, "asScaledDecimal:", &[two]);
    let (float, class) = (s.float(1e300), s.global("Array"));
    let large = s.eval(two, "raisedTo:", &[Oop::small_integer(100).unwrap()]);
    for (kind, scalars, references) in [
        ("scalar", true, false),
        ("completedValue", true, false),
        ("optional", true, false),
        ("immutableText", false, false),
        ("immutableBytes", false, false),
        ("admissibleReference", false, true),
        ("boundedSequence", false, false),
    ] {
        let kind = interned(&mut s, kind);
        s.interp.pinned().push(kind);
        let accepts = |argument| satisfies(&s.interp, &s.heap, kind, argument);
        for argument in [nil, yes, no, two, scaled, float, large] {
            assert_eq!(accepts(argument), scalars, "{argument:?} as {kind:?}");
        }
        assert_eq!(accepts(class), references, "a class as {kind:?}");
    }
    // `#(optional immutableText)`: what the text's kind refuses alone.
    let array = s.global("Array");
    let names = ["optional", "immutableText"].map(|name| interned(&mut s, name));
    let pair = s.eval(array, "with:with:", &names);
    let kind = s.eval(pair, "asLiteralArray", &[]);
    assert!(satisfies(&s.interp, &s.heap, kind, nil));
    assert!(!satisfies(&s.interp, &s.heap, kind, yes));
}

/// §27.6.1: arithmetic, comparisons and conversions copy a long number out of the heap. The system is asked for
/// that memory first. Where it refuses, the primitive fails and the method signals an Error that says so; a
/// comparison by exact value, which has no method to signal it, is an allocation without room. `=` copies
/// nothing. Whoever copied without asking would end this test's process.
#[test]
fn a_long_number_is_copied_only_where_the_system_has_memory() {
    if !mt_heap::guard::settlement_guard_enabled() {
        return;
    }
    let mut s = Session::open();
    let int = |n: i64| Oop::small_integer(n).unwrap();
    // `eval` pins its answer: these in a row. 8 MiB each but for the third and the last two.
    let first = s.interp.pinned_roots().len();
    let at = |s: &Session, k: usize| s.interp.pinned_roots()[first + k];
    s.eval(int(1), "bitShift:", &[int(1 << 26)]);
    s.eval(int(3), "bitShift:", &[int(1 << 26)]);
    s.eval(int(1), "/", &[int(3)]);
    let long = at(&s, 0);
    s.eval(long, "/", &[int(3)]);
    s.eval(int(1), "bitShift:", &[int(1 << 21)]);
    s.eval(int(1), "bitShift:", &[int(1 << 21)]);
    let (long, other, third, ratio, short, again) = (0, 1, 2, 3, 4, 5);
    enum With {
        Nothing,
        Pinned(usize),
        Number(i64),
    }
    use With::{Nothing, Number, Pinned};
    let mut cases: Vec<(usize, &str, With, bool)> = [
        "+", "-", "*", "//", "\\\\", "quo:", "rem:", "bitAnd:", "bitOr:", "bitXor:", "<", ">",
        "<=", ">=",
    ]
    .into_iter()
    .map(|selector| (long, selector, Pinned(other), true))
    .collect();
    cases.extend([
        (long, "+", Number(1), true),
        (long, "bitShift:", Number(1), true),
        (long, "bitShift:", Number(-1), true),
        (long, "asFloat", Nothing, true),
        (ratio, "asFloat", Nothing, true),
        (long, "/", Number(5), true),
        (long, "<", Pinned(third), false),
        (third, "<", Pinned(long), false),
        (ratio, "<", Pinned(third), false),
    ]);
    for (receiver, selector, with, signalled) in cases {
        let arguments: Vec<Oop> = match with {
            Nothing => vec![],
            Pinned(k) => vec![at(&s, k)],
            Number(n) => vec![int(n)],
        };
        let receiver = at(&s, receiver);
        let zone = mt_core::no_alloc::BoundedZone::refusing(4 << 20);
        if signalled {
            let sent = s.send(receiver, selector, &arguments);
            let Step::Terminated(mt_process::Termination::Unhandled(failed)) = sent else {
                panic!("{selector}: {sent:?}");
            };
            let text = (s.interp).describe_exception(&s.heap, &mut s.process, failed.exception);
            assert!(text.contains("no room "), "{selector}: {text}");
        } else {
            // Decided by the send itself.
            let symbol = s.symbol(selector);
            let sent =
                (s.interp).start_send(&mut s.heap, &mut s.process, receiver, symbol, &arguments);
            let Err(mt_interp::VmError::Allocation(error)) = sent else {
                panic!("{selector}: {sent:?}");
            };
            assert!(
                matches!(error, mt_heap::AllocError::OutOfMemory { .. }),
                "{error}"
            );
        }
        drop(zone);
        s.process = s.interp.new_process(&mut s.heap).unwrap();
    }
    let zone = mt_core::no_alloc::BoundedZone::refusing(4 << 20);
    for (a, b, equal) in [
        (long, long, true),
        (long, other, false),
        (ratio, long, false),
        (ratio, ratio, true),
    ] {
        let answer = s.eval(at(&s, a), "=", &[at(&s, b)]);
        assert_eq!(answer, s.interp.boolean(equal));
    }
    assert_eq!(s.eval(at(&s, long), "isZero", &[]), s.interp.boolean(false));
    drop(zone);
    // Two of 256 KiB are computed with as before; the question for them would be a panic in this zone.
    let zone = mt_core::no_alloc::BoundedZone::enter((1 << 19) + 64);
    let (a, b) = (at(&s, short), at(&s, again));
    assert_eq!(s.eval(a, "=", &[b]), s.interp.boolean(true));
    assert_eq!(s.eval(a, "<", &[b]), s.interp.boolean(false));
    let sum = s.eval(a, "+", &[b]);
    drop(zone);
    // With memory the long ones have their answers too.
    let half = s.eval(sum, "//", &[int(2)]);
    assert_eq!(s.eval(half, "=", &[at(&s, short)]), s.interp.boolean(true));
    let twice = s.eval(at(&s, long), "+", &[at(&s, long)]);
    let half = s.eval(twice, "bitShift:", &[int(-1)]);
    assert_eq!(s.eval(half, "=", &[at(&s, long)]), s.interp.boolean(true));
}

/// §27.6.1: what a primitive asks the system for is enough. It asks for all of its copies in one piece and
/// gives it back; what it holds at once afterwards, counted by a debug build's allocator, is no more than
/// that, for every operation and for the lengths that take the most.
#[test]
fn a_primitive_holds_no_more_than_it_has_asked_for() {
    if !mt_heap::guard::settlement_guard_enabled() {
        return;
    }
    const LENGTH: usize = 1 << 20;
    // What a collection of the heap may note beside the numbers.
    const BESIDE: usize = 1 << 12;
    let mut s = Session::open();
    let int = |n: i64| Oop::small_integer(n).unwrap();
    let first = s.interp.pinned_roots().len();
    // A little more than a megabyte with bits all over it, its negative, another as long, and a Fraction.
    s.eval(int(1), "bitShift:", &[int(8 * LENGTH as i64 + 100)]);
    let at = |s: &Session, k: usize| s.interp.pinned_roots()[first + k];
    s.eval(at(&s, 0), "//", &[int(7)]);
    s.eval(int(0), "-", &[at(&s, 1)]);
    s.eval(at(&s, 0), "//", &[int(11)]);
    s.eval(at(&s, 1), "/", &[int(1 << 40)]);
    let (long, negative, other, ratio) = (1, 2, 3, 4);
    let mut cases: Vec<(usize, &str, Option<Oop>)> = vec![];
    for receiver in [long, negative] {
        for selector in [
            "+", "-", "*", "//", "\\\\", "quo:", "rem:", "bitAnd:", "bitOr:", "bitXor:", "<",
        ] {
            cases.push((receiver, selector, Some(int(3))));
            cases.push((receiver, selector, Some(int(-3))));
            if selector != "*" {
                cases.push((receiver, selector, None));
            }
        }
        // By a little less than the number's length, by two thirds of it, by the length and by more; to
        // the right.
        let bits = 8 * LENGTH as i64;
        for shift in [
            0,
            1,
            bits * 2 / 3,
            bits - 200,
            bits,
            bits * 3,
            -1,
            -bits / 2,
        ] {
            cases.push((receiver, "bitShift:", Some(int(shift))));
        }
    }
    let mut most = 0.0f64;
    let mut seen = |s: &mut Session, receiver: usize, selector: &str, arguments: &[Oop]| {
        let receiver = at(s, receiver);
        let symbol = s.symbol(selector);
        let tally = mt_core::no_alloc::Tally::start();
        (s.interp)
            .start_send(&mut s.heap, &mut s.process, receiver, symbol, arguments)
            .unwrap();
        let (peak, asked) = (tally.peak(), tally.longest());
        assert!(asked >= LENGTH, "{selector} asks: {asked}");
        assert!(peak <= asked + BESIDE, "{selector}: {peak} after {asked}");
        most = most.max(peak as f64 / asked as f64);
    };
    for (receiver, selector, with) in cases {
        let argument = with.unwrap_or_else(|| at(&s, other));
        seen(&mut s, receiver, selector, &[argument]);
    }
    for receiver in [long, negative, ratio] {
        seen(&mut s, receiver, "asFloat", &[]);
    }
    let third = s.eval(int(1), "/", &[int(3)]);
    seen(&mut s, ratio, "<", &[third]);
    assert!(most >= 1.0, "the question itself is counted: {most}");
}

/// The Float of a decimal number's text is decided by its first digits (`NumberParts class >>
/// floatOfDigits:at:scale:`), so no Integer as long as the text arises, and no step takes as long as one.
/// Counted, and not timed: arithmetic takes the memory of long Integers from the allocator of a debug build.
#[test]
fn a_long_fraction_is_read_without_a_long_integer() {
    if !mt_heap::guard::settlement_guard_enabled() {
        return;
    }
    // The digits of each text take more than 41,000 bytes as an Integer.
    const LONGEST: usize = 1 << 13;
    let mut s = Session::open();
    let (sevens, zeros) = ("7".repeat(100_000), "0".repeat(100_000));
    for text in [
        format!("0.{sevens}"),
        format!("{sevens}.5e-100000"),
        format!("0.{zeros}1e100001"),
        format!("1{zeros}.0e-100000"),
        format!("0.5{zeros}1"),
    ] {
        let value: f64 = text.parse().unwrap();
        let class = s.global("Json");
        let reader = s.eval(class, "basicNew", &[]);
        let at_reader = s.interp.pinned_roots().len() - 1;
        let string = s.string(&text);
        let _ = reader;
        let reader = s.interp.pinned_roots()[at_reader];
        let reader = s.eval(reader, "setText:", &[string]);
        let tally = mt_core::no_alloc::Tally::start();
        let read = s.eval(reader, "parse", &[]);
        let longest = tally.longest();
        assert_eq!(s.float_of(read), Some(value), "{}", &text[..9]);
        assert!(longest <= LONGEST, "Json, {}: {longest}", &text[..9]);
        let class = s.global("NumberParts");
        let string = s.string(&text);
        let parts = s.eval(class, "parse:", &[string]);
        let tally = mt_core::no_alloc::Tally::start();
        let read = s.eval(parts, "floatValue", &[]);
        let longest = tally.longest();
        assert_eq!(s.float_of(read), Some(value), "{}", &text[..9]);
        assert!(longest <= LONGEST, "NumberParts, {}: {longest}", &text[..9]);
    }
}
