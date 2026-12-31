//! Initialization rules (§4.9.3–4.9.5, §6.4; ADR-021 F.1's amendment): the evaluation of the rule
//! of a write-once or a process-local binding, and what a write-once rule may do.
//!
//! `WriteOnce` and `ProcessLocal` (`corpus/`) evaluate their rules through the primitives here.
//! Each pushes a `mt_process::NativeKind::RuleExtent` frame over its send and sends `value` to the
//! rule above it. The frame is what the text calls the evaluation in progress: a nested read finds it
//! and fails into its body, which signals `RecursiveInitialization` (§4.9.4), and whatever ends
//! the evaluation drops it — the rule's value, an exception, a retry, an abort, a cancellation.
//!
//! **Effects** (§4.9.5). A write-once rule may do what a transaction may do, whoever reads first.
//! Inside a transaction the attempt's effect gate says so already. Outside one the process is of
//! kind [`ProcessKind::Rule`] for the evaluation and runs in the mode [`InRule`]: `Plain`'s in
//! every respect but the gate (`Interpreter::rule_refuses`), so ordinary execution tests
//! nothing new. The gate asks the table's transaction class, not a list of its own; the few rows
//! an attempt admits and then refuses in part ask [`Process::rule_restricts`] themselves.
//!
//! What is not the rule's runs unrestricted ([`Process::rule_restricts`]): the handlers around
//! the read, and an `afterCommit:` block, which a transaction would run after its commit. A structured
//! child is part of every evaluation that was in progress when its scope or its operation began, whoever
//! creates it (§4.9.4), and is held to the rules that held the creator then
//! ([`Process::rules_in_progress`]).

use std::marker::PhantomData;

use mt_authority::Plain;
use mt_core::Oop;
use mt_heap::Heap;
use mt_process::{Process, ProcessKind, RuleScope};

use crate::primitives::{PrimCall, PrimResult, PrimitiveEntry, TxClass};
use crate::runtime::require;
use crate::transactions::Mode;
use crate::{Interpreter, Step, VmError};

type Out = Result<PrimResult, VmError>;

/// The mode of a write-once rule outside a transaction: `M`, which is `Plain` or its
/// `--low-latency` twin, with the gate of §4.9.5. Compiled code is `M`'s: it reaches every
/// primitive through the mode's send.
#[derive(Clone, Copy, Debug)]
pub struct InRule<M>(PhantomData<M>);

impl<M: Mode> Mode for InRule<M> {
    const IN_ATTEMPT: bool = false;
    const IN_RULE: bool = true;
    const JIT: Option<mt_jit::CodeMode> = M::JIT;
    type Store = M::Store;
    type Access<'a> = Plain;

    #[inline(always)]
    fn access(_: &mut Option<Box<mt_process::Attempt>>) -> Plain {
        Plain
    }
}

/// The rows that an attempt admits and whose function there refuses in part what it is asked:
/// inside a rule they run that function, which asks [`Process::rule_restricts`] where it would
/// ask for the attempt.
const PARTLY_REFUSED: [&str; 4] = [
    "processName",
    "processPriority",
    "processIsTerminated",
    "leaseTemporaryFootprints",
];

impl Interpreter {
    /// Whether the running write-once rule may not run the primitive `entry` (§4.9.5): what the
    /// effect gate refuses an attempt (ADR-019 H.1). `unhandledException` alone is let through:
    /// it ends the process of an `Error` no handler took, which has left the rule by then, and a
    /// refusal would signal another one for ever.
    #[inline(never)]
    pub(crate) fn rule_refuses(&self, process: &Process, entry: &PrimitiveEntry) -> bool {
        matches!(entry.tx, TxClass::Forbidden | TxClass::Staged)
            && entry.name != "unhandledException"
            && process.rule_restricts()
    }

    /// The function of `entry` during a write-once rule outside a transaction.
    #[inline(never)]
    pub(crate) fn rule_function(&self, entry: &PrimitiveEntry) -> crate::primitives::PrimFn {
        entry
            .fun_in_attempt
            .filter(|_| PARTLY_REFUSED.contains(&entry.name))
            .unwrap_or(entry.fun)
    }

    /// The step of a `mt_process::NativeKind::RuleExtent` frame at `index`, on top: the value above it is
    /// the send's answer — `nil` for an `afterCommit:` block — and the extent ends. Where the
    /// process's kind ends with it, the dispatch chooses the mode again.
    pub(crate) fn step_rule_extent(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        scope: RuleScope,
    ) -> Step {
        if process.stack.len() <= process.frames[index].operand_base() {
            return Step::Error(VmError::StackUnderflow);
        }
        let value = match (process.stack.pop(), scope) {
            (Some(value), RuleScope::WriteOnce | RuleScope::Local) => value,
            _ => self.nil,
        };
        let kind = process.kind;
        match self.return_from_top(heap, process, value) {
            Step::Continue if process.kind != kind => Step::ModeSwitch,
            step => step,
        }
    }

    /// Evaluates `rule` in an extent of `facility` over the primitive's receiver and arguments:
    /// `value` sent to it above the frame, whose step answers the rule's value.
    fn evaluate_rule(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        facility: Oop,
        scope: RuleScope,
        rule: Oop,
    ) -> Out {
        let value = require(self.selectors.value, "value")?;
        let kind = process.kind;
        process.begin_rule(facility, scope, call.arity);
        process.frames.last_mut().expect("just pushed").code = call.method(self);
        process.stack.push(rule);
        Ok(PrimResult::Control(
            match self.send(heap, process, value, 0, None) {
                Step::Continue if process.kind != kind => Step::ModeSwitch,
                step => step,
            },
        ))
    }

    /// `Transaction afterCommit:` outside an attempt during a write-once rule: a transaction
    /// would accept the block and run it unrestricted once it committed, so the rule's runs at
    /// once and unrestricted (§4.9.5: "rejected … exactly when a transaction … would reject it").
    /// `None` where no rule restricts the process, and the row fails into its body as ever.
    pub(crate) fn defer_in_rule(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
    ) -> Option<Out> {
        if process.kind != ProcessKind::Rule || call.arity != 1 || !process.rule_restricts() {
            return None;
        }
        let block = call.arg(process, 0);
        (self.block_arity(heap, block) == Some(0))
            .then(|| self.evaluate_rule(heap, process, call, Oop::NULL, RuleScope::Deferred, block))
    }
}

/// Evaluates the receiver's rule, the argument, unless an evaluation of it is in progress in the
/// process: then the read is a nested one (§4.9.4, §6.4) and the primitive fails into its body.
fn rule_value(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    scope: RuleScope,
) -> Out {
    let facility = call.receiver(process);
    if call.arity != 1 || !facility.is_reference() || process.evaluates(facility) {
        return Ok(PrimResult::Fail);
    }
    let rule = call.arg(process, 0);
    interp.evaluate_rule(heap, process, call, facility, scope, rule)
}

/// `WriteOnce >> valueOfRule: aSafeCallable` (`writeOnceRuleValue`; §4.9.4, §4.9.5).
pub fn prim_write_once_rule_value(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    rule_value(interp, heap, process, call, RuleScope::WriteOnce)
}

/// `ProcessLocal >> valueOfRule: aBlock` (`processLocalRuleValue`; §6.4).
pub fn prim_process_local_rule_value(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    rule_value(interp, heap, process, call, RuleScope::Local)
}

/// `Transaction class >> restrictsEffects` (`effectsRestricted`; §4.9.5): whether the running code
/// may only do what a transaction may do — inside a transaction, and in a write-once rule.
pub fn prim_effects_restricted(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let restricted = process.txn.is_some() || process.rule_restricts();
    Ok(PrimResult::Return(interp.boolean(restricted)))
}
