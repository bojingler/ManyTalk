//! The capture engine shared by safe-callable construction and boundary invocation (§6.8.3,
//! §6.8.6, §6.9.3; ADR-011 D.1): resolving a block's capture manifest against a capture plan,
//! reading the captured bindings under the creator's authority, validating them with the
//! boundary engine and recording them in a read-only template.
//!
//! The template is the flat `(scope level, slot index, value)` Array of
//! `mt_core::layout::safe_callable_template`; `SafeCallable` invocation builds a fresh private
//! environment from it on every call (`primitives::blocks::activate_safe_callable`), and an
//! independent child's entry activation is the same activation on a one-shot template: a fresh
//! environment per invocation (§6.8.2), invocation-private cells (F-34.3-037), no copying of
//! referents (F-34.3-038), reflection seeing only the imported bindings (F-34.3-041). Since slice
//! WS-K91 a repeatedly invoked callable whose template holds immutable bindings only
//! ([`ResolvedPlan::shares_environment`]) carries one read-only environment built with the
//! template, which every invocation runs in: a separate logical environment each, one physical
//! one (§6.8.2, §6.9.7; ADR-011 D.1's amendment).
//!
//! Snapshot capture is the only policy in M2; a plan that borrows or allocates fails with
//! [`PlanError::Borrowing`] / [`PlanError::Allocating`] (borrow and allocation requests are
//! accepted only by structured operations, §4.21.2), which the corpus reports as
//! `InvalidCapture`. A `CapturePlan`'s request facets are Arrays, empty
//! when absent (ADR-013 §2); `nil` and an empty Array request nothing. The corpus façades of
//! independent operations (`futureUnder:`, `Task execute:under:`, `asSafeCallableUnder:`,
//! `Generator on:under:`) already reject a plan with requests before calling a primitive
//! (`CapturePlan >> asIndependentPlan`); this check is the runtime's own.
//!
//! # For WS-A's `childCreate`
//!
//! The child-creation primitive calls [`resolve_plan`] and then
//! `build_template(interp, heap, process, closure, &plan, Recipient::Child(pid), false)`: the
//! same walk as safe-callable construction except that a lexical non-local return is **not**
//! rejected (`reject_nlr == false`, §6.8.8: a `^` executed in the child finds a dead home and
//! signals `CannotReturn` there, F-34.3-042). The `boundary_stand_in` of the skeleton is replaced
//! by this pair of functions; a [`PlanError`] becomes `InvalidCapture`, a
//! [`TemplateError::Boundary`] becomes `BoundaryViolation` (`Violation::describe` gives the
//! message text), and the returned [`BuiltTemplate`] holds the template, the capture names and
//! the validated receiver, all of which the caller must root (push on `Interpreter::scratch`)
//! before it allocates again.
//!
//! # Transactions (ADR-019 C.11)
//!
//! Safe-callable construction (`safeCallableCreate`) runs inside a transaction's attempt (C.8);
//! child creation and the structured operations are refused there (H.2). The template and its
//! names are fresh Arrays in the attempt's chunks, which a retry or an abort discards
//! (F-34.3-155), so their fill keeps `rt_set_slot`. The manifests, compiled blocks, capture plans
//! and a closure's runtime slots are read-only metadata, read with trusted loads; a captured
//! binding is a lexical cell of its creator's context, owner-only storage no other process shares
//! (C.3), whose plain load is what the attempt's mode itself does (C.1).

use mt_bytecode::layout::block;
use mt_core::layout::{block_closure, capture_manifest_object as cm, context, manifest_entry};
use mt_core::layout::{safe_callable_template, well_known_classes};
use mt_core::{Oop, Tag};
use mt_heap::Heap;
use mt_process::Process;

use crate::runtime::{rt_int, rt_set_slot, rt_slot, small};
use crate::{Interpreter, VmError};
use mt_authority::boundary::{self, Mode, Recipient, Violation};

/// The capture treatment of one binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    /// An immutable binding: copied after validation (§6.8.4).
    Immutable,
    /// A mutable cell named by the plan: its contents are read once, at creation (§6.8.6).
    Snapshot,
}

/// A manifest resolved against a plan: every binding the template will hold, in manifest order
/// (immutable bindings first, then the snapshotted cells). The name oops are valid until the
/// next allocation; [`build_template`] re-reads them from the manifest after it allocates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedPlan {
    /// `(name Symbol, scope level, slot index, policy)` per captured binding.
    pub entries: Vec<(Oop, u16, u16, Policy)>,
    /// The block or a nested block uses `self`, `super` or an instance variable: the receiver
    /// is an immutable binding like any other and is validated as one.
    pub references_self: bool,
    /// A lexical non-local return exists in the block or a nested block.
    pub has_nlr: bool,
    /// The answer plan that governs the child (§19.12.6; ADR-041 G), or `nil`: for the judgement of its
    /// arguments, before the first allocation, which may move it.
    pub answering: Oop,
    /// The plan asks the operation to supervise the child (§19.12.8; ADR-041 G): its creator
    /// answers its restart offers. Of a safe callable, which has no child, that is refused.
    pub supervised: bool,
}

impl ResolvedPlan {
    /// Whether every invocation of a callable over this plan's template may run in one shared,
    /// read-only environment built once (slice WS-K91; ADR-011 D.1's amendment): the template
    /// captures at least one binding and every capture is an immutable binding — no snapshotted
    /// cell, whose invocation-private copy an invocation may assign (§6.9.4, F-34.3-037,
    /// F-34.3-039).
    ///
    /// Why nothing then writes the environment: its slots are the outer slots the manifest names,
    /// and only `StoreOuterTemporary` of the block or a block nested in it stores into an outer
    /// slot. The verifier, which every compiled block the runtime runs has passed (ADR-005), admits
    /// no store into an argument or binding slot, own or outer, and a manifest lists exactly the
    /// outer slots the block and its nested blocks use, a `#mutableCell` exactly for a `var`
    /// temporary; the entries here are that manifest's. No program reaches the environment
    /// otherwise: no `Context` primitive answers an outer context, `instVarAt:` refuses
    /// runtime-protected objects, and a closure's outer context is always a frame's own context.
    /// Its identity is therefore unobservable, and one physical environment is the separate
    /// logical environments §6.8.2 and §6.9.7 ask for: an immutable binding reads the same in
    /// each (§6.8.4).
    pub fn shares_environment(&self) -> bool {
        !self.entries.is_empty()
            && self
                .entries
                .iter()
                .all(|&(.., policy)| policy == Policy::Immutable)
    }
}

/// Why a plan does not resolve (the corpus signals `InvalidCapture`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// A mutable cell the block (or a nested block, §6.8.3) uses is not named by the plan
    /// (F-34.3-036).
    MutableWithoutPolicy(Oop),
    /// A plan name that resolves to no binding of the manifest.
    UnknownName(Oop),
    /// A plan name that resolves to more than one binding.
    Conflicting(Oop),
    /// The plan borrows (M4).
    Borrowing,
    /// The plan allocates under a lease (M4).
    Allocating,
    /// A safe callable's plan brings an answer plan, which governs the child of an operation
    /// (§19.12.6; ADR-041 G).
    Answering,
    /// The plan's `answering` facet holds an object that the runtime did not make as an answer plan.
    NotAnAnswerPlan,
    /// A safe callable's plan asks to supervise the child of an operation (§19.12.8; ADR-041 G), or the
    /// plan's `supervised` facet holds no Boolean.
    Supervised,
    /// The plan is neither `nil`, an Array of Symbols nor a `CapturePlan`.
    NotAPlan,
    /// The block is not a closure over the runtime's code and context
    /// ([`Interpreter::is_runtime_closure`]; slice WS-K34): a `BlockClosure basicNew:` naming a
    /// `CompiledBlock basicNew:` would carry bytecodes nothing verified into a child or a safe
    /// callable (§28.3).
    NotARuntimeBlock,
    /// The plan names a mutable cell of a block that another process created: a snapshot would
    /// read the cell under an authority the running process does not have (§6.8.11: "only when
    /// the block has no mutable lexical cell").
    ForeignCell(Oop),
    /// The block lies in the fresh storage of an allocation lease that the running process has
    /// returned (§4.21.9): a settled descendant's, which the process may no longer evaluate either.
    ReturnedStorage,
}

impl PlanError {
    /// The well-known class of the signal: `OwnershipError` for a block that the process may not read
    /// any more, as its evaluation signals; `InvalidCapture` for all that is wrong with the block or its
    /// plan.
    pub fn signals(self) -> usize {
        match self {
            PlanError::ReturnedStorage => well_known_classes::OWNERSHIP_ERROR,
            _ => well_known_classes::INVALID_CAPTURE,
        }
    }
}

/// Why a template could not be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateError {
    /// `reject_nlr` was asked and the block has a lexical non-local return (§6.9.6).
    NonLocalReturn,
    /// A captured binding (or the receiver) may not cross to the recipient (§7): the violation
    /// and the capture that met it, for the message ([`boundary_failure_text`]).
    Boundary(Violation, Captured),
}

/// The capture a boundary refused. The oops are **not rooted**: the message is formatted
/// before anything is allocated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Captured {
    /// Lexical `self` — written, or reached through an instance variable or `super` — and the
    /// receiver it names.
    Receiver(Oop),
    /// An immutable binding: its name Symbol and its value.
    Binding {
        /// The binding's name Symbol.
        name: Oop,
        /// The value the binding holds.
        value: Oop,
    },
    /// An argument of the answer plan that governs the child (§6.8.9, §19.12.6).
    Answer {
        /// The Symbol of the restart whose argument it is.
        restart: Oop,
        /// The argument.
        value: Oop,
    },
}

/// The operation a capture failure is reported for: what the message starts with and which
/// remedy it names (slice A13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureSite {
    /// A future, a task or a generator (`childCreate`).
    Spawn,
    /// A task-scope fork.
    Fork,
    /// A collection or reduction callback.
    Callback,
    /// A safe callable (`safeCallableCreate`).
    SafeCallable,
}

impl CaptureSite {
    fn prefix(self) -> &'static str {
        match self {
            CaptureSite::Spawn => "the block cannot be spawned",
            CaptureSite::Fork => "the block cannot be forked",
            CaptureSite::Callback => "the callback cannot be invoked",
            CaptureSite::SafeCallable => "the block cannot become a safe callable",
        }
    }

    /// Whether the operation's plan may lend storage (§6.8.7).
    fn lends(self) -> bool {
        matches!(self, CaptureSite::Fork | CaptureSite::Callback)
    }
}

fn symbol_text(heap: &Heap, symbol: Oop) -> String {
    crate::runtime::rt_bytes(heap, symbol)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_else(|_| "?".to_string())
}

fn article(name: &str) -> &'static str {
    if name.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    }
}

/// The `InvalidCapture` text of a plan that does not resolve, naming the cell or plan name and
/// the fix (slice A13).
pub fn plan_failure_text(heap: &Heap, site: CaptureSite, error: PlanError) -> String {
    let prefix = site.prefix();
    match error {
        PlanError::MutableWithoutPolicy(name) => {
            let name = symbol_text(heap, name);
            format!(
                "{prefix}: it captures the var cell {name} without a snapshot; name it in the \
                 operation's under: plan (#({name})), or bind its value to a temporary before the \
                 block"
            )
        }
        PlanError::UnknownName(name) => format!(
            "{prefix}: the plan names {}, which the block does not capture",
            symbol_text(heap, name)
        ),
        PlanError::Conflicting(name) => format!(
            "{prefix}: the plan name {} resolves to more than one binding",
            symbol_text(heap, name)
        ),
        PlanError::Borrowing | PlanError::Allocating => {
            format!("{prefix}: borrow and allocation requests are for structured operations")
        }
        PlanError::Answering => {
            format!("{prefix}: an answer plan governs a child of an operation, and this is none")
        }
        PlanError::NotAnAnswerPlan => {
            format!("{prefix}: the plan answers with an object that is no answer plan")
        }
        PlanError::Supervised => {
            format!("{prefix}: only the child of an operation is supervised, or is not")
        }
        PlanError::NotAPlan => {
            format!("{prefix}: the plan is neither nil, an Array of Symbols nor a CapturePlan")
        }
        PlanError::NotARuntimeBlock => {
            format!("{prefix}: the block is not a closure the runtime made over compiled code")
        }
        PlanError::ForeignCell(name) => format!(
            "{prefix}: another process created the block, and it captures the var cell {}, which \
             only that process may read",
            symbol_text(heap, name)
        ),
        PlanError::ReturnedStorage => format!(
            "{prefix}: it lies in the fresh storage of an allocation lease this process has returned \
             (§4.21.9)"
        ),
    }
}

/// The `BoundaryViolation` (or, for a safe callable, `InvalidCapture`) text of a capture that
/// may not cross: which capture, its class, why, and — for owned storage — what to write
/// instead (slice A13).
pub fn boundary_failure_text(
    interp: &Interpreter,
    heap: &Heap,
    site: CaptureSite,
    violation: Violation,
    captured: Captured,
) -> String {
    let (subject, value, receiver) = match captured {
        Captured::Receiver(r) => ("self".to_string(), r, true),
        Captured::Binding { name, value } => (symbol_text(heap, name), value, false),
        Captured::Answer { restart, value } => {
            let class = interp.class_name_of(heap, value);
            return format!(
                "{}: its answer plan chooses {} with {} {class}, which may not enter: {}",
                site.prefix(),
                symbol_text(heap, restart),
                article(&class),
                violation.describe()
            );
        }
    };
    let class = interp.class_name_of(heap, value);
    let owned = matches!(
        violation,
        Violation::ProcessOwned { .. } | Violation::ActorOwned
    );
    let hint = match (owned, receiver, site.lends()) {
        (false, _, _) => String::new(),
        (true, true, false) => format!(
            "; bind the values the block needs to temporaries before it, or make {class} an \
             actor and send it requests (inside a turn, capture Actor current rather than self)"
        ),
        (true, true, true) => "; bind the values the block needs to temporaries before the \
                               operation, or lend the receiver's state with an under: plan"
            .to_string(),
        (true, false, false) => {
            "; capture a value instead (a value object, a read-only copy)".to_string()
        }
        (true, false, true) => {
            "; capture a value instead (a value object, a read-only copy), or lend it with an \
             under: plan"
                .to_string()
        }
    };
    format!(
        "{}: it captures {subject} ({} {class}): {}{hint}",
        site.prefix(),
        article(&class),
        violation.describe()
    )
}

/// What [`build_template`] produced. The three oops are fresh or re-read and **not rooted**: the
/// caller pushes them on the scratch holder before its next allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltTemplate {
    /// The read-only `(level, index, value)` template Array (tag `VALUE`).
    pub template: Oop,
    /// The read-only Array of the captured binding names in template order (tag `VALUE`).
    pub names: Oop,
    /// The validated receiver, or `nil` when the block does not reference `self`.
    pub receiver: Oop,
}

/// Fields of the corpus value class `CapturePlan` (`#fields : [ #snapshotting, #borrowing,
/// #allocating, #snapshotKey, #requestKey, #answering, #supervised ]`; the two keys are the plan's
/// derived equality key, ADR-013, which the resolver does not read).
pub(crate) mod capture_plan {
    pub const SNAPSHOTTING: usize = 0;
    pub const BORROWING: usize = 1;
    pub const ALLOCATING: usize = 2;
    /// The `AnswerPlan` that governs the child, or `nil` (§19.12.6; ADR-041 G).
    pub const ANSWERING: usize = 5;
    /// Boolean: the creator supervises the child (§19.12.8).
    pub const SUPERVISED: usize = 6;
}

fn is_nil(interp: &Interpreter, oop: Oop) -> bool {
    oop.is_null() || oop == interp.nil
}

/// `(name, level, index)` of the entries in a manifest Array (none for `nil`).
pub(crate) fn manifest_entries(
    interp: &Interpreter,
    heap: &Heap,
    entries: Oop,
) -> Result<Vec<(Oop, u16, u16)>, VmError> {
    if is_nil(interp, entries) {
        return Ok(Vec::new());
    }
    (0..heap.len(entries))
        .map(|i| {
            let e = rt_slot(heap, entries, i)?;
            let name = rt_slot(heap, e, manifest_entry::NAME)?;
            let level = rt_int(heap, e, manifest_entry::LEVEL)?;
            let index = rt_int(heap, e, manifest_entry::INDEX)?;
            Ok((name, level as u16, index as u16))
        })
        .collect()
}

/// Whether a request facet of a `CapturePlan` (`borrowing`, `allocating`) holds a request:
/// `nil` and an empty Array hold none (ADR-013 §2: every facet is an Array, empty when
/// absent; `nil` is the M2 spelling); anything else is a request, which M2 rejects.
fn requests(interp: &Interpreter, heap: &Heap, facet: Oop) -> bool {
    !(is_nil(interp, facet) || (interp.is_array(heap, facet) && heap.len(facet) == 0))
}

/// The names of an Array of Symbols, or `None` when `plan` is not an Array.
fn names_of(interp: &Interpreter, heap: &Heap, plan: Oop) -> Result<Option<Vec<Oop>>, VmError> {
    if is_nil(interp, plan) {
        return Ok(Some(Vec::new()));
    }
    if !interp.is_array(heap, plan) {
        return Ok(None);
    }
    (0..heap.len(plan))
        .map(|i| rt_slot(heap, plan, i))
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

/// Resolves the manifest of `closure` (a `BlockClosure`) against `plan` — `nil`, an Array of
/// Symbols naming the cells to snapshot, or a `CapturePlan` value (ADR-011 D.1, §6.8.3, §6.9.3):
/// every mutable cell of the manifest must be named ([`PlanError::MutableWithoutPolicy`],
/// F-34.3-036), every plan name must resolve to exactly one binding
/// ([`PlanError::UnknownName`], [`PlanError::Conflicting`]), and a block with a mutable cell must be
/// `process`'s own ([`PlanError::ForeignCell`]) and no block may lie in the storage of a lease that
/// `process` has returned ([`PlanError::ReturnedStorage`]); unused source receivers and locals
/// are not in the manifest and are therefore never imported (F-34.3-035). `Err(VmError)` is a
/// broken layout; `Ok(Err(_))` a plan the corpus rejects with `InvalidCapture`.
///
/// `site` says who takes the plan. Borrow and allocation requests are for structured operations
/// (ADR-018 B.1, B.3 step 1; WS-F3.6), whose `crate::plans` resolves and validates them; the plan of
/// any other taker is refused here when it has one. An answer plan governs a child, so a safe
/// callable takes none (ADR-041 G).
pub fn resolve_plan(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    closure: Oop,
    plan: Oop,
    site: CaptureSite,
) -> Result<Result<ResolvedPlan, PlanError>, VmError> {
    let structured = site.lends();
    let mut answering = interp.nil;
    // Slice WS-K34: every capture — a child's, a structured operation's, a safe callable's —
    // takes a closure over the runtime's code and context alone.
    if !interp.is_runtime_closure(heap, closure) {
        return Ok(Err(PlanError::NotARuntimeBlock));
    }
    // §6.8.11: a block that another process created is found in storage, and the storage decides
    // (§4.21.9) before anything is read of it.
    let foreign = {
        let outer = rt_slot(heap, closure, block_closure::OUTER_CONTEXT)?;
        !process.object.is_null()
            && !is_nil(interp, outer)
            && rt_slot(heap, outer, context::PROCESS)? != process.object
    };
    if foreign && interp.in_returned_storage(heap, process, closure) {
        return Ok(Err(PlanError::ReturnedStorage));
    }
    let cb = rt_slot(heap, closure, block_closure::COMPILED_BLOCK)?;
    let mut has_nlr = rt_slot(heap, cb, block::CONTAINS_NLR)? == interp.true_object;
    let manifest = rt_slot(heap, cb, block::MANIFEST)?;
    let (immutable, mutable, references_self) = if is_nil(interp, manifest) {
        (Vec::new(), Vec::new(), false)
    } else {
        if heap.len(manifest) <= cm::HAS_NON_LOCAL_RETURN {
            return Err(VmError::Layout("CaptureManifest slots"));
        }
        has_nlr |= rt_slot(heap, manifest, cm::HAS_NON_LOCAL_RETURN)? == interp.true_object;
        (
            manifest_entries(
                interp,
                heap,
                rt_slot(heap, manifest, cm::IMMUTABLE_BINDINGS)?,
            )?,
            manifest_entries(interp, heap, rt_slot(heap, manifest, cm::MUTABLE_CELLS)?)?,
            rt_slot(heap, manifest, cm::REFERENCES_SELF)? == interp.true_object,
        )
    };
    // The plan: an Array of names, or a CapturePlan whose borrowing and allocating parts must
    // be empty (nil or an empty Array) in M2.
    let mut supervised = false;
    let plan_names = match names_of(interp, heap, plan)? {
        Some(names) => names,
        None => {
            let Some(plan_class) = interp.global_class(heap, "CapturePlan") else {
                return Ok(Err(PlanError::NotAPlan));
            };
            if heap.class_index_of(plan) != Some(plan_class)
                || !heap.format(plan).holds_oops()
                || heap.len(plan) <= capture_plan::SUPERVISED
            {
                return Ok(Err(PlanError::NotAPlan));
            }
            let flag = rt_slot(heap, plan, capture_plan::SUPERVISED)?;
            supervised = flag == interp.true_object();
            // Whatever is neither supervised nor plainly unsupervised is refused.
            if !(supervised || flag == interp.boolean(false))
                || (supervised && site == CaptureSite::SafeCallable)
            {
                return Ok(Err(PlanError::Supervised));
            }
            answering = rt_slot(heap, plan, capture_plan::ANSWERING)?;
            if !is_nil(interp, answering) {
                if site == CaptureSite::SafeCallable {
                    return Ok(Err(PlanError::Answering));
                }
                if crate::answer_plans::rows(interp, heap, answering).is_none() {
                    return Ok(Err(PlanError::NotAnAnswerPlan));
                }
            }
            if !structured && requests(interp, heap, rt_slot(heap, plan, capture_plan::BORROWING)?)
            {
                return Ok(Err(PlanError::Borrowing));
            }
            if !structured && requests(interp, heap, rt_slot(heap, plan, capture_plan::ALLOCATING)?)
            {
                return Ok(Err(PlanError::Allocating));
            }
            match names_of(
                interp,
                heap,
                rt_slot(heap, plan, capture_plan::SNAPSHOTTING)?,
            )? {
                Some(names) => names,
                None => return Ok(Err(PlanError::NotAPlan)),
            }
        }
    };
    for &(name, ..) in &mutable {
        if !plan_names.contains(&name) {
            return Ok(Err(PlanError::MutableWithoutPolicy(name)));
        }
    }
    // §6.8.11: the cells of a block found in storage stay its creator's.
    if foreign && let Some(&(name, ..)) = mutable.first() {
        return Ok(Err(PlanError::ForeignCell(name)));
    }
    for &name in &plan_names {
        let matches = immutable
            .iter()
            .chain(mutable.iter())
            .filter(|(n, ..)| *n == name)
            .count();
        match matches {
            0 => return Ok(Err(PlanError::UnknownName(name))),
            1 => {}
            _ => return Ok(Err(PlanError::Conflicting(name))),
        }
    }
    let entries = immutable
        .into_iter()
        .map(|(n, l, i)| (n, l, i, Policy::Immutable))
        .chain(
            mutable
                .into_iter()
                .map(|(n, l, i)| (n, l, i, Policy::Snapshot)),
        )
        .collect();
    Ok(Ok(ResolvedPlan {
        entries,
        references_self,
        has_nlr,
        answering,
        supervised,
    }))
}

/// The binding names of `closure`'s manifest in plan order (immutable bindings, then mutable
/// cells), read now — the callers re-read them after allocating.
fn entry_names(interp: &Interpreter, heap: &Heap, closure: Oop) -> Result<Vec<Oop>, VmError> {
    let cb = rt_slot(heap, closure, block_closure::COMPILED_BLOCK)?;
    let manifest = rt_slot(heap, cb, block::MANIFEST)?;
    if is_nil(interp, manifest) {
        return Ok(Vec::new());
    }
    let immutable = manifest_entries(
        interp,
        heap,
        rt_slot(heap, manifest, cm::IMMUTABLE_BINDINGS)?,
    )?;
    let mutable = manifest_entries(interp, heap, rt_slot(heap, manifest, cm::MUTABLE_CELLS)?)?;
    Ok(immutable
        .into_iter()
        .chain(mutable)
        .map(|(name, ..)| name)
        .collect())
}

/// What the code of a closure, and of the blocks nested in it, uses of its environment (§6.8.3): the
/// facts of its capture manifest that carrying the closure to another activation needs.
#[derive(Debug, Default)]
pub struct Captures {
    /// Each captured outer binding: the lexical level of its context, 1 for the closure's own outer
    /// context, and its index among the context's named slots.
    pub bindings: Vec<(u16, u16)>,
    /// Whether `self`, `super` or an instance variable occurs.
    pub uses_receiver: bool,
}

/// The [`Captures`] of `closure`, a closure the runtime made; none without a manifest. Unlike
/// [`resolve_plan`] it asks for no policy: the closure stays in its process (§18.5).
pub fn captures(interp: &Interpreter, heap: &Heap, closure: Oop) -> Result<Captures, VmError> {
    let cb = rt_slot(heap, closure, block_closure::COMPILED_BLOCK)?;
    let manifest = rt_slot(heap, cb, block::MANIFEST)?;
    if is_nil(interp, manifest) {
        return Ok(Captures::default());
    }
    let mut bindings = Vec::new();
    for part in [cm::IMMUTABLE_BINDINGS, cm::MUTABLE_CELLS] {
        let entries = manifest_entries(interp, heap, rt_slot(heap, manifest, part)?)?;
        bindings.extend(entries.into_iter().map(|(_, level, index)| (level, index)));
    }
    Ok(Captures {
        bindings,
        uses_receiver: rt_slot(heap, manifest, cm::REFERENCES_SELF)? == interp.true_object,
    })
}

/// The current contents of the outer binding `level`/`index` of `closure` (a snapshot read under
/// the creator's authority, §6.8.6; a clean closure's captured value, `blockCleanParts`).
pub(crate) fn captured_value(
    interp: &Interpreter,
    heap: &Heap,
    closure: Oop,
    level: u16,
    index: u16,
) -> Result<Oop, VmError> {
    let (ctx, slot) = captured_place(interp, heap, closure, level, index)?;
    rt_slot(heap, ctx, slot)
}

/// Where the outer binding `level`/`index` of `closure` lives: a context and its slot.
pub(crate) fn captured_place(
    interp: &Interpreter,
    heap: &Heap,
    closure: Oop,
    level: u16,
    index: u16,
) -> Result<(Oop, usize), VmError> {
    let mut ctx = rt_slot(heap, closure, block_closure::OUTER_CONTEXT)?;
    for _ in 1..level {
        if is_nil(interp, ctx) {
            return Err(VmError::Layout("captured binding beyond the context chain"));
        }
        ctx = rt_slot(heap, ctx, context::OUTER)?;
    }
    if is_nil(interp, ctx) {
        return Err(VmError::Layout("captured binding without a context"));
    }
    Ok((ctx, context::NAMED_SLOTS + index as usize))
}

/// The boundary engine's verdict on `value`, shared with `recipient` (§7, §6.9.4).
pub(crate) fn admissible(
    interp: &Interpreter,
    heap: &Heap,
    value: Oop,
    recipient: Recipient,
) -> Result<(), Violation> {
    boundary::validate(
        heap,
        &interp.authority,
        value,
        recipient,
        Mode::RepeatedSharing,
    )
    .verdict
}

/// A structured recipient's verdict on one captured value (ADR-018 B.4; WS-F3.6): the caller's
/// `validate_structured` with the coverage of the footprints the accepted plan grants.
pub type StructuredVerdict<'a> = &'a dyn Fn(&Interpreter, &Heap, Oop) -> Result<(), Violation>;

/// The boundary rule a template's captures are judged by.
#[derive(Clone, Copy)]
enum Judge<'a> {
    /// An ordinary recipient (`childCreate`, safe callables).
    Recipient(Recipient),
    /// A structured child or a collection's invocations (ADR-018 B.4, E.3, F.2).
    Structured(StructuredVerdict<'a>),
}

fn judged(interp: &Interpreter, heap: &Heap, value: Oop, judge: Judge) -> Result<(), Violation> {
    match judge {
        Judge::Recipient(recipient) => admissible(interp, heap, value, recipient),
        Judge::Structured(verdict) => verdict(interp, heap, value),
    }
}

/// Reads every binding of `plan` from `closure`'s context chain, validates it (and the receiver,
/// when the block references `self`) with the boundary engine for `recipient`, and records
/// `(level, index, value)` in a read-only template together with the names (ADR-011 D.1).
/// With `reject_nlr` a lexical non-local return fails construction before anything is
/// allocated (§6.9.6); without it the child meets `CannotReturn` when the `^` runs (§6.8.8).
/// Nothing is allocated before every validation has passed, so a rejection leaves no handle.
pub fn build_template(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    closure: Oop,
    plan: &ResolvedPlan,
    recipient: Recipient,
    reject_nlr: bool,
) -> Result<Result<BuiltTemplate, TemplateError>, VmError> {
    build_judged(
        interp,
        heap,
        process,
        closure,
        plan,
        Judge::Recipient(recipient),
        reject_nlr,
    )
}

/// [`build_template`] for a structured child (ADR-018 B.4, E.3, F.2): the receiver and every
/// captured binding are judged by `verdict` — `mt_authority::boundary::validate_structured`
/// for a fork's pid, or for a collection's common template, built once for every invocation,
/// for each invocation (the caller's) — and a lexical non-local return is admitted: executed in
/// the child it finds no home and signals `CannotReturn`, a child failure (§11.5, §6.8.8). The
/// verdict's coverage is what the accepted plan grants (WS-F3.6): a captured reference into one
/// of those footprints passes (B.4, §6.8.7); its oops must be current (every verdict precedes
/// the first allocation).
pub fn build_template_structured(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    closure: Oop,
    plan: &ResolvedPlan,
    verdict: StructuredVerdict<'_>,
) -> Result<Result<BuiltTemplate, TemplateError>, VmError> {
    build_judged(
        interp,
        heap,
        process,
        closure,
        plan,
        Judge::Structured(verdict),
        false,
    )
}

fn build_judged(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    closure: Oop,
    plan: &ResolvedPlan,
    judge: Judge,
    reject_nlr: bool,
) -> Result<Result<BuiltTemplate, TemplateError>, VmError> {
    if reject_nlr && plan.has_nlr {
        return Ok(Err(TemplateError::NonLocalReturn));
    }
    let receiver = if plan.references_self {
        let r = rt_slot(heap, closure, block_closure::RECEIVER)?;
        if let Err(v) = judged(interp, heap, r, judge) {
            return Ok(Err(TemplateError::Boundary(v, Captured::Receiver(r))));
        }
        r
    } else {
        interp.nil
    };
    for &(name, level, index, _) in &plan.entries {
        let value = captured_value(interp, heap, closure, level, index)?;
        if let Err(v) = judged(interp, heap, value, judge) {
            return Ok(Err(TemplateError::Boundary(
                v,
                Captured::Binding { name, value },
            )));
        }
    }
    // §6.8.9, §19.12.6: the arguments of the answer plan enter with it, as captures do.
    for (restart, value) in crate::answer_plans::arguments(interp, heap, plan.answering) {
        if let Err(v) = judged(interp, heap, value, judge) {
            return Ok(Err(TemplateError::Boundary(
                v,
                Captured::Answer { restart, value },
            )));
        }
    }
    let mark = interp.scratch.len();
    interp.scratch.push(closure);
    interp.scratch.push(receiver);
    // Runtime structures of the callable or child (ADR-018 C.2): in the home region whatever
    // allocation domain is selected.
    let template = interp.new_runtime_array(
        heap,
        process,
        plan.entries.len() * safe_callable_template::STRIDE,
    )?;
    interp.scratch.push(template);
    let names = interp.new_runtime_array(heap, process, plan.entries.len())?;
    interp.scratch.push(names);
    // Nothing allocates below: the oops read from scratch stay current. The name Symbols of
    // `plan.entries` were read before the allocations, so they are re-read from the manifest
    // (the collector may have moved them); the order is the plan's (immutable, then mutable).
    let (closure, receiver, template, names) = (
        interp.scratch[mark],
        interp.scratch[mark + 1],
        interp.scratch[mark + 2],
        interp.scratch[mark + 3],
    );
    let current_names = entry_names(interp, heap, closure)?;
    if current_names.len() != plan.entries.len() {
        interp.scratch.truncate(mark);
        return Err(VmError::Layout(
            "capture manifest changed under construction",
        ));
    }
    for (k, &(_, level, index, _)) in plan.entries.iter().enumerate() {
        let value = captured_value(interp, heap, closure, level, index)?;
        let base = k * safe_callable_template::STRIDE;
        rt_set_slot(heap, template, base, small(i64::from(level)))?;
        rt_set_slot(heap, template, base + 1, small(i64::from(index)))?;
        rt_set_slot(heap, template, base + 2, value)?;
        rt_set_slot(heap, names, k, current_names[k])?;
    }
    interp.scratch.truncate(mark);
    // The template and its names are immutable (§6.9.4): read-only identity arrays.
    heap.set_tag(template, Tag::VALUE);
    heap.set_tag(names, Tag::VALUE);
    Ok(Ok(BuiltTemplate {
        template,
        names,
        receiver,
    }))
}
