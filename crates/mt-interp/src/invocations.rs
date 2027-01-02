//! The per-invocation path of structured operations, made cheap (ADR-018 G.4, G.5; WS-A7, slice
//! A7.3).
//!
//! G.5's exit measurement found an invocation of a parallel collection spending more time in
//! the scope slab's one lock than in its body once 15 workers ran it: materialising, judging and
//! settling one invocation looked the operation's record up eight times. Each worker's
//! interpreter therefore keeps
//!
//! - an **operation cache** ([`OperationCache`]): the [`OperationView`] of the few operations
//!   whose invocations it materialises or settles — kind, owner, band, pool, cancellation word,
//!   pid block, the per-position operands, consumers, endpoints and plan leases fixed at
//!   admission, and the operation's oops —, read once under the slab's lock, with what the
//!   worker derives from it once (whether the block takes a `ChildAuthority`, whether the result
//!   Array is fresh storage of an allocation lease). Materialising and settling an invocation
//!   then lock the slab only for what does change: the claim of a chunk of positions, and the
//!   settlement of a failure, a cancellation, a reduction's position or a collection's last
//!   member (a success settles through the shared `MemberStates`,
//!   `mt_ledger::Ledger::settle_succeeded`). The cache is emptied at every collection, which may move the oops it
//!   holds, as the method cache is ([`Interpreter`]'s `Roots`); every view is consulted only
//!   while its operation provably lives (a claimed or running position keeps its record), so a
//!   freed record's slot, reused under the next generation, never matches a stale entry;
//! - the **entry selectors** `privateCallback:`, `privateCallback:with:` and
//!   `privateCallback:with:with:`, interned once (the method itself comes from the method cache,
//!   whose code epoch sees a redefinition), where every invocation looked its selector up in the
//!   symbol table under the symbol lock;
//! - **spare native processes**: G.4's re-armed native process. A settled invocation's
//!   `mt_process::Process` is kept by the worker that settled it and re-armed
//!   ([`Process::rearm`]) for the next invocation that worker materialises — a fresh pid,
//!   invocation, cancellation state and `Process` object each time, so logical identity is per
//!   invocation as before (§11.1); the operation's cancellation word is kept rather than cloned
//!   when the next invocation is of the same operation —, so a short body allocates no frame,
//!   stack or box. An invocation that parks keeps its process; nothing waits for a spare.
//!
//! None of this changes what a program or a diagnostic observes: the views are the record's
//! values, and a re-armed process is indistinguishable from a new one.

use mt_bytecode::layout::method;
use mt_core::layout::{safe_callable, well_known_classes};
use mt_core::{Oop, ScopeIdx};
use mt_heap::Heap;
use mt_ledger::{OperationView, ScopeKind};
use mt_process::{Marker, Process};

use crate::Interpreter;
use crate::runtime::{rt_int, rt_slot};

/// The operations a worker caches at once: a worker usually serves one collection at a time; a
/// few entries keep nested and concurrent ones from evicting each other.
const CACHED_OPERATIONS: usize = 4;

/// The settled invocation processes a worker keeps for re-arming: enough for the invocations a
/// driver's chunk runs on one worker, few enough that an idle worker holds little.
const SPARE_PROCESSES: usize = 32;

/// The storage of a parallel collection's result Array, which the invoker's selection at the
/// acceptance decided (§11.4): what else an element has to satisfy beside the invoker's authority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResultsIn {
    /// The invoker's own, or no Array: nothing else.
    Own,
    /// Fresh storage of a live allocation lease (ADR-018 F.4): admissible for its destination.
    /// Storage allocated before cannot become fresh storage later, so only then does judging a
    /// result ask the tables which lease holds it.
    Fresh,
    /// An object of a shared region: admissible for repeated sharing (§4.21.2, §11.6). A region's
    /// objects stay shared, so the answer holds for the operation.
    Shared,
}

/// One cached operation: its view and what the worker derived from it once.
#[derive(Debug)]
pub(crate) struct CachedOperation {
    /// The operation.
    pub(crate) scope: ScopeIdx,
    /// The record's view.
    pub(crate) view: OperationView,
    /// Whether the block takes a `ChildAuthority` beyond its operands.
    pub(crate) takes_authority: bool,
    /// What storage the result Array lay in when the view was read.
    pub(crate) results_in: ResultsIn,
    /// A transactional operation's family (ADR-020 C.2), taken from the world's family map at the
    /// first need ([`Interpreter::operation_family`]; slice WS-A11.2), so that a member's start,
    /// wake and settlement do not each take the map's mutex.
    pub(crate) family: Option<std::sync::Arc<mt_process::family::TxFamily>>,
}

/// A worker's operation cache, entry selectors and spare native processes (see the module
/// documentation).
#[derive(Debug, Default)]
pub(crate) struct OperationCache {
    entries: Vec<CachedOperation>,
    next: usize,
    /// `privateCallback:` … by argument count; `Oop::NULL` until interned.
    selectors: [Oop; 4],
    /// Settled invocations' native processes, boxed: the box is re-used too, since the
    /// scheduler holds every process boxed.
    #[allow(clippy::vec_box)]
    spares: Vec<Box<Process>>,
}

impl OperationCache {
    /// Forgets every view and selector (a collection may have moved their oops); the spare
    /// processes hold no oop and stay.
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.next = 0;
        self.selectors = [Oop::NULL; 4];
    }

    fn position(&self, scope: ScopeIdx) -> Option<usize> {
        self.entries.iter().position(|e| e.scope == scope)
    }

    /// The cached view of `scope`, if [`Interpreter::operation`] read it since the last
    /// collection — borrowing only the cache, so the interpreter's other fields stay usable.
    pub(crate) fn cached(&self, scope: ScopeIdx) -> Option<&CachedOperation> {
        self.position(scope).map(|at| &self.entries[at])
    }

    fn insert(&mut self, entry: CachedOperation) -> usize {
        if self.entries.len() < CACHED_OPERATIONS {
            self.entries.push(entry);
            return self.entries.len() - 1;
        }
        let at = self.next;
        self.next = (self.next + 1) % CACHED_OPERATIONS;
        self.entries[at] = entry;
        at
    }
}

/// The entry selector of an invocation taking `n` arguments (ADR-018 I: `#callbackStarted`).
pub(crate) fn callback_selector(n: usize) -> Option<&'static str> {
    match n {
        1 => Some("privateCallback:"),
        2 => Some("privateCallback:with:"),
        3 => Some("privateCallback:with:with:"),
        _ => None,
    }
}

impl Interpreter {
    /// The cached view of `scope` — read under the slab's lock on a miss —, or `None` once its
    /// record is freed. Call only while the operation provably lives (a claimed, running or
    /// settling position of it, or its owner in its join). Outside transactions' attempts only
    /// (ADR-019 C.11): invocations materialise and settle with no attempt attached to the worker,
    /// their operations being refused inside one, so the callable's arity is a trusted load of a
    /// runtime-protected handle.
    pub(crate) fn operation(&mut self, heap: &Heap, scope: ScopeIdx) -> Option<&CachedOperation> {
        if let Some(at) = self.operations.position(scope) {
            return Some(&self.operations.entries[at]);
        }
        let view = self.ledger.operation_view(scope)?;
        let operands = if view.kind.is_reduction() { 2 } else { 1 };
        let takes_authority = view.kind != ScopeKind::Forks
            && view.callable.is_reference()
            && rt_int(heap, view.callable, safe_callable::ARITY).is_ok_and(|a| a > operands);
        let results_in = if view.results.is_reference() {
            let tables = self.authority.read();
            let tag = heap.tag(view.results);
            let region = tables.region_of_tag(tag).and_then(|r| tables.region(r));
            if tables.fresh_storage_of(tag).is_some() {
                ResultsIn::Fresh
            } else if region.is_some_and(|r| r.domain == mt_authority::Domain::Shared) {
                ResultsIn::Shared
            } else {
                ResultsIn::Own
            }
        } else {
            ResultsIn::Own
        };
        let at = self.operations.insert(CachedOperation {
            scope,
            view,
            takes_authority,
            results_in,
            family: None,
        });
        Some(&self.operations.entries[at])
    }

    /// The family of the transactional operation `scope` (ADR-020 C.2) through this worker's
    /// operation cache (slice WS-A11.2): the world's family map is asked once per worker and
    /// operation — its mutex was taken at every member's start, wake and settlement. Call only
    /// while the operation provably lives (as [`operation`](Self::operation)): the world removes a
    /// family once every member has settled, and a cached one goes with the cache at the next
    /// collection. `None` for an operation without a family.
    pub(crate) fn operation_family(
        &mut self,
        heap: &Heap,
        scope: ScopeIdx,
    ) -> Option<std::sync::Arc<mt_process::family::TxFamily>> {
        self.operation(heap, scope)?;
        let at = self.operations.position(scope)?;
        if let Some(family) = &self.operations.entries[at].family {
            return Some(std::sync::Arc::clone(family));
        }
        let family = self.world.family(scope)?;
        self.operations.entries[at].family = Some(std::sync::Arc::clone(&family));
        Some(family)
    }

    /// The pool of the operation `scope` — the owner's, which every invocation inherits (§6.2);
    /// the default pool once its record is gone.
    pub(crate) fn operation_pool(&mut self, heap: &Heap, scope: ScopeIdx) -> mt_core::PoolId {
        self.operation(heap, scope)
            .map_or(mt_core::PoolId::DEFAULT, |op| op.view.pool)
    }

    /// The entry selector of an invocation taking `nargs` arguments, interned once per
    /// collection cycle; `None` for an image without it (a hand-built one) or an arity without
    /// an entry.
    pub(crate) fn callback_entry_selector(&mut self, heap: &Heap, nargs: usize) -> Option<Oop> {
        let cached = *self.operations.selectors.get(nargs)?;
        if !cached.is_null() {
            return Some(cached);
        }
        let selector = self.symbol_named(heap, callback_selector(nargs)?)?;
        self.operations.selectors[nargs] = selector;
        Some(selector)
    }

    /// Whether the frame at `index` is the entry method an invocation's process began in
    /// ([`callback_selector`]), below the operation's callable: the runtime's machinery, which the
    /// logical stack of the child does not show (§28.1: "A child's chain ends at its own body").
    /// It is the process's lowest activation; a method of that name which the callback itself
    /// reaches is an ordinary one. So is the entry of a child that an answer plan governs
    /// ([`Interpreter::activate_governed`]), which its marker tells. And so is each activation of an
    /// `ActorMessage`, below the method of a turn.
    pub(crate) fn is_callback_entry(
        &mut self,
        heap: &Heap,
        process: &Process,
        index: usize,
    ) -> bool {
        // What starts a turn runs in methods of the accepted message, which no program is given: the turn's
        // own method is its base (§28.1).
        if crate::actors::is_actor_message(self, heap, process.frames[index].receiver) {
            return true;
        }
        if process.frames[..index]
            .iter()
            .any(|frame| !frame.is_native())
        {
            return false;
        }
        if matches!(process.frames[index].marker, Marker::Governed { .. }) {
            return true;
        }
        if process.invocation.is_none() {
            return false;
        }
        let code = process.frames[index].code;
        if !self.is_instance_of_well_known(heap, code, well_known_classes::COMPILED_METHOD) {
            return false;
        }
        let entry = rt_int(heap, code, method::NUM_ARGS)
            .ok()
            .and_then(|nargs| usize::try_from(nargs).ok())
            .and_then(|nargs| self.callback_entry_selector(heap, nargs));
        entry.is_some_and(|entry| {
            rt_slot(heap, code, method::SELECTOR).is_ok_and(|selector| selector == entry)
        })
    }

    /// A native process for a new invocation with pid `pid`: a spare one re-armed
    /// ([`Process::rearm`]), or a new one.
    pub(crate) fn invocation_process(
        &mut self,
        pid: u64,
        authority: mt_authority::AuthorityContext,
    ) -> Box<Process> {
        match self.operations.spares.pop() {
            Some(mut process) => {
                process.rearm(pid, Oop::NULL, authority);
                process
            }
            None => Box::new(Process::new(pid, Oop::NULL, authority)),
        }
    }

    /// Keeps a settled invocation's native process for re-arming (G.4) — emptied now, so it
    /// holds no oop while it waits —, or drops it when the worker keeps enough.
    pub(crate) fn recycle_process(&mut self, mut process: Box<Process>) {
        if self.operations.spares.len() >= SPARE_PROCESSES {
            return;
        }
        process.empty();
        self.operations.spares.push(process);
    }
}
