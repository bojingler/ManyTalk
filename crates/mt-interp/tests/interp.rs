//! Behaviour tests of the interpreter over a hand-built mini image (`common`), all under GC
//! stress (every allocation collects) to prove the rooting discipline of ADR-003.

mod common;

use common::*;
use mt_bytecode::SpecialSelector as S;
use mt_core::layout::safe_callable;
use mt_core::{Oop, Tag};
use mt_interp::{Interpreter, PrimitiveRegistry, Step, VmError};
use mt_process::{ProcessState, Termination};

fn script(
    w: &mut World,
    selector: &str,
    args: &[&str],
    temps: &[&str],
    literals: Vec<mt_bytecode::Literal>,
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

/// `self log: <expr>` where `expr` is left on the stack by `ops`.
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

#[test]
fn arithmetic_comparison_and_special_selector_fallback() {
    let mut w = World::new();
    script(
        &mut w,
        "arith",
        &[],
        &[],
        vec![int(3), int(4), int(2), int(1)],
        &[
            pl(0),
            pl(1),
            sp(S::Plus),
            pl(2),
            sp(S::Times),
            pl(3),
            sp(S::Minus),
            ret(),
        ],
    );
    // log 7 // 2, -7 \\ 2, 6 / 3, 7 / 2 (falls back to Integer>>/), 7 quo: -2, -7 rem: 2
    let lits = vec![
        int(7),
        int(2),
        sym("log:"),
        int(-7),
        int(6),
        int(3),
        int(-2),
        sym("quo:"),
        sym("rem:"),
    ];
    script(
        &mut w,
        "divisions",
        &[],
        &[],
        lits,
        &cat(&[
            logged(&[pl(0), pl(1), sp(S::IntegerDivide)], 2),
            logged(&[pl(3), pl(1), sp(S::Modulo)], 2),
            logged(&[pl(4), pl(5), sp(S::Divide)], 2),
            logged(&[pl(0), pl(1), sp(S::Divide)], 2),
            logged(&[pl(0), pl(6), send(7, 1)], 2),
            logged(&[pl(3), pl(1), send(8, 1)], 2),
            vec![pnil(), ret()],
        ]),
    );
    let lits = vec![
        int(3),
        int(4),
        sym("log:"),
        sym("a"),
        sym("b"),
        strlit("ab"),
        strlit("ab"),
    ];
    script(
        &mut w,
        "compare",
        &[],
        &[],
        lits,
        &cat(&[
            logged(&[pl(0), pl(1), sp(S::Less)], 2),
            logged(&[pl(1), pl(0), sp(S::Greater)], 2),
            logged(&[pl(0), pl(0), sp(S::LessOrEqual)], 2),
            logged(&[pl(0), pl(1), sp(S::GreaterOrEqual)], 2),
            logged(&[pl(0), pl(0), sp(S::Equal)], 2),
            logged(&[pl(0), pl(1), sp(S::NotEqual)], 2),
            logged(&[pl(0), pl(0), sp(S::Identical)], 2),
            logged(&[pl(0), pl(1), sp(S::NotIdentical)], 2),
            logged(&[pl(3), pl(3), sp(S::Identical)], 2),
            logged(&[pl(3), pl(4), sp(S::Identical)], 2),
            logged(&[pl(5), pl(6), sp(S::Equal)], 2),
            logged(&[pl(5), pl(6), sp(S::Identical)], 2),
            vec![pnil(), ret()],
        ]),
    );
    script(
        &mut w,
        "overflow",
        &[],
        &[],
        vec![glob("SmallInteger"), sym("maxVal"), int(1)],
        &[pg(0), send(1, 0), pl(2), sp(S::Plus), ret()],
    );
    let zero_block = block(
        &[],
        &[],
        vec![int(1), int(0)],
        &[pl(0), pl(1), sp(S::IntegerDivide), retb()],
    );
    let handler = block(&["e"], &[], vec![sym("zero")], &[pl(0), retb()]);
    script(
        &mut w,
        "zeroDivide",
        &[],
        &[],
        vec![zero_block, glob("ZeroDivide"), handler, sym("on:do:")],
        &[blk(0), pg(1), blk(2), send(3, 2), ret()],
    );

    assert_eq!(int_of(w.eval("Script", "arith")), 13);
    let (_, log) = w.script("divisions");
    assert_eq!(log.len(), 6);
    assert_eq!(ints(&log[..3]), vec![3, 1, 2]);
    assert!(w.is_symbol(log[3], "inexactDivision"));
    assert_eq!(ints(&log[4..]), vec![-3, -1]);
    let (_, log) = w.script("compare");
    let t = w.true_oop();
    let f = w.false_oop();
    assert_eq!(log, vec![t, t, t, f, t, t, t, t, t, f, t, t]);
    let r = w.eval("Script", "overflow");
    assert!(
        w.is_symbol(r, "arithmeticFailed"),
        "BigIntegerOps stub declines: {r:?}"
    );
    let r = w.eval("Script", "zeroDivide");
    assert!(w.is_symbol(r, "zero"));
    assert!(
        w.heap.stats().collections > 0,
        "GC stress collected during the runs"
    );
}

#[test]
fn sends_super_sends_and_does_not_understand() {
    let mut w = World::new();
    script(
        &mut w,
        "superSend",
        &[],
        &[],
        vec![
            glob("TestSub"),
            sym("new"),
            sym("describe"),
            sym("doubleDescribe"),
            sym("log:"),
        ],
        &cat(&[
            logged(&[pg(0), send(1, 0), send(2, 0)], 4),
            vec![pg(0), send(1, 0), send(3, 0), ret()],
        ]),
    );
    let failing = block(
        &[],
        &[],
        vec![int(1), sym("fooBar:")],
        &[ps(), pl(0), send(1, 1), retb()],
    );
    let selector_of = block(
        &["e"],
        &[],
        vec![sym("message"), sym("selector")],
        &[pt(0), send(0, 0), send(1, 0), retb()],
    );
    script(
        &mut w,
        "dnu",
        &[],
        &[],
        vec![
            failing.clone(),
            glob("MessageNotUnderstood"),
            selector_of,
            sym("on:do:"),
        ],
        &[blk(0), pg(1), blk(2), send(3, 2), ret()],
    );
    let arg_of = block(
        &["e"],
        &[],
        vec![sym("message"), sym("arguments"), int(1), sym("basicAt:")],
        &[pt(0), send(0, 0), send(1, 0), pl(2), send(3, 1), retb()],
    );
    script(
        &mut w,
        "dnuArgs",
        &[],
        &[],
        vec![
            failing.clone(),
            glob("MessageNotUnderstood"),
            arg_of,
            sym("on:do:"),
        ],
        &[blk(0), pg(1), blk(2), send(3, 2), ret()],
    );
    let receiver_of = block(
        &["e"],
        &[],
        vec![sym("receiver")],
        &[pt(0), send(0, 0), retb()],
    );
    script(
        &mut w,
        "dnuReceiver",
        &[],
        &[],
        vec![
            failing.clone(),
            glob("MessageNotUnderstood"),
            receiver_of,
            sym("on:do:"),
        ],
        &[blk(0), pg(1), blk(2), send(3, 2), ret()],
    );
    let resume = block(
        &["e"],
        &[],
        vec![int(42), sym("resume:")],
        &[pt(0), pl(0), send(1, 1), retb()],
    );
    script(
        &mut w,
        "dnuResume",
        &[],
        &[],
        vec![failing, glob("MessageNotUnderstood"), resume, sym("on:do:")],
        &[blk(0), pg(1), blk(2), send(3, 2), ret()],
    );

    let (r, log) = w.script("superSend");
    assert!(w.is_symbol(log[0], "base") && w.is_symbol(r, "base"));
    let r = w.eval("Script", "dnu");
    assert!(w.is_symbol(r, "fooBar:"), "{r:?}");
    assert_eq!(int_of(w.eval("Script", "dnuArgs")), 1);
    let run = w.run("Script", "dnuReceiver");
    let receiver = w.oop(run.receiver);
    assert_eq!(run.step, Step::Done(receiver));
    assert_eq!(int_of(w.eval("Script", "dnuResume")), 42);
    let (_, misses) = w.interp().cache_stats();
    assert!(
        misses > 0,
        "every collection empties the cache under GC stress"
    );
    w.heap.set_gc_stress(false);
    w.eval("Script", "superSend");
    w.eval("Script", "superSend");
    let (hits, _) = w.interp().cache_stats();
    assert!(
        hits > 0,
        "the cache is hit once collections stop emptying it"
    );
}

#[test]
fn closures_see_outer_temporaries_after_the_method_returned() {
    let mut w = World::new();
    let counter = block(
        &[],
        &[],
        vec![int(1)],
        &[pot(1, 0), pl(0), sp(S::Plus), psot(1, 0), pot(1, 0), retb()],
    );
    script(
        &mut w,
        "makeCounter",
        &[],
        &["n"],
        vec![int(0), counter],
        &[pl(0), pst(0), blk(1), ret()],
    );
    script(
        &mut w,
        "counters",
        &[],
        &["c", "d"],
        vec![sym("makeCounter"), sym("value"), int(10)],
        &[
            ps(),
            send(0, 0),
            pst(0),
            ps(),
            send(0, 0),
            pst(1),
            pt(0),
            send(1, 0),
            pop(),
            pt(0),
            send(1, 0),
            pop(),
            pt(1),
            send(1, 0),
            pop(),
            pt(0),
            send(1, 0),
            pl(2),
            sp(S::Times),
            pt(1),
            send(1, 0),
            sp(S::Plus),
            ret(),
        ],
    );
    let inner = block(
        &[],
        &[],
        vec![int(1)],
        &[pot(2, 0), pl(0), sp(S::Plus), retb()],
    );
    let outer = block(
        &[],
        &[],
        vec![inner, sym("value")],
        &[blk(0), send(1, 0), retb()],
    );
    script(
        &mut w,
        "outerTwo",
        &[],
        &["a"],
        vec![int(5), outer, sym("value")],
        &[pl(0), pst(0), blk(1), send(2, 0), ret()],
    );
    assert_eq!(int_of(w.eval("Script", "counters")), 32);
    assert_eq!(int_of(w.eval("Script", "outerTwo")), 6);
}

#[test]
fn non_local_return_through_a_primitive_invoked_block_and_ensure_frames() {
    let mut w = World::new();
    // #(1 2 3) do: [:x | self log: x. x = 2 ifTrue: [^ x * 10]]. ^ 0
    let each = block(
        &["x"],
        &[],
        vec![sym("log:"), int(2), int(10)],
        &[
            ps(),
            pt(0),
            send(0, 1),
            pop(),
            pt(0),
            pl(1),
            sp(S::Equal),
            jf("skip"),
            pt(0),
            pl(2),
            sp(S::Times),
            nlr(),
            label("skip"),
            pnil(),
            retb(),
        ],
    );
    script(
        &mut w,
        "findTwo",
        &[],
        &[],
        vec![arr(vec![int(1), int(2), int(3)]), each, sym("do:"), int(0)],
        &[pl(0), blk(1), send(2, 1), pop(), pl(3), ret()],
    );
    // [#(1 2 3) do: [:x | [x = 2 ifTrue: [^ x * 10]. self log: x] ensure: [self log: 100 + x]]] ensure: [self log: 1000]. ^ 0
    let inner = block(
        &[],
        &[],
        vec![int(2), int(10), sym("log:")],
        &[
            pot(1, 0),
            pl(0),
            sp(S::Equal),
            jf("skip"),
            pot(1, 0),
            pl(1),
            sp(S::Times),
            nlr(),
            label("skip"),
            ps(),
            pot(1, 0),
            send(2, 1),
            retb(),
        ],
    );
    let inner_cleanup = block(
        &[],
        &[],
        vec![int(100), sym("log:")],
        &[ps(), pl(0), pot(1, 0), sp(S::Plus), send(1, 1), retb()],
    );
    let each = block(
        &["x"],
        &[],
        vec![inner, inner_cleanup, sym("ensure:")],
        &[blk(0), blk(1), send(2, 1), retb()],
    );
    let body = block(
        &[],
        &[],
        vec![arr(vec![int(1), int(2), int(3)]), each, sym("do:")],
        &[pl(0), blk(1), send(2, 1), retb()],
    );
    let outer_cleanup = block(
        &[],
        &[],
        vec![int(1000), sym("log:")],
        &[ps(), pl(0), send(1, 1), retb()],
    );
    script(
        &mut w,
        "findTwoEnsure",
        &[],
        &[],
        vec![body, outer_cleanup, sym("ensure:"), int(0)],
        &[blk(0), blk(1), send(2, 1), pop(), pl(3), ret()],
    );
    let (r, log) = w.script("findTwo");
    assert_eq!((int_of(r), ints(&log)), (20, vec![1, 2]));
    let (r, log) = w.script("findTwoEnsure");
    assert_eq!((int_of(r), ints(&log)), (20, vec![1, 101, 102, 1000]));
}

#[test]
fn ensure_and_if_curtailed_on_normal_return_non_local_return_and_exception() {
    let mut w = World::new();
    let log1 = block(
        &[],
        &[],
        vec![int(1), sym("log:"), int(10)],
        &[ps(), pl(0), send(1, 1), pop(), pl(2), retb()],
    );
    let log2 = block(
        &[],
        &[],
        vec![int(2), sym("log:")],
        &[ps(), pl(0), send(1, 1), retb()],
    );
    let log3 = block(
        &[],
        &[],
        vec![int(3), sym("log:")],
        &[ps(), pl(0), send(1, 1), retb()],
    );
    script(
        &mut w,
        "ensureNormal",
        &[],
        &[],
        vec![log1.clone(), log2.clone(), sym("ensure:")],
        &[blk(0), blk(1), send(2, 1), ret()],
    );
    let nlr_body = block(
        &[],
        &[],
        vec![int(1), sym("log:"), int(20)],
        &[ps(), pl(0), send(1, 1), pop(), pl(2), nlr()],
    );
    script(
        &mut w,
        "ensureNlr",
        &[],
        &[],
        vec![
            nlr_body.clone(),
            log2.clone(),
            sym("ensure:"),
            int(99),
            sym("log:"),
            int(0),
        ],
        &[
            blk(0),
            blk(1),
            send(2, 1),
            pop(),
            ps(),
            pl(3),
            send(4, 1),
            pop(),
            pl(5),
            ret(),
        ],
    );
    let inner = block(
        &[],
        &[],
        vec![nlr_body, log2.clone(), sym("ensure:")],
        &[blk(0), blk(1), send(2, 1), retb()],
    );
    script(
        &mut w,
        "ensureNested",
        &[],
        &[],
        vec![inner, log3.clone(), sym("ensure:"), int(0)],
        &[blk(0), blk(1), send(2, 1), pop(), pl(3), ret()],
    );
    // [[Error signal. self log: 99] ensure: [self log: 2]] on: Error do: [:e | self log: 3. 7]
    let raiser = block(
        &[],
        &[],
        vec![glob("Error"), sym("signal"), int(99), sym("log:")],
        &[pg(0), send(1, 0), pop(), ps(), pl(2), send(3, 1), retb()],
    );
    let protected = block(
        &[],
        &[],
        vec![raiser.clone(), log2.clone(), sym("ensure:")],
        &[blk(0), blk(1), send(2, 1), retb()],
    );
    let handler = block(
        &["e"],
        &[],
        vec![int(3), sym("log:"), int(7)],
        &[ps(), pl(0), send(1, 1), pop(), pl(2), retb()],
    );
    script(
        &mut w,
        "ensureException",
        &[],
        &[],
        vec![protected, glob("Error"), handler, sym("on:do:")],
        &[blk(0), pg(1), blk(2), send(3, 2), ret()],
    );
    let curtailed_ok = block(
        &[],
        &[],
        vec![log1, log2.clone(), sym("ifCurtailed:")],
        &[blk(0), blk(1), send(2, 1), retb()],
    );
    script(
        &mut w,
        "ifCurtailedNormal",
        &[],
        &[],
        vec![curtailed_ok, sym("value")],
        &[blk(0), send(1, 0), ret()],
    );
    let curtailed = block(
        &[],
        &[],
        vec![raiser, log2, sym("ifCurtailed:")],
        &[blk(0), blk(1), send(2, 1), retb()],
    );
    let return9 = block(
        &["e"],
        &[],
        vec![int(9), sym("return:")],
        &[pt(0), pl(0), send(1, 1), retb()],
    );
    script(
        &mut w,
        "ifCurtailedException",
        &[],
        &[],
        vec![curtailed, glob("Error"), return9, sym("on:do:")],
        &[blk(0), pg(1), blk(2), send(3, 2), ret()],
    );

    let (r, log) = w.script("ensureNormal");
    assert_eq!((int_of(r), ints(&log)), (10, vec![1, 2]));
    let (r, log) = w.script("ensureNlr");
    assert_eq!((int_of(r), ints(&log)), (20, vec![1, 2]));
    let (r, log) = w.script("ensureNested");
    assert_eq!((int_of(r), ints(&log)), (20, vec![1, 2, 3]));
    let (r, log) = w.script("ensureException");
    assert_eq!(
        (int_of(r), ints(&log)),
        (7, vec![3, 2]),
        "the handler runs above the signal context, the cleanup when the on:do: returns"
    );
    let (r, log) = w.script("ifCurtailedNormal");
    assert_eq!((int_of(r), ints(&log)), (10, vec![1]));
    let (r, log) = w.script("ifCurtailedException");
    assert_eq!((int_of(r), ints(&log)), (9, vec![2]));
}

fn on_do(
    protected: mt_bytecode::Literal,
    class: &str,
    handler: mt_bytecode::Literal,
) -> (Vec<mt_bytecode::Literal>, Vec<Op>) {
    (
        vec![protected, glob(class), handler, sym("on:do:")],
        vec![blk(0), pg(1), blk(2), send(3, 2), ret()],
    )
}

#[test]
fn on_do_with_return_retry_resume_pass_and_outer() {
    let mut w = World::new();
    let raise = block(
        &[],
        &[],
        vec![glob("Error"), sym("signal"), int(1)],
        &[pg(0), send(1, 0), pop(), pl(2), retb()],
    );
    let (l, c) = on_do(
        raise.clone(),
        "Error",
        block(
            &["e"],
            &[],
            vec![int(5), sym("return:")],
            &[pt(0), pl(0), send(1, 1), retb()],
        ),
    );
    script(&mut w, "handlerReturn", &[], &[], l, &c);
    let (l, c) = on_do(
        raise.clone(),
        "Error",
        block(&["e"], &[], vec![int(6)], &[pl(0), retb()]),
    );
    script(&mut w, "handlerFallOff", &[], &[], l, &c);
    // | n | n := 0. ^ [n := n + 1. n < 3 ifTrue: [Error signal]. n] on: Error do: [:e | e retry]
    let counting = block(
        &[],
        &[],
        vec![int(1), int(3), glob("Error"), sym("signal")],
        &[
            pot(1, 0),
            pl(0),
            sp(S::Plus),
            psot(1, 0),
            pot(1, 0),
            pl(1),
            sp(S::Less),
            jf("done"),
            pg(2),
            send(3, 0),
            pop(),
            label("done"),
            pot(1, 0),
            retb(),
        ],
    );
    let retry = block(
        &["e"],
        &[],
        vec![sym("retry")],
        &[pt(0), send(0, 0), retb()],
    );
    script(
        &mut w,
        "handlerRetry",
        &[],
        &["n"],
        vec![
            int(0),
            counting.clone(),
            glob("Error"),
            retry.clone(),
            sym("on:do:"),
        ],
        &[pl(0), pst(0), blk(1), pg(2), blk(3), send(4, 2), ret()],
    );
    // retry with an ensure: inside: [[...counting...] ensure: [self log: n]] on: Error do: [:e | e retry]
    let log_n = block(
        &[],
        &[],
        vec![sym("log:")],
        &[ps(), pot(2, 0), send(0, 1), retb()],
    );
    let counting2 = block(
        &[],
        &[],
        vec![int(1), int(3), glob("Error"), sym("signal")],
        &[
            pot(2, 0),
            pl(0),
            sp(S::Plus),
            psot(2, 0),
            pot(2, 0),
            pl(1),
            sp(S::Less),
            jf("done"),
            pg(2),
            send(3, 0),
            pop(),
            label("done"),
            pot(2, 0),
            retb(),
        ],
    );
    let counting_ensured = block(
        &[],
        &[],
        vec![counting2, log_n, sym("ensure:")],
        &[blk(0), blk(1), send(2, 1), retb()],
    );
    script(
        &mut w,
        "retryWithEnsure",
        &[],
        &["n"],
        vec![
            int(0),
            counting_ensured,
            glob("Error"),
            retry,
            sym("on:do:"),
        ],
        &[pl(0), pst(0), blk(1), pg(2), blk(3), send(4, 2), ret()],
    );
    let seven = block(&[], &[], vec![int(7)], &[pl(0), retb()]);
    let (l, c) = on_do(
        raise.clone(),
        "Error",
        block(
            &["e"],
            &[],
            vec![seven, sym("retryUsing:")],
            &[pt(0), blk(0), send(1, 1), retb()],
        ),
    );
    script(&mut w, "handlerRetryUsing", &[], &[], l, &c);
    // [(Notification signal) + 1] on: Notification do: [:e | e resume: 41]
    let notify_plus = block(
        &[],
        &[],
        vec![glob("Notification"), sym("signal"), int(1)],
        &[pg(0), send(1, 0), pl(2), sp(S::Plus), retb()],
    );
    let (l, c) = on_do(
        notify_plus.clone(),
        "Notification",
        block(
            &["e"],
            &[],
            vec![int(41), sym("resume:")],
            &[pt(0), pl(0), send(1, 1), retb()],
        ),
    );
    script(&mut w, "handlerResume", &[], &[], l, &c);
    // [Error signal] on: Error do: [:e | [e resume: 1] on: Error do: [:e2 | #notResumable]]
    let resume_attempt = block(
        &[],
        &[],
        vec![int(1), sym("resume:")],
        &[pot(1, 0), pl(0), send(1, 1), retb()],
    );
    let inner_handler = block(&["e2"], &[], vec![sym("notResumable")], &[pl(0), retb()]);
    let handler = block(
        &["e"],
        &[],
        vec![resume_attempt, glob("Error"), inner_handler, sym("on:do:")],
        &[blk(0), pg(1), blk(2), send(3, 2), retb()],
    );
    let (l, c) = on_do(raise.clone(), "Error", handler);
    script(&mut w, "handlerResumeNonResumable", &[], &[], l, &c);
    // [[Error signal. 1] on: Error do: [:e | self log: 1. e pass]] on: Error do: [:e | self log: 2. e return: 3]
    let passer = block(
        &["e"],
        &[],
        vec![int(1), sym("log:"), sym("pass")],
        &[ps(), pl(0), send(1, 1), pop(), pt(0), send(2, 0), retb()],
    );
    let inner = block(
        &[],
        &[],
        vec![raise.clone(), glob("Error"), passer, sym("on:do:")],
        &[blk(0), pg(1), blk(2), send(3, 2), retb()],
    );
    let returner = block(
        &["e"],
        &[],
        vec![int(2), sym("log:"), int(3), sym("return:")],
        &[
            ps(),
            pl(0),
            send(1, 1),
            pop(),
            pt(0),
            pl(2),
            send(3, 1),
            retb(),
        ],
    );
    let (l, c) = on_do(inner, "Error", returner);
    script(&mut w, "handlerPass", &[], &[], l, &c);
    // [[Notification signal + 10] on: Notification do: [:e | e outer + 1]] on: Notification do: [:e | e resume: 100]
    let notify_ten = block(
        &[],
        &[],
        vec![glob("Notification"), sym("signal"), int(10)],
        &[pg(0), send(1, 0), pl(2), sp(S::Plus), retb()],
    );
    let outer_plus = block(
        &["e"],
        &[],
        vec![sym("outer"), int(1)],
        &[pt(0), send(0, 0), pl(1), sp(S::Plus), retb()],
    );
    let inner = block(
        &[],
        &[],
        vec![
            notify_ten.clone(),
            glob("Notification"),
            outer_plus,
            sym("on:do:"),
        ],
        &[blk(0), pg(1), blk(2), send(3, 2), retb()],
    );
    let resume100 = block(
        &["e"],
        &[],
        vec![int(100), sym("resume:")],
        &[pt(0), pl(0), send(1, 1), retb()],
    );
    let (l, c) = on_do(inner, "Notification", resume100.clone());
    script(&mut w, "handlerOuterResume", &[], &[], l, &c);
    let pass = block(&["e"], &[], vec![sym("pass")], &[pt(0), send(0, 0), retb()]);
    let inner = block(
        &[],
        &[],
        vec![notify_ten, glob("Notification"), pass, sym("on:do:")],
        &[blk(0), pg(1), blk(2), send(3, 2), retb()],
    );
    let (l, c) = on_do(inner, "Notification", resume100);
    script(&mut w, "handlerPassResume", &[], &[], l, &c);
    // [[Error signal] on: Error do: [:e | Error signal: 'second'. 1]] on: Error do: [:e | e messageText]
    let second = block(
        &["e"],
        &[],
        vec![glob("Error"), strlit("second"), sym("signal:"), int(1)],
        &[pg(0), pl(1), send(2, 1), pop(), pl(3), retb()],
    );
    let inner = block(
        &[],
        &[],
        vec![raise.clone(), glob("Error"), second, sym("on:do:")],
        &[blk(0), pg(1), blk(2), send(3, 2), retb()],
    );
    let (l, c) = on_do(
        inner,
        "Error",
        block(
            &["e"],
            &[],
            vec![sym("messageText")],
            &[pt(0), send(0, 0), retb()],
        ),
    );
    script(&mut w, "signalInHandlerSkipsItsOwnFrame", &[], &[], l, &c);
    script(
        &mut w,
        "unhandledNotification",
        &[],
        &[],
        vec![glob("Notification"), sym("signal")],
        &[pg(0), send(1, 0), ret()],
    );
    script(
        &mut w,
        "returnOutsideHandler",
        &[],
        &[],
        vec![glob("Error"), sym("new"), int(1), sym("return:")],
        &[pg(0), send(1, 0), pl(2), send(3, 1), ret()],
    );
    let raise_new = block(
        &[],
        &[],
        vec![glob("Error"), sym("new"), sym("signal")],
        &[pg(0), send(1, 0), send(2, 0), retb()],
    );
    let (l, c) = on_do(
        raise_new,
        "Error",
        block(
            &["e"],
            &[],
            vec![sym("signalContext"), sym("receiver")],
            &[pt(0), send(0, 0), send(1, 0), retb()],
        ),
    );
    script(&mut w, "signalContextReceiver", &[], &[], l, &c);

    assert_eq!(int_of(w.eval("Script", "handlerReturn")), 5);
    assert_eq!(int_of(w.eval("Script", "handlerFallOff")), 6);
    assert_eq!(int_of(w.eval("Script", "handlerRetry")), 3);
    let (r, log) = w.script("retryWithEnsure");
    assert_eq!((int_of(r), ints(&log)), (3, vec![1, 2, 3]));
    assert_eq!(int_of(w.eval("Script", "handlerRetryUsing")), 7);
    assert_eq!(int_of(w.eval("Script", "handlerResume")), 42);
    let r = w.eval("Script", "handlerResumeNonResumable");
    assert!(w.is_symbol(r, "notResumable"), "{r:?}");
    let (r, log) = w.script("handlerPass");
    assert_eq!((int_of(r), ints(&log)), (3, vec![1, 2]));
    assert_eq!(int_of(w.eval("Script", "handlerOuterResume")), 101);
    assert_eq!(int_of(w.eval("Script", "handlerPassResume")), 110);
    let r = w.eval("Script", "signalInHandlerSkipsItsOwnFrame");
    assert_eq!(w.text_of(r), "second");
    assert_eq!(w.eval("Script", "unhandledNotification"), w.nil());
    let r = w.eval("Script", "returnOutsideHandler");
    assert!(w.is_symbol(r, "noActiveHandler"));
    let run = w.run("Script", "signalContextReceiver");
    let receiver = w.oop(run.receiver);
    assert_eq!(run.step, Step::Done(receiver));
}

#[test]
fn nested_handlers_and_exceptions_signalled_inside_cleanups() {
    let mut w = World::new();
    let raise = block(
        &[],
        &[],
        vec![glob("Error"), sym("signal")],
        &[pg(0), send(1, 0), retb()],
    );
    let raise_zero = block(
        &[],
        &[],
        vec![glob("ZeroDivide"), sym("basicNew"), sym("signal")],
        &[pg(0), send(1, 0), send(2, 0), retb()],
    );
    let one = block(&["e"], &[], vec![int(1)], &[pl(0), retb()]);
    let two = block(&["e"], &[], vec![int(2)], &[pl(0), retb()]);
    let inner = block(
        &[],
        &[],
        vec![raise_zero, glob("ZeroDivide"), one.clone(), sym("on:do:")],
        &[blk(0), pg(1), blk(2), send(3, 2), retb()],
    );
    let (l, c) = on_do(inner, "Error", two.clone());
    script(&mut w, "innerFirst", &[], &[], l, &c);
    let inner = block(
        &[],
        &[],
        vec![raise.clone(), glob("ZeroDivide"), one, sym("on:do:")],
        &[blk(0), pg(1), blk(2), send(3, 2), retb()],
    );
    let (l, c) = on_do(inner, "Error", two);
    script(&mut w, "outerCatchesWhatInnerDoesNot", &[], &[], l, &c);
    // [[[Error signal] ensure: [self log: 1. Notification signal. self log: 2]] on: Error do: [:e | e return: 5]]
    //     on: Notification do: [:n | self log: 3. n resume: nil]
    let cleanup = block(
        &[],
        &[],
        vec![
            int(1),
            sym("log:"),
            glob("Notification"),
            sym("signal"),
            int(2),
        ],
        &[
            ps(),
            pl(0),
            send(1, 1),
            pop(),
            pg(2),
            send(3, 0),
            pop(),
            ps(),
            pl(4),
            send(1, 1),
            retb(),
        ],
    );
    let protected = block(
        &[],
        &[],
        vec![raise.clone(), cleanup, sym("ensure:")],
        &[blk(0), blk(1), send(2, 1), retb()],
    );
    let return5 = block(
        &["e"],
        &[],
        vec![int(5), sym("return:")],
        &[pt(0), pl(0), send(1, 1), retb()],
    );
    let inner = block(
        &[],
        &[],
        vec![protected, glob("Error"), return5.clone(), sym("on:do:")],
        &[blk(0), pg(1), blk(2), send(3, 2), retb()],
    );
    let note = block(
        &["n"],
        &[],
        vec![int(3), sym("log:"), sym("resume:")],
        &[
            ps(),
            pl(0),
            send(1, 1),
            pop(),
            pt(0),
            pnil(),
            send(2, 1),
            retb(),
        ],
    );
    let (l, c) = on_do(inner, "Notification", note);
    script(&mut w, "notificationInCleanup", &[], &[], l, &c);
    // [[Error signal] ensure: [self log: 1. Error signal]] on: Error do: [:e | e return: 4]  -- the cleanup runs once
    let cleanup_raises = block(
        &[],
        &[],
        vec![int(1), sym("log:"), glob("Error"), sym("signal")],
        &[ps(), pl(0), send(1, 1), pop(), pg(2), send(3, 0), retb()],
    );
    let protected = block(
        &[],
        &[],
        vec![raise, cleanup_raises, sym("ensure:")],
        &[blk(0), blk(1), send(2, 1), retb()],
    );
    let (l, c) = on_do(
        protected,
        "Error",
        block(
            &["e"],
            &[],
            vec![int(4), sym("return:")],
            &[pt(0), pl(0), send(1, 1), retb()],
        ),
    );
    script(&mut w, "cleanupRaisesOnce", &[], &[], l, &c);

    assert_eq!(int_of(w.eval("Script", "innerFirst")), 1);
    assert_eq!(int_of(w.eval("Script", "outerCatchesWhatInnerDoesNot")), 2);
    let (r, log) = w.script("notificationInCleanup");
    assert_eq!((int_of(r), ints(&log)), (5, vec![1, 3, 2]));
    let (r, log) = w.script("cleanupRaisesOnce");
    assert_eq!((int_of(r), ints(&log)), (4, vec![1]));
}

#[test]
fn cannot_return_for_a_dead_home_and_for_a_foreign_process() {
    let mut w = World::new();
    script(
        &mut w,
        "makeReturner",
        &[],
        &[],
        vec![block(&[], &[], vec![int(42)], &[pl(0), nlr()])],
        &[blk(0), ret()],
    );
    let invoke_dead = block(
        &[],
        &[],
        vec![sym("makeReturner"), sym("value")],
        &[ps(), send(0, 0), send(1, 0), retb()],
    );
    let (l, c) = on_do(
        invoke_dead,
        "CannotReturn",
        block(&["e"], &[], vec![sym("cannot")], &[pl(0), retb()]),
    );
    script(&mut w, "deadHome", &[], &[], l, &c);
    // park: Shared := [^ 42]. Processor yield. ^ Shared value
    script(
        &mut w,
        "park",
        &[],
        &[],
        vec![
            block(&[], &[], vec![int(42)], &[pl(0), nlr()]),
            glob("Shared"),
            glob("Processor"),
            sym("yield"),
            sym("value"),
        ],
        &[
            blk(0),
            psg(1),
            pg(2),
            send(3, 0),
            pop(),
            pg(1),
            send(4, 0),
            ret(),
        ],
    );
    let invoke_foreign = block(
        &[],
        &[],
        vec![glob("Shared"), sym("value")],
        &[pg(0), send(1, 0), retb()],
    );
    let (l, c) = on_do(
        invoke_foreign,
        "CannotReturn",
        block(&["e"], &[], vec![sym("foreign")], &[pl(0), retb()]),
    );
    script(&mut w, "foreign", &[], &[], l, &c);

    let r = w.eval("Script", "deadHome");
    assert!(w.is_symbol(r, "cannot"), "{r:?}");
    // A block never reaches another process through a global (ADR-011 E.3, F-34.3-143): the
    // store itself is a BoundaryViolation, so the foreign-process leg of §5.4 is exercised by
    // boundary invocation (F-34.3-042) instead. The unhandled violation ends the process.
    let a = w.run("Script", "park");
    assert!(
        matches!(a.step, Step::Terminated(Termination::Unhandled(_))),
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

/// ADR-032 F item 1 (slice WS-R1P.5, WS-P8.0c's finding): materialising a frame moves its
/// temporaries into its `Context` and sets the value-stack slots they leave to `nil`, so that
/// what a collection traces of the process (`Process::trace`, every value-stack slot) reaches
/// nothing through them: once the `Context`'s slot is overwritten, the object it held is no
/// root of the process. Before the fix the stack slot still held it.
#[test]
fn materialising_a_frame_clears_the_stack_slots_its_temporaries_leave() {
    let mut w = World::new();
    script(&mut w, "twoTemps", &[], &["a", "b"], vec![], &[ps(), ret()]);
    let held = w.instance("TestObject", 0);
    w.finish_with_stress(false);
    let receiver = w.nil();
    let mut process = w.spawn(receiver, "Script", "twoTemps", &[]);
    let (held, nil) = (w.oop(held), w.nil());
    let interp = w.interp.as_mut().unwrap();
    let frame = process.top_index().unwrap();
    let base = process.frames[frame].base as usize;
    // `b := held` while the temporaries are stack slots.
    process.stack[base + 1] = held;
    interp
        .materialise(&mut w.heap, &mut process, frame)
        .unwrap();
    assert_eq!(
        interp.read_temp(&w.heap, &process, frame, 1).unwrap(),
        held,
        "the Context took the temporary"
    );
    interp
        .write_temp(&mut w.heap, &mut process, frame, 1, nil)
        .unwrap();
    let mut reached = false;
    mt_heap::Roots::trace(&mut process, mt_heap::Visit::Read, &mut |oop| {
        reached |= *oop == held
    });
    assert!(!reached, "a stale stack slot keeps the object alive");
    assert_eq!(&process.stack[base..base + 2], &[nil, nil]);
}

#[test]
fn this_context_reflection_and_context_primitives() {
    let mut w = World::new();
    script(
        &mut w,
        "ctxMethod",
        &[],
        &[],
        vec![sym("method"), sym("selector")],
        &[tc(), send(0, 0), send(1, 0), ret()],
    );
    script(
        &mut w,
        "ctxReceiver",
        &[],
        &[],
        vec![sym("receiver")],
        &[tc(), send(0, 0), ret()],
    );
    script(
        &mut w,
        "senderSelector",
        &[],
        &[],
        vec![sym("sender"), sym("method"), sym("selector")],
        &[tc(), send(0, 0), send(1, 0), send(2, 0), ret()],
    );
    script(
        &mut w,
        "ctxSender",
        &[],
        &[],
        vec![sym("senderSelector")],
        &[ps(), send(0, 0), ret()],
    );
    script(
        &mut w,
        "ctxTemps",
        &[],
        &["a"],
        vec![int(5), int(1), sym("tempAt:")],
        &[pl(0), pst(0), tc(), pl(1), send(2, 1), ret()],
    );
    script(
        &mut w,
        "ctxTempPut",
        &[],
        &["a"],
        vec![int(5), int(1), int(9), sym("tempAt:put:")],
        &[
            pl(0),
            pst(0),
            tc(),
            pl(1),
            pl(2),
            send(3, 2),
            pop(),
            pt(0),
            ret(),
        ],
    );
    script(
        &mut w,
        "ctxArgPut:",
        &["x"],
        &[],
        vec![int(1), int(3), sym("tempAt:put:")],
        &[tc(), pl(0), pl(1), send(2, 2), pop(), pt(0), ret()],
    );
    let attempt = block(
        &[],
        &[],
        vec![int(1), sym("ctxArgPut:")],
        &[ps(), pl(0), send(1, 1), retb()],
    );
    let (l, c) = on_do(
        attempt,
        "ImmutableError",
        block(&["e"], &[], vec![sym("immutable")], &[pl(0), retb()]),
    );
    script(&mut w, "ctxArgImmutable", &[], &[], l, &c);
    let home_receiver = block(
        &[],
        &[],
        vec![sym("home"), sym("receiver")],
        &[tc(), send(0, 0), send(1, 0), retb()],
    );
    script(
        &mut w,
        "ctxHome",
        &[],
        &[],
        vec![home_receiver, sym("value")],
        &[blk(0), send(1, 0), ret()],
    );
    script(
        &mut w,
        "ctxPc",
        &[],
        &[],
        vec![sym("pc")],
        &[tc(), send(0, 0), ret()],
    );
    script(
        &mut w,
        "bottomSender",
        &[],
        &[],
        vec![sym("sender")],
        &[tc(), send(0, 0), ret()],
    );

    let r = w.eval("Script", "ctxMethod");
    assert!(w.is_symbol(r, "ctxMethod"));
    let run = w.run("Script", "ctxReceiver");
    let receiver = w.oop(run.receiver);
    assert_eq!(run.step, Step::Done(receiver));
    let r = w.eval("Script", "ctxSender");
    assert!(w.is_symbol(r, "ctxSender"), "{r:?}");
    assert_eq!(int_of(w.eval("Script", "ctxTemps")), 5);
    assert_eq!(
        int_of(w.eval("Script", "ctxTempPut")),
        9,
        "the frame reads its temporaries from the context once materialised"
    );
    let r = w.eval("Script", "ctxArgImmutable");
    assert!(w.is_symbol(r, "immutable"), "{r:?}");
    let run = w.run("Script", "ctxHome");
    let receiver = w.oop(run.receiver);
    assert_eq!(run.step, Step::Done(receiver));
    assert!(int_of(w.eval("Script", "ctxPc")) > 0);
    assert_eq!(w.eval("Script", "bottomSender"), w.nil());
}

#[test]
fn perform_family_dispatches_like_an_ordinary_send() {
    let mut w = World::new();
    let lits = vec![
        glob("TestObject"),
        sym("new"),
        int(1),
        int(2),
        sym("setX:y:"),
        sym("log:"),
        sym("x"),
        sym("perform:"),
        sym("double:"),
        int(21),
        sym("perform:with:"),
        arr(vec![int(7), int(8)]),
        sym("perform:withArguments:"),
        sym("x:"),
        arr(vec![]),
    ];
    let nope = block(
        &[],
        &[],
        vec![sym("nope"), sym("perform:")],
        &[pot(1, 0), pl(0), send(1, 1), retb()],
    );
    let sel = block(
        &["e"],
        &[],
        vec![sym("message"), sym("selector")],
        &[pt(0), send(0, 0), send(1, 0), retb()],
    );
    let mut lits2 = lits.clone();
    lits2.extend([nope, glob("MessageNotUnderstood"), sel, sym("on:do:")]);
    script(
        &mut w,
        "performs",
        &[],
        &["t"],
        lits2,
        &cat(&[
            vec![
                pg(0),
                send(1, 0),
                pst(0),
                pt(0),
                pl(2),
                pl(3),
                send(4, 2),
                pop(),
            ],
            logged(&[pt(0), pl(6), send(7, 1)], 5),
            logged(&[pt(0), pl(8), pl(9), send(10, 2)], 5),
            logged(&[pt(0), pl(4), pl(11), send(12, 2), send(6, 0)], 5),
            logged(&[pt(0), pl(13), pl(14), send(12, 2)], 5),
            vec![blk(15), pg(16), blk(17), send(18, 2), ret()],
        ]),
    );
    let (r, log) = w.script("performs");
    assert_eq!(ints(&log[..3]), vec![1, 42, 7]);
    assert!(
        w.is_symbol(log[3], "performFailed"),
        "arity mismatch fails the primitive"
    );
    assert!(w.is_symbol(r, "nope"));
}

#[test]
fn barrier_faults_become_exceptions_and_the_cache_is_refilled() {
    let mut w = World::new();
    // | p | p := Pt x: 1 y: 2. ^ [p instVarAt: 1 put: 5] on: ImmutableError do: [:e | #immutable]
    let store = block(
        &[],
        &[],
        vec![int(1), int(5), sym("instVarAt:put:")],
        &[pot(1, 0), pl(0), pl(1), send(2, 2), retb()],
    );
    let immutable = block(&["e"], &[], vec![sym("immutable")], &[pl(0), retb()]);
    script(
        &mut w,
        "writeCompletedValue",
        &[],
        &["p"],
        vec![
            glob("Pt"),
            int(1),
            int(2),
            sym("x:y:"),
            store,
            glob("ImmutableError"),
            immutable.clone(),
            sym("on:do:"),
        ],
        &[
            pg(0),
            pl(1),
            pl(2),
            send(3, 2),
            pst(0),
            blk(4),
            pg(5),
            blk(6),
            send(7, 2),
            ret(),
        ],
    );
    let set = block(
        &[],
        &[],
        vec![int(3), int(4), sym("setX:y:")],
        &[pot(1, 0), pl(0), pl(1), send(2, 2), retb()],
    );
    script(
        &mut w,
        "bytecodeStoreIntoValue",
        &[],
        &["p"],
        vec![
            glob("Pt"),
            int(1),
            int(2),
            sym("x:y:"),
            set,
            glob("ImmutableError"),
            immutable.clone(),
            sym("on:do:"),
            sym("log:"),
            sym("x"),
        ],
        &cat(&[
            vec![pg(0), pl(1), pl(2), send(3, 2), pst(0)],
            logged(&[pt(0), send(9, 0)], 8),
            vec![blk(4), pg(5), blk(6), send(7, 2), ret()],
        ]),
    );
    let literal_store = block(
        &[],
        &[],
        vec![
            arr(vec![int(1), int(2)]),
            int(1),
            int(3),
            sym("basicAt:put:"),
        ],
        &[pl(0), pl(1), pl(2), send(3, 2), retb()],
    );
    let (l, c) = on_do(literal_store, "ImmutableError", immutable);
    script(&mut w, "literalArrayIsReadOnly", &[], &[], l, &c);
    let read_runtime = block(
        &[],
        &[],
        vec![int(1), sym("instVarAt:")],
        &[tc(), pl(0), send(1, 1), retb()],
    );
    let owned = block(&["e"], &[], vec![sym("owned")], &[pl(0), retb()]);
    let (l, c) = on_do(read_runtime, "OwnershipError", owned.clone());
    script(&mut w, "readRuntimeObject", &[], &[], l, &c);
    // process A: Shared := TestObject new. Shared x: 5. ^ Shared x
    script(
        &mut w,
        "share",
        &[],
        &[],
        vec![
            glob("TestObject"),
            sym("new"),
            glob("Shared"),
            int(5),
            sym("x:"),
            sym("x"),
        ],
        &[
            pg(0),
            send(1, 0),
            psg(2),
            pg(2),
            pl(3),
            send(4, 1),
            pop(),
            pg(2),
            send(5, 0),
            ret(),
        ],
    );
    let foreign_read = block(
        &[],
        &[],
        vec![glob("Shared"), sym("x")],
        &[pg(0), send(1, 0), retb()],
    );
    let (l, c) = on_do(
        foreign_read,
        "OwnershipError",
        block(&["e"], &[], vec![sym("foreign")], &[pl(0), retb()]),
    );
    script(&mut w, "foreignRead", &[], &[], l, &c);
    let foreign_write = block(
        &[],
        &[],
        vec![glob("Shared"), int(1), sym("x:")],
        &[pg(0), pl(1), send(2, 1), retb()],
    );
    let (l, c) = on_do(
        foreign_write,
        "OwnershipError",
        block(&["e"], &[], vec![sym("foreignWrite")], &[pl(0), retb()]),
    );
    script(&mut w, "foreignWrite", &[], &[], l, &c);
    script(
        &mut w,
        "foreignIdentity",
        &[],
        &[],
        vec![glob("Shared")],
        &[pg(0), pg(0), sp(S::Identical), ret()],
    );

    let r = w.eval("Script", "writeCompletedValue");
    assert!(w.is_symbol(r, "immutable"), "{r:?}");
    let (r, log) = w.script("bytecodeStoreIntoValue");
    assert!(w.is_symbol(r, "immutable"), "{r:?}");
    assert_eq!(ints(&log), vec![1], "reads of a completed value succeed");
    let r = w.eval("Script", "literalArrayIsReadOnly");
    assert!(w.is_symbol(r, "immutable"), "{r:?}");
    let r = w.eval("Script", "readRuntimeObject");
    assert!(w.is_symbol(r, "owned"), "{r:?}");
    // A process-owned object never becomes reachable through a global (ADR-011 E.3, §4.9): the
    // store fails with BoundaryViolation before the binding changes, so no foreign process can
    // even hold the alias the foreignRead/foreignWrite scripts would meet OwnershipError on.
    let a = w.run("Script", "share");
    assert!(
        matches!(a.step, Step::Terminated(Termination::Unhandled(_))),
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
    assert_eq!(
        w.eval("Script", "foreignIdentity"),
        w.true_oop(),
        "identity needs no authority"
    );
}

#[test]
fn owned_regions_tag_allocations_and_the_domain_is_restored_on_every_exit() {
    let mut w = World::new();
    // | r o | r := OwnedRegion create. r allocateDuring: [o := TestObject new]. self log: AllocationDomain current isNil. self log: r descriptor regionId. ^ o
    let alloc_o = block(
        &[],
        &[],
        vec![glob("TestObject"), sym("new")],
        &[pg(0), send(1, 0), psot(1, 1), pot(1, 1), retb()],
    );
    script(
        &mut w,
        "regionAlloc",
        &[],
        &["r", "o"],
        vec![
            glob("OwnedRegion"),
            sym("create"),
            alloc_o,
            sym("allocateDuring:"),
            glob("AllocationDomain"),
            sym("current"),
            sym("isNil"),
            sym("log:"),
            sym("descriptor"),
            sym("regionId"),
        ],
        &cat(&[
            vec![pg(0), send(1, 0), pst(0), pt(0), blk(2), send(3, 1), pop()],
            logged(&[pg(4), send(5, 0), send(6, 0)], 7),
            logged(&[pt(0), send(8, 0), send(9, 0)], 7),
            vec![pt(1), ret()],
        ]),
    );
    // | r | r := OwnedRegion create. [r allocateDuring: [Error signal]] on: Error do: [:e | e return: nil]. self log: AllocationDomain current isNil. ^ TestObject new
    let raise = block(
        &[],
        &[],
        vec![glob("Error"), sym("signal")],
        &[pg(0), send(1, 0), retb()],
    );
    let during = block(
        &[],
        &[],
        vec![raise, sym("allocateDuring:")],
        &[pot(1, 0), blk(0), send(1, 1), retb()],
    );
    let ret_nil = block(
        &["e"],
        &[],
        vec![sym("return:")],
        &[pt(0), pnil(), send(0, 1), retb()],
    );
    script(
        &mut w,
        "regionRestoreOnException",
        &[],
        &["r"],
        vec![
            glob("OwnedRegion"),
            sym("create"),
            during,
            glob("Error"),
            ret_nil,
            sym("on:do:"),
            glob("AllocationDomain"),
            sym("current"),
            sym("isNil"),
            sym("log:"),
            glob("TestObject"),
            sym("new"),
        ],
        &cat(&[
            vec![
                pg(0),
                send(1, 0),
                pst(0),
                blk(2),
                pg(3),
                blk(4),
                send(5, 2),
                pop(),
            ],
            logged(&[pg(6), send(7, 0), send(8, 0)], 9),
            vec![pg(10), send(11, 0), ret()],
        ]),
    );
    // | r1 r2 | ... r1 allocateDuring: [self log: TestObject new. r2 allocateDuring: [self log: TestObject new]. self log: TestObject new]. ^ TestObject new
    let inner = block(
        &[],
        &[],
        vec![glob("TestObject"), sym("new"), sym("log:")],
        &[ps(), pg(0), send(1, 0), send(2, 1), retb()],
    );
    let outer = block(
        &[],
        &[],
        vec![
            glob("TestObject"),
            sym("new"),
            sym("log:"),
            inner,
            sym("allocateDuring:"),
        ],
        &[
            ps(),
            pg(0),
            send(1, 0),
            send(2, 1),
            pop(),
            pot(1, 1),
            blk(3),
            send(4, 1),
            pop(),
            ps(),
            pg(0),
            send(1, 0),
            send(2, 1),
            retb(),
        ],
    );
    script(
        &mut w,
        "regionNested",
        &[],
        &["r1", "r2"],
        vec![
            glob("OwnedRegion"),
            sym("create"),
            outer,
            sym("allocateDuring:"),
            glob("TestObject"),
            sym("new"),
        ],
        &[
            pg(0),
            send(1, 0),
            pst(0),
            pg(0),
            send(1, 0),
            pst(1),
            pt(0),
            blk(2),
            send(3, 1),
            pop(),
            pg(4),
            send(5, 0),
            ret(),
        ],
    );
    script(
        &mut w,
        "shareControl",
        &[],
        &[],
        vec![
            glob("OwnedRegion"),
            sym("create"),
            sym("control"),
            glob("Shared"),
        ],
        &[pg(0), send(1, 0), send(2, 0), psg(3), pnil(), ret()],
    );
    script(
        &mut w,
        "selectForeignControl",
        &[],
        &[],
        vec![
            glob("AllocationDomain"),
            glob("Shared"),
            sym("privateSelect:"),
        ],
        &[pg(0), pg(1), send(2, 1), ret()],
    );

    let run = w.run("Script", "regionAlloc");
    let Step::Done(o) = run.step else {
        panic!("{:?}", run.step)
    };
    let home = run.process.authority.home_tag();
    let created = w.interp().authority.root_tag(mt_authority::RegionId(2));
    assert_ne!(home, created);
    assert_eq!(w.heap.tag(o), created, "allocated in the selected region");
    let log = w.log_of(run.receiver);
    assert_eq!(
        log[0],
        w.true_oop(),
        "domain restored after allocateDuring:"
    );
    assert_eq!(int_of(log[1]), 2, "region id of the created region");
    assert!(!run.process.authority.has_selection());
    let run = w.run("Script", "regionRestoreOnException");
    let Step::Done(o) = run.step else {
        panic!("{:?}", run.step)
    };
    assert_eq!(
        w.heap.tag(o),
        run.process.authority.home_tag(),
        "domain restored by the ensure: on exception"
    );
    let log = w.log_of(run.receiver);
    assert_eq!(log[0], w.true_oop());
    let run = w.run("Script", "regionNested");
    let Step::Done(o) = run.step else {
        panic!("{:?}", run.step)
    };
    let log = w.log_of(run.receiver);
    let tags: Vec<Tag> = log.iter().map(|o| w.heap.tag(*o)).collect();
    assert_eq!(tags[0], tags[2]);
    assert_ne!(tags[0], tags[1]);
    assert_eq!(w.heap.tag(o), run.process.authority.home_tag());
    // An owner-bound RegionControl never crosses into a global (ADR-011 C.5, E.3): the store
    // is a BoundaryViolation, so no other process can even hold the control.
    let a = w.run("Script", "shareControl");
    assert!(
        matches!(a.step, Step::Terminated(Termination::Unhandled(_))),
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
fn deep_recursion_uses_the_logical_stack_not_the_native_stack() {
    let handle = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let mut w = World::new();
            // rec: n   n = 0 ifTrue: [^ 0]. ^ (self rec: n - 1) + 1
            script(
                &mut w,
                "rec:",
                &["n"],
                &[],
                vec![int(0), int(1), sym("rec:")],
                &[
                    pt(0),
                    pl(0),
                    sp(S::Equal),
                    jf("go"),
                    pl(0),
                    ret(),
                    label("go"),
                    ps(),
                    pt(0),
                    pl(1),
                    sp(S::Minus),
                    send(2, 1),
                    pl(1),
                    sp(S::Plus),
                    ret(),
                ],
            );
            script(
                &mut w,
                "deep",
                &[],
                &[],
                vec![int(100_000), sym("rec:")],
                &[ps(), pl(0), send(1, 1), ret()],
            );
            let started = std::time::Instant::now();
            let run = w.run("Script", "deep");
            (
                run.step,
                run.process.frames.capacity(),
                run.process.steps,
                started.elapsed(),
            )
        })
        .unwrap();
    let (step, capacity, steps, elapsed) = handle.join().unwrap();
    assert_eq!(step, Step::Done(Oop::small_integer(100_000).unwrap()));
    assert!(
        capacity > 100_000,
        "100 001 frames lived in the frame vector, not on the 256 KB native stack"
    );
    assert!(steps > 1_000_000);
    eprintln!("deep recursion: {steps} steps in {elapsed:?}");
}

#[test]
fn step_yield_round_robin_of_two_processes_matches_the_solo_runs() {
    let mut w = World::new();
    let raise = block(
        &[],
        &[],
        vec![glob("Error"), sym("signal"), int(99), sym("log:")],
        &[pg(0), send(1, 0), pop(), ps(), pl(2), send(3, 1), retb()],
    );
    let cleanup = block(
        &[],
        &[],
        vec![int(2), sym("log:")],
        &[ps(), pl(0), send(1, 1), retb()],
    );
    let protected = block(
        &[],
        &[],
        vec![raise, cleanup, sym("ensure:")],
        &[blk(0), blk(1), send(2, 1), retb()],
    );
    let handler = block(
        &["e"],
        &[],
        vec![int(3), sym("log:"), int(7)],
        &[ps(), pl(0), send(1, 1), pop(), pl(2), retb()],
    );
    let (l, c) = on_do(protected, "Error", handler);
    script(&mut w, "work", &[], &[], l, &c);
    script(
        &mut w,
        "yielder",
        &[],
        &[],
        vec![
            int(1),
            sym("log:"),
            glob("Processor"),
            sym("yield"),
            int(2),
            int(3),
        ],
        &cat(&[
            logged(&[pl(0)], 1),
            vec![pg(2), send(3, 0), pop()],
            logged(&[pl(4)], 1),
            vec![pl(5), ret()],
        ]),
    );
    let solo = w.run("Script", "work");
    assert_eq!(solo.step, Step::Done(Oop::small_integer(7).unwrap()));
    let solo_log = ints(&w.log_of(solo.receiver));
    assert_eq!(solo_log, vec![3, 2]);
    let solo_steps = solo.process.steps;
    w.interp().park(solo.process);
    // Each receiver belongs to the process that runs it (as `World::run` arranges), so its
    // slots accept the process's own objects (ADR-011 E.3).
    let r1 = w.instance("Script", 0);
    let r1_oop = w.oop(r1);
    let p1 = w.spawn(r1_oop, "Script", "work", &[]);
    let home1 = p1.authority.home_tag();
    let r1_oop = w.oop(r1);
    w.heap.set_tag(r1_oop, home1);
    w.interp().park(p1);
    let r2 = w.instance("Script", 0);
    let r2_oop = w.oop(r2);
    let p2 = w.spawn(r2_oop, "Script", "work", &[]);
    let home2 = p2.authority.home_tag();
    let r2_oop = w.oop(r2);
    w.heap.set_tag(r2_oop, home2);
    w.interp().park(p2);
    let pids = [w.interp().parked()[1].pid, w.interp().parked()[2].pid];
    let mut results = [None, None];
    while results.iter().any(Option::is_none) {
        for (i, pid) in pids.iter().enumerate() {
            if results[i].is_some() {
                continue;
            }
            let mut p = w.interp().unpark(*pid).unwrap();
            let step = w.interp.as_mut().unwrap().step(&mut w.heap, &mut p);
            if step != Step::Continue {
                results[i] = Some((step, p.steps));
            }
            w.interp().park(p);
        }
    }
    let seven = Step::Done(Oop::small_integer(7).unwrap());
    assert_eq!(
        results,
        [Some((seven, solo_steps)), Some((seven, solo_steps))]
    );
    assert_eq!(ints(&w.log_of(r1)), solo_log);
    assert_eq!(ints(&w.log_of(r2)), solo_log);
    let run = w.run("Script", "yielder");
    assert_eq!(run.step, Step::Yield);
    assert_eq!(ints(&w.log_of(run.receiver)), vec![1]);
    let mut p = run.process;
    assert_eq!(p.state, ProcessState::Runnable);
    let step = w.interp.as_mut().unwrap().run(&mut w.heap, &mut p);
    assert_eq!(step, Step::Done(Oop::small_integer(3).unwrap()));
    assert_eq!(ints(&w.log_of(run.receiver)), vec![1, 2]);
    assert_eq!(
        p.state,
        ProcessState::Finished(Oop::small_integer(3).unwrap())
    );
}

#[test]
fn unhandled_errors_terminate_the_process_after_its_cleanups_and_are_reported() {
    let mut w = World::new();
    script(
        &mut w,
        "boom",
        &[],
        &[],
        vec![strlit("boom"), sym("error:")],
        &[ps(), pl(0), send(1, 1), ret()],
    );
    let body = block(
        &[],
        &[],
        vec![strlit("boom"), sym("error:")],
        &[ps(), pl(0), send(1, 1), retb()],
    );
    let cleanup = block(
        &[],
        &[],
        vec![int(1), sym("log:")],
        &[ps(), pl(0), send(1, 1), retb()],
    );
    script(
        &mut w,
        "boomEnsured",
        &[],
        &[],
        vec![body, cleanup, sym("ensure:"), int(0)],
        &[blk(0), blk(1), send(2, 1), pop(), pl(3), ret()],
    );
    script(
        &mut w,
        "dnuUnhandled",
        &[],
        &[],
        vec![sym("fooBar")],
        &[ps(), send(0, 0), ret()],
    );
    let run = w.run("Script", "boom");
    let Step::Terminated(Termination::Unhandled(mt_process::Failed { exception: e, .. })) =
        run.step
    else {
        panic!("{:?}", run.step)
    };
    assert_eq!(w.class_name(e), "Error");
    assert!(matches!(
        run.process.state,
        ProcessState::Terminated(Termination::Unhandled(_))
    ));
    assert!(run.process.frames.is_empty() && run.process.stack.is_empty());
    let t = w.transcript();
    assert!(
        t.contains("Unhandled Error: boom") && t.contains("Script>>boom"),
        "{t}"
    );
    let run = w.run("Script", "boomEnsured");
    assert!(matches!(
        run.step,
        Step::Terminated(Termination::Unhandled(_))
    ));
    assert_eq!(
        ints(&w.log_of(run.receiver)),
        vec![1],
        "ensure: ran before termination"
    );
    let run = w.run("Script", "dnuUnhandled");
    let Step::Terminated(Termination::Unhandled(mt_process::Failed { exception: e, .. })) =
        run.step
    else {
        panic!("{:?}", run.step)
    };
    assert_eq!(w.class_name(e), "MessageNotUnderstood");
}

#[test]
fn method_installation_bumps_the_epoch_and_protects_value_semantics() {
    let mut w = World::new();
    // The administrator's decision D141 (slice WS-K40; §28.3): a method is installed only in the
    // class it was compiled for or a subclass of it, so each method the doits install is lowered
    // for the class they install it in, under another selector, and fetched from there.
    w.install(
        "TestObject",
        false,
        &method(
            "TestObject",
            "alt",
            &[],
            &[],
            vec![sym("alt")],
            &[pl(0), ret()],
        ),
    );
    for class in ["TestObject", "Pt"] {
        w.install(
            class,
            false,
            &method(
                class,
                "altEq:",
                &["o"],
                &[],
                vec![sym("altEq")],
                &[pl(0), ret()],
            ),
        );
    }
    // self log: TestObject new describe. TestObject addSelector: #describe withMethod: (TestObject primMethodAt: #alt). self log: TestObject new describe.
    // TestObject removeSelector: #describe. ^ [TestObject new describe] on: MessageNotUnderstood do: [:e | #gone]
    let gone = block(
        &[],
        &[],
        vec![glob("TestObject"), sym("new"), sym("describe")],
        &[pg(0), send(1, 0), send(2, 0), retb()],
    );
    let lits = vec![
        glob("TestObject"),
        sym("new"),
        sym("describe"),
        sym("log:"),
        glob("TestObject"),
        sym("alt"),
        sym("primMethodAt:"),
        sym("addSelector:withMethod:"),
        sym("removeSelector:"),
        gone,
        glob("MessageNotUnderstood"),
        block(&["e"], &[], vec![sym("gone")], &[pl(0), retb()]),
        sym("on:do:"),
    ];
    script(
        &mut w,
        "installAndCall",
        &[],
        &[],
        lits,
        &cat(&[
            logged(&[pg(0), send(1, 0), send(2, 0)], 3),
            vec![pg(0), pl(2), pg(4), pl(5), send(6, 1), send(7, 2), pop()],
            logged(&[pg(0), send(1, 0), send(2, 0)], 3),
            vec![pg(0), pl(2), send(8, 1), pop()],
            vec![blk(9), pg(10), blk(11), send(12, 2), ret()],
        ]),
    );
    let attempt = block(
        &[],
        &[],
        vec![
            glob("Pt"),
            sym("="),
            glob("Pt"),
            sym("altEq:"),
            sym("primMethodAt:"),
            sym("addSelector:withMethod:"),
        ],
        &[pg(0), pl(1), pg(2), pl(3), send(4, 1), send(5, 2), retb()],
    );
    let (l, c) = on_do(
        attempt,
        "ProtectedSemanticsError",
        block(&["e"], &[], vec![sym("protected")], &[pl(0), retb()]),
    );
    script(&mut w, "protectedInstall", &[], &[], l, &c);
    script(
        &mut w,
        "identityInstall",
        &[],
        &[],
        vec![
            glob("TestObject"),
            sym("="),
            glob("TestObject"),
            sym("altEq:"),
            sym("primMethodAt:"),
            sym("addSelector:withMethod:"),
            sym("new"),
            int(1),
            sym("log:"),
        ],
        &cat(&[
            vec![pg(0), pl(1), pg(2), pl(3), send(4, 1), send(5, 2), pop()],
            logged(&[pg(0), send(6, 0), pl(7), sp(S::Equal)], 8),
            logged(&[pg(0), send(6, 0), pl(7), sp(S::NotEqual)], 8),
            logged(&[pl(7), pg(0), send(6, 0), sp(S::Equal)], 8),
            vec![pg(0), send(6, 0), pg(0), send(6, 0), sp(S::Equal), ret()],
        ]),
    );
    script(
        &mut w,
        "methodDictionary",
        &[],
        &[],
        vec![
            glob("TestObject"),
            sym("methodDictionary"),
            sym("size"),
            sym("log:"),
            int(1),
            sym("keyAt:"),
            sym("valueAt:"),
            sym("selector"),
        ],
        &cat(&[
            vec![
                pg(0),
                send(1, 0),
                dup(),
                send(2, 0),
                ps(),
                sp(S::Identical),
                pop(),
            ],
            logged(&[dup(), send(2, 0)], 3),
            vec![
                dup(),
                pl(4),
                send(5, 1),
                ps(),
                sp(S::Identical),
                pop(),
                dup(),
                pl(4),
                send(6, 1),
                send(7, 0),
                ps(),
                sp(S::Identical),
                pop(),
                pl(4),
                send(5, 1),
                ret(),
            ],
        ]),
    );

    w.finish();
    let epoch_before = w.interp().code_epoch();
    let (r, log) = w.script("installAndCall");
    assert!(
        w.is_symbol(log[0], "base") && w.is_symbol(log[1], "alt"),
        "the cached describe was invalidated by the install"
    );
    assert!(w.is_symbol(r, "gone"));
    assert!(w.interp().code_epoch() >= epoch_before + 2);
    let r = w.eval("Script", "protectedInstall");
    assert!(w.is_symbol(r, "protected"), "{r:?}");
    // §1.7.4 (F-34.3-347): the installed `=` runs between two identity objects alone.
    let (r, log) = w.script("identityInstall");
    assert_eq!(log, [w.false_oop(), w.true_oop(), w.false_oop()]);
    assert!(w.is_symbol(r, "altEq"), "{r:?}");
}

#[test]
fn behavior_method_dictionary_is_a_fresh_snapshot_built_by_a_native_continuation() {
    let mut w = World::new();
    // | d | d := TestObject methodDictionary. self log: d size. ^ (d valueAt: 1) selector == (d keyAt: 1)
    script(
        &mut w,
        "snapshot",
        &[],
        &["d"],
        vec![
            glob("TestObject"),
            sym("methodDictionary"),
            sym("size"),
            sym("log:"),
            int(1),
            sym("valueAt:"),
            sym("selector"),
            sym("keyAt:"),
        ],
        &cat(&[
            vec![pg(0), send(1, 0), pst(0)],
            logged(&[pt(0), send(2, 0)], 3),
            vec![
                pt(0),
                pl(4),
                send(5, 1),
                send(6, 0),
                pt(0),
                pl(4),
                send(7, 1),
                sp(S::Identical),
                ret(),
            ],
        ]),
    );
    let (r, log) = w.script("snapshot");
    assert_eq!(r, w.true_oop());
    assert_eq!(int_of(log[0]), 7, "x x: y y: setX:y: describe double:");
}

#[test]
fn strings_symbols_characters_and_bytes() {
    let mut w = World::new();
    let lits = vec![
        strlit("abc"),
        sym("size"),
        sym("log:"),
        strlit("héllo"),
        int(2),
        sym("at:"),
        sym("foo"),
        sym("asString"),
        strlit("foo"),
        sym("asSymbol"),
        glob("Character"),
        int(65),
        sym("value:"),
        chr('a'),
        sym("codePoint"),
        Literal::ByteArray(vec![104, 105]),
        int(1),
        sym("decodeUtf8From:to:"),
        int(4),
        strlit("abc"),
        sym("asByteArray"),
        sym("basicSize"),
    ];
    use mt_bytecode::Literal;
    script(
        &mut w,
        "text",
        &[],
        &[],
        lits,
        &cat(&[
            logged(&[pl(0), send(1, 0)], 2),
            logged(&[pl(3), pl(4), send(5, 1)], 2),
            logged(&[pl(6), send(7, 0)], 2),
            logged(&[pl(8), send(9, 0), pl(6), sp(S::Identical)], 2),
            logged(&[pg(10), pl(11), send(12, 1)], 2),
            logged(&[pl(13), send(14, 0)], 2),
            logged(&[pl(15), pl(16), pl(4), send(17, 2)], 2),
            logged(&[pl(0), pl(18), send(5, 1)], 2),
            logged(&[pl(0), pl(19), sp(S::Equal)], 2),
            logged(&[pl(0), send(20, 0), send(21, 0)], 2),
            vec![pnil(), ret()],
        ]),
    );
    let (_, log) = w.script("text");
    assert_eq!(int_of(log[0]), 3);
    assert_eq!(log[1], Oop::character(0xE9).unwrap());
    assert_eq!(w.text_of(log[2]), "foo");
    assert_eq!(w.class_name(log[2]), "String");
    assert_eq!(log[3], w.true_oop(), "'foo' asSymbol == #foo");
    assert_eq!(log[4], Oop::character(65).unwrap());
    assert_eq!(int_of(log[5]), 97);
    assert_eq!(w.text_of(log[6]), "hi");
    assert!(w.is_symbol(log[7], "outOfBounds"));
    assert_eq!(log[8], w.true_oop());
    assert_eq!(int_of(log[9]), 3);
}

#[test]
fn globals_and_class_variables_go_through_binding_objects() {
    let mut w = World::new();
    let counter = mt_bytecode::Literal::ClassVariable {
        class_name: "Script".into(),
        name: "Counter".into(),
    };
    // Counter isNil ifTrue: [Counter := 0]. ^ Counter := Counter + 1
    script(
        &mut w,
        "bumpCounter",
        &[],
        &[],
        vec![counter, int(0), int(1)],
        &[
            pg(0),
            pnil(),
            sp(S::Identical),
            jf("have"),
            pl(1),
            psg(0),
            label("have"),
            pg(0),
            pl(2),
            sp(S::Plus),
            sg(0),
            ret(),
        ],
    );
    script(
        &mut w,
        "bumpTwice",
        &[],
        &[],
        vec![sym("bumpCounter")],
        &[ps(), send(0, 0), pop(), ps(), send(0, 0), ret()],
    );
    script(
        &mut w,
        "setShared",
        &[],
        &[],
        vec![glob("Shared"), int(77)],
        &[pl(1), psg(0), pg(0), ret()],
    );
    assert_eq!(int_of(w.eval("Script", "bumpTwice")), 2);
    assert_eq!(
        int_of(w.eval("Script", "bumpTwice")),
        4,
        "class variables persist across runs"
    );
    assert_eq!(int_of(w.eval("Script", "setShared")), 77);
}

#[test]
fn dynamic_bindings_are_restored_on_every_exit() {
    let mut w = World::new();
    // | b | b := DynamicBinding default: 1. self log: b value.
    // b value: 2 during: [self log: b value. [b value: 3 during: [self log: b value. Error signal]] on: Error do: [:e | e return: nil]. self log: b value].
    // self log: b value. ^ b isBound
    let innermost = block(
        &[],
        &[],
        vec![sym("value"), sym("log:"), glob("Error"), sym("signal")],
        &[
            ps(),
            pot(3, 0),
            send(0, 0),
            send(1, 1),
            pop(),
            pg(2),
            send(3, 0),
            retb(),
        ],
    );
    let attempt = block(
        &[],
        &[],
        vec![int(3), innermost, sym("value:during:")],
        &[pot(2, 0), pl(0), blk(1), send(2, 2), retb()],
    );
    let ret_nil = block(
        &["e"],
        &[],
        vec![sym("return:")],
        &[pt(0), pnil(), send(0, 1), retb()],
    );
    let during = block(
        &[],
        &[],
        vec![
            sym("value"),
            sym("log:"),
            attempt,
            glob("Error"),
            ret_nil,
            sym("on:do:"),
        ],
        &[
            ps(),
            pot(1, 0),
            send(0, 0),
            send(1, 1),
            pop(),
            blk(2),
            pg(3),
            blk(4),
            send(5, 2),
            pop(),
            ps(),
            pot(1, 0),
            send(0, 0),
            send(1, 1),
            retb(),
        ],
    );
    script(
        &mut w,
        "bindings",
        &[],
        &["b"],
        vec![
            glob("DynamicBinding"),
            int(1),
            sym("default:"),
            sym("value"),
            sym("log:"),
            int(2),
            during,
            sym("value:during:"),
            sym("isBound"),
        ],
        &cat(&[
            vec![pg(0), pl(1), send(2, 1), pst(0)],
            logged(&[pt(0), send(3, 0)], 4),
            vec![pt(0), pl(5), blk(6), send(7, 2), pop()],
            logged(&[pt(0), send(3, 0)], 4),
            vec![pt(0), send(8, 0), ret()],
        ]),
    );
    let (r, log) = w.script("bindings");
    assert_eq!(ints(&log), vec![1, 2, 3, 2, 1]);
    assert_eq!(r, w.false_oop());
}

#[test]
fn safe_callables_run_with_a_fresh_environment_from_the_template() {
    let mut w = World::new();
    // scBlock | t | t := 0. ^ [:a | a + t]          scBlock2 | t | t := 0. ^ [:a | t := t + a. t]
    script(
        &mut w,
        "scBlock",
        &[],
        &["t"],
        vec![
            int(0),
            block(
                &["a"],
                &[],
                vec![],
                &[pt(0), pot(1, 0), sp(S::Plus), retb()],
            ),
        ],
        &[pl(0), pst(0), blk(1), ret()],
    );
    script(
        &mut w,
        "scBlock2",
        &[],
        &["t"],
        vec![
            int(0),
            block(
                &["a"],
                &[],
                vec![],
                &[pot(1, 0), pt(0), sp(S::Plus), psot(1, 0), pot(1, 0), retb()],
            ),
        ],
        &[pl(0), pst(0), blk(1), ret()],
    );
    script(
        &mut w,
        "runSc:",
        &["sc"],
        &[],
        vec![int(8), sym("value:")],
        &[pt(0), pl(0), send(1, 1), ret()],
    );
    script(
        &mut w,
        "runSc2:",
        &["sc"],
        &[],
        vec![int(5), sym("value:")],
        &[
            pt(0),
            pl(0),
            send(1, 1),
            pt(0),
            pl(0),
            send(1, 1),
            sp(S::Plus),
            ret(),
        ],
    );
    w.finish();
    for (method_selector, runner, initial, expected) in [
        ("scBlock", "runSc:", 42, 50),
        ("scBlock2", "runSc2:", 10, 30),
    ] {
        let script_class = w.oop(w.classes["Script"].class);
        let sel_h = w.intern(method_selector);
        let selector = w.oop(sel_h);
        let method = w
            .interp
            .as_ref()
            .unwrap()
            .lookup_method(&w.heap, script_class, selector)
            .unwrap()
            .unwrap();
        let compiled_block = w
            .heap
            .slot(method, mt_bytecode::layout::method::LITERALS_START + 1);
        let cb = w.hold_oop(compiled_block);
        let template = w.instance("Array", 3);
        let t = w.oop(template);
        w.heap.set_slot(t, 0, Oop::small_integer(1).unwrap());
        w.heap.set_slot(t, 1, Oop::small_integer(0).unwrap());
        w.heap.set_slot(t, 2, Oop::small_integer(initial).unwrap());
        let callable = w.instance("SafeCallable", 0);
        let c = w.oop(callable);
        // Runtime-protected, as `safeCallableCreate` allocates it: the safe-callable rows take no
        // other (slice WS-K34).
        w.heap.set_tag(c, Tag::RUNTIME);
        let cb_oop = w.oop(cb);
        let t = w.oop(template);
        w.heap.set_slot(c, safe_callable::COMPILED_BLOCK, cb_oop);
        w.heap.set_slot(c, safe_callable::TEMPLATE, t);
        w.heap
            .set_slot(c, safe_callable::ARITY, Oop::small_integer(1).unwrap());
        let receiver = w.instance("Script", 0);
        let (r, c) = (w.oop(receiver), w.oop(callable));
        let mut process = w.spawn(r, "Script", runner, &[c]);
        let step = w.interp.as_mut().unwrap().run(&mut w.heap, &mut process);
        assert_eq!(
            step,
            Step::Done(Oop::small_integer(expected).unwrap()),
            "{method_selector}"
        );
    }
}

/// The two blocks of [`safe_callables_run_with_a_fresh_environment_from_the_template`] and their
/// runners, plus `tempOf:` (`c tempAt: 1`): `scBlock` reads its outer `t`, `scBlock2` assigns it.
fn safe_callable_scripts(w: &mut World) {
    script(
        w,
        "scBlock",
        &[],
        &["t"],
        vec![
            int(0),
            block(
                &["a"],
                &[],
                vec![],
                &[pt(0), pot(1, 0), sp(S::Plus), retb()],
            ),
        ],
        &[pl(0), pst(0), blk(1), ret()],
    );
    script(
        w,
        "scBlock2",
        &[],
        &["t"],
        vec![
            int(0),
            block(
                &["a"],
                &[],
                vec![],
                &[pot(1, 0), pt(0), sp(S::Plus), psot(1, 0), pot(1, 0), retb()],
            ),
        ],
        &[pl(0), pst(0), blk(1), ret()],
    );
    script(
        w,
        "runSc2:",
        &["sc"],
        &[],
        vec![int(5), sym("value:")],
        &[
            pt(0),
            pl(0),
            send(1, 1),
            pt(0),
            pl(0),
            send(1, 1),
            sp(S::Plus),
            ret(),
        ],
    );
    script(
        w,
        "tempOf:",
        &["c"],
        &[],
        vec![int(1), sym("tempAt:")],
        &[pt(0), pl(0), send(1, 1), ret()],
    );
}

/// A hand-built `SafeCallable` of `slots` slots over the block of `method_selector` with the
/// one-entry template `(1, 0, initial)`, runtime-protected as the safe-callable rows require.
fn hand_built_callable(w: &mut World, method_selector: &str, slots: usize, initial: i64) -> Handle {
    let script_class = w.oop(w.classes["Script"].class);
    let sel_h = w.intern(method_selector);
    let selector = w.oop(sel_h);
    let method = w
        .interp
        .as_ref()
        .unwrap()
        .lookup_method(&w.heap, script_class, selector)
        .unwrap()
        .unwrap();
    let compiled_block = w
        .heap
        .slot(method, mt_bytecode::layout::method::LITERALS_START + 1);
    let cb = w.hold_oop(compiled_block);
    let template = w.instance("Array", 3);
    let t = w.oop(template);
    w.heap.set_slot(t, 0, Oop::small_integer(1).unwrap());
    w.heap.set_slot(t, 1, Oop::small_integer(0).unwrap());
    w.heap.set_slot(t, 2, Oop::small_integer(initial).unwrap());
    // The World's `SafeCallable` declares four slots; the indexed part makes up the rest.
    let callable = w.instance("SafeCallable", slots - 4);
    let c = w.oop(callable);
    w.heap.set_tag(c, Tag::RUNTIME);
    let (cb_oop, t) = (w.oop(cb), w.oop(template));
    w.heap.set_slot(c, safe_callable::COMPILED_BLOCK, cb_oop);
    w.heap.set_slot(c, safe_callable::TEMPLATE, t);
    w.heap
        .set_slot(c, safe_callable::ARITY, Oop::small_integer(1).unwrap());
    callable
}

/// A hand-built shared environment (slice WS-K91, `build_environment`'s `shared` form): one
/// read-only synthetic `Context`, `PROCESS` nil, holding `value` in its slot 0.
fn hand_built_environment(w: &mut World, value: i64) -> Handle {
    use mt_core::layout::context;
    let environment = w.instance("Context", 1);
    let e = w.oop(environment);
    w.heap
        .set_slot(e, context::FRAME_ID, Oop::small_integer(-1).unwrap());
    w.heap
        .set_slot(e, context::GENERATION, Oop::small_integer(0).unwrap());
    w.heap
        .set_slot(e, context::NAMED_SLOTS, Oop::small_integer(value).unwrap());
    w.heap.set_tag(e, Tag::VALUE);
    environment
}

/// Runs `runner` on a fresh `Script` with `argument` as its argument (read after the receiver's
/// allocation: the World runs under collector stress).
fn run_with_callable(w: &mut World, runner: &str, argument: Handle) -> Step {
    let receiver = w.instance("Script", 0);
    let (r, a) = (w.oop(receiver), w.oop(argument));
    let mut process = w.spawn(r, "Script", runner, &[a]);
    w.interp.as_mut().unwrap().run(&mut w.heap, &mut process)
}

#[test]
fn a_callable_without_a_shared_environment_builds_one_per_invocation() {
    // Slice WS-K91 (ADR-005's amendment): a callable of five slots — an image of an earlier
    // binary's, a hand-built heap's — has no ENVIRONMENT slot and reads as having none; one of six
    // with `nil` there is every callable over a snapshotted cell. Both build a fresh environment
    // per invocation, so scBlock2's assignment reaches neither the template nor the next
    // invocation: (10 + 5) + (10 + 5).
    let mut w = World::new();
    safe_callable_scripts(&mut w);
    w.finish();
    for slots in [5, 6] {
        let callable = hand_built_callable(&mut w, "scBlock2", slots, 10);
        let c = w.oop(callable);
        assert_eq!(w.heap.len(c), slots);
        assert_eq!(
            run_with_callable(&mut w, "runSc2:", callable),
            Step::Done(Oop::small_integer(30).unwrap()),
            "{slots} slots"
        );
    }
}

#[test]
fn every_invocation_reads_a_shared_environment_and_a_store_into_it_faults() {
    // Slice WS-K91: a callable whose ENVIRONMENT slot holds an environment runs every invocation
    // in it, building none: scBlock's `a + t` reads t = 42 there, invocation after invocation.
    // The rule never gives a callable whose block assigns an outer binding a shared environment
    // (`capture::ResolvedPlan::shares_environment`, the verifier's manifest rule); seeded with one
    // here, scBlock2's `t := t + a` faults on the read-only environment instead of reaching the
    // next invocation: the run ends with the store's error and the environment keeps 10.
    use mt_core::layout::context;
    let mut w = World::new();
    safe_callable_scripts(&mut w);
    script(
        &mut w,
        "runSc:",
        &["sc"],
        &[],
        vec![int(8), sym("value:")],
        &[pt(0), pl(0), send(1, 1), ret()],
    );
    w.finish();
    let callable = hand_built_callable(&mut w, "scBlock", 6, 0);
    let environment = hand_built_environment(&mut w, 42);
    let (c, e) = (w.oop(callable), w.oop(environment));
    w.heap.set_slot(c, safe_callable::ENVIRONMENT, e);
    for _ in 0..3 {
        assert_eq!(
            run_with_callable(&mut w, "runSc:", callable),
            Step::Done(Oop::small_integer(50).unwrap())
        );
    }
    let writer = hand_built_callable(&mut w, "scBlock2", 6, 0);
    let seeded = hand_built_environment(&mut w, 10);
    let (c, e) = (w.oop(writer), w.oop(seeded));
    w.heap.set_slot(c, safe_callable::ENVIRONMENT, e);
    let step = run_with_callable(&mut w, "runSc2:", writer);
    // `StoreOuterTemporary` through the mode: the read-only context answers `Immutable`, which
    // the store reports as a broken layout — the run ends, nothing leaks.
    assert_eq!(
        step,
        Step::Error(mt_interp::VmError::Layout("outer temporary store")),
        "a store into the shared environment faults"
    );
    let e = w.oop(seeded);
    assert_eq!(
        w.heap.slot(e, context::NAMED_SLOTS),
        Oop::small_integer(10).unwrap()
    );
}

#[test]
fn every_reader_of_a_shared_environments_process_slot_answers_another_process() {
    // Slice WS-K91: a shared environment's PROCESS is nil — it belongs to no process. No closure
    // or frame has it as its own context, so none of these reaches it; each answers "another
    // process's" for it, the direction that refuses: the home check of a non-local return
    // (Foreign), the live frame a context denotes (none), and a `Context` primitive, which takes
    // a runtime-protected context only and so fails for the read-only environment.
    let mut w = World::new();
    safe_callable_scripts(&mut w);
    w.finish();
    let environment = hand_built_environment(&mut w, 7);
    let receiver = w.instance("Script", 0);
    let (r, e) = (w.oop(receiver), w.oop(environment));
    let process = w.spawn(r, "Script", "tempOf:", &[e]);
    // Re-read: the spawn allocated.
    let e = w.oop(environment);
    let interp = w.interp.as_ref().unwrap();
    assert_eq!(
        interp.home_status(&w.heap, &process, e).unwrap(),
        mt_interp::blocks::HomeStatus::Foreign
    );
    assert_eq!(
        interp.live_frame_of_context(&w.heap, &process, e).unwrap(),
        None
    );
    let step = run_with_callable(&mut w, "tempOf:", environment);
    let Step::Done(answer) = step else {
        panic!("tempOf: {step:?}");
    };
    let failed = w.intern("outOfBounds");
    assert_eq!(
        answer,
        w.oop(failed),
        "contextTempAt refuses the environment"
    );
}

#[test]
fn cancellation_runs_cleanups_and_is_masked_while_a_cleanup_runs() {
    let mut w = World::new();
    // [self log: 1. Processor yield. self log: 99] ensure: [self log: 2. Processor yield. self log: 3]. self log: 100. ^ 0
    let body = block(
        &[],
        &[],
        vec![
            int(1),
            sym("log:"),
            glob("Processor"),
            sym("yield"),
            int(99),
        ],
        &[
            ps(),
            pl(0),
            send(1, 1),
            pop(),
            pg(2),
            send(3, 0),
            pop(),
            ps(),
            pl(4),
            send(1, 1),
            retb(),
        ],
    );
    let cleanup = block(
        &[],
        &[],
        vec![int(2), sym("log:"), glob("Processor"), sym("yield"), int(3)],
        &[
            ps(),
            pl(0),
            send(1, 1),
            pop(),
            pg(2),
            send(3, 0),
            pop(),
            ps(),
            pl(4),
            send(1, 1),
            retb(),
        ],
    );
    script(
        &mut w,
        "cancellable",
        &[],
        &[],
        vec![body, cleanup, sym("ensure:"), int(100), sym("log:"), int(0)],
        &[
            blk(0),
            blk(1),
            send(2, 1),
            pop(),
            ps(),
            pl(3),
            send(4, 1),
            pop(),
            pl(5),
            ret(),
        ],
    );
    let run = w.run("Script", "cancellable");
    assert_eq!(run.step, Step::Yield);
    let mut p = run.process;
    p.cancel.request();
    let step = w.interp.as_mut().unwrap().run(&mut w.heap, &mut p);
    assert_eq!(step, Step::Yield, "parked inside the cleanup");
    assert!(
        p.cancel.mask_depth > 0,
        "delivery is masked while the cleanup runs"
    );
    p.cancel.request();
    let step = w.interp.as_mut().unwrap().run(&mut w.heap, &mut p);
    assert_eq!(step, Step::Terminated(Termination::Cancelled));
    assert_eq!(ints(&w.log_of(run.receiver)), vec![1, 2, 3]);
    assert_eq!(p.state, ProcessState::Terminated(Termination::Cancelled));
    assert!(p.frames.is_empty() && p.cancel.mask_depth == 0);
}

#[test]
fn non_boolean_conditionals_send_must_be_boolean() {
    let mut w = World::new();
    script(
        &mut w,
        "nilTest",
        &[],
        &[],
        vec![int(1), int(2)],
        &[
            pnil(),
            jf("f"),
            pl(0),
            jmp("e"),
            label("f"),
            pl(1),
            label("e"),
            ret(),
        ],
    );
    assert_eq!(
        int_of(w.eval("Script", "nilTest")),
        1,
        "mustBeBoolean was sent and execution continued without jumping"
    );
}

#[test]
fn processes_blocks_and_reflection_primitives() {
    let mut w = World::new();
    script(
        &mut w,
        "active",
        &[],
        &[],
        vec![
            glob("Processor"),
            sym("activeProcess"),
            strlit("main"),
            sym("name:"),
            sym("name"),
            sym("log:"),
            sym("isTerminated"),
        ],
        &cat(&[
            vec![pg(0), send(1, 0), pl(2), send(3, 1), pop()],
            logged(&[pg(0), send(1, 0), send(4, 0)], 5),
            logged(&[pg(0), send(1, 0), send(6, 0)], 5),
            vec![pg(0), send(1, 0), ret()],
        ]),
    );
    let add = block(
        &["a", "b"],
        &[],
        vec![],
        &[pt(0), pt(1), sp(S::Plus), retb()],
    );
    let ident = block(&["a"], &[], vec![], &[pt(0), retb()]);
    let nine = block(&[], &[], vec![int(9)], &[pl(0), retb()]);
    script(
        &mut w,
        "blocks",
        &[],
        &[],
        vec![
            add,
            arr(vec![int(1), int(2)]),
            sym("valueWithArguments:"),
            sym("log:"),
            ident,
            sym("value"),
            nine,
            sym("numArgs"),
            int(7),
            sym("cull:"),
        ],
        &cat(&[
            logged(&[blk(0), pl(1), send(2, 1)], 3),
            logged(&[blk(4), send(5, 0)], 3),
            logged(&[blk(6), send(7, 0)], 3),
            logged(&[blk(4), pl(8), send(9, 1)], 3),
            logged(&[blk(6), pl(8), send(9, 1)], 3),
            vec![pnil(), ret()],
        ]),
    );
    // | a | a := Array basicNew: 3. a basicAt: 1 put: 5. log a basicSize, a basicAt: 1, a shallowCopy basicAt: 1, TestObject new instVarAt: 1, Pt isCompleted ...
    script(
        &mut w,
        "reflect",
        &[],
        &["a"],
        vec![
            glob("Array"),
            int(3),
            sym("basicNew:"),
            int(1),
            int(5),
            sym("basicAt:put:"),
            sym("basicSize"),
            sym("log:"),
            sym("basicAt:"),
            sym("shallowCopy"),
            glob("TestObject"),
            sym("new"),
            sym("instVarAt:"),
            glob("Pt"),
            int(2),
            sym("x:y:"),
            sym("isCompleted"),
            sym("isReadOnly"),
            sym("class"),
            sym("name"),
            sym("superclass"),
            sym("isKindOf:"),
            glob("Object"),
        ],
        &cat(&[
            vec![
                pg(0),
                pl(1),
                send(2, 1),
                pst(0),
                pt(0),
                pl(3),
                pl(4),
                send(5, 2),
                pop(),
            ],
            logged(&[pt(0), send(6, 0)], 7),
            logged(&[pt(0), pl(3), send(8, 1)], 7),
            logged(&[pt(0), send(9, 0), pl(3), send(8, 1)], 7),
            logged(&[pg(10), send(11, 0), pl(3), send(12, 1)], 7),
            logged(&[pg(13), pl(3), pl(14), send(15, 2), send(16, 0)], 7),
            logged(&[pg(13), pl(3), pl(14), send(15, 2), send(17, 0)], 7),
            logged(&[pt(0), send(18, 0), send(19, 0)], 7),
            logged(&[pg(13), send(20, 0), send(19, 0)], 7),
            logged(&[pt(0), pg(22), send(21, 1)], 7),
            vec![pnil(), ret()],
        ]),
    );
    let run = w.run("Script", "active");
    let Step::Done(p) = run.step else { panic!() };
    assert_eq!(p, run.process.object);
    let log = w.log_of(run.receiver);
    assert_eq!(w.text_of(log[0]), "main");
    assert_eq!(log[1], w.false_oop());
    let (_, log) = w.script("blocks");
    assert_eq!(int_of(log[0]), 3);
    assert!(w.is_symbol(log[1], "wrongArity"));
    assert_eq!(int_of(log[2]), 0);
    assert_eq!(int_of(log[3]), 7);
    assert_eq!(int_of(log[4]), 9);
    let (_, log) = w.script("reflect");
    assert_eq!(ints(&log[..3]), vec![3, 5, 5]);
    assert_eq!(log[3], w.nil());
    assert_eq!(log[4], w.true_oop());
    assert_eq!(log[5], w.true_oop());
    assert!(w.is_symbol(log[6], "Array"));
    assert!(w.is_symbol(log[7], "Object"));
    assert_eq!(log[8], w.true_oop());
}

/// The administrator's decision D190 (slice WS-K93): `==` and `~~` are the runtime's, answered
/// before any lookup for every receiver — here a receiver whose lookup is its own dictionary
/// alone (`Confined`, a second root, the analogue of a remote stand-in: its own `==`, `~~`, `~=`
/// and `identityHash` installed by hand, as no compiler and no installation would, and a
/// `doesNotUnderstand:` that "forwards" every miss). The special selector, a literal send of either
/// and `perform:` answer identity; nil's fast path answers the pair false. Since §1.7.4 of the
/// Foundation 0.10.0 `~=`, `=` with a value and `identityHash` are the runtime's too (F-34.3-357).
/// No method of the class is reached, nor is the forwarder, which a miss reaches.
#[test]
fn identity_is_answered_before_the_lookup_of_a_class_whose_lookup_is_its_own() {
    let mut w = World::new();
    w.global_instance("C1", "Confined");
    w.global_instance("C2", "Confined");
    for (selector, arguments) in [
        ("==", &["o"][..]),
        ("~~", &["o"][..]),
        ("~=", &["o"][..]),
        ("identityHash", &[][..]),
    ] {
        w.install(
            "Confined",
            false,
            &method(
                "Confined",
                selector,
                arguments,
                &[],
                vec![sym("reached")],
                &[pl(0), ret()],
            ),
        );
    }
    w.install(
        "Confined",
        false,
        &method(
            "Confined",
            "doesNotUnderstand:",
            &["m"],
            &[],
            vec![sym("forwarded")],
            &[pl(0), ret()],
        ),
    );
    script(
        &mut w,
        "confined",
        &[],
        &[],
        vec![
            glob("C1"),
            glob("C2"),
            sym("log:"),
            sym("=="),
            sym("~~"),
            sym("foo"),
            sym("perform:with:"),
            sym("~="),
            sym("="),
            sym("identityHash"),
            int(42),
        ],
        &cat(&[
            logged(&[pg(0), pg(0), sp(S::Identical)], 2),
            logged(&[pg(0), pg(1), sp(S::Identical)], 2),
            logged(&[pg(0), pg(1), sp(S::NotIdentical)], 2),
            logged(&[pg(0), pg(0), sp(S::NotIdentical)], 2),
            logged(&[pg(0), pnil(), sp(S::Identical)], 2),
            logged(&[pnil(), pg(0), sp(S::NotIdentical)], 2),
            logged(&[pg(0), pg(0), send(3, 1)], 2),
            logged(&[pg(0), pg(1), send(4, 1)], 2),
            logged(&[ps(), pl(3), pg(0), send(6, 2)], 2),
            logged(&[ps(), pl(4), ps(), send(6, 2)], 2),
            logged(&[pg(0), send(5, 0)], 2),
            logged(&[pg(0), pl(10), sp(S::Equal)], 2),
            logged(&[pg(0), pl(10), sp(S::NotEqual)], 2),
            logged(&[pl(10), pg(0), sp(S::Equal)], 2),
            logged(&[pg(0), pl(10), send(7, 1)], 2),
            logged(&[pg(0), pl(10), send(8, 1)], 2),
            logged(&[pg(0), send(9, 0)], 2),
            vec![pg(0), ret()],
        ]),
    );
    let (receiver, log) = w.script("confined");
    let (t, f) = (w.true_oop(), w.false_oop());
    assert_eq!(&log[..10], &[t, f, t, f, f, t, t, t, f, f]);
    assert!(w.is_symbol(log[10], "forwarded"), "a miss is forwarded");
    assert_eq!(&log[11..16], &[f, t, f, t, f]);
    assert_eq!(
        int_of(log[16]),
        i64::from(w.heap.ident_hash(receiver)),
        "the hash of the header"
    );
}

/// §1.7.4 (F-34.3-355): a `super` send of a protected selector is the send to `self`, in a class
/// without a superclass too, where no lookup could start (`Interpreter::rootless_super`): the
/// receiver's own `=` decides `super ~= x` between two identity objects. A `super` send of any other
/// selector there stays an error, as it was.
#[test]
fn a_super_send_of_a_protected_selector_needs_no_superclass() {
    let mut w = World::new();
    w.global_instance("C1", "Confined");
    w.global_instance("C2", "Confined");
    w.install(
        "Confined",
        false,
        &method("Confined", "=", &["o"], &[], vec![], &[ptrue(), ret()]),
    );
    for (selector, sent) in [
        ("superSame:", "=="),
        ("superNotSame:", "~~"),
        ("superDiffers:", "~="),
        ("superEquals:", "="),
    ] {
        w.install(
            "Confined",
            false,
            &method(
                "Confined",
                selector,
                &["o"],
                &[],
                vec![sym(sent)],
                &[ps(), pt(0), ssend(0, 1), ret()],
            ),
        );
    }
    w.install(
        "Confined",
        false,
        &method(
            "Confined",
            "superHash",
            &[],
            &[],
            vec![sym("identityHash")],
            &[ps(), ssend(0, 0), ret()],
        ),
    );
    script(
        &mut w,
        "rootSuper",
        &[],
        &[],
        vec![
            glob("C1"),
            glob("C2"),
            sym("log:"),
            sym("superSame:"),
            sym("superNotSame:"),
            sym("superDiffers:"),
            sym("superHash"),
            sym("superEquals:"),
            int(42),
        ],
        &cat(&[
            logged(&[pg(0), pg(0), send(3, 1)], 2),
            logged(&[pg(0), pg(1), send(3, 1)], 2),
            logged(&[pg(0), pg(1), send(4, 1)], 2),
            logged(&[pg(0), pg(1), send(5, 1)], 2),
            logged(&[pg(0), pl(8), send(5, 1)], 2),
            logged(&[pg(0), send(6, 0)], 2),
            vec![pg(0), ret()],
        ]),
    );
    script(
        &mut w,
        "rootSuperEquals",
        &[],
        &[],
        vec![glob("C1"), glob("C2"), sym("superEquals:")],
        &[pg(0), pg(1), send(2, 1), ret()],
    );
    let (receiver, log) = w.script("rootSuper");
    let (t, f) = (w.true_oop(), w.false_oop());
    assert_eq!(&log[..5], &[t, f, t, f, t]);
    assert_eq!(int_of(log[5]), i64::from(w.heap.ident_hash(receiver)));
    let run = w.run("Script", "rootSuperEquals");
    assert!(
        matches!(
            run.step,
            Step::Error(VmError::Layout("super send from a root class"))
        ),
        "{:?}",
        run.step
    );
}

/// D190 (2), slice WS-K93: nil, true and false are the one instance of their class each — in the
/// mini image three identity classes, so their tag is no value's and the class test of
/// `shallowCopy` is what answers them. The primitive itself, named by a method of each class,
/// answers the receiver; `basicNew` and `basicNew:` fail on the three classes (the method's
/// fallback answers its marker) and still instantiate another class.
#[test]
fn nil_true_and_false_are_neither_copied_nor_instantiated() {
    let mut w = World::new();
    for class in ["UndefinedObject", "True", "False"] {
        w.install(
            class,
            false,
            &prim_method(
                class,
                "primCopy",
                &[],
                &[],
                vec![sym("copyFailed")],
                &[pl(0), ret()],
                "shallowCopy",
            ),
        );
    }
    script(
        &mut w,
        "singletons",
        &[],
        &[],
        vec![
            sym("primCopy"),
            sym("log:"),
            glob("UndefinedObject"),
            glob("True"),
            glob("False"),
            sym("basicNew"),
            sym("basicNew:"),
            int(2),
            glob("TestObject"),
            sym("class"),
        ],
        &cat(&[
            logged(&[pnil(), send(0, 0), pnil(), sp(S::Identical)], 1),
            logged(&[ptrue(), send(0, 0), ptrue(), sp(S::Identical)], 1),
            logged(&[pfalse(), send(0, 0), pfalse(), sp(S::Identical)], 1),
            logged(&[pg(2), send(5, 0)], 1),
            logged(&[pg(3), send(5, 0)], 1),
            logged(&[pg(4), send(5, 0)], 1),
            logged(&[pg(2), pl(7), send(6, 1)], 1),
            logged(&[pg(3), pl(7), send(6, 1)], 1),
            logged(&[pg(8), send(5, 0), send(9, 0), pg(8), sp(S::Identical)], 1),
            vec![pnil(), ret()],
        ]),
    );
    let (_, log) = w.script("singletons");
    let t = w.true_oop();
    assert_eq!(&log[..3], &[t, t, t], "the primitive answers the receiver");
    for (k, entry) in log[3..8].iter().enumerate() {
        assert!(w.is_symbol(*entry, "cannotInstantiate"), "refusal {k}");
    }
    assert_eq!(log[8], t, "another class instantiates");
}

#[test]
fn class_instance_variables_are_class_side_state_of_a_protected_class_object() {
    let mut w = World::new();
    // Script class >> bump   Registry isNil ifTrue: [Registry := 0]. ^ Registry := Registry + 1
    let slot = mt_core::layout::class_object::SLOT_COUNT as u16;
    w.install(
        "Script",
        true,
        &method(
            "Script class",
            "bump",
            &[],
            &[],
            vec![int(0), int(1)],
            &[
                prv(slot),
                pnil(),
                sp(S::Identical),
                jf("have"),
                pl(0),
                psrv(slot),
                label("have"),
                prv(slot),
                pl(1),
                sp(S::Plus),
                strv(slot),
                ret(),
            ],
        ),
    );
    script(
        &mut w,
        "bumpClass",
        &[],
        &[],
        vec![glob("Script"), sym("bump")],
        &[pg(0), send(1, 0), pop(), pg(0), send(1, 0), ret()],
    );
    let runtime_slot = block(
        &[],
        &[],
        vec![glob("Script"), int(1), sym("instVarAt:")],
        &[pg(0), pl(1), send(2, 1), retb()],
    );
    let (l, c) = on_do(
        runtime_slot,
        "OwnershipError",
        block(&["e"], &[], vec![sym("owned")], &[pl(0), retb()]),
    );
    script(&mut w, "runtimeSlot", &[], &[], l, &c);
    assert_eq!(int_of(w.eval("Script", "bumpClass")), 2);
    let r = w.eval("Script", "runtimeSlot");
    assert!(
        w.is_symbol(r, "owned"),
        "the runtime slots of a class object stay protected: {r:?}"
    );
}

#[test]
fn transcript_goes_to_the_host() {
    let mut w = World::new();
    script(
        &mut w,
        "hello",
        &[],
        &[],
        vec![glob("Transcript"), strlit("hello"), sym("show:")],
        &[pg(0), pl(1), send(2, 1), ret()],
    );
    w.eval("Script", "hello");
    assert_eq!(w.transcript(), "hello");
}

#[test]
fn primitive_table_covers_the_corpus_contract() {
    let contract = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/PRIMITIVES.md"
    ))
    .unwrap();
    let documented: Vec<String> = contract
        .lines()
        .filter_map(|line| {
            let cell = line.strip_prefix("| `")?;
            let name: String = cell.chars().take_while(|c| *c != '`').collect();
            (!name.is_empty() && !name.contains(' ')).then_some(name)
        })
        .collect();
    // The registry `manytalk` assembles (ADR-011 C.4): the kernel table, the facilities and the
    // transactions (ADR-019 A.7).
    let registry = PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ]);
    for name in &documented {
        assert!(
            registry.lookup(name.as_bytes()).is_some(),
            "{name} is documented but not in the registry"
        );
    }
    assert!(documented.len() >= 117);
    let w = World::new();
    let interp = Interpreter::new(&w.heap);
    assert_eq!(interp.nil(), w.heap.nil());
}

#[test]
fn shared_processes_allocate_in_the_image_shared_region_and_finished_processes_continue() {
    let mut w = World::new();
    // The booting host initialises a global in a shared process: another process then reads it.
    script(
        &mut w,
        "share",
        &[],
        &[],
        vec![
            glob("TestObject"),
            sym("new"),
            glob("Shared"),
            int(5),
            sym("x:"),
            sym("x"),
        ],
        &[
            pg(0),
            send(1, 0),
            psg(2),
            pg(2),
            pl(3),
            send(4, 1),
            pop(),
            pg(2),
            send(5, 0),
            ret(),
        ],
    );
    script(
        &mut w,
        "readShared",
        &[],
        &[],
        vec![glob("Shared"), sym("x")],
        &[pg(0), send(1, 0), ret()],
    );
    script(
        &mut w,
        "arith",
        &[],
        &[],
        vec![int(3), int(4)],
        &[pl(0), pl(1), sp(S::Plus), ret()],
    );
    w.finish();
    let share_h = w.intern("share");
    let receiver_h = w.instance("Script", 0);
    let mut boot = w
        .interp
        .as_mut()
        .unwrap()
        .new_shared_process(&mut w.heap)
        .unwrap();
    // Re-read the handles: creating the process allocated (and collected under GC stress).
    let share = w.oop(share_h);
    let receiver = w.oop(receiver_h);
    assert_eq!(
        boot.authority.home_tag(),
        Tag(mt_core::layout::IMAGE_SHARED_TAG)
    );
    w.interp
        .as_mut()
        .unwrap()
        .start_send(&mut w.heap, &mut boot, receiver, share, &[])
        .unwrap();
    let step = w.interp.as_mut().unwrap().run(&mut w.heap, &mut boot);
    assert_eq!(step, Step::Done(Oop::small_integer(5).unwrap()));
    w.interp().park(boot);
    let shared_binding = w.global_binding("Shared");
    let shared_oop = w.oop(shared_binding);
    let object = w
        .heap
        .slot(shared_oop, mt_core::layout::global_binding::VALUE);
    assert_eq!(
        w.heap.tag(object),
        Tag(mt_core::layout::IMAGE_SHARED_TAG),
        "allocated in the shared region"
    );
    assert_eq!(
        int_of(w.eval("Script", "readShared")),
        5,
        "an ordinary process reads shared state without OwnershipError"
    );
    // A finished process is re-armed with a compiled method (the host's doit path).
    let run = w.run("Script", "readShared");
    assert_eq!(run.step, Step::Done(Oop::small_integer(5).unwrap()));
    let mut process = run.process;
    let script_class = w.oop(w.classes["Script"].class);
    let arith_h = w.intern("arith");
    let arith = w.oop(arith_h);
    let method = w
        .interp
        .as_ref()
        .unwrap()
        .lookup_method(&w.heap, script_class, arith)
        .unwrap()
        .unwrap();
    let receiver = w.oop(run.receiver);
    w.interp
        .as_mut()
        .unwrap()
        .continue_with(&w.heap, &mut process, receiver, method, &[])
        .unwrap();
    assert_eq!(
        w.interp.as_mut().unwrap().run(&mut w.heap, &mut process),
        Step::Done(Oop::small_integer(7).unwrap())
    );
    assert_eq!(
        process.state,
        ProcessState::Finished(Oop::small_integer(7).unwrap())
    );
}
