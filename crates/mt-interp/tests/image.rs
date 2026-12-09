//! Runs corpus methods from a kernel image built from `corpus/` with `mt-boot` (a
//! dev-dependency): the real classes, symbols, globals and compiled methods, through the same
//! interpreter the hand-built tests use. The image is built once per test binary.

use std::path::Path;
use std::sync::OnceLock;
use std::sync::{Arc, Mutex};

use mt_boot::{BootOptions, ValuesCompleter, build_image_bytes, open_image_bytes, plan_corpus};
use mt_core::{Oop, WorkerId};
use mt_heap::{Heap, HeapConfig, Roots};
use mt_interp::{
    AllocContext, BigIntegerOps, CompareOp, CompileRequest, CompletionFailure, Host, HostError,
    IntegerOp, Interpreter, PrimitiveRegistry, Step, ValueSemantics,
};
use mt_process::Process;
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

/// A host that keeps the transcript (unhandled-exception reports included).
struct ReportHost(Arc<Mutex<String>>);

impl Host for ReportHost {
    fn transcript_write(&mut self, bytes: &[u8]) {
        self.0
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
    known: mt_values::KnownClasses,
    transcript: Arc<Mutex<String>>,
    /// The one process every expression of the session runs in (objects it creates are its
    /// own; a second process would meet `OwnershipError` reading them).
    process: Process,
}

impl Session {
    fn open() -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let known = *opened.values.known();
        let heap = opened.heap;
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        interp.set_value_semantics(Box::new(Semantics(opened.values)));
        interp.set_big_integers(Box::new(BigInts(Values::new(&heap, known))));
        let transcript = Arc::new(Mutex::new(String::new()));
        interp.set_host(Box::new(ReportHost(transcript.clone())));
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
            .alloc_float(&mut self.heap, WorkerId(0), &mut self.interp, value)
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
    use mt_core::layout::{class_object, method_dictionary};
    let dictionary = s.heap.slot(class, class_object::METHOD_DICTIONARY);
    let selectors = s.heap.slot(dictionary, method_dictionary::SELECTORS);
    let size = s
        .heap
        .slot(dictionary, method_dictionary::SIZE)
        .small_integer_value()
        .unwrap() as usize;
    (0..size)
        .map(|i| s.text(s.heap.slot(selectors, i)))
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
            Step::Terminated(mt_process::Termination::Unhandled(e)) => {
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
    // ADR-T01 E.2, F row H9 (the branch's decision T12; slice tessera-hood-tx-float):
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
        Step::Terminated(mt_process::Termination::Unhandled(e)) => {
            assert_eq!(s.interp.class_name_of(&s.heap, e), "InvalidArgument");
        }
        other => panic!("a String is refused with InvalidArgument: {other:?}"),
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
        Step::Terminated(mt_process::Termination::Unhandled(e)) => {
            assert_eq!(s.interp.class_name_of(&s.heap, e), "SubscriptOutOfBounds");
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
        Step::Terminated(mt_process::Termination::Unhandled(e)) => {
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
