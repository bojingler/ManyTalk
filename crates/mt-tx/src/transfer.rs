//! The body of [`mt_interp::TxHooks`]'s `extract` (§18.5, §§19.3–19.5; ADR-040 F.1, F.2): what the
//! completion of a handler carries out of the transactions and layers that the handler has
//! entered.
//!
//! It runs once, at the send, before anything unwinds, and relative to every scope the transfer
//! leaves. What it answers is final: no reference leads to it but the transfer's, so no cleanup
//! on the way sees or changes it, and nothing is left to allocate after the rollback (F.3).
//!
//! | What is met | Becomes |
//! |---|---|
//! | An immediate, or an object that no abandoned scope allocated | Itself (§19.4) |
//! | A completed value that one allocated | A copy of its class and representation, each component once (§19.3) |
//! | An ordinary block that one allocated: an operand, or held by a binding of such a block, or its receiver | A block of the same code, rebuilt (F.2) |
//! | Anything else: another identity object that one allocated, a value that holds a block of one | Refused (§19.5) |
//!
//! **A block** is its code, its receiver and the activations it closes over (§6.8.1). The `Context` of
//! an activation entered outside every abandoned scope lies outside them too (ADR-019 C.3, ADR-020
//! B.2), and it stays: the bindings are the same, with what the rollback leaves in them, and so is the
//! home of a `^`. The context of one entered inside is discarded, and a new one takes its place. It
//! has the slots that the capture manifests name (§6.8.3), carried as an operand is, and `nil` in the
//! others. It denotes the same activation, which is over after the transfer, so a `^` to it signals
//! `CannotReturn` (§5.4). The receiver comes along where the block uses it.
//!
//! All operands of a transfer have one plan, in which each object occurs once: blocks that share a
//! binding share the rebuilt one, and a block that refers to itself does so again.
//!
//! No limit of a failure description applies: an operand is carried whole or not at all, and a
//! shortage of storage is an ordinary allocation failure at the send (§27.6).

use std::collections::HashMap;

use mt_core::layout::{block_closure, context, well_known_classes};
use mt_core::{AllocationClass, Branch, FaultOperation, Format, InjectionPoint, Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Abandoned, AllocFault, Interpreter, VmError, capture};
use mt_process::Process;

/// What a slot of a rebuilt closure or context, or an operand, holds in the end.
#[derive(Clone, Copy, Debug)]
enum Link {
    /// `nil`: a slot that nothing carried uses.
    Nil,
    /// What the original holds: no abandoned scope allocated it.
    Same,
    /// What takes the place of the object at this position of the plan.
    New(usize),
}

/// The slots of a value that hold another value of the plan: `(slot, that value's position)`.
type Parts = Vec<(usize, usize)>;

/// How the object at a position of the plan is made again.
enum Node {
    /// A completed value.
    Value(Parts),
    /// A closure.
    Block { outer: Link, receiver: Link },
    /// The context of an activation entered inside an abandoned scope, with its named slots.
    Context {
        outer: Link,
        home: Link,
        receiver: Link,
        named: Vec<Link>,
    },
}

/// The discarded objects that the operands carry, each once, a value after its components.
#[derive(Default)]
struct Plan {
    originals: Vec<Oop>,
    nodes: Vec<Node>,
    operands: Vec<Link>,
}

/// Why a plan was not made.
enum Stop {
    /// A discarded object that cannot leave the scopes.
    Refused,
    /// The layout is not the runtime's.
    Fault(VmError),
}

impl From<VmError> for Stop {
    fn from(error: VmError) -> Stop {
        Stop::Fault(error)
    }
}

/// Makes a [`Plan`]. It allocates no object, so every oop it reads stays valid, and it does not
/// recurse: values and chains of blocks are as deep as the program made them.
struct Planner<'a> {
    interp: &'a Interpreter,
    heap: &'a Heap,
    abandoned: Abandoned,
    plan: Plan,
    /// The plan's position of an original, by its address.
    positions: HashMap<u64, usize>,
    /// The closures and contexts whose links are not made yet.
    pending: Vec<usize>,
}

impl Planner<'_> {
    fn plan(mut self, operands: &[Oop]) -> Result<Plan, Stop> {
        for &operand in operands {
            let link = self.link(operand)?;
            self.plan.operands.push(link);
        }
        while let Some(position) = self.pending.pop() {
            match self.plan.nodes[position] {
                Node::Block { .. } => self.block(position)?,
                Node::Context { .. } => self.context(position)?,
                Node::Value(_) => {}
            }
        }
        Ok(self.plan)
    }

    fn push(&mut self, original: Oop, node: Node) -> usize {
        let position = self.plan.nodes.len();
        self.positions.insert(original.raw(), position);
        self.plan.originals.push(original);
        self.plan.nodes.push(node);
        position
    }

    /// The link to `oop`, an operand, a receiver or the contents of a binding.
    fn link(&mut self, oop: Oop) -> Result<Link, Stop> {
        if !self.abandoned.discards(self.heap, oop) {
            return Ok(Link::Same);
        }
        if let Some(&position) = self.positions.get(&oop.raw()) {
            return match self.plan.nodes[position] {
                // An activation that a carried block closes over: `thisContext` is no block's.
                Node::Context { .. } => Err(Stop::Refused),
                _ => Ok(Link::New(position)),
            };
        }
        if !self.interp.is_closure(self.heap, oop) {
            return self.value(oop).map(Link::New);
        }
        if !self.interp.is_runtime_closure(self.heap, oop) {
            return Err(Stop::Refused);
        }
        let (outer, receiver) = (Link::Nil, Link::Nil);
        let position = self.push(oop, Node::Block { outer, receiver });
        self.pending.push(position);
        Ok(Link::New(position))
    }

    /// Adds the discarded object `value` with its components and answers its position; refuses it when
    /// one of the discarded ones is no completed value.
    fn value(&mut self, value: Oop) -> Result<usize, Stop> {
        // The values entered and not finished: the next slot to look at, the parts found.
        let mut open: Vec<(Oop, usize, Parts)> = Vec::new();
        let mut next = Some(value);
        loop {
            if let Some(oop) = next.take() {
                if self.heap.branch(oop) != Branch::Value || !self.heap.is_completed(oop) {
                    return Err(Stop::Refused);
                }
                open.push((oop, 0, Vec::new()));
            }
            let Some((value, slot, parts)) = open.last_mut() else {
                // The value entered first is finished last.
                return Ok(self.plan.nodes.len() - 1);
            };
            let slots = match self.heap.format(*value) {
                Format::Pointers => self.heap.len(*value),
                Format::Bytes | Format::Words => 0,
                _ => return Err(Stop::Refused),
            };
            while *slot < slots {
                let field = self.heap.slot(*value, *slot);
                match self.positions.get(&field.raw()) {
                    Some(&position) => match self.plan.nodes[position] {
                        Node::Value(_) => parts.push((*slot, position)),
                        // A value takes no block of the scope along, carried or not (§19.3).
                        _ => return Err(Stop::Refused),
                    },
                    // Looked at again once it is in the plan.
                    None if self.abandoned.discards(self.heap, field) => {
                        next = Some(field);
                        break;
                    }
                    None => {}
                }
                *slot += 1;
            }
            if next.is_none()
                && let Some((value, _, parts)) = open.pop()
            {
                self.push(value, Node::Value(parts));
            }
        }
    }

    /// Links the closure at `position`, and in the contexts it reaches the slots that it captures.
    fn block(&mut self, position: usize) -> Result<(), Stop> {
        let closure = self.plan.originals[position];
        self.survives(self.heap.slot(closure, block_closure::COMPILED_BLOCK))?;
        let captures = capture::captures(self.interp, self.heap, closure)?;
        let own = self.heap.slot(closure, block_closure::RECEIVER);
        let used = if captures.uses_receiver {
            self.link(own)?
        } else {
            Link::Nil
        };
        let first = self.heap.slot(closure, block_closure::OUTER_CONTEXT);
        self.plan.nodes[position] = Node::Block {
            outer: self.activation(first)?,
            receiver: used,
        };
        // An activation around a surviving one survives, with its bindings.
        let (mut ctx, mut level) = (first, 1u16);
        while self.abandoned.discards(self.heap, ctx) {
            let at = self.activation_position(ctx)?;
            for &(_, index) in captures.bindings.iter().filter(|(l, _)| *l == level) {
                self.binding(at, ctx, index as usize)?;
            }
            // The receiver of a block is that of the method around it, and so is its contexts'.
            if captures.uses_receiver
                && self.heap.slot(ctx, context::RECEIVER) == own
                && let Node::Context { receiver, .. } = &mut self.plan.nodes[at]
            {
                *receiver = used;
            }
            ctx = self.heap.slot(ctx, context::OUTER);
            level += 1;
        }
        let ended = ctx.is_null() || ctx == self.interp.nil();
        if ended && captures.bindings.iter().any(|&(l, _)| l >= level) {
            return Err(VmError::Layout("captured binding beyond the context chain").into());
        }
        Ok(())
    }

    /// Carries the named slot `index` of `ctx`, the context at the plan's position `at`.
    fn binding(&mut self, at: usize, ctx: Oop, index: usize) -> Result<(), Stop> {
        let missing = VmError::Layout("captured binding beyond its context");
        match &self.plan.nodes[at] {
            Node::Context { named, .. } => match named.get(index) {
                Some(Link::Nil) => {}
                Some(_) => return Ok(()),
                None => return Err(missing.into()),
            },
            _ => return Err(missing.into()),
        }
        let link = self.link(self.heap.slot(ctx, context::NAMED_SLOTS + index))?;
        if let Node::Context { named, .. } = &mut self.plan.nodes[at] {
            named[index] = link;
        }
        Ok(())
    }

    /// Links the context at `position` to the activations around it.
    fn context(&mut self, position: usize) -> Result<(), Stop> {
        let ctx = self.plan.originals[position];
        self.survives(self.heap.slot(ctx, context::CODE))?;
        let around = self.activation(self.heap.slot(ctx, context::OUTER))?;
        let returned = self.activation(self.heap.slot(ctx, context::HOME))?;
        if let Node::Context { outer, home, .. } = &mut self.plan.nodes[position] {
            (*outer, *home) = (around, returned);
        }
        Ok(())
    }

    /// The link to `ctx`, a context that a closure or a context names as its outer one or its home.
    fn activation(&mut self, ctx: Oop) -> Result<Link, Stop> {
        if self.abandoned.discards(self.heap, ctx) {
            self.activation_position(ctx).map(Link::New)
        } else {
            Ok(Link::Same)
        }
    }

    /// The position of the discarded context `ctx`, added with no slot carried yet.
    fn activation_position(&mut self, ctx: Oop) -> Result<usize, Stop> {
        if let Some(&position) = self.positions.get(&ctx.raw()) {
            return Ok(position);
        }
        let is_context =
            self.interp
                .is_instance_of_well_known(self.heap, ctx, well_known_classes::CONTEXT);
        let named = self.heap.len(ctx).checked_sub(context::NAMED_SLOTS);
        let (true, Some(named)) = (is_context, named) else {
            return Err(VmError::Layout("an activation that is no context").into());
        };
        let node = Node::Context {
            outer: Link::Nil,
            home: Link::Nil,
            receiver: Link::Nil,
            named: vec![Link::Nil; named],
        };
        let position = self.push(ctx, node);
        self.pending.push(position);
        Ok(position)
    }

    /// Refuses what a scope discards though the runtime carries it as it is: code made there.
    fn survives(&self, oop: Oop) -> Result<(), Stop> {
        if self.abandoned.discards(self.heap, oop) {
            return Err(Stop::Refused);
        }
        Ok(())
    }
}

/// [`mt_interp::TxHooks`]'s `extract`: `operands` as they may leave the scopes `abandoned`, or
/// `false`, and nothing has happened.
pub fn extract(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    operands: &mut [Oop],
    abandoned: Abandoned,
) -> Result<bool, VmError> {
    let planner = Planner {
        interp,
        heap,
        abandoned,
        plan: Plan::default(),
        positions: HashMap::new(),
        pending: Vec::new(),
    };
    let plan = match planner.plan(operands) {
        Ok(plan) => plan,
        Err(Stop::Refused) => return Ok(false),
        Err(Stop::Fault(error)) => return Err(error),
    };
    if plan.nodes.is_empty() {
        return Ok(true);
    }
    // The operands, the originals and then what takes their place, rooted across the allocations.
    let mark = interp.pinned().len();
    interp.pinned().extend_from_slice(operands);
    let originals = interp.pinned().len();
    interp.pinned().extend_from_slice(&plan.originals);
    let copies = interp.pinned().len();
    let made = plan.nodes.iter().enumerate().try_for_each(|(i, node)| {
        let original = originals + i;
        let copy = match node {
            Node::Value(parts) => {
                copy_value(interp, heap, process, abandoned, original, parts, copies)?
            }
            Node::Block { .. } => {
                let tag = interp.runtime_tag(process)?;
                allocate_like(interp, heap, process, abandoned, original, tag)?
            }
            Node::Context { .. } => {
                allocate_like(interp, heap, process, abandoned, original, Tag::RUNTIME)?
            }
        };
        interp.pinned().push(copy);
        Ok::<(), VmError>(())
    });
    if made.is_ok() {
        // Nothing allocates below, and blocks and contexts refer to one another in cycles.
        for (i, node) in plan.nodes.iter().enumerate() {
            fill(interp, heap, node, originals + i, copies + i, copies);
        }
        for (i, (operand, link)) in operands.iter_mut().zip(&plan.operands).enumerate() {
            *operand = resolve(interp, *link, interp.pinned_roots()[mark + i], copies);
        }
    }
    interp.pinned().truncate(mark);
    made.map(|()| true)
}

/// What a slot with `link` holds where the original held `old`.
fn resolve(interp: &Interpreter, link: Link, old: Oop, copies: usize) -> Oop {
    match link {
        Link::Nil => interp.nil(),
        Link::Same => old,
        Link::New(position) => interp.pinned_roots()[copies + position],
    }
}

/// Allocates `request` in the domain that will receive it: the chunks of the scope that goes on, or
/// outside the attempt. A shortage, or one that the fault hook injects ([`FaultOperation`]'s
/// `TransferExtract`), is the ordinary failure of the send.
fn allocate(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    abandoned: Abandoned,
    request: AllocRequest,
) -> Result<Oop, VmError> {
    interp
        .ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Application,
            FaultOperation::TransferExtract,
        )
        .map_err(|_| AllocFault::HeapExhausted)?;
    match abandoned.receiving {
        Some(label) => interp.alloc_in_enclosing_label(heap, process, request, label),
        None => interp.alloc(heap, process, request.outside_attempt()),
    }
}

/// A closure or a context of the class and the length of the one pinned at `original`, not filled:
/// an object the runtime creates for the execution itself, as the original was.
fn allocate_like(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    abandoned: Abandoned,
    original: usize,
    tag: Tag,
) -> Result<Oop, VmError> {
    let original = interp.pinned_roots()[original];
    let request = AllocRequest::pointers(heap.class_index(original), heap.len(original))
        .with_tag(tag)
        .for_runtime();
    allocate(interp, heap, process, abandoned, request)
}

/// Fills the closure or the context pinned at `copy`, which takes the place of the one pinned at
/// `original`; a value is filled as it is copied. Allocates nothing. C.11 bookkeeping: nothing else
/// reaches the copy yet, and it outlives the scopes that hold the original.
fn fill(
    interp: &Interpreter,
    heap: &Heap,
    node: &Node,
    original: usize,
    copy: usize,
    copies: usize,
) {
    let (from, to) = (interp.pinned_roots()[original], interp.pinned_roots()[copy]);
    let put = |slot: usize, link: Link| {
        heap.set_slot(
            to,
            slot,
            resolve(interp, link, heap.slot(from, slot), copies),
        );
    };
    match node {
        Node::Value(_) => {}
        Node::Block { outer, receiver } => {
            put(block_closure::COMPILED_BLOCK, Link::Same);
            put(block_closure::OUTER_CONTEXT, *outer);
            put(block_closure::RECEIVER, *receiver);
        }
        Node::Context {
            outer,
            home,
            receiver,
            named,
        } => {
            // The activation keeps its process, code, frame and generation, by which a `^` finds that
            // it is over; who sent it and the closure it ran go with the scope.
            for slot in [
                context::PROCESS,
                context::CODE,
                context::PC,
                context::FRAME_ID,
                context::GENERATION,
            ] {
                put(slot, Link::Same);
            }
            put(context::SENDER, Link::Nil);
            put(context::CLOSURE, Link::Nil);
            put(context::OUTER, *outer);
            put(context::HOME, *home);
            put(context::RECEIVER, *receiver);
            for (i, link) in named.iter().enumerate() {
                put(context::NAMED_SLOTS + i, *link);
            }
            // The shared environment of a safe callable's invocations is read-only (§6.9.4).
            if heap.tag(from) != heap.tag(to) {
                heap.set_tag(to, heap.tag(from));
            }
        }
    }
}

/// A copy of the completed value pinned at `original` (§19.3: the exact class and representation, no
/// constructor and no accessor of the program, the completion's own checks), with the copies pinned
/// from `copies` on in the slots `parts` names.
fn copy_value(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    abandoned: Abandoned,
    original: usize,
    parts: &[(usize, usize)],
    copies: usize,
) -> Result<Oop, VmError> {
    let value = interp.pinned_roots()[original];
    let (format, len) = (heap.format(value), heap.len(value));
    let request = AllocRequest::new(heap.class_index(value), format, len)
        .in_branch(Branch::Value)
        .in_class(AllocationClass::Application)
        .with_tag(interp.runtime_tag(process)?)
        .for_runtime();
    let copy = allocate(interp, heap, process, abandoned, request)?;
    // Nothing allocates below. C.11 bookkeeping: the copy outlives the scopes that hold the
    // original, and nothing else reaches it yet.
    let value = interp.pinned_roots()[original];
    match format {
        Format::Bytes => {
            let bytes = heap.bytes(value).to_vec();
            heap.set_bytes(copy, &bytes);
        }
        Format::Words => {
            for i in 0..len {
                let word = heap.word(value, i);
                heap.set_word(copy, i, word);
            }
        }
        _ => {
            for i in 0..len {
                let field = heap.slot(value, i);
                heap.set_slot(copy, i, field);
            }
            for &(slot, part) in parts {
                let part = interp.pinned_roots()[copies + part];
                heap.set_slot(copy, slot, part);
            }
        }
    }
    interp
        .complete_value(heap, copy)
        .map_err(|_| VmError::Layout("the completion of an extracted value"))?;
    Ok(copy)
}
