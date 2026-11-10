//! The access events of the `level0-bound` census (ADR-029 A.2; slice WS-P7.1), a measuring build
//! never shipped: the barrier reports every access it admits on the program's behalf to one hook,
//! which `mt_interp::level0_bound` registers when the run asks for the census
//! (`MANYTALK_LEVEL0_BOUND`). The default build compiles none of this.
//!
//! The hook receives the object and the kind of access; it classifies them (region 0 or a shared
//! region: `s`; the process's home tag older than the extent: `o`, a store of any non-shared
//! storage older than the extent: `w`; another tag's read: `l`). A read of a completed value or a
//! read-only identity object (tag 1) and the runtime's trusted reads of its own structures are
//! not reported, as ADR-022 B.2 admits them and an attempt pays nothing for them.

use std::sync::OnceLock;

use mt_core::Oop;
use mt_heap::Heap;

use crate::context::AuthorityContext;
use crate::shared_tables::SharedTables;

/// What the barrier admitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A read (a slot, a byte, a word, a bulk read of a whole object, a `var` binding's value).
    Read,
    /// A store.
    Write,
}

/// The census's hook, registered once by `mt_interp::level0_bound`: the heap, the shared
/// tables, the accessing process's authority context (absent for a `var` binding's own accessor,
/// which needs none: a `var` binding is shared), the object and the kind of access.
pub type Hook = fn(&Heap, &SharedTables, Option<&AuthorityContext>, Oop, Event);

static HOOK: OnceLock<Hook> = OnceLock::new();

/// Registers the census's hook (idempotent: the first registration stands).
pub fn set_hook(hook: Hook) {
    let _ = HOOK.set(hook);
}

/// Reports an admitted access to the hook, if one is registered (ADR-029 A.2).
#[inline]
pub(crate) fn note(
    heap: &Heap,
    tables: &SharedTables,
    ctx: Option<&AuthorityContext>,
    oop: Oop,
    event: Event,
) {
    if let Some(hook) = HOOK.get() {
        hook(heap, tables, ctx, oop, event);
    }
}
