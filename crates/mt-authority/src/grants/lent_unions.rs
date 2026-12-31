//! Random runs of loans over unions of an owned region's footprints against sets of slots (Foundation
//! §4.13.4, §4.15.2, §4.15.4–4.15.6, §4.16.1, §4.16.3; ADR-018's amendment on what a large union costs):
//! subregions, some within others, ranges, empty footprints and unions of up to forty of these, some
//! within others, are lent by the owner, lent on by the holders and given back, one or many in a plan.
//! The model knows for each live loan the slots that it covers and the loan it was lent on from, and
//! nothing of an index, a sweep or a sorted list. So it says for a plan of many parts what it says for
//! one of few. Every plan is asked twice, and between the two its reservation is made and something may
//! end, return or be lent. After every step the tables answer accesses to random slots, one and several
//! at once, as the model does.
//!
//! A run takes its choices from a seed, which a failure names. `MT_LENT_UNIONS_SEEDS=first..end` runs
//! these seeds instead of the first 3,000: one to look at a failure, or many. The review ran 10000..60000,
//! in the optimised profile (`docs/maintain/development.md`).

use std::ops::Range;

use mt_core::{ErrorCategory, LeaseIdx, NoAllocZone, Oop, Pid};
use mt_ledger::{GrantClass, LeaseKind};

use super::waiting_order::Draw;
use super::{Acceptance, Coverage, Delegation, GrantRequest, SlotProbe, few_parts};
use crate::context::{Access, AuthorityContext};
use crate::tables::{AuthorityTables, Domain, FootprintId, RegionId, SubdivisionId};

/// The objects of the region, and the slots of each.
const OBJECTS: usize = 10;
const SLOTS: u32 = 12;
/// The region itself, which is the first, and its subregions.
const SUBREGIONS: usize = 7;
/// The region's owner, and a process that nobody lends anything to.
const OWNER: u64 = 1;
const STRANGER: u64 = 2;

/// Slots of the objects, a bit for each.
type Slots = u128;

/// `len` slots of `object` from `first` on.
fn slots_of(object: usize, first: u32, len: u32) -> Slots {
    ((1 << len) - 1) << (object as u32 * SLOTS + first)
}

#[derive(Clone, Copy, Debug)]
enum Covers {
    /// Of an object, the first slot and how many.
    Range(usize, u32, u32),
    Subregion(usize),
}

#[derive(Debug)]
struct Footprint {
    id: FootprintId,
    covers: Covers,
    slots: Slots,
    ended: bool,
}

/// A request of a plan, or the union that one names: its parts are places in `Run::footprints`.
#[derive(Clone, Debug)]
struct Asked {
    footprint: FootprintId,
    /// Whether that is a union, though it may have one part.
    union: bool,
    parts: Vec<usize>,
    exclusive: bool,
    delegation: Delegation,
    holder: u64,
}

/// A live loan.
#[derive(Clone, Debug)]
struct Loan {
    lease: LeaseIdx,
    parent: Option<LeaseIdx>,
    slots: Slots,
    asked: Asked,
}

/// How often something happened that a run is for.
#[derive(Debug, Default)]
struct Seen {
    accepted: usize,
    refused: [usize; 3],
    /// Plans of more parts than are compared in pairs, those of a holder among them, and those whose
    /// answer changed between the two questions.
    many: usize,
    many_of_a_holder: usize,
    changed: usize,
    /// Accesses to several slots that one part of a loan has, and that only several parts have.
    together: usize,
    apart: usize,
}

struct Run {
    seed: u64,
    d: Draw,
    t: AuthorityTables,
    region: RegionId,
    /// Each with the place of the one around it.
    subregions: Vec<(SubdivisionId, Option<usize>)>,
    /// Each with its identity hash, which three share, and the place of its subregion.
    objects: Vec<(Oop, u32, usize)>,
    footprints: Vec<Footprint>,
    unions: Vec<(FootprintId, Vec<usize>)>,
    loans: Vec<Loan>,
    leases: u32,
    holders: u64,
}

impl Run {
    fn new(seed: u64) -> Run {
        let mut d = Draw(seed);
        let mut t = AuthorityTables::new();
        let region = t.create_region(Domain::Process(OWNER));
        let root = SubdivisionId(t.root_tag(region).0);
        let mut ids = vec![t.whole_region_footprint(OWNER, region).unwrap()];
        let mut subregions = vec![(root, None)];
        for n in 1..SUBREGIONS {
            let around = if n < 4 { 0 } else { d.below(n as u64) as usize };
            let (sub, id) = t.register_subregion(OWNER, subregions[around].0).unwrap();
            subregions.push((sub, Some(around)));
            ids.push(id);
        }
        // A subregion with another one within it has a member of its own, the others have one or none.
        let outer: Vec<usize> = subregions[4..]
            .iter()
            .filter_map(|&(_, around)| around)
            .collect();
        let objects: Vec<(Oop, u32, usize)> = (0..OBJECTS)
            .map(|n| {
                let oop = Oop::small_integer(500 + n as i64).unwrap();
                let sub = (outer.get(n).copied()).unwrap_or(d.below(SUBREGIONS as u64) as usize);
                (oop, 0x30 + n as u32 / 3, sub)
            })
            .collect();
        let mut run = Run {
            seed,
            d,
            t,
            region,
            subregions,
            objects,
            footprints: vec![],
            unions: vec![],
            loans: vec![],
            leases: 0,
            holders: 10,
        };
        for (n, id) in ids.into_iter().enumerate() {
            let members = run.objects.iter().filter(|o| o.2 == n).count();
            if n > 0 {
                run.t.note_members(run.subregions[n].0, members as u32);
            }
            let within = (0..OBJECTS).filter(|&o| run.is_within(run.objects[o].2, n));
            let slots = within.fold(0, |all, o| all | slots_of(o, 0, SLOTS));
            run.add(id, Covers::Subregion(n), slots);
        }
        // In every third run the ranges of an object may overlap, in the others they adjoin at most.
        let overlapping = seed.is_multiple_of(3);
        for object in 0..OBJECTS {
            let mut from = 0;
            for _ in 0..5 {
                let first = match overlapping {
                    true => run.d.below(u64::from(SLOTS)) as u32,
                    false => (from + run.d.below(2) as u32).min(SLOTS),
                };
                let len = (run.d.below(4) as u32).min(SLOTS - first);
                from = first + len;
                let hash = run.objects[object].1;
                let id = (run.t).register_range(OWNER, region, hash, SLOTS, first, len);
                let covers = Covers::Range(object, first, len);
                run.add(id.unwrap(), covers, slots_of(object, first, len));
            }
        }
        run
    }

    fn add(&mut self, id: FootprintId, covers: Covers, slots: Slots) {
        self.footprints.push(Footprint {
            id,
            covers,
            slots,
            ended: false,
        });
    }

    /// Whether the subregion at `sub` is the one at `around` or lies within it.
    fn is_within(&self, sub: usize, around: usize) -> bool {
        std::iter::successors(Some(sub), |&sub| self.subregions[sub].1).any(|sub| sub == around)
    }

    /// Whether the footprint at `outer` contains the one at `inner` (§4.15.2).
    fn contains(&self, outer: usize, inner: usize) -> bool {
        match (self.footprints[outer].covers, self.footprints[inner].covers) {
            (Covers::Subregion(outer), Covers::Subregion(inner)) => self.is_within(inner, outer),
            (Covers::Subregion(outer), Covers::Range(object, ..)) => {
                self.is_within(self.objects[object].2, outer)
            }
            (Covers::Range(..), Covers::Subregion(_)) => false,
            (Covers::Range(a, first, len), Covers::Range(b, from, n)) => {
                a == b && first <= from && from + n <= first + len
            }
        }
    }

    /// The slots of those of `parts` that have not ended.
    fn slots(&self, parts: &[usize]) -> Slots {
        let live = parts.iter().map(|&part| &self.footprints[part]);
        live.filter(|f| !f.ended).fold(0, |all, f| all | f.slots)
    }

    fn one_of<T: Clone>(&mut self, all: &[T]) -> T {
        all[self.d.below(all.len() as u64) as usize].clone()
    }

    fn context(&self, pid: u64) -> AuthorityContext {
        let mut ctx = AuthorityContext::new(pid, self.region, self.subregions[0].0);
        let held = self.loans.iter().filter(|loan| loan.asked.holder == pid);
        ctx.leases = held.map(|loan| loan.lease).collect();
        ctx
    }

    fn loan(&self, lease: LeaseIdx) -> &Loan {
        let mut loans = self.loans.iter();
        loans.find(|loan| loan.lease == lease).expect("it lives")
    }

    /// `lease` and those it was lent on from, outwards.
    fn chain(&self, lease: Option<LeaseIdx>) -> Vec<LeaseIdx> {
        std::iter::successors(lease, |&lease| self.loan(lease).parent).collect()
    }

    /// A union of some of the footprints at `from`, no two with a slot in common (§4.13.4), through
    /// unions, some within others; an empty one may be named by several.
    fn draw_union(&mut self, from: &[usize], most: u64) -> Option<(FootprintId, Vec<usize>)> {
        let mut parts: Vec<usize> = vec![];
        for _ in 0..1 + self.d.below(most) {
            let part = self.one_of(from);
            let apart = self.slots(&parts) & self.footprints[part].slots == 0;
            if apart && !self.footprints[part].ended && !parts.contains(&part) {
                parts.push(part);
            }
        }
        let empty = (parts.iter().copied()).find(|&part| self.footprints[part].slots == 0);
        let mut unions: Vec<FootprintId> = vec![];
        for some in parts.chunks(1 + self.d.below(5) as usize) {
            let mut named = some.to_vec();
            named.extend(empty.filter(|_| self.d.below(3) == 0));
            let mut ids: Vec<FootprintId> = named.iter().map(|&n| self.footprints[n].id).collect();
            if self.d.below(2) == 0 {
                ids.extend(unions.pop());
            }
            unions.push(self.t.create_union(self.region, &ids).unwrap());
        }
        if parts.is_empty() {
            return None;
        }
        let id = self.t.create_union(self.region, &unions).unwrap();
        if self.unions.len() < 40 {
            self.unions.push((id, parts.clone()));
        }
        Some((id, parts))
    }

    /// Who issues a plan, and its requests: of a holder mostly for what it has borrowed.
    fn draw_plan(&mut self) -> (u64, Vec<Asked>) {
        let issuer = match self.d.below(5) {
            0..=2 if !self.loans.is_empty() => self.one_of(&self.loans.clone()).asked.holder,
            _ => OWNER,
        };
        let held: Vec<Loan> = (self.loans.iter())
            .filter(|loan| loan.asked.holder == issuer)
            .cloned()
            .collect();
        let above: Vec<LeaseIdx> = (held.iter())
            .flat_map(|loan| self.chain(Some(loan.lease)))
            .collect();
        let borrowed = |part: &usize| {
            let mut parts = held.iter().flat_map(|loan| &loan.asked.parts);
            parts.any(|&outer| self.contains(outer, *part))
        };
        let every: Vec<usize> = (0..self.footprints.len()).collect();
        let borrowed: Vec<usize> = every.iter().copied().filter(borrowed).collect();
        let mut plan: Vec<Asked> = vec![];
        let requests = 1 + match self.d.below(8) {
            0 => self.d.below(20),
            _ => self.d.below(4),
        };
        // Most plans name nothing twice, so that they are not refused for that.
        let tidy = self.d.below(3) > 0;
        for _ in 0..requests {
            let mut from = match self.d.below(12) {
                1.. if !borrowed.is_empty() => borrowed.clone(),
                0 | 1 => every.clone(),
                2 | 3 => every[..SUBREGIONS].to_vec(),
                _ => every[1..].to_vec(),
            };
            let taken = plan.iter().fold(0, |all, a| all | self.slots(&a.parts));
            from.retain(|&part| !tidy || self.footprints[part].slots & taken == 0);
            if from.is_empty() {
                continue;
            }
            let (union, named) = match self.d.below(8) {
                0 | 1 => {
                    let part = self.one_of(&from);
                    (false, Some((self.footprints[part].id, vec![part])))
                }
                2 if !self.unions.is_empty() => (true, Some(self.one_of(&self.unions.clone()))),
                3 | 4 => (true, self.draw_union(&from, 6)),
                _ => (true, self.draw_union(&from, 50)),
            };
            let Some((footprint, parts)) = named else {
                continue;
            };
            // Some have a loan already, but none of those that this one is lent on from.
            let holder = match self.d.below(6) {
                0 if !self.loans.is_empty() => self.one_of(&self.loans.clone()).asked.holder,
                _ => {
                    self.holders += 1;
                    self.holders
                }
            };
            if above.iter().any(|&l| self.loan(l).asked.holder == holder) {
                continue;
            }
            let delegation = match self.d.below(5) {
                0 => Delegation::None,
                1 => Delegation::ReadOnly,
                _ => Delegation::Partition,
            };
            plan.push(Asked {
                footprint,
                union,
                parts,
                exclusive: self.d.below(2) == 0,
                delegation,
                holder,
            });
        }
        (issuer, plan)
    }

    /// The model's answer to a plan of `issuer`: what each loan is lent on from, or the first refusal
    /// in the order of §4.15.3 and its request.
    fn answer(
        &self,
        issuer: u64,
        plan: &[Asked],
    ) -> Result<Vec<Option<LeaseIdx>>, (ErrorCategory, usize)> {
        let mut parents = vec![];
        for (i, asked) in plan.iter().enumerate() {
            let live = |part: &&usize| !self.footprints[**part].ended;
            let slots = self.slots(&asked.parts);
            let lends = |loan: &&Loan| {
                let permits = match loan.asked.delegation {
                    Delegation::None => false,
                    Delegation::ReadOnly => !asked.exclusive,
                    Delegation::Partition => loan.asked.exclusive || !asked.exclusive,
                };
                let within = |&part: &usize| {
                    let mut held = loan.asked.parts.iter();
                    held.any(|&outer| self.contains(outer, part))
                };
                loan.asked.holder == issuer
                    && permits
                    && asked.parts.iter().filter(live).all(within)
            };
            let parent = self.loans.iter().find(lends).map(|loan| loan.lease);
            if issuer != OWNER && parent.is_none() {
                return Err((ErrorCategory::OwnershipError, i));
            }
            let ended = asked.parts.iter().any(|part| !live(&part));
            // An empty footprint has no slot, but one is not lent twice in a plan (§4.16.3).
            let named_before = |other: &Asked| {
                let empty = |part: &&usize| self.footprints[**part].slots == 0;
                let mut twice = asked.parts.iter().filter(empty);
                (other.exclusive || asked.exclusive)
                    && (self.slots(&other.parts) & slots != 0
                        || twice.any(|part| other.parts.contains(part)))
            };
            if ended || plan[..i].iter().any(named_before) {
                return Err((ErrorCategory::InvalidFootprint, i));
            }
            let chain = self.chain(parent);
            let conflicts = |loan: &Loan| {
                (loan.asked.exclusive || asked.exclusive)
                    && !chain.contains(&loan.lease)
                    && loan.slots & slots != 0
            };
            if self.loans.iter().any(conflicts) {
                return Err((ErrorCategory::BorrowConflict, i));
            }
            parents.push(parent);
        }
        Ok(parents)
    }

    fn coverage(&self, part: usize) -> Coverage {
        let footprint = &self.footprints[part];
        match footprint.covers {
            _ if footprint.ended => Coverage::ENDED,
            Covers::Subregion(n) => Coverage::Subtree(self.subregions[n].0),
            Covers::Range(object, first, len) => {
                let (target, hash, sub) = self.objects[object];
                Coverage::Range {
                    target,
                    hash,
                    first,
                    len,
                    layout: 0,
                    sub: self.subregions[sub].0,
                }
            }
        }
    }

    fn requests(&self, plan: &[Asked]) -> Vec<GrantRequest> {
        let request = |asked: &Asked| {
            let mut parts: Vec<Coverage> = asked.parts.iter().map(|&p| self.coverage(p)).collect();
            GrantRequest {
                kind: match asked.exclusive {
                    true => LeaseKind::Exclusive,
                    false => LeaseKind::ReadOnly,
                },
                class: GrantClass::Ordinary,
                delegation: asked.delegation,
                footprint: asked.footprint,
                region: Some(self.region),
                coverage: match asked.union {
                    // A union may stand among the parts of another one.
                    true if parts.len() % 4 == 3 => {
                        let rest = parts.split_off(parts.len() / 2);
                        parts.insert(1, Coverage::Union(rest));
                        Coverage::Union(parts)
                    }
                    true => Coverage::Union(parts),
                    false => parts.remove(0),
                },
                holder: Pid(asked.holder),
                parent: None,
                manager: false,
            }
        };
        plan.iter().map(request).collect()
    }

    /// `issuer` asks for `plan`, and then for its acceptance. `alone`: nothing happens in between.
    fn lend(&mut self, issuer: u64, plan: &[Asked], alone: bool, seen: &mut Seen) {
        if plan.is_empty() {
            return;
        }
        let ctx = self.context(issuer);
        let mut requests = self.requests(plan);
        let parents = |requests: &[GrantRequest]| -> Vec<Option<LeaseIdx>> {
            requests.iter().map(|request| request.parent).collect()
        };
        let first = self.answer(issuer, plan);
        let verdict = self.t.validate_grants(&ctx, &mut requests).verdict;
        let told = (verdict.map(|()| parents(&requests))).map_err(|r| (r.category, r.request));
        assert_eq!(told, first, "{issuer} asks {plan:?}: {}", self.state());
        match first {
            Ok(_) => seen.accepted += 1,
            Err((ErrorCategory::OwnershipError, _)) => seen.refused[0] += 1,
            Err((ErrorCategory::InvalidFootprint, _)) => seen.refused[1] += 1,
            Err(_) => seen.refused[2] += 1,
        }
        if !few_parts(&requests) {
            seen.many += 1;
            seen.many_of_a_holder += usize::from(issuer != OWNER);
        }
        self.t.reserve_grants_of(&ctx, &requests);
        if !alone {
            match self.d.below(8) {
                0 => self.unregister(Some(plan)),
                1 => {
                    // A process has its loans when it starts, so nobody lends the issuer one now.
                    let (other, mut theirs) = self.draw_plan();
                    theirs.retain(|asked| asked.holder != issuer);
                    if other != issuer {
                        self.lend(other, &theirs, true, seen);
                    }
                }
                2 => self.give_back(Some(issuer)),
                _ => {}
            }
        }
        // The coverage is as old as the first question, so that a part which has ended since then may
        // be refused as one that overlaps: the request is the model's or an earlier one.
        let second = self.answer(issuer, plan);
        seen.changed += usize::from(second.is_ok() != first.is_ok());
        let mut scratch = std::mem::take(&mut self.t.grants.scratch);
        let checked = {
            let _zone = NoAllocZone::enter();
            (self.t).validate_plan(&ctx, &mut requests, Acceptance::Plan, &mut scratch)
        };
        self.t.grants.scratch = scratch;
        assert_eq!(
            checked.is_ok(),
            second.is_ok(),
            "{plan:?}: {}",
            self.state()
        );
        let leases: Vec<LeaseIdx> = (0..plan.len() as u32)
            .map(|n| LeaseIdx::new(self.leases + n, 0))
            .collect();
        let installed = self.t.install_grants(&ctx, &mut requests, &leases);
        match (installed, second) {
            (Err(refusal), Err((_, i))) => assert!(refusal.request <= i, "{}", self.state()),
            (Ok(()), Ok(expected)) => {
                assert_eq!(parents(&requests), expected, "{}", self.state());
                self.leases += plan.len() as u32;
                for ((asked, parent), lease) in plan.iter().zip(expected).zip(leases) {
                    self.loans.push(Loan {
                        lease,
                        parent,
                        slots: self.slots(&asked.parts),
                        asked: asked.clone(),
                    });
                }
            }
            (told, expected) => panic!("{told:?}, not {expected:?}: {}", self.state()),
        }
    }

    /// A registration ends, one of `plan`'s half the time, unless a loan depends on it (§4.13.5).
    fn unregister(&mut self, plan: Option<&[Asked]>) {
        let mut part = 1 + self.d.below(self.footprints.len() as u64 - 1) as usize;
        if let Some(asked) = plan.and_then(|plan| plan.first())
            && self.d.below(2) == 0
        {
            part = self.one_of(&asked.parts);
        }
        // The whole region is no registration.
        if part == 0 {
            return;
        }
        let lent = |loan: &Loan| loan.asked.parts.contains(&part);
        let expected = match self.footprints[part].ended {
            true => Err(ErrorCategory::InvalidFootprint),
            false if self.loans.iter().any(lent) => Err(ErrorCategory::BorrowConflict),
            false => Ok(()),
        };
        let told = self.t.unregister(OWNER, self.footprints[part].id);
        assert_eq!(told, expected, "{part}: {}", self.state());
        self.footprints[part].ended |= told.is_ok();
    }

    /// A loan returns that nothing is lent on from, and that is not `but`'s.
    fn give_back(&mut self, but: Option<u64>) {
        let lent_on = |l: &Loan| self.loans.iter().any(|o| o.parent == Some(l.lease));
        let leaves: Vec<usize> = (self.loans.iter().enumerate())
            .filter(|(_, loan)| !lent_on(loan) && Some(loan.asked.holder) != but)
            .map(|(at, _)| at)
            .collect();
        if !leaves.is_empty() {
            let at = self.one_of(&leaves);
            let loan = self.loans.remove(at);
            let grant = {
                let _zone = NoAllocZone::enter();
                self.t.remove_grant(loan.lease)
            };
            assert!(grant.is_some(), "{loan:?}: {}", self.state());
        }
    }

    /// Whether `pid` may do `op` at a slot (§4.15.4, §4.15.5): under an exclusive loan the innermost
    /// holder alone, and who holds a read-only one lent on from it reads; without one the owner and the
    /// holders read, and the owner writes where nothing is lent.
    fn admits(&self, pid: u64, slot: Slots, op: Access) -> bool {
        let over: Vec<&Loan> = (self.loans.iter())
            .filter(|loan| loan.slots & slot != 0)
            .collect();
        let mut readers = over.iter().filter(|loan| !loan.asked.exclusive);
        let innermost = (over.iter())
            .filter(|loan| loan.asked.exclusive)
            .max_by_key(|loan| self.chain(Some(loan.lease)).len());
        match (innermost, op) {
            (None, Access::Read) => pid == OWNER || readers.any(|l| l.asked.holder == pid),
            (None, Access::Write) => pid == OWNER && over.is_empty(),
            (Some(l), Access::Read) => {
                l.asked.holder == pid || readers.any(|l| l.asked.holder == pid)
            }
            (Some(l), Access::Write) => l.asked.holder == pid && readers.next().is_none(),
        }
    }

    /// Random accesses, and what the tables count.
    fn check(&mut self, seen: &mut Seen) {
        for _ in 0..24 {
            let object = self.d.below(OBJECTS as u64) as usize;
            let first = self.d.below(u64::from(SLOTS)) as u32;
            let len = match self.d.below(2) {
                0 => 1,
                _ => (1 + self.d.below(4) as u32).min(SLOTS - first),
            };
            let pid = match self.d.below(8) {
                0 => STRANGER,
                1..=5 if !self.loans.is_empty() => self.one_of(&self.loans.clone()).asked.holder,
                _ => OWNER,
            };
            let (target, hash, sub) = self.objects[object];
            let ctx = self.context(pid);
            for op in [Access::Read, Access::Write] {
                // Of a loan, one part has them all.
                let has_all = |&part: &usize| match self.footprints[part].covers {
                    Covers::Subregion(_) => {
                        self.footprints[part].slots & slots_of(object, first, len) != 0
                    }
                    Covers::Range(of, from, n) => {
                        of == object && from <= first && first + len <= from + n
                    }
                };
                let together = |loan: &Loan| {
                    loan.asked.holder == pid
                        && (op == Access::Read || loan.asked.exclusive)
                        && loan.asked.parts.iter().any(has_all)
                };
                let each =
                    (first..first + len).all(|s| self.admits(pid, slots_of(object, s, 1), op));
                let expected = each && (pid == OWNER || self.loans.iter().any(together));
                let probe = SlotProbe {
                    target,
                    hash,
                    first,
                    len,
                    named: false,
                };
                let tag = self.subregions[sub].0.tag();
                let told = self.t.verdict_at(&ctx, tag, op, || Some(probe)).verdict;
                let access = (pid, op, object, first, len);
                assert_eq!(told.is_ok(), expected, "{access:?}: {}", self.state());
                seen.together += usize::from(expected && len > 1 && pid != OWNER);
                seen.apart += usize::from(each && !expected);
            }
        }
        let is_range = |part: &&usize| matches!(self.footprints[**part].covers, Covers::Range(..));
        let parts = self.loans.iter().flat_map(|loan| &loan.asked.parts);
        let grants = &self.t.grants;
        assert_eq!(grants.ranges.len(), parts.filter(is_range).count());
        let of_ranges = |loan: &&Loan| loan.asked.parts.iter().all(|part| is_range(&part));
        let of_ranges = self.loans.iter().filter(of_ranges).count();
        assert_eq!(grants.ranged_in(self.region) as usize, of_ranges);
        let listed = grants.subtrees_of(self.region).len();
        assert_eq!(listed + of_ranges, self.loans.len(), "{}", self.state());
    }

    /// What a failure says.
    fn state(&self) -> String {
        let (seed, loans, footprints) = (self.seed, &self.loans, &self.footprints);
        format!("seed {seed}\nloans {loans:?}\nfootprints {footprints:?}")
    }
}

/// The seeds: those of `MT_LENT_UNIONS_SEEDS`, or the first ones.
fn seeds() -> Range<u64> {
    let Ok(text) = std::env::var("MT_LENT_UNIONS_SEEDS") else {
        return 0..3_000;
    };
    let bounds = text
        .split_once("..")
        .expect("MT_LENT_UNIONS_SEEDS=first..end");
    let [first, end] = [bounds.0, bounds.1].map(|n| n.parse().expect("a number"));
    first..end
}

#[test]
fn random_loans_of_unions_are_accepted_and_admit_as_sets_of_slots_say() {
    let (seeds, mut seen) = (seeds(), Seen::default());
    let runs = (seeds.end - seeds.start) as usize;
    for seed in seeds {
        let mut run = Run::new(seed);
        for _ in 0..40 {
            match run.d.below(10) {
                0..=5 => {
                    let (issuer, plan) = run.draw_plan();
                    run.lend(issuer, &plan, false, &mut seen);
                }
                6..=8 => run.give_back(None),
                _ => run.unregister(None),
            }
            run.check(&mut seen);
        }
        while !run.loans.is_empty() {
            run.give_back(None);
            run.check(&mut seen);
        }
        assert!(run.t.grants.is_empty(), "{}", run.state());
        assert_eq!(run.t.region(run.region).unwrap().lent_whole, 0);
    }
    // Each kind of answer comes often enough for the runs to say something of it.
    let often = seen.accepted > 4 * runs
        && seen.refused.iter().all(|&refused| refused > 2 * runs)
        && seen.many > 5 * runs
        && seen.many_of_a_holder > runs
        && 4 * seen.changed > runs
        && seen.together > 8 * runs
        && 4 * seen.apart > runs;
    assert!(often || runs < 1_000, "{runs} runs: {seen:?}");
}

#[test]
fn a_large_request_is_compared_by_its_own_parts_alone() {
    // §4.16.3: the requests of a plan are looked up one after the other. The first of two large ones reads
    // a subregion that is lent for reading already, and the second writes slots that nobody has. It is
    // accepted: what the first one names is none of its concern.
    let lent = 1;
    let ranges_apart = |run: &Run| -> Vec<usize> {
        let ranges = SUBREGIONS..run.footprints.len();
        ranges.filter(|&range| !run.contains(lent, range)).collect()
    };
    // A region with a member in that subregion and enough ranges in others, which overlap nowhere.
    let fits = |run: &Run| {
        !run.seed.is_multiple_of(3)
            && run.footprints[lent].slots != 0
            && ranges_apart(run).len() >= 40
    };
    let mut run = (0..).map(Run::new).find(fits).unwrap();
    let (apart, mut seen) = (ranges_apart(&run), Seen::default());
    let mut asked = |parts: Vec<usize>, exclusive, holder| {
        let ids: Vec<FootprintId> = parts.iter().map(|&part| run.footprints[part].id).collect();
        Asked {
            footprint: run.t.create_union(run.region, &ids).unwrap(),
            union: true,
            parts,
            exclusive,
            delegation: Delegation::None,
            holder,
        }
    };
    let reads = asked(vec![lent], false, 11);
    let first = asked([&[lent][..], &apart[..20]].concat(), false, 12);
    let second = asked(apart[20..40].to_vec(), true, 13);
    run.lend(OWNER, &[reads], true, &mut seen);
    run.lend(OWNER, &[first, second], true, &mut seen);
    assert_eq!((run.loans.len(), seen.many), (3, 1));
    run.check(&mut seen);
}
