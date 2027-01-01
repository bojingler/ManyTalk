//! The actor diagnostics of §31.1 (ADR-017 F; F-34.3-117): `RuntimeDiagnostics actors`,
//! `RuntimeDiagnostics waitChains` and the actor terms of the executor's deadlock report.
//!
//! Wait-chain inspection is implementation diagnostics: it answers counts, pids, actor names and
//! the logical kind of every wait, never actor contents or a resumable context, and it resolves
//! nothing (§31.1). Known edges — a request to an actor, an independent child's future, a
//! transfer claim on a producer, mailbox capacity, a structured operation's first unsettled
//! member, and a waiting shared-storage access (ADR-019 I.4: to a holder of an ordinary grant
//! that suspends it, preferring one that waits itself, or to the earlier access it waits for when
//! it waits only for its turn) — are followed to the process the wait depends on; a wait the runtime
//! cannot follow (a service, a sleep, a checkpoint, a lease) is an edge marked unknown, where the
//! chain ends. A chain is a cycle when it returns to a process or an actor already on it: A's
//! turn waits for a request to B whose active turn waits for a request queued behind A's turn
//! (§15.9.1), or a waiting access's holder waits for the waiter's future. The computation reads
//! the scheduler, the ledger and the authority tables and allocates nothing on the heap, so the
//! parallel executor runs it inside a world stop.
//!
//! Inside a transaction's attempt (ADR-019 C.11, H.2): the primitives here are *diagnostic* — they
//! run and are not rolled back (§31) — and their trusted stores go only into the Arrays they
//! allocate, which lie in the attempt's chunks; the wait chains read a runtime-protected message's
//! selector. [`describe_actor_waits`] runs in the executor's deadlock report, outside attempts.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mt_authority::{AccessDependency, SharedTables};
use mt_core::layout::actor_message;
use mt_core::{ActorId, ChildIdx, Oop, Pid, Tag};
use mt_heap::Heap;
use mt_ledger::Ledger;
use mt_process::{Process, WaitReason};
use mt_sched::Scheduler;

use crate::primitives::{PrimCall, PrimResult};
use crate::runtime::{rt_bytes, rt_set_slot, rt_slot, small};
use crate::{Interpreter, VmError};

/// What the message a waiting process depends on is doing (ADR-017 F.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestState {
    /// Accepted and waiting behind the actor's active turn: it cannot start before that ends.
    Queued,
    /// Its turn is the actor's active turn.
    Active,
    /// Not accepted yet: the sender waits for mailbox capacity.
    Pending,
}

impl RequestState {
    /// The Symbol of the edge's `request` element.
    pub const fn symbol(self) -> &'static str {
        match self {
            RequestState::Queued => "queued",
            RequestState::Active => "active",
            RequestState::Pending => "pending",
        }
    }
}

/// One edge of a wait chain (ADR-017 F.2): a parked process and what it waits on.
#[derive(Clone, Copy, Debug)]
pub struct WaitEdge {
    /// The waiting process.
    pub pid: Pid,
    /// The actor whose turn the waiting process runs, if any.
    pub actor: Option<ActorId>,
    /// The logical kind of the wait ([`WaitReason::kind`]).
    pub kind: &'static str,
    /// For a request to an actor or mailbox capacity: what the awaited message is doing.
    pub request: Option<RequestState>,
    /// The actor the wait depends on, if any.
    pub target: Option<ActorId>,
    /// The process the wait depends on: the target actor's active turn, an independent child's
    /// process, a transfer producer.
    pub target_pid: Option<Pid>,
    /// Whether the runtime knows the dependency (§31.1: "known edges" apart from inferred or
    /// unknown ones).
    pub known: bool,
    /// The awaited request's selector (the deadlock report names it), or `Oop::NULL`.
    pub selector: Oop,
}

/// A chain of waits followed through known edges (ADR-017 F.2).
#[derive(Clone, Debug)]
pub struct WaitChain {
    /// The edges, from the first waiting process on.
    pub edges: Vec<WaitEdge>,
    /// Whether the chain returns to a process or an actor already on it.
    pub cycle: bool,
}

/// The edge of a parked process (no heap allocation; the ledger's locks and the tables' are taken
/// one at a time). `waiting` holds the parked processes' pids: a waiting access's edge goes to a
/// holder among them when it can, so that a chain goes on through it.
fn wait_edge(
    ledger: &Ledger,
    tables: &SharedTables,
    heap: &Heap,
    (pid, reason, actor): (Pid, WaitReason, Option<ActorId>),
    waiting: &HashSet<u64>,
) -> WaitEdge {
    let mut edge = WaitEdge {
        pid,
        actor,
        kind: reason.kind(),
        request: None,
        target: None,
        target_pid: None,
        known: false,
        selector: Oop::NULL,
    };
    match reason {
        WaitReason::Future(idx) => follow_child(ledger, heap, &mut edge, idx),
        WaitReason::Claim(endpoint) => {
            // A claim waits for the endpoint's producer: a child, or an actor's request turn
            // (a transfer reply, ADR-017 D.1).
            if let Some(producer) = ledger.with_endpoint(endpoint, |r| r.producer).flatten() {
                follow_child(ledger, heap, &mut edge, producer);
            }
        }
        WaitReason::Mailbox(target) => {
            edge.target = Some(target);
            edge.request = Some(RequestState::Pending);
            edge.target_pid = ledger
                .with_actor(target, |r| r.active.map(|a| a.pid))
                .flatten();
            edge.known = true;
        }
        // A join or a scope's exit waits for the scope's members: a known edge to the first one
        // that has not settled (ADR-018 J). `nextSettled` waits for any of them.
        WaitReason::Scope(scope) => {
            if let Some(member) = ledger.with_scope(scope, |r| r.awaited_member()).flatten() {
                edge.target_pid = Some(member);
                edge.known = true;
            }
        }
        // A waiting shared-storage access (ADR-019 I.4; §31): a known edge to a holder of an
        // ordinary grant that suspends it, or to the earlier access it waits for when it only
        // waits for its turn.
        WaitReason::Access(queue) => match tables.read().access_dependency(queue, pid) {
            AccessDependency::Holders(holders) => {
                edge.target_pid = holders
                    .iter()
                    .copied()
                    .find(|h| waiting.contains(&h.0))
                    .or_else(|| holders.first().copied());
                edge.known = edge.target_pid.is_some();
            }
            AccessDependency::Behind(head) => {
                edge.target_pid = Some(head);
                edge.known = true;
            }
            AccessDependency::Unknown => {}
        },
        // ADR-020 K.5 (slices WS-F4.1, WS-F4.2): a member waiting for its turn is followed to the
        // first unestablished position before it — a candidate's predecessor, runnable or waiting
        // itself, so a cycle through `#turn` is an application cycle. A head's predecessors are
        // established: it waits for its owner's establishment, an edge the owner's own `#scope`
        // edge already accounts for, and has none here.
        WaitReason::Turn(scope) => {
            let before = ledger
                .with_scope(scope, |r| {
                    let position = u32::try_from(pid.0.checked_sub(r.base_pid.0)?).ok()?;
                    r.first_unestablished_before(position)
                })
                .flatten();
            if let Some(member) = before {
                edge.target_pid = Some(member);
                edge.known = true;
            }
        }
        // ADR-022 H.1, N.1 (slice M8.0 declared the wait, WS-L1.1 parks on it): the
        // owner of a speculative attempt waits for its own attempt, which a helper runs or a
        // checkpoint holds — a known edge that ends the chain, never a cycle: the attempt is a
        // scheduler entry, not a process, and depends on nothing a chain could follow.
        WaitReason::Level0(_) => edge.known = true,
        // §16.8.2 (`crate::progress`): whom a transaction's pause holds back, or who waits for the
        // session's token, waits for the transaction that has it. Never a cycle: that one gives it
        // back before it waits for anybody outside its family. Without one the wake is on its way.
        WaitReason::Precedence => {
            edge.target_pid = tables.precedence().holder();
            edge.known = true;
        }
        // Whoever has a reference to a shared storage may change its cells (§4.14.3): a wait for
        // such a change names nobody.
        WaitReason::Change => {}
        // A lease return is followed from WS-A6 on (ADR-018 J), an offer wait to its supervising
        // process from ADR-041's stage R8 on.
        WaitReason::Lease(_)
        | WaitReason::Offer(_)
        | WaitReason::Checkpoint(_)
        | WaitReason::Service(_)
        | WaitReason::Sleep(_)
        | WaitReason::LowSpace => {}
    }
    edge
}

/// A wait on child record `idx`: a message to an actor (`Ledger::actor_of`), or an independent
/// child, whose producer is the process the wait depends on.
fn follow_child(ledger: &Ledger, heap: &Heap, edge: &mut WaitEdge, idx: ChildIdx) {
    if let Some(target) = ledger.actor_of(idx) {
        request_edge(ledger, heap, edge, target, idx);
    } else if let Some(producer) = ledger.producer_of(idx) {
        edge.target_pid = Some(producer);
        edge.known = true;
    }
}

/// The edge of a wait on message `idx` to actor `target`: its turn is the active one, or it is
/// queued behind the active turn.
fn request_edge(ledger: &Ledger, heap: &Heap, edge: &mut WaitEdge, target: ActorId, idx: ChildIdx) {
    edge.target = Some(target);
    edge.known = true;
    let found = ledger.with_actor(target, |r| {
        let active = r.active.map(|a| (a.idx, a.pid, a.message));
        let queued = r.queue.iter().find(|q| q.idx == idx).map(|q| q.message);
        (active, queued)
    });
    let Some((active, queued)) = found else {
        return;
    };
    let message = match (active, queued) {
        (Some((active_idx, pid, message)), _) if active_idx == idx => {
            edge.request = Some(RequestState::Active);
            edge.target_pid = Some(pid);
            Some(message)
        }
        (_, Some(message)) => {
            edge.request = Some(RequestState::Queued);
            edge.target_pid = active.map(|(_, pid, _)| pid);
            Some(message)
        }
        _ => None,
    };
    if let Some(message) = message {
        edge.selector = rt_slot(heap, message, actor_message::SELECTOR).unwrap_or(Oop::NULL);
    }
}

/// The wait chains of the parked processes (§31.1; ADR-017 F.2): one from every waiting process
/// no other waits on (a chain's head), then one through every cycle — each process on one
/// chain. Allocates nothing on the heap; under the parallel executor the caller stops the world
/// first, so the edges are one consistent snapshot. `tables` are the session's authority tables,
/// whose access queues and grants a waiting access's edge is read from (ADR-019 I.4).
pub fn wait_chains(
    ledger: &Ledger,
    sched: &Scheduler,
    tables: &SharedTables,
    heap: &Heap,
) -> Vec<WaitChain> {
    let parked = sched.wait_edges();
    let waiting: HashSet<u64> = parked.iter().map(|(pid, ..)| pid.0).collect();
    let edges: Vec<WaitEdge> = parked
        .into_iter()
        .map(|parked| wait_edge(ledger, tables, heap, parked, &waiting))
        .collect();
    let by_pid: HashMap<u64, usize> = edges
        .iter()
        .enumerate()
        .map(|(i, e)| (e.pid.0, i))
        .collect();
    let targeted: HashSet<u64> = edges
        .iter()
        .filter(|e| e.known)
        .filter_map(|e| e.target_pid)
        .map(|p| p.0)
        .collect();
    let walk = |start: usize, covered: &mut HashSet<u64>| -> WaitChain {
        let mut chain: Vec<WaitEdge> = Vec::new();
        let mut cycle = false;
        let mut at = Some(start);
        while let Some(i) = at {
            let edge = edges[i];
            if chain.iter().any(|e| e.pid == edge.pid) {
                cycle = true;
                break;
            }
            if !covered.insert(edge.pid.0) {
                // Joins a chain already reported: this one ends where it meets it.
                break;
            }
            let returns = edge.target.is_some_and(|target| {
                chain
                    .iter()
                    .chain(std::iter::once(&edge))
                    .any(|e| e.actor == Some(target))
            });
            chain.push(edge);
            if returns {
                cycle = true;
                break;
            }
            at = if edge.known {
                edge.target_pid.and_then(|p| by_pid.get(&p.0).copied())
            } else {
                None
            };
        }
        WaitChain {
            edges: chain,
            cycle,
        }
    };
    let mut covered: HashSet<u64> = HashSet::new();
    let mut chains = Vec::new();
    for (i, edge) in edges.iter().enumerate() {
        if !targeted.contains(&edge.pid.0) && !covered.contains(&edge.pid.0) {
            chains.push(walk(i, &mut covered));
        }
    }
    for (i, edge) in edges.iter().enumerate() {
        if !covered.contains(&edge.pid.0) {
            chains.push(walk(i, &mut covered));
        }
    }
    chains
}

/// What `process`, parked on [`WaitReason::Change`], waits for, in the words of the send that
/// parked it, which lies on its stack until it is issued again (`Processor awaitEventAfter: aCount
/// for: aSymbol of: aSharedReference`): "an element of a SharedQueue (its reference's identityHash
/// is 12345)", so that two processes at one queue can be told from two at two. Allocation-free on
/// the heap.
pub fn awaited_change(heap: &Heap, process: &Process) -> Option<String> {
    let &[.., words, reference] = process.stack.as_slice() else {
        return None;
    };
    let words = text(heap, words)?;
    Some(if reference.is_reference() {
        format!(
            "{words} (its reference's identityHash is {})",
            heap.ident_hash(reference)
        )
    } else {
        words
    })
}

/// The bytes of a String or Symbol `oop`, if it is one.
fn text(heap: &Heap, oop: Oop) -> Option<String> {
    if !oop.is_reference() {
        return None;
    }
    rt_bytes(heap, oop)
        .ok()
        .map(|b| String::from_utf8_lossy(b).into_owned())
}

/// The actor terms of a deadlock report (ADR-017 F.2): every chain that involves an actor, as
/// "actor 'A' (turn 12) waits for #ping to 'B' (active, turn 15); actor 'B' (turn 15) waits for
/// #pong to 'A' (queued behind turn 12) (cycle)". `None` when no chain does. Allocation-free.
pub fn describe_actor_waits(
    ledger: &Ledger,
    sched: &Scheduler,
    tables: &SharedTables,
    heap: &Heap,
) -> Option<String> {
    let name = |aid: ActorId| -> String {
        let found = ledger.with_actor(aid, |r| (r.name, r.reference));
        match found {
            Some((name, reference)) => match text(heap, name) {
                Some(name) => format!("'{name}'"),
                None if reference.is_reference() => format!(
                    "an unnamed actor (identity hash {})",
                    heap.ident_hash(reference)
                ),
                None => "an unnamed actor".to_owned(),
            },
            None => "an unknown actor".to_owned(),
        }
    };
    let selector = |edge: &WaitEdge| text(heap, edge.selector).unwrap_or_else(|| "?".to_owned());
    let turn =
        |pid: Option<Pid>| pid.map_or_else(|| "no turn".to_owned(), |p| format!("turn {}", p.0));
    let mut parts = Vec::new();
    for chain in wait_chains(ledger, sched, tables, heap) {
        if !chain
            .edges
            .iter()
            .any(|e| e.actor.is_some() || e.target.is_some())
        {
            continue;
        }
        let mut phrases = Vec::new();
        for edge in &chain.edges {
            let who = match edge.actor {
                Some(aid) => format!("actor {} (turn {})", name(aid), edge.pid.0),
                None => format!("process {}", edge.pid.0),
            };
            let what = match (edge.target, edge.request) {
                (Some(target), Some(RequestState::Active)) => format!(
                    "waits for #{} to {} (active, {})",
                    selector(edge),
                    name(target),
                    turn(edge.target_pid)
                ),
                (Some(target), Some(RequestState::Queued)) => format!(
                    "waits for #{} to {} (queued behind {})",
                    selector(edge),
                    name(target),
                    turn(edge.target_pid)
                ),
                (Some(target), Some(RequestState::Pending)) => format!(
                    "waits for mailbox capacity of {} ({})",
                    name(target),
                    turn(edge.target_pid)
                ),
                (Some(target), None) => format!("waits for a message to {}", name(target)),
                (None, _) if edge.known => format!(
                    "waits on a {} of process {}",
                    edge.kind,
                    edge.target_pid.map_or(0, |p| p.0)
                ),
                (None, _) => format!("waits on a {} (unknown edge)", edge.kind),
            };
            phrases.push(format!("{who} {what}"));
        }
        let mut part = phrases.join("; ");
        if chain.cycle {
            part.push_str(" (cycle)");
        }
        parts.push(part);
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

type Out = Result<PrimResult, VmError>;

/// A count as a SmallInteger, saturating.
fn count(n: u64) -> Oop {
    small(i64::try_from(n).unwrap_or(i64::from(i32::MAX)))
}

/// `RuntimeDiagnostics class >> actors` (§31.1; ADR-017 F.1, as amended in M4 slice 0): one
/// read-only record per actor whose record exists — accepting, closing, and terminated ones not
/// yet reclaimed — in spawn order: `{ name. state. activeTurn. queued. capacity.
/// pendingSenders. turns. failures. referenceHash }`: counts, pids and the identity hash of the
/// actor's reference, never contents nor a table index; `pendingSenders` counts the senders
/// waiting for capacity, those a slot was handed to included (B.5). Reclaimed actors are not
/// listed; `actorCounts` counts them. A record reclaimed while the rows are built is left out.
pub fn prim_actors_snapshot(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let ids = interp.ledger.actor_ids();
    let mark = interp.scratch.len();
    for aid in ids {
        let row = interp.new_array(heap, process, 9)?;
        // Read after the allocation: the record holds the current oops.
        let Some(fields) = interp.ledger.with_actor(aid, |r| {
            (
                r.state,
                r.name,
                r.active.map(|a| a.pid),
                r.queue.len() as u64,
                r.capacity,
                (r.pending.len() + r.handed.len()) as u64,
                r.turns,
                r.failures,
                r.reference,
            )
        }) else {
            continue;
        };
        let (state, name, active, queued, capacity, pending, turns, failures, reference) = fields;
        let state = interp.actor_symbol(heap, |s| s.state(state));
        let nil = interp.nil;
        rt_set_slot(heap, row, 0, if name.is_null() { nil } else { name })?;
        rt_set_slot(heap, row, 1, state)?;
        rt_set_slot(heap, row, 2, active.map_or(nil, |p| small(p.as_small())))?;
        rt_set_slot(heap, row, 3, count(queued))?;
        rt_set_slot(heap, row, 4, capacity.map_or(nil, |c| small(i64::from(c))))?;
        rt_set_slot(heap, row, 5, count(pending))?;
        rt_set_slot(heap, row, 6, count(turns))?;
        rt_set_slot(heap, row, 7, count(failures))?;
        let hash = if reference.is_reference() {
            small(i64::from(heap.ident_hash(reference)))
        } else {
            nil
        };
        rt_set_slot(heap, row, 8, hash)?;
        heap.set_tag(row, Tag::VALUE);
        interp.scratch.push(row);
    }
    // The rows ride in the scratch holder across the outer Array's allocation.
    let rows = interp.scratch.len() - mark;
    let outer = interp.new_array(heap, process, rows);
    let outer = match outer {
        Ok(outer) => outer,
        Err(error) => {
            interp.scratch.truncate(mark);
            return Err(error);
        }
    };
    for i in 0..rows {
        rt_set_slot(heap, outer, i, interp.scratch[mark + i])?;
    }
    interp.scratch.truncate(mark);
    heap.set_tag(outer, Tag::VALUE);
    Ok(PrimResult::Return(outer))
}

/// `RuntimeDiagnostics class >> actorCounts` (§31.1; ADR-017 F.1 as amended in M4 slice 0): a
/// read-only `{ existing. reclaimed. capacity }` — the actor records that exist now (the
/// records `actors` lists), the records reclaimed in this session, and the table's capacity,
/// the actors that may exist at once (`--ledger-actors`). Counts only.
pub fn prim_actor_counts(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let counts = interp.new_array(heap, process, 3)?;
    let ledger = &interp.ledger;
    rt_set_slot(heap, counts, 0, count(ledger.actor_count() as u64))?;
    rt_set_slot(heap, counts, 1, count(ledger.reclaimed_actors()))?;
    rt_set_slot(heap, counts, 2, count(u64::from(ledger.actor_capacity())))?;
    heap.set_tag(counts, Tag::VALUE);
    Ok(PrimResult::Return(counts))
}

/// `Actor class >> defaultMailboxCapacity` (Foundation §15.10, Companion §3.1; slice A14): the
/// published capacity of a mailbox spawned without a capacity declaration (`--mailbox-capacity`).
pub fn prim_default_mailbox_capacity(
    interp: &mut Interpreter,
    _heap: &mut Heap,
    _process: &mut Process,
    _: &PrimCall,
) -> Out {
    let capacity = interp.ledger.capacities().mailbox_default;
    Ok(PrimResult::Return(count(u64::from(capacity))))
}

/// `RuntimeDiagnostics class >> waitChains` (§31.1; ADR-017 F.2): the wait chains of the parked
/// processes, each `{ edges. cycle }` with `edges` an Array of `{ pid. actor. waitKind. request.
/// target. targetPid. known }` — names, pids, Symbols and Booleans, never contents. The chains
/// are computed inside a world stop (trivial in reference mode), then built.
pub fn prim_wait_chains(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let ledger = Arc::clone(&interp.ledger);
    let sched = Arc::clone(&interp.sched);
    let tables = Arc::clone(&interp.authority);
    let chains = {
        let stop = interp.stop_world(heap, process);
        wait_chains(&ledger, &sched, &tables, &stop)
    };
    let mark = interp.scratch.len();
    // The Symbols first (each an allocation, so a GC point), rooted in the scratch holder. The
    // actors' names are read from their records after every allocation (the collector updates
    // the records).
    let mut symbols: HashMap<&'static str, usize> = HashMap::new();
    for edge in chains.iter().flat_map(|c| c.edges.iter()) {
        for name in std::iter::once(edge.kind).chain(edge.request.map(RequestState::symbol)) {
            if !symbols.contains_key(name) {
                let symbol = interp.intern(heap, process, name.as_bytes())?;
                symbols.insert(name, interp.scratch.len());
                interp.scratch.push(symbol);
            }
        }
    }
    let outer = interp.new_array(heap, process, chains.len())?;
    let outer_slot = interp.scratch.len();
    interp.scratch.push(outer);
    for (c, chain) in chains.iter().enumerate() {
        let pair = interp.new_array(heap, process, 2)?;
        interp.scratch.push(pair);
        let edges = interp.new_array(heap, process, chain.edges.len())?;
        interp.scratch.push(edges);
        for (e, edge) in chain.edges.iter().enumerate() {
            let row = interp.new_array(heap, process, 7)?;
            let nil = interp.nil;
            let name_of = |aid: Option<ActorId>| {
                aid.and_then(|aid| ledger.with_actor(aid, |r| r.name))
                    .filter(|n| !n.is_null())
                    .unwrap_or(nil)
            };
            rt_set_slot(heap, row, 0, small(edge.pid.as_small()))?;
            rt_set_slot(heap, row, 1, name_of(edge.actor))?;
            rt_set_slot(heap, row, 2, interp.scratch[symbols[edge.kind]])?;
            let request = edge
                .request
                .map_or(nil, |r| interp.scratch[symbols[r.symbol()]]);
            rt_set_slot(heap, row, 3, request)?;
            rt_set_slot(heap, row, 4, name_of(edge.target))?;
            let target_pid = edge.target_pid.map_or(nil, |p| small(p.as_small()));
            rt_set_slot(heap, row, 5, target_pid)?;
            rt_set_slot(heap, row, 6, interp.boolean(edge.known))?;
            heap.set_tag(row, Tag::VALUE);
            let edges = interp.scratch[outer_slot + 2];
            rt_set_slot(heap, edges, e, row)?;
        }
        let edges = interp.scratch.pop().expect("pushed above");
        heap.set_tag(edges, Tag::VALUE);
        let pair = interp.scratch.pop().expect("pushed above");
        rt_set_slot(heap, pair, 0, edges)?;
        rt_set_slot(heap, pair, 1, interp.boolean(chain.cycle))?;
        heap.set_tag(pair, Tag::VALUE);
        let outer = interp.scratch[outer_slot];
        rt_set_slot(heap, outer, c, pair)?;
    }
    let outer = interp.scratch[outer_slot];
    interp.scratch.truncate(mark);
    heap.set_tag(outer, Tag::VALUE);
    Ok(PrimResult::Return(outer))
}
