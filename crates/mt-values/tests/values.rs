//! Heap-level tests of `mt-values`: declaration validation (§1.7.1), descriptor layout and
//! reflection (§1.10), completion (§1.9), the value laws over fuzzed nested values with identity
//! components (§1.2, §1.4, §1.7.3–1.7.5), the §34.3 value block rows F-34.3-047/048/049/052/
//! 053/054, the privileged domains (§1.8), hash stability across `Heap::collect` and image
//! save/restore (§1.7.5, §2.4) and gc_stress.

use std::collections::HashSet;

use mt_core::{Branch, ClassIndex, Format, Oop, Tag, WorkerId};
use mt_heap::{
    AllocError, AllocRequest, ClassRecord, Heap, HeapConfig, ImageMeta, ImmediateClasses, RootSet,
    Roots, mix64,
};
use mt_values::layout::value_descriptor as vd;
use mt_values::{
    ByteValueError, CompletionError, Constraint, Declaration, DeclarationError, DeclarationPart,
    DeclaredDomain, DomainId, Integer, KnownClasses, Number, NumericClassError, PrivilegedDomain,
    StateError, Values, ValuesState, ieee_equal, numeric_compare, numeric_equal,
};

const W: WorkerId = WorkerId(0);
const BASE_A: u64 = 0x0000_1000_0000_0000;
const BASE_B: u64 = 0x0000_7F00_0000_0000;

fn record(format: Format, branch: Branch, size: u32) -> ClassRecord {
    ClassRecord {
        name_symbol: Oop::NULL,
        class_object: Oop::NULL,
        format,
        branch,
        instance_size: size,
        superclass: None,
        descriptor: None,
    }
}

/// splitmix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix64(self.0)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// A heap with the privileged classes, `nil` installed, and a `Values`.
struct Fx {
    heap: Heap,
    values: Values,
    roots: RootSet,
    known: KnownClasses,
    /// An identity class with one slot.
    object: ClassIndex,
    /// `UndefinedObject`: the zero-field value class of `nil`.
    undefined: ClassIndex,
}

impl Fx {
    // The base below fills only the frozen region's fields (ADR-033 stage C, branch `ws-z5`).
    #[allow(clippy::needless_update)]
    fn with_config(seed: u64, initial_words: usize, float_format: Format) -> Fx {
        let heap = Heap::new(HeapConfig {
            base: BASE_A,
            initial_words,
            max_words: 1 << 26,
            workers: 1,
            id_key: mix64(seed),
            hash_salt: mix64(seed ^ 0x5A17),
            gc_stress: false,
            // ADR-027 B.2 (D62): Windows' switch, off — the reservation, as before.
            #[cfg(windows)]
            zeroed_semispaces: false,
            // ADR-032 E (slice WS-R1P.3): no ceiling, no fixed heap, the floor and the bound alone.
            ceiling_words: None,
            fixed_words: None,
            clock: mt_heap::RuleClock::Off,
            pages: false,
            // ADR-032 (slice WS-R1P.1): the copy's one-thread setting, the library's default.
            copy_threads: 1,
            copy_threads_at_live_words: mt_heap::COPY_THREADS_AT_LIVE_WORDS,
            // ADR-032 D.4 (slice WS-R1P.4): no break-even, every collection at `copy_threads`.
            copy_break_even_words: 0,
            // ADR-034 B.1 (slice WS-RC1): every collection copies, the library's default.
            compaction: mt_heap::Compaction::Never,
            serial_copies: false,
            // ADR-033 stage C (branch `ws-z5`): the frozen region's fields, which a workspace build
            // with `manytalk/frozen` gives the heap; none to fill without it.
            ..HeapConfig::default()
        });
        let define = |f, b, n| heap.classes_mut().define(record(f, b, n)).unwrap();
        let object = define(Format::Pointers, Branch::Identity, 1);
        let known = KnownClasses {
            value_descriptor: define(Format::Pointers, Branch::Identity, vd::SLOT_COUNT as u32),
            array: define(Format::Pointers, Branch::Identity, 0),
            symbol: define(Format::Bytes, Branch::Value, 0),
            string: define(Format::Bytes, Branch::Value, 0),
            byte_array: define(Format::Bytes, Branch::Value, 0),
            small_integer: define(Format::Pointers, Branch::Value, 0),
            large_integer: define(Format::Bytes, Branch::Value, 0),
            float: define(float_format, Branch::Value, 0),
            fraction: define(Format::Pointers, Branch::Value, 2),
            character: define(Format::Pointers, Branch::Value, 0),
            scaled_decimal: Some(define(Format::Pointers, Branch::Value, 3)),
            literal_array: define(Format::Pointers, Branch::Value, 0),
            undefined_object: define(Format::Pointers, Branch::Value, 0),
            true_class: define(Format::Pointers, Branch::Value, 0),
            false_class: define(Format::Pointers, Branch::Value, 0),
        };
        let undefined = known.undefined_object;
        heap.classes_mut().set_immediates(ImmediateClasses {
            small_integer: Some(known.small_integer),
            character: Some(known.character),
            small_float: Some(known.float),
        });
        let values = Values::new(&heap, known);
        let mut fx = Fx {
            heap,
            values,
            roots: RootSet::new(),
            known,
            object,
            undefined,
        };
        fx.declare(undefined, &[], None, &[], DeclaredDomain::Nominal)
            .unwrap();
        let nil = fx.storage(undefined);
        fx.values.complete(&mut fx.heap, nil).unwrap();
        fx.heap.set_nil(nil);
        fx.roots.push(nil);
        // The image builder declares every privileged class; Fraction and ScaledDecimal are the
        // ones the allocation helpers need, the others are left to the tests.
        fx.declare(
            known.fraction,
            &["numerator", "denominator"],
            None,
            &[],
            DeclaredDomain::Privileged(PrivilegedDomain::Numeric),
        )
        .unwrap();
        fx.declare(
            known.scaled_decimal.unwrap(),
            &["numerator", "denominator", "scale"],
            None,
            &[],
            DeclaredDomain::Privileged(PrivilegedDomain::Numeric),
        )
        .unwrap();
        fx
    }

    fn new(seed: u64) -> Fx {
        Fx::with_config(seed, 1 << 20, Format::Words)
    }

    fn define(&mut self, format: Format, branch: Branch, size: u32) -> ClassIndex {
        self.heap
            .classes_mut()
            .define(record(format, branch, size))
            .unwrap()
    }

    fn keep(&mut self, oop: Oop) -> usize {
        self.roots.push(oop);
        self.roots.len() - 1
    }

    fn get(&self, handle: usize) -> Oop {
        self.roots[handle]
    }

    fn symbol(&mut self, name: &str) -> Oop {
        let Fx {
            heap,
            values,
            roots,
            known,
            ..
        } = self;
        values
            .alloc_byte_value(heap, W, roots, known.symbol, name.as_bytes())
            .unwrap()
    }

    fn string(&mut self, text: &str) -> Oop {
        let Fx {
            heap,
            values,
            roots,
            known,
            ..
        } = self;
        values
            .alloc_byte_value(heap, W, roots, known.string, text.as_bytes())
            .unwrap()
    }

    fn bytes(&mut self, data: &[u8]) -> Oop {
        let Fx {
            heap,
            values,
            roots,
            known,
            ..
        } = self;
        values
            .alloc_byte_value(heap, W, roots, known.byte_array, data)
            .unwrap()
    }

    fn number(&mut self, n: &Number) -> Oop {
        let Fx {
            heap,
            values,
            roots,
            ..
        } = self;
        values.alloc_number(heap, W, roots, n).unwrap()
    }

    fn integer(&mut self, i: &Integer) -> Oop {
        self.number(&Number::Integer(i.clone()))
    }

    fn shifted(&mut self, i: &Integer, bits: u64) -> Result<Oop, AllocError> {
        let Fx {
            heap,
            values,
            roots,
            ..
        } = self;
        values.alloc_shifted(heap, W, roots, i, bits)
    }

    fn float(&mut self, f: f64) -> Oop {
        self.number(&Number::Float(f))
    }

    fn fraction(&mut self, n: i64, d: i64) -> Oop {
        let n = Number::rational(Integer::from_i64(n), Integer::from_i64(d)).unwrap();
        self.number(&n)
    }

    fn scaled(&mut self, n: i64, d: i64, scale: u64) -> Oop {
        let n = Number::scaled_decimal(Integer::from_i64(n), Integer::from_i64(d), scale).unwrap();
        self.number(&n)
    }

    fn identity(&mut self) -> Oop {
        let request = AllocRequest::pointers(self.object, 1);
        self.heap.alloc(W, &mut self.roots, request).unwrap()
    }

    /// Construction storage of a pointer value class.
    fn storage(&mut self, class: ClassIndex) -> Oop {
        let n = self.heap.classes().get(class).unwrap().instance_size as usize;
        let request = AllocRequest::pointers(class, n).in_branch(Branch::Value);
        self.heap.alloc(W, &mut self.roots, request).unwrap()
    }

    /// Construction storage of a byte or word value class.
    fn indexed_storage(&mut self, class: ClassIndex, format: Format, len: usize) -> Oop {
        let request = AllocRequest::new(class, format, len).in_branch(Branch::Value);
        self.heap.alloc(W, &mut self.roots, request).unwrap()
    }

    fn declare(
        &mut self,
        class: ClassIndex,
        fields: &[&str],
        key: Option<&[&str]>,
        constraints: &[(&str, &str)],
        domain: DeclaredDomain,
    ) -> Result<Oop, DeclarationError> {
        // Every interned symbol is rooted at once: interning the next one may collect.
        let mark = self.roots.len();
        for f in fields {
            let s = self.symbol(f);
            self.roots.push(s);
        }
        let n = fields.len();
        let k = key.map_or(0, <[&str]>::len);
        for f in key.unwrap_or(&[]) {
            let s = self.symbol(f);
            self.roots.push(s);
        }
        for (f, c) in constraints {
            let s = self.symbol(f);
            self.roots.push(s);
            let s = self.symbol(c);
            self.roots.push(s);
        }
        let fields: Vec<Oop> = self.roots[mark..mark + n].to_vec();
        let key: Option<Vec<Oop>> = key.map(|_| self.roots[mark + n..mark + n + k].to_vec());
        let cons: Vec<(Oop, Oop)> = (0..constraints.len())
            .map(|i| {
                (
                    self.roots[mark + n + k + 2 * i],
                    self.roots[mark + n + k + 2 * i + 1],
                )
            })
            .collect();
        let decl = Declaration {
            fields: &fields,
            equality_key: key.as_deref(),
            constraints: &cons,
            domain,
        };
        let Fx {
            heap,
            values,
            roots,
            ..
        } = self;
        let result = values.declare_value_class(heap, W, roots, class, &decl);
        self.roots.truncate(mark);
        result
    }

    /// A declared nominal value class with the given fields (default key, no constraints).
    fn value_class(&mut self, fields: &[&str]) -> ClassIndex {
        let class = self.define(Format::Pointers, Branch::Value, fields.len() as u32);
        self.declare(class, fields, None, &[], DeclaredDomain::Nominal)
            .unwrap();
        class
    }

    /// A completed instance of `class` with the given field values.
    fn make(&mut self, class: ClassIndex, fields: &[Oop]) -> Result<Oop, CompletionError> {
        let mark = self.roots.len();
        self.roots.extend_from_slice(fields);
        let storage = self.storage(class);
        for i in 0..fields.len() {
            let v = self.roots[mark + i];
            self.heap.set_slot(storage, i, v);
        }
        self.roots.truncate(mark);
        self.values
            .complete(&mut self.heap, storage)
            .map(|()| storage)
    }

    fn eq(&self, a: Oop, b: Oop) -> bool {
        self.values.semantic_equal(&self.heap, a, b).unwrap()
    }

    fn hash(&self, a: Oop) -> u32 {
        self.values.semantic_hash(&self.heap, a)
    }

    fn collect(&mut self) {
        let Fx {
            heap,
            values,
            roots,
            ..
        } = self;
        heap.collect(&mut [roots, values]);
    }

    fn descriptor(&self, class: ClassIndex) -> mt_values::Descriptor {
        self.values.describe_class(&self.heap, class).unwrap()
    }
}

#[test]
fn declaration_validation_rejects_and_establishes_nothing() {
    let mut fx = Fx::new(1);
    let state = fx.values.state();
    let point = fx.define(Format::Pointers, Branch::Value, 2);
    let nominal = DeclaredDomain::Nominal;
    let cases: Vec<(&str, Result<Oop, DeclarationError>)> = vec![
        (
            "duplicate field",
            fx.declare(point, &["x", "x"], None, &[], nominal),
        ),
        (
            "unknown key field",
            fx.declare(point, &["x", "y"], Some(&["z"]), &[], nominal),
        ),
        (
            "repeated key field",
            fx.declare(point, &["x", "y"], Some(&["x", "x"]), &[], nominal),
        ),
        (
            "constraint on unknown field",
            fx.declare(point, &["x", "y"], None, &[("z", "number")], nominal),
        ),
        (
            "repeated constraint",
            fx.declare(
                point,
                &["x", "y"],
                None,
                &[("x", "number"), ("x", "value")],
                nominal,
            ),
        ),
        (
            "unknown constraint",
            fx.declare(point, &["x", "y"], None, &[("x", "unicorn")], nominal),
        ),
        (
            "field count",
            fx.declare(point, &["x", "y", "z"], None, &[], nominal),
        ),
        (
            "privileged domain for an ordinary class",
            fx.declare(
                point,
                &["x", "y"],
                None,
                &[],
                DeclaredDomain::Privileged(PrivilegedDomain::Numeric),
            ),
        ),
    ];
    let expected = [
        DeclarationError::DuplicateField { index: 1 },
        DeclarationError::UnknownKeyField { index: 0 },
        DeclarationError::RepeatedKeyField { index: 1 },
        DeclarationError::UnknownConstraintField { index: 0 },
        DeclarationError::RepeatedConstraintField { index: 1 },
        DeclarationError::UnknownConstraint { index: 0 },
        DeclarationError::FieldCountMismatch {
            declared: 3,
            instance_size: 2,
        },
        DeclarationError::PrivilegedDomainNotAllowed(PrivilegedDomain::Numeric),
    ];
    for ((what, result), want) in cases.iter().zip(expected) {
        assert_eq!(*result, Err(want), "{what}");
    }
    // Non-symbol entries, wrong class kinds, indexed representations, privileged classes.
    let not_symbols = [fx.string("x"), Oop::small_integer(3).unwrap()];
    for (i, bad) in not_symbols.into_iter().enumerate() {
        let good = fx.symbol("y");
        let fields = [bad, good];
        let Fx {
            heap,
            values,
            roots,
            ..
        } = &mut fx;
        let decl = Declaration {
            fields: &fields,
            equality_key: None,
            constraints: &[],
            domain: nominal,
        };
        assert_eq!(
            values.declare_value_class(heap, W, roots, point, &decl),
            Err(DeclarationError::NotASymbol {
                part: DeclarationPart::Fields,
                index: 0
            }),
            "non-symbol {i}"
        );
        let decl = Declaration {
            fields: &[good],
            equality_key: Some(&[bad]),
            constraints: &[],
            domain: nominal,
        };
        assert!(matches!(
            values.declare_value_class(heap, W, roots, point, &decl),
            Err(DeclarationError::NotASymbol {
                part: DeclarationPart::EqualityKey,
                ..
            }) | Err(DeclarationError::FieldCountMismatch { .. })
        ));
    }
    assert_eq!(
        fx.declare(fx.object, &["cell"], None, &[], nominal),
        Err(DeclarationError::NotAValueClass(fx.object))
    );
    assert_eq!(
        fx.declare(ClassIndex::new(999).unwrap(), &[], None, &[], nominal),
        Err(DeclarationError::NoSuchClass(ClassIndex::new(999).unwrap()))
    );
    let bytes_class = fx.define(Format::Bytes, Branch::Value, 0);
    assert_eq!(
        fx.declare(bytes_class, &["x"], None, &[], nominal),
        Err(DeclarationError::FieldsOnIndexedRepresentation(
            Format::Bytes
        ))
    );
    assert_eq!(
        fx.declare(fx.known.float, &[], None, &[], nominal),
        Err(DeclarationError::PrivilegedClassRequiresDomain(
            PrivilegedDomain::Numeric
        ))
    );
    assert_eq!(
        fx.declare(
            fx.known.string,
            &[],
            None,
            &[],
            DeclaredDomain::Privileged(PrivilegedDomain::Symbol)
        ),
        Err(DeclarationError::PrivilegedDomainNotAllowed(
            PrivilegedDomain::Symbol
        ))
    );
    // Nothing was established: no descriptor, no domain id consumed.
    assert_eq!(fx.values.descriptor_of(&fx.heap, point), None);
    assert_eq!(fx.values.state(), state);
    // A valid declaration succeeds; a second one for the same class is rejected (§1.10).
    let d = fx
        .declare(
            point,
            &["x", "y"],
            Some(&["y"]),
            &[("x", "number")],
            nominal,
        )
        .unwrap();
    assert_eq!(fx.values.descriptor_of(&fx.heap, point), Some(d));
    assert_eq!(
        fx.declare(point, &["x", "y"], None, &[], nominal),
        Err(DeclarationError::AlreadyDeclared(point))
    );
    assert_eq!(fx.values.state().next_domain, state.next_domain + 1);
    assert!(
        DeclarationError::UnknownConstraint { index: 0 }
            .to_string()
            .contains("vocabulary")
    );
    // A known class whose record has the wrong format for its representation.
    let mut odd = Fx::with_config(2, 1 << 16, Format::Pointers);
    assert_eq!(
        odd.declare(
            odd.known.float,
            &[],
            None,
            &[],
            DeclaredDomain::Privileged(PrivilegedDomain::Numeric)
        ),
        Err(DeclarationError::PrivilegedFormatMismatch {
            expected: Format::Words,
            found: Format::Pointers,
        })
    );
}

#[test]
fn descriptor_layout_and_reflection() {
    let mut fx = Fx::new(3);
    let point = fx.define(Format::Pointers, Branch::Value, 2);
    let d = fx
        .declare(
            point,
            &["x", "y"],
            Some(&["y"]),
            &[("x", "number")],
            DeclaredDomain::Nominal,
        )
        .unwrap();
    let heap = &fx.heap;
    assert_eq!(heap.class_index(d), fx.known.value_descriptor);
    assert_eq!(heap.branch(d), Branch::Identity);
    assert_eq!(heap.tag(d), Tag::VALUE);
    assert_eq!(heap.len(d), vd::SLOT_COUNT);
    assert_eq!(
        heap.slot(d, vd::VALUE_CLASS),
        heap.nil(),
        "no class object yet"
    );
    let names = heap.slot(d, vd::FIELD_NAMES);
    assert_eq!(heap.class_index(names), fx.known.array);
    assert_eq!(heap.tag(names), Tag::VALUE);
    assert_eq!(heap.len(names), 2);
    assert_eq!(heap.bytes(heap.slot(names, 0)), b"x");
    assert_eq!(heap.bytes(heap.slot(names, 1)), b"y");
    let key = heap.slot(d, vd::EQUALITY_KEY);
    assert_eq!(heap.len(key), 1);
    assert_eq!(heap.slot(key, 0), Oop::small_integer(1).unwrap());
    let domain = heap.slot(d, vd::DOMAIN).small_integer_value().unwrap();
    assert!(domain as u64 >= DomainId::FIRST_NOMINAL);
    let cons = heap.slot(d, vd::CONSTRAINTS);
    assert_eq!(heap.bytes(heap.slot(cons, 0)), b"number");
    assert_eq!(heap.slot(cons, 1), heap.nil());
    assert_eq!(heap.slot(d, vd::VERSION), Oop::small_integer(1).unwrap());
    let decoded = fx.descriptor(point);
    assert_eq!(decoded.field_names.len(), 2);
    assert_eq!(decoded.equality_key, vec![1]);
    assert_eq!(decoded.domain.raw(), domain as u64);
    assert_eq!(decoded.constraints, vec![Some(Constraint::Number), None]);
    assert_eq!(decoded.version, 1);
    assert_eq!(decoded.class_object, fx.heap.nil());
    assert_eq!(fx.values.read_descriptor(&fx.heap, names), None);
    assert_eq!(fx.values.read_descriptor(&fx.heap, fx.heap.nil()), None);
    // Privileged descriptors carry a Symbol naming the domain (equal by value).
    let numeric = DeclaredDomain::Privileged(PrivilegedDomain::Numeric);
    let df = fx.declare(fx.known.float, &[], None, &[], numeric).unwrap();
    let dq = fx
        .values
        .descriptor_of(&fx.heap, fx.known.fraction)
        .unwrap();
    let sym = fx.heap.slot(df, vd::DOMAIN);
    assert_eq!(fx.heap.bytes(sym), b"numeric");
    assert_eq!(fx.heap.class_index(sym), fx.known.symbol);
    assert!(fx.heap.is_completed(sym) && fx.heap.tag(sym) == Tag::VALUE);
    assert!(
        fx.eq(fx.heap.slot(dq, vd::DOMAIN), sym),
        "the same domain name"
    );
    assert_eq!(fx.descriptor(fx.known.float).domain, DomainId::NUMERIC);
    assert_eq!(fx.descriptor(fx.known.fraction).equality_key, vec![0, 1]);
    assert_eq!(
        fx.values
            .domain_of(&fx.heap, Oop::small_integer(7).unwrap()),
        Some(DomainId::NUMERIC)
    );
    let mut visited = 0;
    fx.values.trace(mt_heap::Visit::Read, &mut |_| visited += 1);
    assert_eq!(visited, 0, "Values holds no heap reference");
    for d in [
        fx.known.string,
        fx.known.symbol,
        fx.known.byte_array,
        fx.known.large_integer,
        fx.known.small_integer,
        fx.known.character,
    ] {
        let domain = fx.known.privileged_domain_of(d).unwrap();
        let desc = fx
            .declare(d, &[], None, &[], DeclaredDomain::Privileged(domain))
            .unwrap();
        assert_eq!(fx.descriptor(d).domain, domain.id());
        assert_eq!(
            fx.heap.bytes(fx.heap.slot(desc, vd::DOMAIN)),
            domain.name().as_bytes()
        );
    }
}

/// F-34.3-047: independently declared value classes with identical fields remain unequal.
#[test]
fn identical_fields_in_different_declarations_are_unequal() {
    let mut fx = Fx::new(4);
    let point = fx.value_class(&["x", "y"]);
    let twin = fx.value_class(&["x", "y"]);
    let (one, two) = (
        Oop::small_integer(1).unwrap(),
        Oop::small_integer(2).unwrap(),
    );
    let p = fx.make(point, &[one, two]).unwrap();
    let t = fx.make(twin, &[one, two]).unwrap();
    let p2 = fx.make(point, &[one, two]).unwrap();
    assert!(!fx.eq(p, t) && !fx.eq(t, p));
    assert!(fx.eq(p, p2) && fx.eq(p2, p));
    assert_eq!(fx.hash(p), fx.hash(p2));
    assert_ne!(fx.descriptor(point).domain, fx.descriptor(twin).domain);
    // "Redeclaring" a name is a new class with a new domain; the old class is untouched.
    let point_again = fx.value_class(&["x", "y"]);
    let p3 = fx.make(point_again, &[one, two]).unwrap();
    assert!(!fx.eq(p, p3));
    assert!(
        fx.descriptor(point_again).domain > fx.descriptor(twin).domain,
        "domain ids only move forward"
    );
}

/// F-34.3-048 and F-34.3-049: equal keys produce equal hashes; identity components contribute
/// identity only, so mutable contents never change an enclosing value.
#[test]
fn equal_keys_equal_hashes_and_identity_components() {
    let mut fx = Fx::new(5);
    let record = fx.define(Format::Pointers, Branch::Value, 2);
    fx.declare(
        record,
        &["key", "note"],
        Some(&["key"]),
        &[],
        DeclaredDomain::Nominal,
    )
    .unwrap();
    let boxed = fx.value_class(&["contents"]);
    let seven = Oop::small_integer(7).unwrap();
    let (a_note, b_note) = (fx.string("a"), fx.string("b"));
    let ra = fx.make(record, &[seven, a_note]).unwrap();
    let rb = fx.make(record, &[seven, b_note]).unwrap();
    assert!(fx.eq(ra, rb), "only the key field counts");
    assert_eq!(fx.hash(ra), fx.hash(rb));
    assert_eq!(
        fx.hash(ra),
        fx.heap.ident_hash(ra),
        "identityHash = hash (§1.1)"
    );
    assert!(fx.heap.is_completed(ra) && fx.heap.tag(ra) == Tag::VALUE);
    let eight = Oop::small_integer(8).unwrap();
    let r8 = fx.make(record, &[eight, a_note]).unwrap();
    assert!(!fx.eq(ra, r8));

    let cell = fx.identity();
    let b1 = fx.make(boxed, &[cell]).unwrap();
    let before = fx.hash(b1);
    fx.heap.set_slot(cell, 0, Oop::small_integer(42).unwrap());
    assert_eq!(fx.hash(b1), before, "mutating the referent changes nothing");
    let b2 = fx.make(boxed, &[cell]).unwrap();
    assert!(fx.eq(b1, b2) && fx.eq(b2, b1));
    assert_eq!(fx.hash(b2), before);
    let other = fx.identity();
    fx.heap.set_slot(other, 0, Oop::small_integer(42).unwrap());
    let b3 = fx.make(boxed, &[other]).unwrap();
    assert!(
        !fx.eq(b1, b3),
        "a distinct identity object is a different component"
    );
    assert!(
        !fx.eq(b1, cell) && !fx.eq(cell, b1),
        "cross-branch is false"
    );
    assert!(!fx.eq(cell, other) && fx.eq(cell, cell));
    assert_eq!(fx.hash(cell), fx.heap.ident_hash(cell));
    // Nested values: a box of a box of a record.
    let inner = fx.make(boxed, &[ra]).unwrap();
    let outer = fx.make(boxed, &[inner]).unwrap();
    let inner2 = fx.make(boxed, &[rb]).unwrap();
    let outer2 = fx.make(boxed, &[inner2]).unwrap();
    assert!(fx.eq(outer, outer2));
    assert_eq!(fx.hash(outer), fx.hash(outer2));
    assert!(!fx.eq(outer, inner));
}

/// F-34.3-052: descriptors are immutable; existing values keep their equality and hash.
#[test]
fn descriptor_changes_are_rejected_and_existing_values_untouched() {
    let mut fx = Fx::new(6);
    let point = fx.value_class(&["x", "y"]);
    let (one, two) = (
        Oop::small_integer(1).unwrap(),
        Oop::small_integer(2).unwrap(),
    );
    let existing = fx.make(point, &[one, two]).unwrap();
    let hash_before = fx.hash(existing);
    let descriptor_before = fx.descriptor(point);
    assert_eq!(
        fx.declare(point, &["x", "y", "z"], None, &[], DeclaredDomain::Nominal),
        Err(DeclarationError::AlreadyDeclared(point))
    );
    let replacement = fx.value_class(&["x", "y", "z"]);
    assert_ne!(replacement, point);
    let nil = fx.heap.nil();
    let r = fx.make(replacement, &[one, two, nil]).unwrap();
    assert_eq!(fx.descriptor(point), descriptor_before);
    assert_eq!(fx.hash(existing), hash_before);
    let same = fx.make(point, &[one, two]).unwrap();
    assert!(fx.eq(existing, same));
    assert!(!fx.eq(existing, r) && !fx.eq(r, existing));
    assert_eq!(fx.descriptor(replacement).field_names.len(), 3);
    assert_eq!(fx.descriptor(point).field_names.len(), 2);
}

/// F-34.3-053: construction rejects unfinished components, direct cycles and constraint
/// violations; nothing becomes visible.
#[test]
fn completion_rejections() {
    let mut fx = Fx::new(7);
    let link = fx.define(Format::Pointers, Branch::Value, 1);
    fx.declare(
        link,
        &["next"],
        None,
        &[("next", "value")],
        DeclaredDomain::Nominal,
    )
    .unwrap();
    let interval = fx.define(Format::Pointers, Branch::Value, 3);
    fx.declare(
        interval,
        &["start", "stop", "step"],
        None,
        &[("start", "number"), ("stop", "integer"), ("step", "text")],
        DeclaredDomain::Nominal,
    )
    .unwrap();
    let holder = fx.define(Format::Pointers, Branch::Value, 1);
    fx.declare(
        holder,
        &["ref"],
        None,
        &[("ref", "identity")],
        DeclaredDomain::Nominal,
    )
    .unwrap();
    let nil = fx.heap.nil();
    let unfinished = fx.storage(link);
    fx.heap.set_slot(unfinished, 0, nil);
    assert!(!fx.values.is_completed(&fx.heap, unfinished));
    let rejected = |fx: &Fx, storage: Oop| {
        assert!(!fx.heap.is_completed(storage));
        assert_eq!(fx.heap.tag(storage), Tag::RUNTIME);
    };
    assert_eq!(
        fx.make(link, &[unfinished]),
        Err(CompletionError::UnfinishedComponent { field: 0 })
    );
    let selfish = fx.storage(link);
    fx.heap.set_slot(selfish, 0, selfish);
    let hash_before = fx.heap.ident_hash(selfish);
    assert_eq!(
        fx.values.complete(&mut fx.heap, selfish),
        Err(CompletionError::DirectCycle { field: 0 })
    );
    rejected(&fx, selfish);
    assert_eq!(fx.heap.ident_hash(selfish), hash_before);
    let cell = fx.identity();
    assert_eq!(
        fx.make(link, &[cell]),
        Err(CompletionError::ConstraintViolated {
            field: 0,
            constraint: Constraint::Value
        })
    );
    let l0 = fx.make(link, &[nil]).unwrap();
    let l1 = fx.make(link, &[l0]).unwrap();
    assert!(fx.heap.is_completed(l1));
    let l0b = fx.make(link, &[nil]).unwrap();
    let l1b = fx.make(link, &[l0b]).unwrap();
    assert!(fx.eq(l1, l1b) && !fx.eq(l1, l0));
    assert_eq!(fx.hash(l1), fx.hash(l1b));
    // Constraints: #number, #integer, #text.
    let (text, sym) = (fx.string("a"), fx.symbol("a"));
    let (three, half) = (Oop::small_integer(3).unwrap(), fx.fraction(1, 2));
    let f = fx.float(1.5);
    assert_eq!(
        fx.make(interval, &[text, three, text]),
        Err(CompletionError::ConstraintViolated {
            field: 0,
            constraint: Constraint::Number
        })
    );
    assert_eq!(
        fx.make(interval, &[half, f, text]),
        Err(CompletionError::ConstraintViolated {
            field: 1,
            constraint: Constraint::Integer
        })
    );
    assert_eq!(
        fx.make(interval, &[half, three, sym]),
        Err(CompletionError::ConstraintViolated {
            field: 2,
            constraint: Constraint::Text
        }),
        "a Symbol is not text (§1.7.2)"
    );
    let big = fx.integer(&Integer::pow2(70));
    assert!(fx.make(interval, &[f, big, text]).is_ok());
    assert_eq!(
        fx.make(holder, &[three]),
        Err(CompletionError::ConstraintViolated {
            field: 0,
            constraint: Constraint::Identity
        })
    );
    assert!(fx.make(holder, &[cell]).is_ok());
    // Null word, wrong branch, immediates, missing descriptor, wrong shape, twice.
    let storage = fx.storage(link);
    fx.heap.set_slot(storage, 0, Oop::NULL);
    assert_eq!(
        fx.values.complete(&mut fx.heap, storage),
        Err(CompletionError::FieldNotInitialised { field: 0 })
    );
    rejected(&fx, storage);
    assert_eq!(
        fx.values.complete(&mut fx.heap, cell),
        Err(CompletionError::NotValueBranch)
    );
    assert_eq!(
        fx.values.complete(&mut fx.heap, three),
        Err(CompletionError::NotAHeapObject)
    );
    assert_eq!(
        fx.values.complete(&mut fx.heap, l0),
        Err(CompletionError::AlreadyCompleted)
    );
    let undeclared = fx.define(Format::Pointers, Branch::Value, 1);
    let u = fx.storage(undeclared);
    assert_eq!(
        fx.values.complete(&mut fx.heap, u),
        Err(CompletionError::NoDescriptor(undeclared))
    );
    let request = AllocRequest::pointers(link, 2).in_branch(Branch::Value);
    let wide = fx.heap.alloc(W, &mut fx.roots, request).unwrap();
    assert_eq!(
        fx.values.complete(&mut fx.heap, wide),
        Err(CompletionError::RepresentationMismatch {
            expected: 1,
            found: 2
        })
    );
    // Construction storage equals only itself and never a completed value.
    assert!(fx.eq(unfinished, unfinished));
    assert!(!fx.eq(unfinished, l0) && !fx.eq(l0, unfinished));
    assert_eq!(fx.hash(unfinished), fx.heap.ident_hash(unfinished));
    assert!(
        CompletionError::UnfinishedComponent { field: 0 }
            .to_string()
            .contains("construction storage")
    );
}

#[test]
fn privileged_representations_are_validated_at_completion() {
    let mut fx = Fx::new(8);
    let k = fx.known;
    let fraction = |fx: &mut Fx, n: Oop, d: Oop| fx.make(k.fraction, &[n, d]);
    let small = |v: i64| Oop::small_integer(v).unwrap();
    assert_eq!(
        fraction(&mut fx, small(2), small(4)),
        Err(CompletionError::InvalidFraction),
        "not reduced"
    );
    // A denominator of one is a representation of its own (§1.5), equal to its Integer by
    // value and hashing alike, never identical to it (§1.1).
    let two_over_one = fraction(&mut fx, small(2), small(1)).expect("denominator one");
    assert!(fx.eq(two_over_one, small(2)) && fx.eq(small(2), two_over_one));
    assert_eq!(fx.hash(two_over_one), fx.hash(small(2)));
    assert!(!mt_values::representation_identical(&fx.heap, two_over_one, small(2)).unwrap());
    assert_eq!(
        fraction(&mut fx, small(1), small(-2)),
        Err(CompletionError::InvalidFraction),
        "negative denominator"
    );
    let f = fx.float(0.5);
    assert_eq!(
        fraction(&mut fx, f, small(2)),
        Err(CompletionError::InvalidFraction),
        "non-integer part"
    );
    let ok = fraction(&mut fx, small(1), small(2)).unwrap();
    assert!(fx.eq(ok, f) && fx.eq(f, ok));
    let negative = fraction(&mut fx, small(-1), small(2)).unwrap();
    let negative_float = fx.float(-0.5);
    assert!(fx.eq(negative, negative_float) && !fx.eq(negative, ok));
    let big = fx.integer(&Integer::pow2(80));
    let ok2 = fraction(&mut fx, small(1), big).unwrap();
    let half = fx.fraction(1, 2);
    assert!(!fx.eq(ok2, half));
    let tiny = fx.float(2f64.powi(-80));
    assert!(fx.eq(ok2, tiny) && fx.eq(tiny, ok2));
    assert_eq!(fx.hash(ok2), fx.hash(tiny));
    // LargeInteger: minimal encoding, outside the SmallInteger range.
    let li = fx.indexed_storage(k.large_integer, Format::Bytes, 2);
    fx.heap.set_bytes(li, &[1, 0]);
    assert_eq!(
        fx.values.complete_bytes(&mut fx.heap, li),
        Err(CompletionError::InvalidLargeInteger),
        "redundant sign byte"
    );
    let li = fx.indexed_storage(k.large_integer, Format::Bytes, 1);
    fx.heap.set_bytes(li, &[5]);
    assert_eq!(
        fx.values.complete(&mut fx.heap, li),
        Err(CompletionError::InvalidLargeInteger),
        "fits a SmallInteger"
    );
    let li = fx.indexed_storage(k.large_integer, Format::Bytes, 8);
    fx.heap
        .set_bytes(li, &Integer::pow2(62).to_le_twos_complement());
    fx.values.complete(&mut fx.heap, li).unwrap();
    let two62 = fx.float(2f64.powi(62));
    assert!(fx.eq(li, two62));
    // Float: exactly one word; text: UTF-8.
    let fl = fx.indexed_storage(k.float, Format::Words, 2);
    assert_eq!(
        fx.values.complete(&mut fx.heap, fl),
        Err(CompletionError::InvalidFloat)
    );
    let s = fx.indexed_storage(k.string, Format::Bytes, 2);
    fx.heap.set_bytes(s, &[0xC3, 0x28]);
    assert_eq!(
        fx.values.complete(&mut fx.heap, s),
        Err(CompletionError::InvalidUtf8)
    );
    let b = fx.indexed_storage(k.byte_array, Format::Bytes, 2);
    fx.heap.set_bytes(b, &[0xC3, 0x28]);
    fx.values.complete(&mut fx.heap, b).unwrap();
    let same_bytes = fx.bytes(&[0xC3, 0x28]);
    assert!(fx.eq(b, same_bytes));
    // A pointer-shaped privileged class with the wrong shape.
    let imm = fx.indexed_storage(k.small_integer, Format::Bytes, 1);
    assert!(matches!(
        fx.values.complete(&mut fx.heap, imm),
        Err(CompletionError::RepresentationMismatch { .. })
    ));
    let Fx {
        heap,
        values,
        roots,
        ..
    } = &mut fx;
    assert_eq!(
        values.alloc_byte_value(heap, W, roots, k.string, &[0xFF]),
        Err(ByteValueError::InvalidUtf8)
    );
    assert_eq!(
        values.alloc_byte_value(heap, W, roots, k.float, b"x"),
        Err(ByteValueError::NotAByteValueClass(k.float))
    );
}

/// F-34.3-054: privileged numeric representations agree across three or more
/// representations, with signed zero, NaN and infinities handled.
#[test]
fn numeric_representations_agree() {
    let mut fx = Fx::new(9);
    let large = Integer::pow2(64);
    let reps = [
        Oop::small_integer(4).unwrap(),
        fx.float(4.0),
        fx.fraction(1, 2),
        fx.float(0.5),
        fx.integer(&large),
        fx.float(large.to_f64()),
        fx.fraction(1, 3),
        fx.float(1.0 / 3.0),
        fx.float(0.1),
        fx.fraction(1, 10),
        fx.float(0.0),
        fx.float(-0.0),
        Oop::small_integer(0).unwrap(),
        fx.float(f64::NAN),
        fx.float(-f64::NAN),
        fx.float(f64::INFINITY),
        fx.float(f64::NEG_INFINITY),
        fx.integer(&-&Integer::pow2(70)),
        fx.float(-(2f64.powi(70))),
        Oop::small_integer(Oop::SMALL_INTEGER_MAX).unwrap(),
        fx.integer(&Integer::from_i64(Oop::SMALL_INTEGER_MAX + 1)),
        fx.float(2f64.powi(62)),
        // Floats on both sides of where the immediates end, and the integer that one of them is.
        fx.float(2f64.powi(129)),
        fx.integer(&Integer::pow2(129)),
        fx.float(f64::from_bits(2f64.powi(129).to_bits() - 1)),
        fx.float(2f64.powi(-127)),
        fx.float(-(2f64.powi(-127))),
        fx.float(f64::from_bits(2f64.powi(-127).to_bits() + 1)),
        fx.float(5e-324),
    ];
    assert_eq!(fx.heap.class_index(reps[4]), fx.known.large_integer);
    for &o in &reps {
        let Some(value) = fx.values.float_of(&fx.heap, o) else {
            continue;
        };
        assert_eq!(fx.heap.class_index_of(o), Some(fx.known.float));
        assert_eq!(
            o.is_reference(),
            Oop::small_float(value).is_none(),
            "{value:?}"
        );
        assert_eq!(
            mt_values::number_bytes(Some(&fx.known), &fx.heap, o),
            Some(8)
        );
    }
    assert_eq!(fx.heap.class_index(reps[2]), fx.known.fraction);
    assert_eq!(fx.heap.class_index(reps[20]), fx.known.large_integer);
    let number = |fx: &Fx, o: Oop| fx.values.number_of(&fx.heap, o).unwrap();
    for &a in &reps {
        assert!(fx.eq(a, a), "reflexive {a:?}");
        for &b in &reps {
            assert_eq!(fx.eq(a, b), fx.eq(b, a), "symmetric {a:?} {b:?}");
            let order = numeric_compare(&number(&fx, a), &number(&fx, b));
            // One total order consistent with equality (§1.8.4): equal numbers tie, unequal
            // numbers — NaN included — are ordered.
            if fx.eq(a, b) {
                assert_eq!(fx.hash(a), fx.hash(b), "{a:?} {b:?}");
                assert!(order.is_eq(), "equal numbers tie {a:?} {b:?}");
            } else {
                assert!(order.is_ne(), "unequal numbers are ordered {a:?} {b:?}");
            }
            for &c in &reps {
                if fx.eq(a, b) && fx.eq(b, c) {
                    assert!(fx.eq(a, c), "transitive {a:?} {b:?} {c:?}");
                }
            }
        }
    }
    assert!(fx.eq(reps[0], reps[1]), "4 = 4.0");
    assert!(fx.eq(reps[2], reps[3]), "(1/2) = 0.5");
    assert!(fx.eq(reps[4], reps[5]), "2^64 = 2^64 asFloat");
    assert!(!fx.eq(reps[6], reps[7]), "(1/3) ~= (1/3) asFloat");
    assert!(!fx.eq(reps[8], reps[9]), "0.1 ~= (1/10)");
    assert!(
        fx.eq(reps[10], reps[11]) && fx.eq(reps[11], reps[12]),
        "0.0 = -0.0 = 0"
    );
    assert_eq!(fx.hash(reps[10]), fx.hash(reps[11]));
    assert!(fx.eq(reps[13], reps[14]), "NaN = NaN");
    assert!(fx.eq(reps[13], reps[13]), "NaN = NaN (reflexive)");
    assert!(!fx.eq(reps[13], reps[15]) && !fx.eq(reps[15], reps[16]));
    assert!(fx.eq(reps[17], reps[18]));
    assert!(!fx.eq(reps[19], reps[20]) && fx.eq(reps[20], reps[21]));
    assert!(fx.eq(reps[22], reps[23]), "2^129 = 2^129 asFloat");
    assert!(!fx.eq(reps[22], reps[24]) && !fx.eq(reps[25], reps[27]));
    let nan = fx.values.float_of(&fx.heap, reps[13]).unwrap();
    assert!(!ieee_equal(nan, nan));
    assert!(ieee_equal(
        fx.values.float_of(&fx.heap, reps[10]).unwrap(),
        fx.values.float_of(&fx.heap, reps[11]).unwrap()
    ));
    assert_eq!(fx.values.float_of(&fx.heap, reps[0]), None);
    assert_eq!(
        fx.values.integer_of(&fx.heap, reps[4]),
        Some(Integer::pow2(64))
    );
    assert_eq!(fx.values.integer_of(&fx.heap, reps[1]), None);
    assert!(fx.values.number_of(&fx.heap, fx.heap.nil()).is_none());
    // The numeric hash of an integral Float is the hash of the Integer, of a dyadic Float the
    // hash of the reduced Fraction (checked through the equal pairs above) and immediates hash
    // without any allocation.
    assert_eq!(fx.hash(Oop::small_integer(4).unwrap()), fx.hash(reps[1]));
}

/// ADR-001's amendment on SmallFloats: no Float that fits an immediate is ever completed as an object,
/// so that a value has one form and `==` sees one representation (§1.8.4).
#[test]
fn a_float_that_an_immediate_holds_is_never_an_object() {
    let mut fx = Fx::new(9);
    let float = fx.known.float;
    for value in [
        0.0,
        -0.0,
        1.5,
        2f64.powi(128),
        f64::MAX,
        f64::NAN,
        2f64.powi(-127),
        5e-324,
    ] {
        let made = fx.float(value);
        let object = fx.indexed_storage(float, Format::Words, 1);
        fx.heap.set_word(object, 0, value.to_bits());
        let completed = fx.values.complete(&mut fx.heap, object);
        if made.is_reference() {
            assert_eq!(completed, Ok(()), "{value:?}");
            assert_eq!(
                mt_values::representation_identical(&fx.heap, made, object),
                Ok(true)
            );
            assert!(fx.eq(made, object));
            assert_eq!(fx.hash(made), fx.hash(object));
        } else {
            assert_eq!(completed, Err(CompletionError::InvalidFloat), "{value:?}");
            assert_eq!(fx.float(value), made);
        }
    }
}

/// D175 (§1.8.4 as revised; F-34.3-231, F-34.3-232, F-34.3-233): a ScaledDecimal is a member of
/// the numeric domain by its exact value whatever its scale — equal and hashed alike to the
/// Integers, Fractions and Floats of that value, ordered among them —, while representation
/// identity keeps its class and scale apart; completion validates its three fields, and a
/// loaded image admits the class only through its numeric descriptor.
#[test]
fn scaled_decimals_join_the_numeric_domain() {
    let mut fx = Fx::new(11);
    let k = fx.known;
    let sd_class = k.scaled_decimal.unwrap();
    let small = |v: i64| Oop::small_integer(v).unwrap();
    let zero_s2 = fx.scaled(0, 1, 2);
    let one_five_s1 = fx.scaled(15, 10, 1);
    let one_five_s2 = fx.scaled(150, 100, 2);
    let three_halves = fx.fraction(3, 2);
    let one_five = fx.float(1.5);
    let neg_zero = fx.float(-0.0);
    let nan = fx.float(f64::NAN);
    let huge_scale = fx.scaled(3, 2, Number::MAX_SCALE);
    let beyond = {
        let n = Number::scaled_decimal(Integer::pow2(2000), Integer::one(), 2).unwrap();
        fx.number(&n)
    };
    let beyond_int = fx.integer(&Integer::pow2(2000));
    assert_eq!(fx.heap.class_index(one_five_s1), sd_class);
    assert_eq!(
        fx.values.domain_of(&fx.heap, one_five_s1),
        Some(DomainId::NUMERIC)
    );
    // 0s2 = 0, 1.5s1 = (3/2), 1.5s1 = 1.5, 1.5s1 = 1.50s2, 0s2 = -0.0, hashes equal.
    for (a, b) in [
        (zero_s2, small(0)),
        (one_five_s1, three_halves),
        (one_five_s1, one_five),
        (one_five_s1, one_five_s2),
        (zero_s2, neg_zero),
        (huge_scale, one_five),
        (beyond, beyond_int),
    ] {
        assert!(fx.eq(a, b) && fx.eq(b, a), "{a:?} = {b:?}");
        assert_eq!(fx.hash(a), fx.hash(b), "{a:?} hash {b:?}");
    }
    // Representation identity keeps kinds and scales apart (§1.1), and separately made equal
    // representations are identical.
    let identical = |fx: &Fx, a, b| mt_values::representation_identical(&fx.heap, a, b).unwrap();
    assert!(!identical(&fx, one_five_s1, three_halves));
    assert!(!identical(&fx, one_five_s1, one_five_s2));
    assert!(!identical(&fx, zero_s2, small(0)));
    let again = fx.scaled(3, 2, 1);
    assert!(identical(&fx, one_five_s1, again));
    // NaN equals no ScaledDecimal and sits above every one; 1.5s1 < 2.
    assert!(!fx.eq(nan, zero_s2) && !fx.eq(zero_s2, nan));
    let number = |fx: &Fx, o: Oop| fx.values.number_of(&fx.heap, o).unwrap();
    assert!(numeric_compare(&number(&fx, nan), &number(&fx, beyond)).is_gt());
    assert!(numeric_compare(&number(&fx, one_five_s1), &number(&fx, small(2))).is_lt());
    assert!(
        matches!(number(&fx, one_five_s2), Number::ScaledDecimal(r, 2)
            if r.numerator() == &Integer::from_i64(3) && r.denominator() == &Integer::from_i64(2))
    );
    // Completion: lowest terms, a positive denominator, a scale from 0 to Number::MAX_SCALE.
    let make = |fx: &mut Fx, n: Oop, d: Oop, s: Oop| fx.make(sd_class, &[n, d, s]);
    let beyond_bound = small(Number::MAX_SCALE as i64 + 1);
    for (n, d, s, why) in [
        (small(2), small(4), small(1), "not reduced"),
        (small(1), small(-2), small(1), "negative denominator"),
        (small(1), small(0), small(1), "zero denominator"),
        (small(1), small(2), small(-1), "negative scale"),
        (small(1), small(2), beyond_bound, "a scale beyond the bound"),
        (
            small(1),
            small(2),
            small(Oop::SMALL_INTEGER_MAX),
            "the greatest SmallInteger scale",
        ),
        (small(1), small(2), one_five, "a Float scale"),
        (one_five, small(2), small(1), "a Float numerator"),
    ] {
        assert_eq!(
            make(&mut fx, n, d, s),
            Err(CompletionError::InvalidScaledDecimal),
            "{why}"
        );
    }
    let made = make(&mut fx, small(-13), small(4), small(2)).unwrap();
    let minus = fx.fraction(-13, 4);
    assert!(fx.eq(made, minus) && fx.hash(made) == fx.hash(minus));
    // A completed one whose scale exceeds the bound, which only a crafted image holds, is no
    // number: unequal to its value, still equal to itself, nothing computed from its scale.
    fx.heap.set_slot(made, 2, beyond_bound);
    assert!(fx.values.number_of(&fx.heap, made).is_none());
    assert!(!fx.eq(made, minus) && fx.eq(made, made));
    fx.heap.set_slot(made, 2, small(2));
    assert!(fx.eq(made, minus));
    // A ScaledDecimal satisfies the #number constraint.
    let holder = fx.define(Format::Pointers, Branch::Value, 1);
    fx.declare(
        holder,
        &["n"],
        None,
        &[("n", "number")],
        DeclaredDomain::Nominal,
    )
    .unwrap();
    fx.make(holder, &[one_five_s1])
        .expect("a ScaledDecimal is a #number");
    // A loaded image finds the class by its numeric descriptor in the class table, whatever
    // global names it (no well-known slot); a nominal value class does not count.
    let unknown = KnownClasses {
        scaled_decimal: None,
        ..k
    };
    assert_eq!(
        unknown
            .with_scaled_decimal_of(&fx.heap)
            .unwrap()
            .scaled_decimal,
        Some(sd_class)
    );
    // No other class can join the numeric domain by declaration (§1.8.1).
    let pretender = fx.define(Format::Pointers, Branch::Value, 3);
    assert_eq!(
        fx.declare(
            pretender,
            &["numerator", "denominator", "scale"],
            None,
            &[],
            DeclaredDomain::Privileged(PrivilegedDomain::Numeric),
        ),
        Err(DeclarationError::PrivilegedDomainNotAllowed(
            PrivilegedDomain::Numeric
        ))
    );
    // A class table that holds a second numeric class, or one of another shape, no declaration
    // made: the image is refused rather than one of them guessed.
    let classes = fx.heap.classes();
    let descriptor = classes.get(sd_class).unwrap().descriptor;
    let original = classes.get(pretender).unwrap();
    let forged = ClassRecord {
        descriptor,
        ..original
    };
    classes.set(pretender, forged).unwrap();
    assert_eq!(
        unknown.with_scaled_decimal_of(&fx.heap),
        Err(NumericClassError::Ambiguous(sd_class, pretender))
    );
    let sd_record = classes.get(sd_class).unwrap();
    classes
        .set(
            sd_class,
            ClassRecord {
                descriptor: None,
                ..sd_record
            },
        )
        .unwrap();
    let two_fields = ClassRecord {
        instance_size: 2,
        ..forged
    };
    classes.set(pretender, two_fields).unwrap();
    assert_eq!(
        unknown.with_scaled_decimal_of(&fx.heap),
        Err(NumericClassError::Shape(pretender))
    );
    classes.set(pretender, original).unwrap();
    assert_eq!(
        unknown
            .with_scaled_decimal_of(&fx.heap)
            .unwrap()
            .scaled_decimal,
        None,
        "no class declares it"
    );
}

#[test]
fn text_symbol_bytes_and_character_domains() {
    let mut fx = Fx::new(10);
    let (s1, s2, s3) = (fx.string("abc"), fx.string("abc"), fx.string("abd"));
    let (y1, y2) = (fx.symbol("abc"), fx.symbol("abc"));
    let (b1, b2) = (fx.bytes(b"abc"), fx.bytes(b"abc"));
    let empty = fx.string("");
    let empty_bytes = fx.bytes(&[]);
    assert!(fx.eq(s1, s2) && fx.eq(s2, s1) && !fx.eq(s1, s3));
    assert_eq!(fx.hash(s1), fx.hash(s2));
    assert!(fx.eq(y1, y2) && fx.hash(y1) == fx.hash(y2));
    assert!(!fx.eq(s1, y1) && !fx.eq(y1, s1), "#abc ~= 'abc'");
    assert!(fx.eq(b1, b2) && !fx.eq(b1, s1) && !fx.eq(b1, y1));
    let empty2 = fx.string("");
    assert!(!fx.eq(empty, empty_bytes) && fx.eq(empty, empty2));
    assert_ne!(
        fx.hash(s1),
        fx.hash(y1),
        "domains salt the hash differently"
    );
    let (a, a2, b) = (
        Oop::character(97).unwrap(),
        Oop::character(97).unwrap(),
        Oop::character(98).unwrap(),
    );
    assert!(fx.eq(a, a2) && !fx.eq(a, b));
    assert_eq!(fx.hash(a), fx.hash(a2));
    assert_ne!(fx.hash(a), fx.hash(b));
    assert!(
        !fx.eq(a, Oop::small_integer(97).unwrap()),
        "character ~= integer"
    );
    let a_string = fx.string("a");
    assert!(!fx.eq(a, a_string));
    let cell = fx.identity();
    assert!(!fx.eq(s1, cell) && !fx.eq(cell, s1));
    let nil = fx.heap.nil();
    assert!(fx.eq(nil, nil) && !fx.eq(nil, s1) && !fx.eq(nil, Oop::small_integer(0).unwrap()));
    let another_nil = fx.make(fx.undefined, &[]).unwrap();
    assert!(
        fx.eq(nil, another_nil),
        "zero-field values of one class are equal"
    );
    assert_eq!(fx.hash(nil), fx.hash(another_nil));
    let truthy = fx.value_class(&[]);
    let t = fx.make(truthy, &[]).unwrap();
    assert!(!fx.eq(t, nil), "another zero-field class is another domain");
    assert_eq!(fx.values.domain_of(&fx.heap, s1), Some(DomainId::TEXT));
    assert_eq!(fx.values.domain_of(&fx.heap, y1), Some(DomainId::SYMBOL));
    assert_eq!(fx.values.domain_of(&fx.heap, b1), Some(DomainId::BYTES));
    assert_eq!(fx.values.domain_of(&fx.heap, a), Some(DomainId::CHARACTER));
    assert_eq!(fx.values.domain_of(&fx.heap, cell), None);
    assert_eq!(fx.values.domain_of(&fx.heap, Oop::NULL), None);
    assert_eq!(
        fx.values.domain_of(&fx.heap, t),
        Some(fx.descriptor(truthy).domain)
    );
    assert!(fx.values.is_completed(&fx.heap, a) && fx.values.is_completed(&fx.heap, s1));
    assert!(!fx.values.is_completed(&fx.heap, Oop::NULL));
    assert!(!fx.values.is_completed(&fx.heap, cell));
    // Nominal byte-shaped value classes compare by content within their domain.
    let blob = fx.define(Format::Bytes, Branch::Value, 0);
    fx.declare(blob, &[], None, &[], DeclaredDomain::Nominal)
        .unwrap();
    let blob2 = fx.define(Format::Bytes, Branch::Value, 0);
    fx.declare(blob2, &[], None, &[], DeclaredDomain::Nominal)
        .unwrap();
    let mk = |fx: &mut Fx, class, data: &[u8]| {
        let o = fx.indexed_storage(class, Format::Bytes, data.len());
        fx.heap.set_bytes(o, data);
        fx.values.complete(&mut fx.heap, o).unwrap();
        o
    };
    let (x1, x2, x3) = (
        mk(&mut fx, blob, b"abc"),
        mk(&mut fx, blob, b"abc"),
        mk(&mut fx, blob, b"abd"),
    );
    let z = mk(&mut fx, blob2, b"abc");
    assert!(fx.eq(x1, x2) && fx.hash(x1) == fx.hash(x2) && !fx.eq(x1, x3));
    assert!(!fx.eq(x1, z) && !fx.eq(x1, b1) && !fx.eq(x1, s1));
}

/// A grammar of values with structural equality by construction.
#[derive(Clone, Debug)]
enum Spec {
    Int(i64),
    Large(i128),
    Float(u64),
    Frac(i64, i64),
    Str(String),
    Sym(String),
    Bytes(Vec<u8>),
    Char(u32),
    Ident(usize),
    Nil,
    Point(Box<Spec>, Box<Spec>),
    Boxed(Box<Spec>),
    Record(Box<Spec>, Box<Spec>),
}

fn gen_spec(rng: &mut Rng, depth: u32) -> Spec {
    let leaf = depth == 0 || rng.below(3) == 0;
    if leaf {
        match rng.below(10) {
            0 => Spec::Int(rng.below(6) as i64 - 3),
            1 => Spec::Large((1i128 << 70) + rng.below(3) as i128),
            2 => Spec::Float(
                [
                    1.0f64,
                    0.5,
                    -0.0,
                    f64::NAN,
                    f64::INFINITY,
                    2.5,
                    1e20,
                    (1u128 << 70) as f64,
                ][rng.below(8) as usize]
                    .to_bits(),
            ),
            3 => Spec::Frac(1 + rng.below(3) as i64, 2 + rng.below(3) as i64),
            4 => Spec::Str(["a", "b", "", "héllo"][rng.below(4) as usize].to_string()),
            5 => Spec::Sym(["a", "b", "key"][rng.below(3) as usize].to_string()),
            6 => Spec::Bytes(vec![1u8; rng.below(3) as usize]),
            7 => Spec::Char(97 + rng.below(3) as u32),
            8 => Spec::Ident(rng.below(3) as usize),
            _ => Spec::Nil,
        }
    } else {
        match rng.below(3) {
            0 => Spec::Point(
                Box::new(gen_spec(rng, depth - 1)),
                Box::new(gen_spec(rng, depth - 1)),
            ),
            1 => Spec::Boxed(Box::new(gen_spec(rng, depth - 1))),
            _ => Spec::Record(
                Box::new(gen_spec(rng, depth - 1)),
                Box::new(gen_spec(rng, depth - 1)),
            ),
        }
    }
}

struct Classes {
    point: ClassIndex,
    boxed: ClassIndex,
    record: ClassIndex,
}

fn build(fx: &mut Fx, classes: &Classes, idents: &[Oop], spec: &Spec) -> Oop {
    match spec {
        Spec::Int(v) => Oop::small_integer(*v).unwrap(),
        Spec::Large(v) => fx.integer(&Integer::from_i128(*v)),
        Spec::Float(bits) => fx.float(f64::from_bits(*bits)),
        Spec::Frac(n, d) => fx.fraction(*n, *d),
        Spec::Str(s) => fx.string(s),
        Spec::Sym(s) => fx.symbol(s),
        Spec::Bytes(b) => fx.bytes(b),
        Spec::Char(c) => Oop::character(*c).unwrap(),
        Spec::Ident(i) => idents[*i],
        Spec::Nil => fx.heap.nil(),
        Spec::Point(a, b) => {
            let x = build(fx, classes, idents, a);
            let y = build(fx, classes, idents, b);
            fx.make(classes.point, &[x, y]).unwrap()
        }
        Spec::Boxed(a) => {
            let x = build(fx, classes, idents, a);
            fx.make(classes.boxed, &[x]).unwrap()
        }
        Spec::Record(k, n) => {
            let key = build(fx, classes, idents, k);
            let note = build(fx, classes, idents, n);
            fx.make(classes.record, &[key, note]).unwrap()
        }
    }
}

/// The coarse "kind" of a spec: specs of different kinds can never be equal.
fn kind(spec: &Spec) -> u8 {
    match spec {
        Spec::Int(_) | Spec::Large(_) | Spec::Float(_) | Spec::Frac(..) => 0,
        Spec::Str(_) => 1,
        Spec::Sym(_) => 2,
        Spec::Bytes(_) => 3,
        Spec::Char(_) => 4,
        Spec::Ident(_) => 5,
        Spec::Nil => 6,
        Spec::Point(..) => 7,
        Spec::Boxed(_) => 8,
        Spec::Record(..) => 9,
    }
}

#[test]
fn value_laws_hold_over_fuzzed_nested_values() {
    let mut fx = Fx::new(11);
    let record = fx.define(Format::Pointers, Branch::Value, 2);
    fx.declare(
        record,
        &["key", "note"],
        Some(&["key"]),
        &[],
        DeclaredDomain::Nominal,
    )
    .unwrap();
    let classes = Classes {
        point: fx.value_class(&["x", "y"]),
        boxed: fx.value_class(&["contents"]),
        record,
    };
    let idents: Vec<Oop> = (0..3).map(|_| fx.identity()).collect();
    let mut rng = Rng(11);
    let specs: Vec<Spec> = (0..36).map(|_| gen_spec(&mut rng, 3)).collect();
    // Two independent instances per spec, so that every spec has an equal partner.
    let mut pool: Vec<(usize, Oop)> = Vec::new();
    for (i, spec) in specs.iter().enumerate() {
        pool.push((i, build(&mut fx, &classes, &idents, spec)));
        pool.push((i, build(&mut fx, &classes, &idents, spec)));
    }
    assert_eq!(
        fx.heap.stats().collections,
        0,
        "no implicit collection moved anything"
    );
    let mut equal_pairs = 0;
    for &(ia, a) in &pool {
        assert!(fx.eq(a, a), "reflexive {:?}", specs[ia]);
        assert_eq!(fx.hash(a), fx.hash(a));
        for &(ib, b) in &pool {
            let e = fx.eq(a, b);
            assert_eq!(e, fx.eq(b, a), "symmetric {:?} {:?}", specs[ia], specs[ib]);
            if ia == ib {
                assert!(e, "same construction is equal: {:?}", specs[ia]);
            }
            if kind(&specs[ia]) != kind(&specs[ib]) {
                assert!(
                    !e,
                    "different kinds never equal: {:?} {:?}",
                    specs[ia], specs[ib]
                );
            }
            if e {
                equal_pairs += 1;
                assert_eq!(fx.hash(a), fx.hash(b), "equal ⇒ equal hash {:?}", specs[ia]);
            }
        }
    }
    assert!(equal_pairs >= pool.len() * 2 - pool.len() / 2);
    let oops: Vec<Oop> = pool.iter().map(|p| p.1).collect();
    for &a in &oops {
        for &b in &oops {
            if !fx.eq(a, b) {
                continue;
            }
            for &c in &oops {
                assert_eq!(fx.eq(b, c), fx.eq(a, c), "transitive");
            }
        }
    }
    // Hash quality: distinct equivalence classes mostly hash differently.
    let mut classes_seen: Vec<Oop> = Vec::new();
    for &o in &oops {
        if !classes_seen.iter().any(|&c| fx.eq(c, o)) {
            classes_seen.push(o);
        }
    }
    let hashes: HashSet<u32> = classes_seen.iter().map(|&o| fx.hash(o)).collect();
    assert!(
        hashes.len() * 10 >= classes_seen.len() * 9,
        "{} classes, {} hashes",
        classes_seen.len(),
        hashes.len()
    );
}

#[test]
fn hashes_survive_collection_and_image_round_trip() {
    let mut fx = Fx::new(12);
    let point = fx.value_class(&["x", "y"]);
    let boxed = fx.value_class(&["contents"]);
    let numeric = DeclaredDomain::Privileged(PrivilegedDomain::Numeric);
    fx.declare(fx.known.float, &[], None, &[], numeric).unwrap();
    let cell = fx.identity();
    let cell_h = fx.keep(cell);
    let cell_hash = fx.heap.ident_hash(cell);
    let mut specimens = Vec::new();
    let s = fx.string("hello");
    specimens.push(fx.keep(s));
    let f = fx.float(1e300);
    specimens.push(fx.keep(f));
    let q = fx.fraction(1, 2);
    specimens.push(fx.keep(q));
    let big = fx.integer(&Integer::pow2(100));
    specimens.push(fx.keep(big));
    let p = fx.make(point, &[s, f]).unwrap();
    specimens.push(fx.keep(p));
    let b = fx.make(boxed, &[cell]).unwrap();
    specimens.push(fx.keep(b));
    let bb = fx.make(boxed, &[p]).unwrap();
    specimens.push(fx.keep(bb));
    let hb = fx.float(0.5);
    let hb = fx.make(boxed, &[hb]).unwrap();
    specimens.push(fx.keep(hb));
    let qb = fx.make(boxed, &[q]).unwrap();
    specimens.push(fx.keep(qb));
    let nil = fx.heap.nil();
    let n = fx.make(point, &[nil, big]).unwrap();
    specimens.push(fx.keep(n));
    let hashes: Vec<u32> = specimens.iter().map(|&h| fx.hash(fx.get(h))).collect();
    let ident_hashes: Vec<u32> = specimens
        .iter()
        .map(|&h| fx.heap.ident_hash(fx.get(h)))
        .collect();
    let relation = |fx: &Fx, specimens: &[usize]| -> Vec<bool> {
        let mut r = Vec::new();
        for &a in specimens {
            for &b in specimens {
                r.push(fx.eq(fx.get(a), fx.get(b)));
            }
        }
        r
    };
    let relation_before = relation(&fx, &specimens);
    assert!(
        relation_before[7 * specimens.len() + 8],
        "(1/2) = 0.5, in a value each"
    );
    let descriptors_before = (fx.descriptor(point), fx.descriptor(boxed));
    for round in 0..4 {
        if round == 2 {
            fx.heap.set_gc_stress(true);
            let extra = fx.string("stress");
            let extra_h = fx.keep(extra);
            let e = fx.make(point, &[fx.get(extra_h), fx.get(extra_h)]).unwrap();
            let e_h = fx.keep(e);
            let e2 = fx.make(point, &[fx.get(extra_h), fx.get(extra_h)]).unwrap();
            assert!(fx.eq(fx.get(e_h), e2));
            fx.heap.set_gc_stress(false);
        }
        fx.collect();
        assert!(fx.heap.stats().collections > 0);
        for (i, &h) in specimens.iter().enumerate() {
            assert_eq!(fx.hash(fx.get(h)), hashes[i], "semantic hash after GC");
            assert_eq!(fx.heap.ident_hash(fx.get(h)), ident_hashes[i]);
        }
        assert_eq!(relation(&fx, &specimens), relation_before);
        assert_eq!(fx.hash(fx.get(cell_h)), cell_hash, "identity hash kept");
        let fresh = fx.make(boxed, &[fx.get(cell_h)]).unwrap();
        assert!(fx.eq(fresh, fx.get(specimens[5])));
        assert_eq!(fx.hash(fresh), hashes[5]);
    }
    assert_eq!(fx.descriptor(point).field_names.len(), 2);
    assert_eq!(fx.descriptor(point).domain, descriptors_before.0.domain);
    assert_eq!(fx.descriptor(boxed).domain, descriptors_before.1.domain);

    // Save, restore at another base, restore the Values from its persisted state.
    let state = fx.values.state();
    let state_bytes = state.to_bytes();
    let root_count = fx.roots.len();
    let image = {
        let Fx {
            heap,
            values,
            roots,
            ..
        } = &mut fx;
        heap.save(&mut [roots, values], &ImageMeta::default())
            .unwrap()
    };
    let loaded = Heap::load(&image, BASE_B).unwrap();
    assert_eq!(loaded.heap.hash_salt(), fx.heap.hash_salt());
    let restored = Values::restore(
        &loaded.heap,
        fx.known,
        ValuesState::from_bytes(&state_bytes).unwrap(),
    )
    .unwrap();
    assert_eq!(restored.state(), state);
    let mut fx2 = Fx {
        heap: loaded.heap,
        values: restored,
        roots: RootSet {
            oops: loaded.roots[..root_count].to_vec(),
        },
        known: fx.known,
        object: fx.object,
        undefined: fx.undefined,
    };
    assert_eq!(fx2.heap.base(), BASE_B);
    for (i, &h) in specimens.iter().enumerate() {
        assert_eq!(
            fx2.hash(fx2.get(h)),
            hashes[i],
            "semantic hash after restore"
        );
        assert_eq!(fx2.heap.ident_hash(fx2.get(h)), ident_hashes[i]);
    }
    assert_eq!(relation(&fx2, &specimens), relation_before);
    assert_eq!(fx2.descriptor(point).domain, descriptors_before.0.domain);
    assert_eq!(
        fx2.descriptor(point).equality_key,
        descriptors_before.0.equality_key
    );
    assert_eq!(fx2.descriptor(fx2.known.fraction).domain, DomainId::NUMERIC);
    let p_again = {
        let (s, f) = (fx2.get(specimens[0]), fx2.get(specimens[1]));
        fx2.make(point, &[s, f]).unwrap()
    };
    assert!(fx2.eq(p_again, fx2.get(specimens[4])));
    assert_eq!(fx2.hash(p_again), hashes[4]);
    let new_class = fx2.value_class(&["z"]);
    assert!(
        fx2.descriptor(new_class).domain.raw() >= state.next_domain,
        "no domain id is reused after a restore"
    );
    let (q2, half) = (fx2.fraction(1, 2), fx2.float(0.5));
    assert!(fx2.eq(q2, half) && fx2.eq(q2, fx2.get(specimens[2])));
    let again = fx2.make(boxed, &[half]).unwrap();
    assert!(fx2.eq(again, fx2.get(specimens[7])));
    // A privileged declaration in the restored runtime creates its domain symbol afresh.
    let d = fx2
        .declare(
            fx2.known.string,
            &[],
            None,
            &[],
            DeclaredDomain::Privileged(PrivilegedDomain::Text),
        )
        .unwrap();
    assert_eq!(fx2.heap.bytes(fx2.heap.slot(d, vd::DOMAIN)), b"text");
    assert_eq!(
        Values::restore(&fx2.heap, fx2.known, ValuesState { next_domain: 1 }).err(),
        Some(StateError::DomainOutOfRange(1))
    );
}

#[test]
fn gc_stress_declaration_and_completion() {
    let mut fx = Fx::with_config(13, 1 << 14, Format::Words);
    fx.heap.set_gc_stress(true);
    let point = fx.define(Format::Pointers, Branch::Value, 2);
    let d = fx
        .declare(
            point,
            &["x", "y"],
            Some(&["x", "y"]),
            &[("x", "number"), ("y", "value")],
            DeclaredDomain::Nominal,
        )
        .unwrap();
    assert_eq!(fx.values.descriptor_of(&fx.heap, point), Some(d));
    let decoded = fx.descriptor(point);
    assert_eq!(
        decoded.constraints,
        vec![Some(Constraint::Number), Some(Constraint::Value)]
    );
    let numeric = DeclaredDomain::Privileged(PrivilegedDomain::Numeric);
    fx.declare(fx.known.float, &[], None, &[], numeric).unwrap();
    let mut handles = Vec::new();
    for i in 0..40 {
        let x = fx.integer(&(&Integer::pow2(64) + &Integer::from_i64(i % 5)));
        let xh = fx.keep(x);
        let y = fx.fraction(1 + i % 3, 7);
        let yh = fx.keep(y);
        let p = fx.make(point, &[fx.get(xh), fx.get(yh)]).unwrap();
        handles.push(fx.keep(p));
    }
    assert!(fx.heap.stats().collections > 100);
    for &a in &handles {
        for &b in &handles {
            let (x, y) = (fx.get(a), fx.get(b));
            let same = {
                let xa = fx.heap.slot(x, 0);
                let xb = fx.heap.slot(y, 0);
                let ya = fx.heap.slot(x, 1);
                let yb = fx.heap.slot(y, 1);
                fx.heap.bytes(xa) == fx.heap.bytes(xb) && fx.heap.slot(ya, 0) == fx.heap.slot(yb, 0)
            };
            assert_eq!(fx.eq(x, y), same);
            if same {
                assert_eq!(fx.hash(x), fx.hash(y));
            }
        }
    }
    let f = fx.float(2f64.powi(64));
    let fh = fx.keep(f);
    let xh = fx.keep(fx.heap.slot(fx.get(handles[0]), 0));
    assert!(
        fx.eq(fx.get(fh), fx.get(xh)),
        "2^64 as Float and LargeInteger"
    );
    assert_eq!(fx.hash(fx.get(fh)), fx.hash(fx.get(xh)));
}

#[test]
fn allocation_helpers_normalise_and_round_trip() {
    let mut fx = Fx::new(14);
    let small = fx.integer(&Integer::from_i64(-5));
    assert_eq!(small, Oop::small_integer(-5).unwrap());
    let edge = fx.integer(&Integer::from_i64(Oop::SMALL_INTEGER_MAX));
    assert!(edge.is_small_integer());
    let beyond = fx.integer(&Integer::from_i64(Oop::SMALL_INTEGER_MAX + 1));
    assert!(beyond.is_reference());
    assert_eq!(fx.heap.class_index(beyond), fx.known.large_integer);
    assert!(fx.heap.is_completed(beyond) && fx.heap.tag(beyond) == Tag::VALUE);
    assert_eq!(
        fx.heap.bytes(beyond),
        Integer::from_i64(Oop::SMALL_INTEGER_MAX + 1).to_le_twos_complement()
    );
    assert_eq!(
        fx.values.integer_of(&fx.heap, beyond),
        Some(Integer::from_i64(Oop::SMALL_INTEGER_MAX + 1))
    );
    let neg = fx.integer(&-&Integer::pow2(90));
    assert_eq!(
        fx.values.integer_of(&fx.heap, neg),
        Some(-&Integer::pow2(90))
    );
    let f = fx.float(-0.0);
    assert_eq!(
        fx.values.float_of(&fx.heap, f).map(f64::to_bits),
        Some((-0.0f64).to_bits())
    );
    assert!(f.is_small_float());
    let large = fx.float(-1e300);
    assert_eq!(fx.values.float_of(&fx.heap, large), Some(-1e300));
    assert_eq!(fx.heap.format(large), Format::Words);
    let q = fx.number(&Number::rational(Integer::pow2(65), Integer::from_i64(6)).unwrap());
    assert_eq!(fx.heap.class_index(q), fx.known.fraction);
    assert!(fx.heap.is_completed(q));
    let num = fx.heap.slot(q, 0);
    let den = fx.heap.slot(q, 1);
    assert_eq!(fx.values.integer_of(&fx.heap, num), Some(Integer::pow2(64)));
    assert_eq!(den, Oop::small_integer(3).unwrap());
    match fx.values.number_of(&fx.heap, q).unwrap() {
        Number::Fraction(r) => {
            assert_eq!(r.numerator(), &Integer::pow2(64));
            assert_eq!(r.denominator(), &Integer::from_i64(3));
        }
        other => panic!("{other:?}"),
    }
    let integral =
        fx.number(&Number::rational(Integer::from_i64(6), Integer::from_i64(3)).unwrap());
    assert_eq!(integral, Oop::small_integer(2).unwrap());
    let s = fx.symbol("héllo");
    assert_eq!(fx.heap.bytes(s), "héllo".as_bytes());
    assert_eq!(fx.heap.tag(s), Tag::VALUE);
    assert_eq!(fx.values.domain_of(&fx.heap, s), Some(DomainId::SYMBOL));
    assert_eq!(
        fx.values.known().privileged_domain_of(fx.known.symbol),
        Some(PrivilegedDomain::Symbol)
    );
    assert_eq!(
        fx.values.known().privileged_format(fx.known.float),
        Some(Format::Words)
    );
    assert_eq!(fx.values.known().privileged_format(fx.object), None);
    assert_eq!(fx.values.hash_salt(), fx.heap.hash_salt());
}

/// The cost of completion (§1.3) on a value-heavy load: ADR-016 §2 adds an O(slots) step to it
/// (the reference-free mark of FORMAT bit 14, computed from the slots' marks). Measured before
/// and after that change and recorded in ADR-016's implementation notes:
/// `cargo test --release -p mt-values --test values -- --ignored completion_cost --nocapture`.
/// Only completion is timed; allocation and filling happen before the clock starts.
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn completion_cost_benchmark() {
    use std::time::Instant;
    const SMALL: usize = 1_000_000;
    const STRINGS: usize = 20_000;
    const STRING_BYTES: usize = 4096;
    let median = |mut runs: Vec<f64>| {
        runs.sort_by(f64::total_cmp);
        runs[runs.len() / 2]
    };
    let mut flat = Vec::new();
    let mut nested = Vec::new();
    let mut strings = Vec::new();
    for round in 0..5 {
        let mut fx = Fx::with_config(round, 1 << 24, Format::Words);
        let pair = fx.value_class(&["x", "y"]);
        // 1. A million two-field values over SmallIntegers.
        let mark = fx.roots.len();
        for i in 0..SMALL {
            let storage = fx.storage(pair);
            fx.heap
                .set_slot(storage, 0, Oop::small_integer(i as i64).unwrap());
            fx.heap.set_slot(storage, 1, Oop::small_integer(7).unwrap());
            fx.roots.push(storage);
        }
        let start = Instant::now();
        for k in 0..SMALL {
            let storage = fx.roots[mark + k];
            fx.values.complete(&mut fx.heap, storage).unwrap();
        }
        flat.push(start.elapsed().as_nanos() as f64 / SMALL as f64);
        // 2. A million two-field values whose fields are completed values (each refers to two
        // values of the first batch): the mark reads the referents' headers.
        let mark2 = fx.roots.len();
        for i in 0..SMALL {
            let storage = fx.storage(pair);
            let a = fx.roots[mark + i];
            let b = fx.roots[mark + (i * 7919) % SMALL];
            fx.heap.set_slot(storage, 0, a);
            fx.heap.set_slot(storage, 1, b);
            fx.roots.push(storage);
        }
        let start = Instant::now();
        for k in 0..SMALL {
            let storage = fx.roots[mark2 + k];
            fx.values.complete(&mut fx.heap, storage).unwrap();
        }
        nested.push(start.elapsed().as_nanos() as f64 / SMALL as f64);
        fx.roots.truncate(mark);
        // 3. Long Strings: the reference-free mark is O(1) and the ASCII kind (ADR-021 E.4 b)
        // one pass over the bytes, a word at a time; hashing the bytes dominates.
        let text: Vec<u8> = (0..STRING_BYTES).map(|i| b'a' + (i % 26) as u8).collect();
        let string_class = fx.known.string;
        for _ in 0..STRINGS {
            let storage = fx.indexed_storage(string_class, Format::Bytes, STRING_BYTES);
            fx.heap.set_bytes(storage, &text);
            fx.roots.push(storage);
        }
        let start = Instant::now();
        for k in 0..STRINGS {
            let storage = fx.roots[mark + k];
            fx.values.complete_bytes(&mut fx.heap, storage).unwrap();
        }
        strings.push(start.elapsed().as_nanos() as f64 / STRINGS as f64);
    }
    println!(
        "completion, median of 5 rounds: {:.1} ns per two-field value over immediates, \
         {:.1} ns per two-field value over values, {:.0} ns per {STRING_BYTES}-byte String",
        median(flat),
        median(nested),
        median(strings)
    );
}

#[test]
fn representation_identity_follows_representations_not_allocations() {
    // §1.1–1.2, §1.8.4: equal values of different classes or signs are not identical; values
    // with identical representations are, however and wherever they were allocated.
    let mut fx = Fx::new(8);
    let k = fx.known;
    let same =
        |fx: &Fx, a: Oop, b: Oop| mt_values::representation_identical(&fx.heap, a, b).unwrap();
    let small = |v: i64| Oop::small_integer(v).unwrap();
    let one = fx.float(1.0);
    assert!(
        fx.eq(small(1), one) && !same(&fx, small(1), one),
        "1 = 1.0, 1 ~~ 1.0"
    );
    let (zero, negative_zero) = (fx.float(0.0), fx.float(-0.0));
    assert!(
        fx.eq(zero, negative_zero) && !same(&fx, zero, negative_zero),
        "0.0 ~~ -0.0"
    );
    let (half, other_half) = (fx.fraction(1, 2), fx.fraction(1, 2));
    assert!(
        half != other_half && same(&fx, half, other_half),
        "two (1/2)s"
    );
    let (big, other_big) = (
        fx.integer(&Integer::pow2(100)),
        fx.integer(&Integer::pow2(100)),
    );
    assert!(big != other_big && same(&fx, big, other_big), "two 2^100s");
    let (nan, other_nan) = (fx.float(f64::NAN), fx.float(-f64::NAN));
    assert!(same(&fx, nan, other_nan), "one canonical NaN");
    let one_over_one = fx.make(k.fraction, &[small(1), small(1)]).unwrap();
    assert!(fx.eq(one_over_one, small(1)) && !same(&fx, one_over_one, small(1)));
    assert!(same(&fx, small(7), small(7)) && !same(&fx, small(7), small(8)));
}

/// An array literal (§1.11; ADR-042) of `elements`, completed.
fn literal(fx: &mut Fx, elements: &[Oop]) -> Result<Oop, CompletionError> {
    let mark = fx.roots.len();
    fx.roots.extend_from_slice(elements);
    let class = fx.known.literal_array;
    let storage = fx.indexed_storage(class, Format::Pointers, elements.len());
    for i in 0..elements.len() {
        let v = fx.roots[mark + i];
        fx.heap.set_slot(storage, i, v);
    }
    fx.roots.truncate(mark);
    fx.values.complete(&mut fx.heap, storage).map(|()| storage)
}

#[test]
fn array_literals_are_values_of_a_domain_of_their_own() {
    let mut fx = Fx::new(42);
    let same =
        |fx: &Fx, a: Oop, b: Oop| mt_values::representation_identical(&fx.heap, a, b).unwrap();
    let small = |v: i64| Oop::small_integer(v).unwrap();
    let nil = fx.heap.nil();
    // #(1 (two 'three') nil) twice, from elements allocated apart.
    let twice: Vec<Oop> = (0..2)
        .map(|_| {
            let (two, three) = (fx.symbol("two"), fx.string("three"));
            let inner = literal(&mut fx, &[two, three]).unwrap();
            literal(&mut fx, &[small(1), inner, nil]).unwrap()
        })
        .collect();
    let (a, b) = (twice[0], twice[1]);
    assert!(a != b && fx.eq(a, b) && same(&fx, a, b));
    assert_eq!(fx.hash(a), fx.hash(b));
    assert_eq!(fx.heap.tag(a), Tag::VALUE);
    assert!(
        fx.heap.is_reference_free(a),
        "reference-free by its elements"
    );

    // `=` by `=` of the elements, `==` by `==` (§1.8.4).
    let one = fx.float(1.0);
    let (ones, floats) = (
        literal(&mut fx, &[small(1)]).unwrap(),
        literal(&mut fx, &[one]).unwrap(),
    );
    assert!(fx.eq(ones, floats) && fx.eq(floats, ones) && !same(&fx, ones, floats));
    assert_eq!(fx.hash(ones), fx.hash(floats));

    // Order, length and depth tell two literals apart.
    let nested = literal(&mut fx, &[ones]).unwrap();
    let pair = literal(&mut fx, &[small(1), small(2)]).unwrap();
    let turned = literal(&mut fx, &[small(2), small(1)]).unwrap();
    let empty = literal(&mut fx, &[]).unwrap();
    let other_empty = literal(&mut fx, &[]).unwrap();
    assert!(fx.eq(empty, other_empty) && same(&fx, empty, other_empty));
    for (x, y) in [(ones, nested), (ones, pair), (pair, turned), (empty, ones)] {
        assert!(!fx.eq(x, y) && !fx.eq(y, x) && !same(&fx, x, y));
    }

    // No member of the domain equals a member of another, nor an identity object (§1.1, §1.11).
    let (text, bytes, cell) = (fx.string(""), fx.bytes(&[]), fx.identity());
    let request = AllocRequest::pointers(fx.known.array, 0);
    let array = fx.heap.alloc(W, &mut fx.roots, request).unwrap();
    for other in [text, bytes, cell, array, nil, small(0)] {
        assert!(!fx.eq(empty, other) && !fx.eq(other, empty));
    }
}

#[test]
fn completion_of_an_array_literal_checks_every_element() {
    let mut fx = Fx::new(43);
    let small = |v: i64| Oop::small_integer(v).unwrap();
    let refused = |r: Result<Oop, CompletionError>, at: usize| {
        assert!(
            matches!(r, Err(CompletionError::NotALiteralElement { field }) if field == at),
            "{r:?}"
        );
    };
    // An identity object, an application's value, an instance of an application's subclass of a
    // core value class (a domain of its own, §1.7.2) and an unfinished value.
    let cell = fx.identity();
    refused(literal(&mut fx, &[small(1), cell]), 1);
    let point = fx.value_class(&["x"]);
    let value = fx.make(point, &[small(1)]).unwrap();
    refused(literal(&mut fx, &[value]), 0);
    let fraction = fx.known.fraction;
    let subclass = fx
        .heap
        .classes_mut()
        .define(ClassRecord {
            superclass: Some(fraction),
            ..record(Format::Pointers, Branch::Value, 2)
        })
        .unwrap();
    fx.declare(
        subclass,
        &["numerator", "denominator"],
        None,
        &[],
        DeclaredDomain::Nominal,
    )
    .unwrap();
    let third = fx.make(subclass, &[small(1), small(3)]).unwrap();
    refused(literal(&mut fx, &[small(1), small(2), third]), 2);
    let unfinished = fx.storage(fraction);
    refused(literal(&mut fx, &[unfinished]), 0);
    // Every kind a literal may hold.
    let (float, half, text) = (fx.float(0.5), fx.fraction(1, 2), fx.string("s"));
    let (name, bytes, scaled) = (fx.symbol("n"), fx.bytes(&[1]), fx.scaled(1, 2, 1));
    let letter = Oop::character(97).unwrap();
    let nil = fx.heap.nil();
    literal(
        &mut fx,
        &[float, half, text, name, bytes, scaled, letter, nil],
    )
    .unwrap();
}

/// ADR-021 E.4 b (slice WS-A11.3): completion gives a String, Symbol or ByteArray whose bytes
/// are all ASCII the format kind `variableByteAscii`; such a value and its twin of the plain kind
/// — the same bytes completed before the kind existed, here a value of an image whose kinds were
/// set back to `Bytes`, as a binary of layout 8 wrote them — are equal both ways, hash alike and
/// are identical (`==`, representation identity), since equality, hashing and identity read the
/// bytes and never the kind. A value with other bytes keeps the plain kind.
#[test]
fn ascii_twins_are_equal_hash_alike_and_identical() {
    let mut fx = Fx::new(14);
    let texts = ["", "abc", "an ASCII text longer than a word", "h\u{e9}llo"];
    let mut specimens = Vec::new();
    for text in texts {
        let s = fx.string(text);
        specimens.push(fx.keep(s));
    }
    let symbol = fx.symbol("abc");
    specimens.push(fx.keep(symbol));
    let low = fx.bytes(&[0, 1, 127]);
    specimens.push(fx.keep(low));
    let high = fx.bytes(&[1, 200]);
    specimens.push(fx.keep(high));
    let ascii: Vec<bool> = specimens
        .iter()
        .map(|&h| fx.heap.is_ascii(fx.get(h)))
        .collect();
    assert_eq!(ascii, [true, true, true, false, true, true, false]);
    let hashes: Vec<u32> = specimens.iter().map(|&h| fx.hash(fx.get(h))).collect();
    let state_bytes = fx.values.state().to_bytes();
    let root_count = fx.roots.len();
    let image = {
        let Fx {
            heap,
            values,
            roots,
            ..
        } = &mut fx;
        heap.save(&mut [roots, values], &ImageMeta::default())
            .unwrap()
    };
    // Every value of the ASCII kind set back to the plain kind in the image: its H1 (the
    // semantic hash and the value tag) found once at a word boundary, its kind in the low six
    // bits of the second byte of the H0 word before it.
    let mut old = image.clone();
    for (&h, _) in specimens.iter().zip(&ascii).filter(|(_, a)| **a) {
        let h1 = mt_core::Header1::new(fx.heap.ident_hash(fx.get(h)), Tag::VALUE)
            .raw()
            .to_le_bytes();
        let found: Vec<usize> = (8..old.len() - 7)
            .step_by(8)
            .filter(|&k| old[k..k + 8] == h1)
            .collect();
        assert_eq!(found.len(), 1, "one H1 per specimen");
        let h0 = found[0] - 8;
        assert_eq!(old[h0 + 1] & 0x3F, Format::BYTES_ASCII_KIND);
        old[h0 + 1] = (old[h0 + 1] & !0x3F) | Format::Bytes as u8;
    }
    let loaded = Heap::load(&old, BASE_B).unwrap();
    let restored = Values::restore(
        &loaded.heap,
        fx.known,
        ValuesState::from_bytes(&state_bytes).unwrap(),
    )
    .unwrap();
    let mut fx2 = Fx {
        heap: loaded.heap,
        values: restored,
        roots: RootSet {
            oops: loaded.roots[..root_count].to_vec(),
        },
        known: fx.known,
        object: fx.object,
        undefined: fx.undefined,
    };
    // The twins completed now, in the loaded heap, take the kind again.
    let mut fresh = Vec::new();
    for text in texts {
        let s = fx2.string(text);
        fresh.push(fx2.keep(s));
    }
    let symbol_again = fx2.symbol("abc");
    fresh.push(fx2.keep(symbol_again));
    let low_again = fx2.bytes(&[0, 1, 127]);
    fresh.push(fx2.keep(low_again));
    let high_again = fx2.bytes(&[1, 200]);
    fresh.push(fx2.keep(high_again));
    for (i, (&o, &n)) in specimens.iter().zip(&fresh).enumerate() {
        let (old_value, new_value) = (fx2.get(o), fx2.get(n));
        assert!(
            !fx2.heap.is_ascii(old_value),
            "specimen {i}: the plain kind"
        );
        assert_eq!(fx2.heap.is_ascii(new_value), ascii[i], "specimen {i}");
        assert!(
            fx2.eq(old_value, new_value) && fx2.eq(new_value, old_value),
            "specimen {i}: equal both ways"
        );
        assert_eq!(fx2.hash(old_value), hashes[i], "specimen {i}");
        assert_eq!(fx2.hash(new_value), hashes[i], "specimen {i}");
        assert_eq!(
            fx2.heap.ident_hash(old_value),
            fx2.heap.ident_hash(new_value)
        );
        assert!(
            mt_values::representation_identical(&fx2.heap, old_value, new_value).unwrap()
                && mt_values::representation_identical(&fx2.heap, new_value, old_value).unwrap(),
            "specimen {i}: identical (==)"
        );
    }
    // The privileged domains still tell the twins of different classes apart.
    assert!(
        !fx2.eq(fx2.get(specimens[1]), fx2.get(fresh[4])),
        "'abc' ~= #abc"
    );
}

/// §1.8: `alloc_shifted` answers the number that the arithmetic answers: the same bytes, the same hash, a
/// SmallInteger where it is one.
#[test]
fn a_shifted_integer_is_the_one_that_arithmetic_builds() {
    let mut fx = Fx::new(77);
    let numbers = [
        Integer::from_i64(1),
        Integer::from_i64(-1),
        Integer::from_i64(127),
        Integer::from_i64(128),
        Integer::from_i64(-128),
        Integer::from_i64(-129),
        Integer::from_i64(255),
        Integer::from_i64(-256),
        Integer::from_i64(0x1234_5678_9ABC),
        Integer::zero(),
        &Integer::pow2(200) - &Integer::one(),
        -&Integer::pow2(200),
        &Integer::from_i64(-3) - &Integer::pow2(333),
    ];
    for number in &numbers {
        for bits in (0..200).chain([255, 256, 257, 511, 512, 1000, 4096, 100_003]) {
            let made = fx.shifted(number, bits).unwrap();
            let built = fx.integer(&(number << bits));
            assert_eq!(
                fx.values.integer_of(&fx.heap, made),
                Some(number << bits),
                "{number} << {bits}"
            );
            assert_eq!(made.is_reference(), built.is_reference());
            if made.is_reference() {
                assert_eq!(fx.heap.bytes(made), fx.heap.bytes(built));
                assert_eq!(fx.heap.ident_hash(made), fx.heap.ident_hash(built));
                assert!(fx.heap.is_completed(made));
            } else {
                assert_eq!(made, built);
            }
        }
    }
}

/// §27.6.1: a number of bits asks for a long object, of which the system is asked for nothing beside the
/// heap: in debug builds that is a panic here. One that the heap has room for is written and hashed
/// where it lies, and one that it has no room for is refused before anything is built.
#[test]
fn a_shift_takes_no_memory_beside_the_heap() {
    if !mt_heap::guard::settlement_guard_enabled() {
        return;
    }
    let mut fx = Fx::new(78);
    let zone = mt_core::no_alloc::BoundedZone::enter(1 << 20);
    let long = fx.shifted(&Integer::from_i64(-3), 1 << 26).unwrap();
    drop(zone);
    assert_eq!(fx.heap.len(long), (1 << 23) + 1);
    // A GiB, twice the words that this heap reserves.
    let bits = 1 << 33;
    assert!(fx.heap.max_words() < 1 << 27);
    for number in [1, -1, 12_345] {
        let zone = mt_core::no_alloc::BoundedZone::enter(1 << 20);
        let refused = fx.shifted(&Integer::from_i64(number), bits);
        drop(zone);
        let Err(AllocError::OutOfMemory {
            requested_words, ..
        }) = refused
        else {
            panic!("{refused:?}");
        };
        assert!(requested_words > 1 << 27, "{requested_words}");
    }
    let next = fx.shifted(&Integer::one(), 1000).unwrap();
    assert_eq!(
        fx.values.integer_of(&fx.heap, next),
        Some(Integer::pow2(1000)),
        "the heap goes on"
    );
}

/// §27.6.1: where the system has no memory for the copies of long numbers, a Fraction of them is not completed;
/// `=` needs none. Whoever copied without asking would end this test's process.
#[test]
fn long_numbers_are_copied_only_where_the_system_has_memory() {
    if !mt_heap::guard::settlement_guard_enabled() {
        return;
    }
    let mut fx = Fx::new(83);
    // 2 MiB.
    let long = Integer::pow2(1 << 24);
    let first = fx.roots.len();
    for number in [&long, &long] {
        let oop = fx.integer(number);
        fx.roots.push(oop);
    }
    let fraction = fx.known.fraction;
    let ratio = fx.storage(fraction);
    let [long, again] = [0, 1].map(|i| fx.roots[first + i]);
    fx.heap.set_slot(ratio, 0, long);
    fx.heap.set_slot(ratio, 1, Oop::small_integer(3).unwrap());
    // Under construction it is no number, and its parts are not looked at.
    assert_eq!(fx.values.number_length(&fx.heap, ratio), 0);
    let zone = mt_core::no_alloc::BoundedZone::refusing(1 << 20);
    let equal = fx.values.semantic_equal(&fx.heap, long, again);
    let completed = fx.values.complete(&mut fx.heap, ratio);
    drop(zone);
    assert_eq!(equal, Ok(true));
    assert_eq!(completed, Err(CompletionError::NoMemory));
    // With memory it is.
    assert_eq!(fx.values.complete(&mut fx.heap, ratio), Ok(()));
    assert_eq!(fx.values.number_length(&fx.heap, ratio), 1 << 21);
}

/// §1.8.4: `=` compares two numbers where they lie, without a copy, and answers what their exact values say,
/// for every pair of kinds and of lengths.
#[test]
fn numbers_are_equal_where_they_lie_as_their_values_are() {
    let mut fx = Fx::new(79);
    let int = |n: i64| Integer::from_i64(n);
    let long = &Integer::pow2(5000) + &Integer::one();
    let ratio = |n: &Integer, d: &Integer| Number::rational(n.clone(), d.clone()).unwrap();
    let scaled = |n: &Integer, d: i64, s| Number::scaled_decimal(n.clone(), int(d), s).unwrap();
    let mut numbers: Vec<Number> = [0, 1, 3, -3].map(|n| Number::Integer(int(n))).to_vec();
    numbers.extend(
        [
            Integer::pow2(64),
            Integer::pow2(1023),
            -&Integer::pow2(1023),
            long.clone(),
            -&long,
            &long + &Integer::one(),
        ]
        .map(Number::Integer),
    );
    numbers.extend([
        ratio(&int(1), &int(2)),
        ratio(&int(3), &int(2)),
        ratio(&int(1), &Integer::pow2(1074)),
        ratio(&long, &int(2)),
        ratio(&int(2), &long),
        ratio(&long, &Integer::pow2(5001)),
        scaled(&int(3), 2, 1),
        scaled(&int(3), 2, 5),
        scaled(&int(3), 1, 0),
        scaled(&long, 2, 1),
        scaled(&long, 1, 3),
        scaled(&Integer::pow2(64), 1, 2),
    ]);
    numbers.extend(
        [
            0.0,
            -0.0,
            0.5,
            1.5,
            3.0,
            2f64.powi(64),
            2f64.powi(1023),
            -(2f64.powi(1023)),
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
            f64::from_bits(1),
        ]
        .map(Number::Float),
    );
    let first = fx.roots.len();
    for number in &numbers {
        let oop = fx.number(number);
        fx.roots.push(oop);
        // Another object of the same value, so that the words differ.
        let oop = fx.number(number);
        fx.roots.push(oop);
    }
    let oops: Vec<Oop> = fx.roots.iter().skip(first).copied().collect();
    for (i, x) in numbers.iter().enumerate() {
        for (j, y) in numbers.iter().enumerate() {
            assert_eq!(
                fx.values
                    .semantic_equal(&fx.heap, oops[2 * i], oops[2 * j + 1]),
                Ok(numeric_equal(x, y)),
                "{x:?} = {y:?}"
            );
        }
    }
    if mt_heap::guard::settlement_guard_enabled() {
        // 625 bytes in each long number.
        let _zone = mt_core::no_alloc::BoundedZone::enter(600);
        for &a in &oops {
            for &b in &oops {
                let _ = fx.values.semantic_equal(&fx.heap, a, b);
            }
        }
    }
}
