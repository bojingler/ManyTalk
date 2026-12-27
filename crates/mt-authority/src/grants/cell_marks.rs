//! The marks that the grants over a `SharedStorage` leave in it (ADR-018 B.5 and its amendment on
//! parts; ADR-020 I.3; Foundation §4.14.1, §4.15): set in the step that installs a grant, restored in
//! the step that removes it. What each mark says to an access or a commit is in [`crate::shared`].
//!
//! The marks are a function of the live grants. For a cell:
//!
//! | The live grants over the cell | Its orec |
//! |---|---|
//! | An ordinary exclusive one, over the whole storage or a part | `Granted`, with the innermost one's lease |
//! | None of these, but one over a part, read-only or transaction-local | `Lent`, with the version the cell had |
//! | Only read-only or transaction-local ones over the whole storage, or none | `Unlocked` |
//!
//! And for the storage's `STATE` word: the count is that of the read-only grants over the whole
//! storage, `EXCLUSIVE_ACTIVE` says that an exclusive one over the whole lives, `PARTS_LENT` that
//! one over a part does that covers a cell. An empty range has no cell and leaves no mark (§4.13.4).
//!
//! Grants that share a cell are read-only all, or each lent on from the one around it (§4.15.2), and one
//! returns after everything that was lent on from it. So a returning exclusive grant finds nobody but
//! those around it over its cells, and gives them to the innermost ordinary exclusive one of them, or
//! frees them. A returning grant that left the versions alone may find others beside it, which keep
//! the cells `Lent`.

use mt_heap::SharedHeap;
use std::ops::ControlFlow;

use super::{Coverage, Grant, LeaseKind, SlotProbe, for_each_part};
use crate::shared::{self, CellRange};
use crate::tables::AuthorityTables;
use mt_core::{LeaseIdx, Oop};
use mt_ledger::GrantClass;

#[cfg(test)]
thread_local! {
    /// How often it was asked whether another grant lies over cells.
    pub(super) static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Calls `f` for the cells of each part of `coverage` that covers cells of a shared storage: the
/// storage, its identity hash and the cells.
fn for_each_cells(coverage: &Coverage, f: &mut dyn FnMut(Oop, u32, CellRange)) {
    for_each_part(coverage, &mut |part| {
        if let Coverage::SharedCells {
            storage,
            hash,
            cells,
        } = *part
        {
            f(storage, hash, cells);
        }
    });
}

impl AuthorityTables {
    /// Marks the storage whose cells the grant of `lease` covers, which was just installed: in the
    /// acceptance's world stop and under the write lock that installed it, before any `shared*`
    /// primitive can run. Nothing for any other coverage. Allocates nothing.
    pub fn mark_cells(&mut self, heap: &SharedHeap, lease: LeaseIdx) {
        let Some(grant) = self.grants.get(lease) else {
            return;
        };
        let (kind, class) = (grant.kind, grant.class);
        let mut saved = 0;
        for_each_cells(&grant.coverage, &mut |storage, _, cells| {
            match (kind, class) {
                (LeaseKind::Exclusive, GrantClass::Ordinary) => {
                    let replaced = shared::grant_cells(heap, storage, cells, lease.slot);
                    saved = saved.max(replaced);
                    if cells.whole {
                        shared::begin_exclusive(heap, storage);
                    }
                }
                (LeaseKind::Exclusive, GrantClass::TransactionLocal(_)) if cells.whole => {
                    shared::grant_exclusive_local(heap, storage);
                }
                _ if cells.whole => shared::grant_read_only(heap, storage),
                _ => shared::lend_cells(heap, storage, cells),
            }
            if !cells.whole && cells.len > 0 {
                shared::set_parts_lent(heap, storage, true);
            }
        });
        if let Some(grant) = self.grants.get_mut(lease) {
            grant.saved_version = saved;
        }
    }

    /// Restores the marks of the storage whose cells `grant` covered, which was just removed
    /// ([`remove_grant`](Self::remove_grant)), under the same write lock, so that for every accessor the
    /// removal and the restoration are one step. The cells come first and the `STATE` word after them: who
    /// finds the word without a grant finds the cells free. Nothing for any other coverage. Allocates
    /// nothing and stops no world (§27.6.8).
    pub fn unmark_cells(&self, heap: &SharedHeap, grant: &Grant) {
        let outer = (self.outer_storage_grant(grant))
            .filter(|outer| outer.class == GrantClass::Ordinary)
            .map(|outer| outer.lease.slot);
        for_each_cells(
            &grant.coverage,
            &mut |storage, hash, cells| match (grant.kind, grant.class) {
                (LeaseKind::Exclusive, GrantClass::Ordinary) => match outer {
                    Some(outer) => shared::return_cells_to(heap, storage, cells, outer),
                    None => shared::release_cells(heap, storage, cells, grant.saved_version),
                },
                _ if cells.whole => {}
                _ => self.free_lent_cells(heap, storage, hash, cells),
            },
        );
        // Only when every part's cells are restored: the word speaks for all of them. So the parts that a
        // union names ask once for all, of their one storage, whether others are lent.
        let mut asked = None;
        for_each_cells(&grant.coverage, &mut |storage, hash, cells| {
            let lives = |of: &dyn Fn(&Grant, CellRange) -> bool| {
                self.any_grant_over_cells(storage, hash, CellRange::EVERY, of)
            };
            if !cells.whole {
                if cells.len > 0
                    && asked.replace(storage) != Some(storage)
                    && !lives(&|_, other| !other.whole)
                {
                    shared::set_parts_lent(heap, storage, false);
                }
            } else if grant.kind == LeaseKind::ReadOnly {
                shared::return_read_only(heap, storage);
            } else if !lives(&|g, other| other.whole && g.kind == LeaseKind::Exclusive) {
                shared::end_exclusive(heap, storage);
            }
        });
    }

    /// The cells of a returned grant that left them their versions: each that no other grant over a part
    /// covers is free again. One question to the range index says for all of them that none does; else each
    /// cell is asked for.
    fn free_lent_cells(&self, heap: &SharedHeap, storage: Oop, hash: u32, cells: CellRange) {
        let part = |_: &Grant, other: CellRange| !other.whole;
        let shared_with_another = self.any_grant_over_cells(storage, hash, cells, &part);
        shared::free_lent_cells(heap, storage, cells, |slot| {
            shared_with_another
                && self.any_grant_over_cells(storage, hash, CellRange::part(slot, 1), &part)
        });
    }

    /// Whether a live grant has a part over one of the cells `cells` of `storage` that satisfies `pred`
    /// with the cells of that part.
    fn any_grant_over_cells(
        &self,
        storage: Oop,
        hash: u32,
        cells: CellRange,
        pred: &dyn Fn(&Grant, CellRange) -> bool,
    ) -> bool {
        #[cfg(test)]
        ASKED.set(ASKED.get() + 1);
        let probe = SlotProbe {
            target: storage,
            hash,
            first: cells.first,
            len: cells.len,
            named: false,
        };
        self.grants
            .visit_ranges_over(&probe, &mut |g| {
                let mut found = false;
                for_each_cells(&g.coverage, &mut |s, _, other| {
                    found |= s == storage && other.overlaps(cells) && pred(g, other);
                });
                match found {
                    true => ControlFlow::Break(()),
                    false => ControlFlow::Continue(()),
                }
            })
            .is_break()
    }
}
