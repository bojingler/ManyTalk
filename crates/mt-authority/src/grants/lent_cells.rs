//! Random runs of loans over the cells of one shared storage against a simple model (Foundation
//! §4.14.1, §4.15.2, §4.15.4–4.15.6, §4.16.1; ADR-018's amendment on parts): the storage, ranges of it,
//! empty ones and unions of them are lent by the manager, lent on by the holders and given back, by
//! ordinary grants and by a transaction's. The model knows for each live grant which cells it covers
//! and which one it was lent on from, and nothing of an index, a mark or an identity hash. After
//! every step the tables answer every access of everybody as the model does, and the marks in the
//! storage are what the live grants say.

use std::sync::atomic::Ordering;

use mt_core::layout::shared_storage_object as so;
use mt_core::{AttemptId, ClassIndex, Format, LeaseIdx, NoAllocZone, Oop, Pid, Tag, WorkerId};
use mt_heap::{AllocRequest, Heap, HeapConfig, RootSet};
use mt_ledger::{GrantClass, LeaseKind};

use super::cell_marks::ASKED;
use super::waiting_order::Draw;
use super::{Coverage, Delegation, GrantRequest, LOOKED, SharedCell};
use crate::context::{Access, AuthorityContext};
use crate::shared::{self, CellRange, GVC, Orec};
use crate::tables::{AuthorityTables, Domain, SubdivisionId};

/// How many cells the storage has.
const CELLS: u32 = 5;
/// The manager, and the last of the processes that borrow or only have the reference.
const MANAGER: u64 = 1;
const LAST: u64 = 8;

/// A live grant of the model.
#[derive(Clone, Debug)]
struct Loan {
    lease: LeaseIdx,
    holder: u64,
    exclusive: bool,
    /// Of the transaction, not ordinary.
    local: bool,
    /// The one it was lent on from.
    parent: Option<LeaseIdx>,
    parts: Vec<CellRange>,
}

impl Loan {
    fn covers(&self, cell: u32) -> bool {
        (self.parts.iter()).any(|p| p.first <= cell && cell < p.first.saturating_add(p.len))
    }

    fn cells(&self) -> impl Iterator<Item = u32> {
        (0..CELLS).filter(|&cell| self.covers(cell))
    }

    /// Whether each of `parts` lies within one part of this loan (§4.15.2).
    fn contains(&self, parts: &[CellRange]) -> bool {
        parts.iter().all(|inner| {
            (self.parts.iter())
                .any(|p| p.first <= inner.first && inner.first + inner.len <= p.first + p.len)
        })
    }
}

struct Run {
    heap: Heap,
    roots: RootSet,
    t: AuthorityTables,
    storage: Oop,
    manager: AuthorityContext,
    loans: Vec<Loan>,
    /// The version each cell has while no ordinary exclusive grant covers it.
    versions: [u64; CELLS as usize],
    leases: u32,
    /// How often a request was accepted and refused.
    answers: [usize; 2],
}

/// A heap with one storage of `cells` cells.
fn a_storage(cells: u32) -> (Heap, RootSet, Oop) {
    let mut heap = Heap::new(HeapConfig::default());
    let mut roots = RootSet::new();
    let request = AllocRequest::new(
        ClassIndex::new(1).expect("a class index"),
        Format::Pointers,
        so::slot_count(cells as usize),
    )
    .with_tag(Tag::RUNTIME);
    let storage = heap.alloc(WorkerId(0), &mut roots, request).unwrap();
    let zero = Oop::small_integer(0).unwrap();
    shared::initialise(&heap, storage, cells as usize, zero, Oop::NULL);
    roots.push(storage);
    (heap, roots, storage)
}

impl Run {
    fn new() -> Run {
        let (heap, roots, storage) = a_storage(CELLS);
        let mut t = AuthorityTables::new();
        let region = t.create_region(Domain::Process(MANAGER));
        let root = SubdivisionId(t.root_tag(region).0);
        Run {
            heap,
            roots,
            t,
            storage,
            manager: AuthorityContext::new(MANAGER, region, root),
            loans: Vec::new(),
            versions: [0; CELLS as usize],
            leases: 0,
            answers: [0; 2],
        }
    }

    fn cell(&self, slot: u32) -> SharedCell {
        SharedCell::of(&self.heap, self.storage, slot as usize)
    }

    /// The context of `pid`, with the leases it holds.
    fn context(&self, pid: u64) -> AuthorityContext {
        let mut ctx = self.manager.clone();
        ctx.pid = pid;
        let held = self.loans.iter().filter(|loan| loan.holder == pid);
        ctx.leases = held.map(|loan| loan.lease).collect();
        ctx
    }

    fn loan(&self, lease: LeaseIdx) -> &Loan {
        let mut loans = self.loans.iter();
        loans.find(|loan| loan.lease == lease).expect("it lives")
    }

    /// `lease` and those it was lent on from, outwards.
    fn chain(&self, lease: Option<LeaseIdx>) -> Vec<LeaseIdx> {
        let mut chain = Vec::new();
        let mut at = lease;
        while let Some(lease) = at {
            chain.push(lease);
            at = self.loan(lease).parent;
        }
        chain
    }

    /// The model's rule of an access (§4.15.4, §4.15.5): under an exclusive grant over the cell the
    /// innermost holder alone, and who holds a read-only one lent on from it reads; without one
    /// everybody reads, and writes where nothing is lent.
    fn admits(&self, pid: u64, cell: u32, op: Access) -> bool {
        let over: Vec<&Loan> = self.loans.iter().filter(|l| l.covers(cell)).collect();
        let readers = || over.iter().filter(|l| !l.exclusive);
        let innermost =
            (over.iter().filter(|l| l.exclusive)).max_by_key(|l| self.chain(Some(l.lease)).len());
        match (innermost, op) {
            (None, Access::Read) => true,
            (None, Access::Write) => over.is_empty(),
            (Some(l), Access::Read) if l.holder == pid => true,
            (Some(_), Access::Read) => readers().any(|l| l.holder == pid),
            (Some(l), Access::Write) => l.holder == pid && readers().count() == 0,
        }
    }

    /// `from` lends `parts` to a process that holds nothing they are lent on from.
    fn lend(&mut self, d: &mut Draw, from: u64, parts: Vec<CellRange>, exclusive: bool) {
        // Which grant it is lent on from: the first that permits it.
        let parent = (self.loans.iter())
            .find(|l| l.holder == from && (l.exclusive || !exclusive) && l.contains(&parts))
            .filter(|_| from != MANAGER)
            .map(|l| l.lease);
        let chain = self.chain(parent);
        let to = 2 + d.below(LAST - 2);
        if to == from || chain.iter().any(|&l| self.loan(l).holder == to) {
            return;
        }
        // Within a transaction nothing ordinary is lent.
        let local = d.below(3) == 0 || parent.is_some_and(|l| self.loan(l).local);
        let request = Loan {
            lease: LeaseIdx::new(self.leases, 0),
            holder: to,
            exclusive,
            local,
            parent,
            parts,
        };
        let compatible = self.loans.iter().all(|l| {
            chain.contains(&l.lease)
                || !(l.exclusive || exclusive)
                || !l.cells().any(|cell| request.covers(cell))
        });
        let accepted = (from == MANAGER || parent.is_some()) && compatible;
        assert_eq!(
            self.install(from, &request),
            accepted,
            "{request:?} by {from}"
        );
        self.answers[usize::from(!accepted)] += 1;
        if accepted {
            self.leases += 1;
            self.loans.push(request);
        }
    }

    /// The acceptance of `loan` in the tables, with its marks; whether they take it.
    fn install(&mut self, from: u64, loan: &Loan) -> bool {
        let footprint = self
            .t
            .shared_storage_footprint(0x77, Domain::Process(MANAGER));
        let hash = self.cell(0).hash;
        let cells = |&cells: &CellRange| Coverage::SharedCells {
            storage: self.storage,
            hash,
            cells,
        };
        let mut parts: Vec<Coverage> = loan.parts.iter().map(cells).collect();
        let coverage = match parts.len() {
            1 => parts.remove(0),
            // A union may name another one, at any place.
            n => {
                let rest = parts.split_off(n / 2);
                match loan.lease.slot % 3 {
                    0 => parts.extend(rest),
                    1 => parts = vec![Coverage::Union(parts), Coverage::Union(rest)],
                    _ => {
                        parts = vec![Coverage::Union(parts)];
                        parts.extend(rest);
                    }
                }
                Coverage::Union(parts)
            }
        };
        let mut plan = [GrantRequest {
            kind: match loan.exclusive {
                true => LeaseKind::Exclusive,
                false => LeaseKind::ReadOnly,
            },
            class: match loan.local {
                true => GrantClass::TransactionLocal(AttemptId(30)),
                false => GrantClass::Ordinary,
            },
            delegation: Delegation::Partition,
            footprint,
            region: None,
            coverage,
            holder: Pid(loan.holder),
            parent: None,
            manager: from == MANAGER,
        }];
        self.t.reserve_grants(&plan);
        let issuer = self.context(from);
        let installed = self.t.install_grants(&issuer, &mut plan, &[loan.lease]);
        if installed.is_ok() {
            assert_eq!(plan[0].parent, loan.parent);
            let _zone = NoAllocZone::enter();
            self.t.mark_cells(&self.heap, loan.lease);
        }
        installed.is_ok()
    }

    /// The loan at `at` returns, which nothing is lent on from.
    fn give_back(&mut self, at: usize) {
        let loan = self.loans.remove(at);
        let clock = GVC.load(Ordering::SeqCst);
        let _grant = {
            let _zone = NoAllocZone::enter();
            let grant = self.t.remove_grant(loan.lease).expect("it lives");
            self.t.unmark_cells(&self.heap, &grant);
            grant
        };
        let outer = loan.parent.map(|l| self.loan(l).clone());
        if loan.exclusive && !loan.local && outer.is_none() {
            // Free above the clock and above every version from before (ADR-019 D.3).
            for cell in loan.cells() {
                let orec = shared::load_orec(&self.heap, self.storage, cell as usize);
                let Ok(Orec::Unlocked(version)) = orec else {
                    panic!("cell {cell} is free, not {orec:?}");
                };
                assert!(version > clock && version > self.versions[cell as usize]);
                self.versions[cell as usize] = version;
            }
        }
        // §3.4.1: who gets cells back without a version learns when.
        if let Some(outer) = outer.filter(|outer| outer.exclusive && !loan.local) {
            let ctx = self.context(outer.holder);
            for cell in loan.cells() {
                let since = |op| self.t.cell_returned_since(&ctx, self.cell(cell), op);
                assert!(since(Access::Write) > 0);
                assert!(!loan.exclusive || since(Access::Read) > 0);
            }
        }
    }

    /// Everybody's access to every cell, and the marks.
    fn check(&self) {
        let heap = &self.heap;
        for cell in 0..CELLS {
            for pid in MANAGER..=LAST {
                let ctx = self.context(pid);
                for op in [Access::Read, Access::Write] {
                    let access = self.t.shared_access(&ctx, self.cell(cell), op);
                    let expected = self.admits(pid, cell, op);
                    assert_eq!(
                        access.is_ok(),
                        expected,
                        "{pid} {op:?} {cell}: {:?}",
                        self.loans
                    );
                }
            }
            let over: Vec<&Loan> = self.loans.iter().filter(|l| l.covers(cell)).collect();
            let version = self.versions[cell as usize];
            let ordinary = over.iter().filter(|l| l.exclusive && !l.local);
            let expected = match ordinary.max_by_key(|l| self.chain(Some(l.lease)).len()) {
                Some(l) => Orec::Granted(l.lease.slot),
                None if over.iter().any(|l| !l.parts[0].whole) => Orec::Lent(version),
                None => Orec::Unlocked(version),
            };
            let orec = shared::load_orec(heap, self.storage, cell as usize);
            assert_eq!(orec, Ok(expected), "cell {cell}: {:?}", self.loans);
            // Whom nobody has lent is not asked about, but beside a loan of the whole storage.
            let lent = shared::cell_is_lent(heap, self.storage, cell as usize);
            let whole = self.loans.iter().any(|l| l.parts[0].whole);
            assert_eq!(lent, whole || !over.is_empty(), "cell {cell}");
        }
        let whole = |exclusive| {
            let of = |l: &&Loan| l.parts[0].whole && l.exclusive == exclusive;
            self.loans.iter().filter(of).count() as i64
        };
        let part = |l: &Loan| !l.parts[0].whole && l.parts.iter().any(|p| p.len > 0);
        let bit = |set: bool, bit: i64| if set { bit } else { 0 };
        let expected = whole(false)
            + bit(self.loans.iter().any(part), so::PARTS_LENT)
            + bit(whole(true) > 0, so::EXCLUSIVE_ACTIVE);
        assert_eq!(
            shared::state(heap, self.storage),
            Some(expected),
            "{:?}",
            self.loans
        );
    }

    /// Somebody writes a cell without having asked the tables, as a commit or a stale verdict would.
    fn write(&mut self, cell: u32, clock: u64) {
        let free = !self
            .loans
            .iter()
            .any(|l| l.covers(cell) || l.parts[0].whole);
        let value = Oop::small_integer(i64::from(cell)).unwrap();
        let written = shared::write_cell(&self.heap, self.storage, cell as usize, value);
        assert_eq!(written.is_ok(), free, "cell {cell}: {:?}", self.loans);
        if let Ok(version) = written {
            assert!(version > clock);
            self.versions[cell as usize] = version;
        }
    }

    fn step(&mut self, d: &mut Draw) {
        match d.below(6) {
            0..=2 => {
                let part = |d: &mut Draw| {
                    let first = d.below(u64::from(CELLS) + 1) as u32;
                    CellRange::part(first, d.below(u64::from(CELLS - first) + 1) as u32)
                };
                let mut parts = match d.below(4) {
                    0 => vec![CellRange::whole(CELLS as usize)],
                    _ => vec![part(d)],
                };
                // A union of two of them, which have no cell in common (§4.13.1).
                let second = part(d);
                if !parts[0].whole && d.below(4) == 0 && !parts[0].overlaps(second) {
                    parts.push(second);
                }
                let holders = self.loans.len() as u64;
                let from = match d.below(2) {
                    0 if holders > 0 => self.loans[d.below(holders) as usize].holder,
                    _ => MANAGER,
                };
                let exclusive = d.below(2) == 0;
                self.lend(d, from, parts, exclusive);
            }
            3 | 4 => {
                let lent_on = |l: &Loan| self.loans.iter().any(|o| o.parent == Some(l.lease));
                let leaves: Vec<usize> = (0..self.loans.len())
                    .filter(|&at| !lent_on(&self.loans[at]))
                    .collect();
                if !leaves.is_empty() {
                    self.give_back(leaves[d.below(leaves.len() as u64) as usize]);
                }
            }
            _ => self.write(d.below(u64::from(CELLS)) as u32, GVC.load(Ordering::SeqCst)),
        }
    }
}

#[test]
fn random_loans_of_parts_admit_and_mark_as_the_model_says() {
    let _clock = shared::clock_lock();
    let (mut answers, mut nested, mut deep) = ([0; 2], 0, 0);
    for seed in 0..600 {
        let mut d = Draw(seed);
        let mut run = Run::new();
        for _ in 0..80 {
            run.step(&mut d);
            run.check();
            nested += usize::from(run.loans.iter().any(|l| l.parent.is_some()));
            deep += usize::from((run.loans.iter()).any(|l| run.chain(Some(l.lease)).len() > 2));
        }
        while !run.loans.is_empty() {
            // The last one lent has nothing lent on from it.
            run.give_back(run.loans.len() - 1);
            run.check();
        }
        assert_eq!(shared::state(&run.heap, run.storage), Some(0));
        assert_eq!(run.roots.oops.len(), 1);
        for (all, one) in answers.iter_mut().zip(run.answers) {
            *all += one;
        }
    }
    let [accepted, refused] = answers;
    assert!(accepted > 5_000 && refused > 2_000, "{accepted} {refused}");
    assert!(nested > 5_000 && deep > 500, "{nested} {deep}");
}

#[test]
fn a_returned_union_asks_once_whether_parts_are_lent() {
    // Every answer of the index is looked for in all the parts of the other loan, under the tables' lock.
    let _clock = shared::clock_lock();
    let mut run = Run::new();
    let mut d = Draw(1);
    for slots in [&[0, 2, 4][..], &[1, 3]] {
        let cells = slots.iter().map(|&slot| CellRange::part(slot, 1));
        run.lend(&mut d, MANAGER, cells.collect(), true);
    }
    for left in [1, 0] {
        ASKED.set(0);
        run.give_back(0);
        assert_eq!((run.loans.len(), ASKED.get()), (left, 1));
        run.check();
    }
}

#[test]
fn a_union_that_two_read_is_looked_at_once_a_part() {
    // §4.15.5: what the index finds of a loan is one part, known by its place. Looked for among all the
    // parts, and the loan gone through again for the answer, lending and returning took the square.
    const COUNT: u32 = 1_000;
    let _clock = shared::clock_lock();
    let (heap, _roots, storage) = a_storage(COUNT);
    let mut t = AuthorityTables::new();
    let region = t.create_region(Domain::Process(MANAGER));
    let root = SubdivisionId(t.root_tag(region).0);
    let manager = AuthorityContext::new(MANAGER, region, root);
    let hash = SharedCell::of(&heap, storage, 0).hash;
    let footprint = t.shared_storage_footprint(hash, Domain::Process(MANAGER));
    let part = |slot| Coverage::SharedCells {
        storage,
        hash,
        cells: CellRange::part(slot, 1),
    };
    let mut plan = [7, 8].map(|holder| GrantRequest {
        kind: LeaseKind::ReadOnly,
        class: GrantClass::Ordinary,
        delegation: Delegation::None,
        footprint,
        region: None,
        coverage: Coverage::Union((0..COUNT).map(part).collect()),
        holder: Pid(holder),
        parent: None,
        manager: true,
    });
    let leases = [0, 1].map(|n| LeaseIdx::new(n, 0));
    let looks = |what: &mut dyn FnMut()| {
        LOOKED.set(0);
        what();
        LOOKED.get() / COUNT as usize
    };
    for n in 0..2 {
        let plan = std::slice::from_mut(&mut plan[n]);
        t.reserve_grants(plan);
        let looks = looks(&mut || {
            t.install_grants(&manager, plan, &leases[n..=n]).unwrap();
            t.mark_cells(&heap, leases[n]);
        });
        assert!(looks < 20, "lent to {n}: {looks} for each part");
    }
    for (n, &lease) in leases.iter().enumerate() {
        let looks = looks(&mut || {
            let grant = t.remove_grant(lease).unwrap();
            t.unmark_cells(&heap, &grant);
        });
        assert!(looks < 20, "returned by {n}: {looks} for each part");
        let lent = (0..COUNT as usize).all(|i| shared::cell_is_lent(&heap, storage, i));
        assert_eq!(lent, n == 0, "one still reads until the other returns");
    }
}

#[test]
fn storages_with_one_identity_hash_are_lent_apart() {
    // An identity hash is not unique: the index finds the loans of both, and the storage decides.
    let storages = [600, 601].map(|n| Oop::small_integer(n).unwrap());
    let mut t = AuthorityTables::new();
    let region = t.create_region(Domain::Process(MANAGER));
    let root = SubdivisionId(t.root_tag(region).0);
    let manager = AuthorityContext::new(MANAGER, region, root);
    let footprint = t.shared_storage_footprint(5, Domain::Process(MANAGER));
    for (i, &storage) in storages.iter().enumerate() {
        let mut plan = [GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: None,
            coverage: Coverage::SharedCells {
                storage,
                hash: 5,
                // Cells 0 and 1 of the one, 1 and 2 of the other.
                cells: CellRange::part(i as u32, 2),
            },
            holder: Pid(7 + i as u64),
            parent: None,
            manager: true,
        }];
        t.reserve_grants(&plan);
        let lease = LeaseIdx::new(i as u32, 0);
        t.install_grants(&manager, &mut plan, &[lease]).unwrap();
    }
    let lent = |storage, slot| {
        let cell = SharedCell {
            storage,
            hash: 5,
            slot,
        };
        let suspending = t.suspending_grants(&manager, cell, Access::Read);
        suspending.iter().map(|g| g.holder.0).collect::<Vec<_>>()
    };
    let of = |storage| [0, 1, 2].map(|slot| lent(storage, slot));
    assert_eq!(of(storages[0]), [vec![7], vec![7], vec![]]);
    assert_eq!(of(storages[1]), [vec![], vec![8], vec![8]]);
}
