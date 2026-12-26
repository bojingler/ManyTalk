//! Behaviour tests of the M1c slice-2 primitives (floats, string builders, footprint
//! registration and `basicResize:`, safe-callable construction, value construction) over the
//! hand-built mini image, all under GC stress.

mod common;

use common::*;
use mt_bytecode::Literal;
use mt_bytecode::SpecialSelector as S;
use mt_core::Oop;
use mt_core::layout::footprint_descriptor_object as fd;
use mt_interp::Step;
use mt_values::Values;

fn script(
    w: &mut World,
    selector: &str,
    args: &[&str],
    temps: &[&str],
    literals: Vec<Literal>,
    code: &[Op],
) {
    w.install(
        "Script",
        false,
        &method("Script", selector, args, temps, literals, code),
    );
}

fn int_of(oop: Oop) -> i64 {
    oop.small_integer_value()
        .unwrap_or_else(|| panic!("not a SmallInteger: {oop:?}"))
}

fn flt(v: f64) -> Literal {
    Literal::Float {
        text: v.to_string(),
        value: v,
    }
}

/// `self log: <expr>`.
fn logged(ops: &[Op], log_literal: u16) -> Vec<Op> {
    let mut v = vec![ps()];
    v.extend_from_slice(ops);
    v.push(send(log_literal, 1));
    v.push(pop());
    v
}

fn cat(parts: &[Vec<Op>]) -> Vec<Op> {
    parts.concat()
}

fn on_do(protected: Literal, class: &str, handler: Literal) -> (Vec<Literal>, Vec<Op>) {
    (
        vec![protected, glob(class), handler, sym("on:do:")],
        vec![blk(0), pg(1), blk(2), send(3, 2), ret()],
    )
}

fn float_of(w: &World, oop: Oop) -> f64 {
    let interp = w.interp.as_ref().unwrap();
    let values: Values = interp.numeric_values(&w.heap).expect("known classes");
    values
        .float_of(&w.heap, oop)
        .unwrap_or_else(|| panic!("not a Float: {oop:?}"))
}

#[test]
fn float_arithmetic_comparison_functions_truncation_and_printing() {
    let mut w = World::new();
    let lits = vec![
        flt(2.5),
        flt(1.5),
        sym("log:"),
        int(2),
        flt(0.0),
        flt(3.0),
        sym("<"),
        flt(-0.0),
        sym("ieeeEquals:"),
        flt(4.0),
        sym("sqrt"),
        flt(2.7),
        sym("truncated"),
        flt(-2.7),
        flt(0.1),
        sym("shortestPrintString"),
        int(3),
        sym("asFloat"),
        flt(1e300),
        flt(-1.0),
        sym("ln"),
        sym("isNaN"),
    ];
    script(
        &mut w,
        "floats",
        &[],
        &[],
        lits,
        &cat(&[
            logged(&[pl(0), pl(1), sp(S::Plus)], 2),
            logged(&[pl(0), pl(3), sp(S::Times)], 2),
            logged(&[pl(5), pl(4), sp(S::Divide)], 2),
            logged(&[pl(1), pl(0), send(6, 1)], 2),
            logged(&[pl(4), pl(7), send(8, 1)], 2),
            logged(&[pl(9), send(10, 0)], 2),
            logged(&[pl(11), send(12, 0)], 2),
            logged(&[pl(13), send(12, 0)], 2),
            logged(&[pl(14), send(15, 0)], 2),
            logged(&[pl(16), send(17, 0)], 2),
            logged(&[pl(18), pl(18), sp(S::Times), send(15, 0)], 2),
            logged(&[pl(19), send(20, 0), send(12, 0)], 2),
            logged(&[pl(0), pl(3), sp(S::Less)], 2),
            vec![pnil(), ret()],
        ]),
    );
    let (_, log) = w.script("floats");
    assert_eq!(float_of(&w, log[0]), 4.0);
    assert_eq!(
        float_of(&w, log[1]),
        5.0,
        "a SmallInteger argument is coerced by the body"
    );
    assert!(float_of(&w, log[2]).is_infinite());
    assert_eq!(log[3], w.true_oop());
    assert_eq!(log[4], w.true_oop(), "0.0 ieeeEquals: -0.0");
    assert_eq!(float_of(&w, log[5]), 2.0);
    assert_eq!(int_of(log[6]), 2);
    assert_eq!(int_of(log[7]), -2);
    assert_eq!(w.text_of(log[8]), "0.1");
    assert_eq!(float_of(&w, log[9]), 3.0);
    assert_eq!(w.text_of(log[10]), "Infinity");
    assert!(
        w.is_symbol(log[11], "truncateFailed"),
        "NaN truncated fails into the body: {:?}",
        log[11]
    );
    assert_eq!(log[12], w.false_oop(), "2.5 < 2 compares after coercion");
}

#[test]
fn string_builders_grow_their_buffer_and_byte_buffers_copy_out() {
    let mut w = World::new();
    // | b | b := StringBuilder new. b nextPut: $h. b nextPutAll: 'éllo wörld'. self log: b contents. self log: b size. self log: b byteCount.
    // self log: (b buffer byteArrayFrom: 1 to: 2) basicSize. ^ b nextPut: 3
    let lits = vec![
        glob("StringBuilder"),
        sym("new"),
        chr('h'),
        sym("nextPut:"),
        strlit("éllo wörld"),
        sym("nextPutAll:"),
        sym("contents"),
        sym("log:"),
        sym("size"),
        sym("byteCount"),
        sym("buffer"),
        int(1),
        int(2),
        sym("byteArrayFrom:to:"),
        sym("basicSize"),
        int(3),
        sym("basicAt:"),
    ];
    script(
        &mut w,
        "build",
        &[],
        &["b"],
        lits,
        &cat(&[
            vec![
                pg(0),
                send(1, 0),
                pst(0),
                pt(0),
                pl(2),
                send(3, 1),
                pop(),
                pt(0),
                pl(4),
                send(5, 1),
                pop(),
            ],
            logged(&[pt(0), send(6, 0)], 7),
            logged(&[pt(0), send(8, 0)], 7),
            logged(&[pt(0), send(9, 0)], 7),
            logged(
                &[pt(0), send(10, 0), pl(11), pl(12), send(13, 2), send(14, 0)],
                7,
            ),
            logged(
                &[
                    pt(0),
                    send(10, 0),
                    pl(11),
                    pl(12),
                    send(13, 2),
                    pl(11),
                    send(16, 1),
                ],
                7,
            ),
            vec![pt(0), pl(15), send(3, 1), ret()],
        ]),
    );
    let (r, log) = w.script("build");
    assert_eq!(w.text_of(log[0]), "héllo wörld");
    assert_eq!(int_of(log[1]), 11, "characters");
    assert_eq!(
        int_of(log[2]),
        13,
        "UTF-8 bytes; the 4-byte buffer grew by replacement"
    );
    assert_eq!(int_of(log[3]), 2);
    assert_eq!(int_of(log[4]), u32::from(b'h') as i64);
    assert!(w.is_symbol(r, "notACharacter"));
}

#[test]
fn footprint_registration_follows_the_conformance_oracle() {
    let mut w = World::new();
    // region := OwnedRegion create. member := region allocateDuring: [Array basicNew: 3]. stranger := Array basicNew: 3.
    // log region registeredFootprints basicSize. log (region registerRangeOf: member from: 1 length: 1) isValid.
    // log (region registerRangeOf: stranger from: 1 length: 1). log region registeredFootprints basicSize.
    // log (region registerRangeOf: member from: 1 length: 2)  "overlaps". ^ region
    let alloc_member = block(
        &[],
        &[],
        vec![glob("Array"), int(3), sym("basicNew:")],
        &[pg(0), pl(1), send(2, 1), retb()],
    );
    let lits = vec![
        glob("OwnedRegion"),
        sym("create"),
        alloc_member,
        sym("allocateDuring:"),
        glob("Array"),
        int(3),
        sym("basicNew:"),
        sym("registeredFootprints"),
        sym("basicSize"),
        sym("log:"),
        int(1),
        sym("registerRangeOf:from:length:"),
        sym("isValid"),
        int(2),
    ];
    script(
        &mut w,
        "creation",
        &[],
        &["region", "member", "stranger"],
        lits,
        &cat(&[
            vec![
                pg(0),
                send(1, 0),
                pst(0),
                pt(0),
                blk(2),
                send(3, 1),
                pst(1),
                pg(4),
                pl(5),
                send(6, 1),
                pst(2),
            ],
            logged(&[pt(0), send(7, 0), send(8, 0)], 9),
            logged(&[pt(0), pt(1), pl(10), pl(10), send(11, 3), send(12, 0)], 9),
            logged(&[pt(0), pt(2), pl(10), pl(10), send(11, 3)], 9),
            logged(&[pt(0), send(7, 0), send(8, 0)], 9),
            logged(&[pt(0), pt(1), pl(10), pl(13), send(11, 3)], 9),
            vec![pt(0), ret()],
        ]),
    );
    let (_, log) = w.script("creation");
    assert_eq!(int_of(log[0]), 0);
    assert_eq!(log[1], w.true_oop());
    assert!(
        w.is_symbol(log[2], "invalidFootprint"),
        "a non-member: {:?}",
        log[2]
    );
    assert_eq!(int_of(log[3]), 1);
    assert!(
        w.is_symbol(log[4], "invalidFootprint"),
        "overlapping registration: {:?}",
        log[4]
    );

    // All-or-none batch: out of bounds, overlap, non-member each leave nothing registered; a
    // valid batch answers descriptors in order.
    // buffer := region allocateDuring: [Array basicNew: 10]
    let alloc_buffer = block(
        &[],
        &[],
        vec![glob("Array"), int(10), sym("basicNew:")],
        &[pg(0), pl(1), send(2, 1), retb()],
    );
    // {{buffer. 1. 3}. {buffer. 5. 2}. {buffer. 9. 5}}: build spec arrays with Array basicNew: 3 and basicAt:put:
    fn spec(buf: u16, first: i64, len: i64, lits: &mut Vec<Literal>) -> Vec<Op> {
        // leaves the spec array on the stack: (Array basicNew: 3) basicAt: 1 put: buffer; basicAt: 2 put: first; basicAt: 3 put: len
        let i_first = lits.len() as u16;
        lits.push(int(first));
        let i_len = lits.len() as u16;
        lits.push(int(len));
        vec![
            pg(0),
            pl(5),
            send(6, 1), // Array basicNew: 3 (lits 0 = Array, 5 = 3, 6 = basicNew:)
            dup(),
            pl(12),
            pt(buf),
            send(13, 2),
            pop(), // basicAt: 1 put: buffer (12 = 1, 13 = basicAt:put:)
            dup(),
            pl(14),
            pl(i_first),
            send(13, 2),
            pop(), // basicAt: 2 put: first (14 = 2)
            dup(),
            pl(5),
            pl(i_len),
            send(13, 2),
            pop(), // basicAt: 3 put: len
        ]
    }
    fn specs(items: &[Vec<Op>], count_lit: u16) -> Vec<Op> {
        // (Array basicNew: n) filled with the spec arrays
        let mut v = vec![pg(0), pl(count_lit), send(6, 1)];
        for (i, item) in items.iter().enumerate() {
            v.push(dup());
            v.push(pl(match i {
                0 => 12,
                1 => 14,
                _ => 5,
            }));
            v.extend_from_slice(item);
            v.push(send(13, 2));
            v.push(pop());
        }
        v
    }
    let mut lits = vec![
        glob("Array"),
        glob("OwnedRegion"),
        sym("create"),
        alloc_buffer,
        sym("allocateDuring:"),
        int(3),
        sym("basicNew:"),
        sym("registerDisjointRanges:"),
        sym("log:"),
        sym("registeredFootprints"),
        sym("basicSize"),
        int(4),
        int(1),
        sym("basicAt:put:"),
        int(2),
        int(10),
        sym("isValid"),
        sym("isRange"),
        sym("first"),
        sym("length"),
        sym("target"),
    ];
    let bad_bounds = specs(
        &[
            spec(1, 1, 3, &mut lits),
            spec(1, 5, 2, &mut lits),
            spec(1, 9, 5, &mut lits),
        ],
        5,
    );
    let overlap = specs(&[spec(1, 1, 4, &mut lits), spec(1, 4, 2, &mut lits)], 14);
    let valid = specs(
        &[
            spec(1, 1, 3, &mut lits),
            spec(1, 5, 2, &mut lits),
            spec(1, 8, 0, &mut lits),
        ],
        5,
    );
    // non-member: {buffer. 1. 2}. {Array basicNew: 4. 1. 2}
    let stranger_spec = {
        let mut v = vec![
            pg(0),
            pl(5),
            send(6, 1),
            dup(),
            pl(12),
            pg(0),
            pl(11),
            send(6, 1),
            send(13, 2),
            pop(),
            dup(),
            pl(14),
            pl(12),
            send(13, 2),
            pop(),
            dup(),
            pl(5),
            pl(14),
            send(13, 2),
            pop(),
        ];
        v.truncate(v.len());
        v
    };
    let non_member = specs(&[spec(1, 1, 2, &mut lits), stranger_spec], 14);
    let code = cat(&[
        vec![pg(1), send(2, 0), pst(0), pt(0), blk(3), send(4, 1), pst(1)],
        logged(&cat(&[vec![pt(0)], bad_bounds, vec![send(7, 1)]]), 8),
        logged(&[pt(0), send(9, 0), send(10, 0)], 8),
        logged(&cat(&[vec![pt(0)], overlap, vec![send(7, 1)]]), 8),
        logged(&[pt(0), send(9, 0), send(10, 0)], 8),
        logged(&cat(&[vec![pt(0)], non_member, vec![send(7, 1)]]), 8),
        logged(&[pt(0), send(9, 0), send(10, 0)], 8),
        vec![pt(0)],
        valid,
        vec![send(7, 1), pst(2)],
        logged(&[pt(2), send(10, 0)], 8),
        logged(&[pt(2), pl(12), send(13u16 - 1, 1), send(16, 0)], 8), // (footprints basicAt: 1) isValid  -- 12 = 1, basicAt: is lit 21 below
        logged(&[pt(0), send(9, 0), send(10, 0)], 8),
        vec![pt(2), ret()],
    ]);
    // patch: the basicAt: selector literal
    lits.push(sym("basicAt:"));
    let basic_at = (lits.len() - 1) as u16;
    let code: Vec<Op> = code
        .into_iter()
        .map(|op| match op {
            Op::I(mt_bytecode::Instruction::Send {
                selector: 12,
                arity: 1,
            }) => send(basic_at, 1),
            other => other,
        })
        .collect();
    w.install(
        "Script",
        false,
        &method(
            "Script",
            "batches",
            &[],
            &["region", "buffer", "footprints"],
            lits,
            &code,
        ),
    );
    let (r, log) = w.script("batches");
    assert!(
        w.is_symbol(log[0], "invalidFootprint"),
        "out of bounds: {:?}",
        log[0]
    );
    assert_eq!(int_of(log[1]), 0, "nothing registered");
    assert!(w.is_symbol(log[2], "invalidFootprint"), "overlap");
    assert_eq!(int_of(log[3]), 0);
    assert!(w.is_symbol(log[4], "invalidFootprint"), "non-member");
    assert_eq!(int_of(log[5]), 0);
    assert_eq!(int_of(log[6]), 3, "three descriptors");
    assert_eq!(log[7], w.true_oop());
    assert_eq!(int_of(log[8]), 3, "three registrations");
    assert_eq!(w.class_name(r), "Array");
    // Inspect the descriptors from Rust: kind, first, length, target.
    let footprints = r;
    let firsts: Vec<i64> = (0..3)
        .map(|i| int_of(w.heap.slot(w.heap.slot(footprints, i), 3)))
        .collect();
    let lengths: Vec<i64> = (0..3)
        .map(|i| int_of(w.heap.slot(w.heap.slot(footprints, i), 4)))
        .collect();
    assert_eq!(firsts, vec![1, 5, 8]);
    assert_eq!(lengths, vec![3, 2, 0]);
    for i in 0..3 {
        let d = w.heap.slot(footprints, i);
        assert!(w.is_symbol(w.heap.slot(d, 0), "range"));
        assert_eq!(w.class_name(w.heap.slot(d, 1)), "RegionDescriptor");
        assert_eq!(w.class_name(w.heap.slot(d, fd::COVERED)), "Array");
    }
}

#[test]
fn basic_resize_invalidates_the_ranges_it_cannot_preserve() {
    let mut w = World::new();
    // region := OwnedRegion create. buffer := region allocateDuring: [Array basicNew: 10]. buffer basicAt: 1 put: #first; basicAt: 10 put: #last.
    // hash := buffer identityHash. head := region registerRangeOf: buffer from: 1 length: 3. tail := region registerRangeOf: buffer from: 6 length: 4.
    // log head isValid. log tail isValid. buffer basicResize: 5. log tail isValid. log head isValid.
    // log (region registeredFootprints basicSize). log (region unregister: tail). fresh := region registerRangeOf: buffer from: 4 length: 2.
    // log (FootprintDescriptor unionOf: {fresh. tail}). log (FootprintDescriptor unionOf: {fresh. head}) isValid.
    // log (region unregister: head). log head isValid. log (region unregister: head).
    // log buffer basicSize. log (buffer identityHash = hash). log (buffer basicAt: 1). log (buffer basicAt: 10). log fresh isValid.
    // log (buffer basicResize: 20). ^ buffer
    let alloc_buffer = block(
        &[],
        &[],
        vec![glob("Array"), int(10), sym("basicNew:")],
        &[pg(0), pl(1), send(2, 1), retb()],
    );
    let lits = vec![
        glob("OwnedRegion"),
        sym("create"),
        alloc_buffer,
        sym("allocateDuring:"),
        int(1),
        sym("first"),
        sym("basicAt:put:"),
        int(10),
        sym("last"),
        sym("identityHash"),
        int(3),
        sym("registerRangeOf:from:length:"),
        int(6),
        int(4),
        sym("isValid"),
        sym("log:"),
        int(5),
        sym("basicResize:"),
        sym("registeredFootprints"),
        sym("basicSize"),
        sym("unregister:"),
        int(2),
        glob("FootprintDescriptor"),
        glob("Array"),
        sym("basicNew:"),
        sym("unionOf:"),
        sym("basicAt:"),
        int(20),
    ];
    let pair = |a: u16, b: u16| -> Vec<Op> {
        // (Array basicNew: 2) basicAt: 1 put: a; basicAt: 2 put: b
        vec![
            pg(23),
            pl(21),
            send(24, 1),
            dup(),
            pl(4),
            pt(a),
            send(6, 2),
            pop(),
            dup(),
            pl(21),
            pt(b),
            send(6, 2),
            pop(),
        ]
    };
    script(
        &mut w,
        "resize",
        &[],
        &["region", "buffer", "hash", "head", "tail", "fresh"],
        lits,
        &cat(&[
            vec![pg(0), send(1, 0), pst(0), pt(0), blk(2), send(3, 1), pst(1)],
            vec![
                pt(1),
                pl(4),
                pl(5),
                send(6, 2),
                pop(),
                pt(1),
                pl(7),
                pl(8),
                send(6, 2),
                pop(),
                pt(1),
                send(9, 0),
                pst(2),
            ],
            vec![
                pt(0),
                pt(1),
                pl(4),
                pl(10),
                send(11, 3),
                pst(3),
                pt(0),
                pt(1),
                pl(12),
                pl(13),
                send(11, 3),
                pst(4),
            ],
            logged(&[pt(3), send(14, 0)], 15),
            logged(&[pt(4), send(14, 0)], 15),
            vec![pt(1), pl(16), send(17, 1), pop()],
            logged(&[pt(4), send(14, 0)], 15),
            logged(&[pt(3), send(14, 0)], 15),
            logged(&[pt(0), send(18, 0), send(19, 0)], 15),
            logged(&[pt(0), pt(4), send(20, 1)], 15),
            vec![pt(0), pt(1), pl(13), pl(21), send(11, 3), pst(5)],
            logged(&cat(&[vec![pg(22)], pair(5, 4), vec![send(25, 1)]]), 15),
            logged(
                &cat(&[vec![pg(22)], pair(5, 3), vec![send(25, 1), send(14, 0)]]),
                15,
            ),
            logged(&[pt(0), pt(3), send(20, 1)], 15),
            logged(&[pt(3), send(14, 0)], 15),
            logged(&[pt(0), pt(3), send(20, 1)], 15),
            logged(&[pt(1), send(19, 0)], 15),
            logged(&[pt(1), send(9, 0), pt(2), sp(S::Equal)], 15),
            logged(&[pt(1), pl(4), send(26, 1)], 15),
            logged(&[pt(1), pl(7), send(26, 1)], 15),
            logged(&[pt(5), send(14, 0)], 15),
            logged(&[pt(1), pl(27), send(17, 1)], 15),
            vec![pt(1), ret()],
        ]),
    );
    let (r, log) = w.script("resize");
    let (t, f) = (w.true_oop(), w.false_oop());
    assert_eq!(&log[0..2], &[t, t], "both ranges valid before the shrink");
    assert_eq!(
        log[2], f,
        "the tail reaching beyond the new size is invalidated"
    );
    assert_eq!(
        log[3], t,
        "the head within the surviving slots is preserved"
    );
    assert_eq!(
        int_of(log[4]),
        1,
        "registeredFootprints lists only valid registrations"
    );
    assert!(
        w.is_symbol(log[5], "invalidFootprint"),
        "unregistering a stale descriptor: {:?}",
        log[5]
    );
    assert!(
        w.is_symbol(log[6], "unionFailed"),
        "a union with an invalid part: {:?}",
        log[6]
    );
    assert_eq!(log[7], t, "a union of two valid disjoint ranges is valid");
    assert_eq!(
        w.class_name(log[8]),
        "RegionControl",
        "unregister: answers the control"
    );
    assert_eq!(log[9], f);
    assert!(
        w.is_symbol(log[10], "invalidFootprint"),
        "unregistering twice"
    );
    assert_eq!(int_of(log[11]), 5, "the logical size shrank");
    assert_eq!(log[12], t, "identity hash unchanged");
    assert!(w.is_symbol(log[13], "first"));
    assert!(
        w.is_symbol(log[14], "outOfBounds"),
        "slot 10 ceased to exist: {:?}",
        log[14]
    );
    assert_eq!(
        log[15], t,
        "the fresh range within the new size stays valid"
    );
    assert!(
        w.is_symbol(log[16], "resizeFailed"),
        "growth fails into the body"
    );
    assert_eq!(w.class_name(r), "Array");
    assert_eq!(w.interp.as_ref().unwrap().logical_len(&w.heap, r), 5);
    assert_eq!(w.heap.len(r), 10, "the heap keeps the physical size");

    // Read-only storage has no structural mutation; a foreign owner has no authority.
    let literal = block(
        &[],
        &[],
        vec![
            arr(vec![int(1), int(2), int(3)]),
            int(2),
            sym("basicResize:"),
        ],
        &[pl(0), pl(1), send(2, 1), retb()],
    );
    let (l, c) = on_do(
        literal,
        "ImmutableError",
        block(&["e"], &[], vec![sym("immutable")], &[pl(0), retb()]),
    );
    script(&mut w, "resizeLiteral", &[], &[], l, &c);
    let r = w.eval("Script", "resizeLiteral");
    assert!(w.is_symbol(r, "immutable"), "{r:?}");
    script(
        &mut w,
        "share",
        &[],
        &[],
        vec![glob("Array"), int(4), sym("basicNew:"), glob("Shared")],
        &[pg(0), pl(1), send(2, 1), psg(3), pnil(), ret()],
    );
    let foreign = block(
        &[],
        &[],
        vec![glob("Shared"), int(2), sym("basicResize:")],
        &[pg(0), pl(1), send(2, 1), retb()],
    );
    let (l, c) = on_do(
        foreign,
        "OwnershipError",
        block(&["e"], &[], vec![sym("foreign")], &[pl(0), retb()]),
    );
    script(&mut w, "resizeForeign", &[], &[], l, &c);
    // An owned Array never becomes reachable through a global (ADR-011 E.3): the store is a
    // BoundaryViolation before the binding changes, so a foreign process cannot even reach the
    // object the `resizeForeign` script would meet OwnershipError on.
    let a = w.run("Script", "share");
    assert!(
        matches!(
            a.step,
            Step::Terminated(mt_process::Termination::Unhandled(_))
        ),
        "{:?}",
        a.step
    );
    assert!(
        w.transcript().contains("BoundaryViolation"),
        "{}",
        w.transcript()
    );
    assert_eq!(
        w.interp.as_ref().unwrap().global(&w.heap, "Shared"),
        Some(w.nil()),
        "the global keeps its contents"
    );
}

#[test]
fn subregion_registration_moves_members_to_a_fresh_tag_and_keeps_the_owner_s_authority() {
    let mut w = World::new();
    // region := OwnedRegion create. a := region allocateDuring: [Array basicNew: 2]. b := region allocateDuring: [Array basicNew: 2].
    // sub := region registerSubregionContaining: {a. b}. a basicAt: 1 put: 7. log sub isValid. log (a basicAt: 1). log sub kind.
    // log sub parts basicSize. log (region registerSubregionContaining: {a}). log (region registeredFootprints basicSize). ^ a
    let alloc2 = block(
        &[],
        &[],
        vec![glob("Array"), int(2), sym("basicNew:")],
        &[pg(0), pl(1), send(2, 1), retb()],
    );
    let lits = vec![
        glob("OwnedRegion"),
        sym("create"),
        alloc2,
        sym("allocateDuring:"),
        glob("Array"),
        int(2),
        sym("basicNew:"),
        int(1),
        sym("basicAt:put:"),
        sym("registerSubregionContaining:"),
        int(7),
        sym("isValid"),
        sym("log:"),
        sym("basicAt:"),
        sym("kind"),
        sym("parts"),
        sym("basicSize"),
        sym("registeredFootprints"),
    ];
    script(
        &mut w,
        "subregion",
        &[],
        &["region", "a", "b", "sub"],
        lits,
        &cat(&[
            vec![
                pg(0),
                send(1, 0),
                pst(0),
                pt(0),
                blk(2),
                send(3, 1),
                pst(1),
                pt(0),
                blk(2),
                send(3, 1),
                pst(2),
            ],
            vec![
                pt(0),
                pg(4),
                pl(5),
                send(6, 1),
                dup(),
                pl(7),
                pt(1),
                send(8, 2),
                pop(),
                dup(),
                pl(5),
                pt(2),
                send(8, 2),
                pop(),
                send(9, 1),
                pst(3),
            ],
            vec![pt(1), pl(7), pl(10), send(8, 2), pop()],
            logged(&[pt(3), send(11, 0)], 12),
            logged(&[pt(1), pl(7), send(13, 1)], 12),
            logged(&[pt(3), send(14, 0)], 12),
            logged(&[pt(3), send(15, 0), send(16, 0)], 12),
            logged(
                &[
                    pt(0),
                    pg(4),
                    pl(7),
                    send(6, 1),
                    dup(),
                    pl(7),
                    pt(1),
                    send(8, 2),
                    pop(),
                    send(9, 1),
                ],
                12,
            ),
            logged(&[pt(0), send(17, 0), send(16, 0)], 12),
            vec![pt(1), ret()],
        ]),
    );
    let run = w.run("Script", "subregion");
    let Step::Done(a) = run.step else {
        panic!("{:?}", run.step)
    };
    let log = w.log_of(run.receiver);
    assert_eq!(log[0], w.true_oop());
    assert_eq!(
        int_of(log[1]),
        7,
        "the owner still reaches a member after the tag rewrite"
    );
    assert!(w.is_symbol(log[2], "subregion"));
    assert_eq!(int_of(log[3]), 2);
    assert!(
        w.is_symbol(log[4], "invalidFootprint"),
        "a member already in a subregion is not a direct member of the root: {:?}",
        log[4]
    );
    assert_eq!(int_of(log[5]), 1);
    let home = run.process.authority.home_tag();
    let tag = w.heap.tag(a);
    assert_ne!(tag, home);
    let interp = w.interp.as_ref().unwrap();
    assert_eq!(
        interp.authority.region_of_tag(tag),
        Some(mt_authority::RegionId(2))
    );
    assert!(interp.authority.subdivision(tag).unwrap().parent.is_some());
}

#[test]
fn safe_callable_construction_validates_captures_and_gives_private_cells() {
    let mut w = World::new();
    // scaled := [:factor | [:x | x * factor] asSafeCallableSnapshotting: #()] value: 3. log (scaled value: 2). log (scaled captureNames basicAt: 1).
    let inner = block(
        &["x"],
        &[],
        vec![],
        &[pt(0), pot(1, 0), sp(S::Times), retb()],
    );
    let maker = block(
        &["factor"],
        &[],
        vec![inner, arr(vec![]), sym("asSafeCallableSnapshotting:")],
        &[blk(0), pl(1), send(2, 1), retb()],
    );
    script(
        &mut w,
        "immutableCapture",
        &[],
        &["scaled"],
        vec![
            maker,
            int(3),
            sym("value:"),
            int(2),
            sym("log:"),
            sym("captureNames"),
            int(1),
            sym("basicAt:"),
        ],
        &cat(&[
            vec![blk(0), pl(1), send(2, 1), pst(0)],
            logged(&[pt(0), pl(3), send(2, 1)], 4),
            logged(&[pt(0), send(5, 0), pl(6), send(7, 1)], 4),
            vec![pnil(), ret()],
        ]),
    );
    // Process-owned storage and lexical self are rejected; a String and a literal array are fine.
    let cell_size = block(
        &["cell"],
        &[],
        vec![
            block(
                &[],
                &[],
                vec![sym("basicSize")],
                &[pot(1, 0), send(0, 0), retb()],
            ),
            sym("asSafeCallable"),
        ],
        &[blk(0), send(1, 0), retb()],
    );
    let lits = vec![
        cell_size,
        glob("Array"),
        int(2),
        sym("basicNew:"),
        sym("value:"),
        sym("log:"),
        strlit("abc"),
        arr(vec![int(1), int(2), int(3)]),
        sym("value"),
        glob("TestObject"),
        sym("new"),
        sym("captureSelf"),
    ];
    w.install(
        "TestObject",
        false,
        &method(
            "TestObject",
            "captureSelf",
            &[],
            &[],
            vec![
                block(&[], &[], vec![sym("yourself")], &[ps(), send(0, 0), retb()]),
                sym("asSafeCallable"),
            ],
            &[blk(0), send(1, 0), ret()],
        ),
    );
    script(
        &mut w,
        "admissibility",
        &[],
        &[],
        lits,
        &cat(&[
            logged(&[blk(0), pg(1), pl(2), send(3, 1), send(4, 1)], 5),
            logged(&[blk(0), pl(6), send(4, 1), send(8, 0)], 5),
            logged(&[blk(0), pl(7), send(4, 1), send(8, 0)], 5),
            logged(&[pg(9), send(10, 0), send(11, 0)], 5),
            vec![pnil(), ret()],
        ]),
    );
    // counter := 5. log ([counter] asSafeCallableSnapshotting: #()). log ([counter := 9] asSafeCallable). log [#() basicSize + counter] ... nested
    // callable := [counter * 2] asSafeCallableSnapshotting: #(counter). log callable value. log callable captureNames basicSize. ^ counter
    let read = block(&[], &[], vec![], &[pot(1, 0), retb()]);
    let write = block(
        &[],
        &[],
        vec![int(9)],
        &[pl(0), psot(1, 0), pot(1, 0), retb()],
    );
    let nested = block(
        &[],
        &[],
        vec![block(&[], &[], vec![], &[pot(2, 0), retb()]), sym("value")],
        &[blk(0), send(1, 0), retb()],
    );
    let times2 = block(
        &[],
        &[],
        vec![int(2)],
        &[pot(1, 0), pl(0), sp(S::Times), retb()],
    );
    let lits = vec![
        int(5),
        read,
        arr(vec![]),
        sym("asSafeCallableSnapshotting:"),
        sym("log:"),
        write,
        sym("asSafeCallable"),
        nested,
        times2,
        arr(vec![sym("counter")]),
        sym("value"),
        sym("captureNames"),
        sym("basicSize"),
        arr(vec![sym("nope")]),
    ];
    script(
        &mut w,
        "mutableCells",
        &[],
        &["counter", "callable"],
        lits,
        &cat(&[
            vec![pl(0), pst(0)],
            logged(&[blk(1), pl(2), send(3, 1)], 4),
            logged(&[blk(5), send(6, 0)], 4),
            logged(&[blk(7), send(6, 0)], 4),
            logged(&[blk(8), pl(13), send(3, 1)], 4),
            vec![blk(8), pl(9), send(3, 1), pst(1)],
            logged(&[pt(1), send(10, 0)], 4),
            logged(&[pt(1), send(11, 0), send(12, 0)], 4),
            vec![pt(0), ret()],
        ]),
    );
    // counter := 0. callable := [counter := counter + 1. counter] asSafeCallableSnapshotting: #(counter).
    // log callable value. log callable value. counter := 100. log callable value. log counter.
    // maker := [[:inc | counter := counter + inc. counter]] asSafeCallableSnapshotting: #(counter). first := maker value. second := maker value.
    // log (first value: 1). log (first value: 1). log (second value: 10). log (first value: 1). ^ counter
    let incr = block(
        &[],
        &[],
        vec![int(1)],
        &[pot(1, 0), pl(0), sp(S::Plus), psot(1, 0), pot(1, 0), retb()],
    );
    let nested_incr = block(
        &[],
        &[],
        vec![block(
            &["inc"],
            &[],
            vec![],
            &[pot(2, 0), pt(0), sp(S::Plus), psot(2, 0), pot(2, 0), retb()],
        )],
        &[blk(0), retb()],
    );
    let lits = vec![
        int(0),
        incr,
        arr(vec![sym("counter")]),
        sym("asSafeCallableSnapshotting:"),
        sym("value"),
        sym("log:"),
        int(100),
        nested_incr,
        int(1),
        sym("value:"),
        int(10),
    ];
    script(
        &mut w,
        "privateCells",
        &[],
        &["counter", "callable", "maker", "first", "second"],
        lits,
        &cat(&[
            vec![pl(0), pst(0), blk(1), pl(2), send(3, 1), pst(1)],
            logged(&[pt(1), send(4, 0)], 5),
            logged(&[pt(1), send(4, 0)], 5),
            vec![pl(6), pst(0)],
            logged(&[pt(1), send(4, 0)], 5),
            logged(&[pt(0)], 5),
            vec![
                blk(7),
                pl(2),
                send(3, 1),
                pst(2),
                pt(2),
                send(4, 0),
                pst(3),
                pt(2),
                send(4, 0),
                pst(4),
            ],
            logged(&[pt(3), pl(8), send(9, 1)], 5),
            logged(&[pt(3), pl(8), send(9, 1)], 5),
            logged(&[pt(4), pl(10), send(9, 1)], 5),
            logged(&[pt(3), pl(8), send(9, 1)], 5),
            vec![pt(0), ret()],
        ]),
    );
    // Lexical non-local returns are rejected before construction.
    let nlr_block = block(&[], &[], vec![sym("escaped")], &[pl(0), nlr()]);
    let nested_nlr = block(
        &[],
        &[],
        vec![
            block(&[], &[], vec![sym("x")], &[pl(0), nlr()]),
            sym("value"),
        ],
        &[blk(0), send(1, 0), retb()],
    );
    script(
        &mut w,
        "nlrRejected",
        &[],
        &[],
        vec![nlr_block, sym("asSafeCallable"), nested_nlr, sym("log:")],
        &cat(&[
            logged(&[blk(0), send(1, 0)], 3),
            logged(&[blk(2), send(1, 0)], 3),
            vec![pnil(), ret()],
        ]),
    );

    let (_, log) = w.script("immutableCapture");
    assert_eq!(int_of(log[0]), 6);
    assert!(w.is_symbol(log[1], "factor"));
    let (_, log) = w.script("admissibility");
    assert!(
        w.is_symbol(log[0], "invalidCapture"),
        "a writable Array: {:?}",
        log[0]
    );
    assert_eq!(int_of(log[1]), 3, "a String value is admissible");
    assert_eq!(int_of(log[2]), 3, "an array literal is admissible");
    assert!(
        w.is_symbol(log[3], "invalidCapture"),
        "lexical self on process-owned storage: {:?}",
        log[3]
    );
    let (r, log) = w.script("mutableCells");
    assert!(
        w.is_symbol(log[0], "invalidCapture"),
        "mutable cell without a plan"
    );
    assert!(
        w.is_symbol(log[1], "invalidCapture"),
        "assignment to a mutable cell without a plan"
    );
    assert!(
        w.is_symbol(log[2], "invalidCapture"),
        "a nested block's dependency needs the policy too"
    );
    assert!(
        w.is_symbol(log[3], "invalidCapture"),
        "a plan naming no binding"
    );
    assert_eq!(int_of(log[4]), 10);
    assert_eq!(int_of(log[5]), 1);
    assert_eq!(int_of(r), 5, "the source cell is untouched");
    let (r, log) = w.script("privateCells");
    assert_eq!(
        ints(&log),
        vec![1, 1, 1, 100, 101, 102, 110, 103],
        "the maker's template snapshot was taken when counter was 100; each environment counts privately"
    );
    assert_eq!(
        int_of(r),
        100,
        "assignments inside invocations never reach the source cell"
    );
    let (_, log) = w.script("nlrRejected");
    assert!(w.is_symbol(log[0], "invalidCapture") && w.is_symbol(log[1], "invalidCapture"));
}

#[test]
fn value_construction_from_fields_and_declaration_through_the_host() {
    let mut w = World::new();
    // p := Pt fromFields: #(1 2). log p isCompleted. log p x. log (Pt fromFields: #(1)). ^ ValueClass named: #Q fields: #(a) equalityKey: #(a) constraints: nil
    let lits = vec![
        glob("Pt"),
        arr(vec![int(1), int(2)]),
        sym("fromFields:"),
        sym("isCompleted"),
        sym("log:"),
        sym("x"),
        arr(vec![int(1)]),
        glob("ValueClass"),
        sym("Q"),
        arr(vec![sym("a")]),
        sym("named:fields:equalityKey:constraints:"),
    ];
    script(
        &mut w,
        "construct",
        &[],
        &["p"],
        lits,
        &cat(&[
            vec![pg(0), pl(1), send(2, 1), pst(0)],
            logged(&[pt(0), send(3, 0)], 4),
            logged(&[pt(0), send(5, 0)], 4),
            logged(&[pg(0), pl(6), send(2, 1)], 4),
            vec![pg(7), pl(8), pl(9), pl(9), pnil(), send(10, 4), ret()],
        ]),
    );
    let (r, log) = w.script("construct");
    assert_eq!(log[0], w.true_oop());
    assert_eq!(int_of(log[1]), 1);
    assert!(
        w.is_symbol(log[2], "constructionFailed"),
        "field count mismatch: {:?}",
        log[2]
    );
    assert!(
        w.is_symbol(r, "invalidDeclaration"),
        "the default host declines: {r:?}"
    );
    script(
        &mut w,
        "priority",
        &[],
        &[],
        vec![glob("Processor"), sym("activeProcess"), sym("priority")],
        &[pg(0), send(1, 0), send(2, 0), ret()],
    );
    assert_eq!(int_of(w.eval("Script", "priority")), 1);
}
