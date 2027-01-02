//! **What lies in the region first** (§4.17.4; ADR-011's amendment of the same name): the look that spares a
//! message the walk through everything that its sender holds ([`crate::unit_members`]).
//!
//! An object of the unit that nobody reaches from its root may still be held by the sender, and only a walk
//! through the sender's storage tells. But it matters only if the object may not go along. So the objects that
//! lie in the region are judged first, one after the other and without asking who holds them
//! ([`mt_heap::Stretches`]), together with the values they refer to. Most of the time all of them may go. Then
//! so may every member, whoever holds it, and nothing has to be left out. Otherwise the look says nothing, for
//! the object in the way may be one that nobody holds, and the walks decide.
//!
//! Where several units go together (§15.11.3), all of their regions are looked at, and a reference from one into another
//! is as good as one within it: the object that it designates is judged where it lies.
//!
//! A weak slot and an ephemeron's count like any other here. What they designate in the region goes along, and
//! what they designate elsewhere, if it may not go, leaves the decision to the walks.

use std::ops::Range;

use mt_authority::boundary::{Member, Receiving, Units, judge_member};
use mt_authority::{AuthorityTables, RegionId};
use mt_core::{Oop, Tag};
use mt_heap::{Heap, Roots, StretchWalk};
use mt_process::Process;

use crate::Interpreter;
use crate::unit_members::{Found, STEP};

/// Something may not go along, or there is no room to tell.
struct Undecided;

/// What a look at a region has found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// Everything that lies there may go along.
    MayGo,
    /// Something may not. Whether anybody holds it is another question.
    SomethingMayNot,
    /// It isn't known where the objects lie.
    Unknown,
}

/// The look at one region.
struct RegionLook<'a> {
    region: RegionId,
    /// This unit, and the others that go along with it.
    units: &'a Units,
    /// The tag of its ordinary objects, and the last two seen that are others': of a unit that goes along, and of none. Most
    /// objects have one of the three.
    own: Tag,
    along: Tag,
    other: Tag,
    recipient: Receiving,
    lying: StretchWalk,
    /// The object of the region whose slots are being judged, and the next of them. A long one takes several steps.
    at: Option<(Oop, usize)>,
    /// Values and read-only objects that an object of the region refers to, and those behind them.
    values: Found,
}

impl RegionLook<'_> {
    /// Whether an object with the tag `tag` lies in one of the units.
    fn goes_along(&mut self, tables: &AuthorityTables, tag: Tag) -> bool {
        if tag == self.own || tag == self.along {
            return true;
        }
        if tag == self.other || tag.0 < Tag::FIRST_SUBDIVISION {
            return false;
        }
        let along = (tables.region_of_tag(tag)).is_some_and(|region| self.units.contains(region));
        *(if along {
            &mut self.along
        } else {
            &mut self.other
        }) = tag;
        along
    }

    /// Judges `oop`, which something of the unit designates.
    fn judge(&mut self, heap: &Heap, tables: &AuthorityTables, oop: Oop) -> Result<(), Undecided> {
        if !oop.is_reference() || oop == heap.nil() {
            return Ok(());
        }
        // An object of a unit is judged where it lies.
        if self.goes_along(tables, heap.tag(oop)) || heap.is_reference_free(oop) {
            return Ok(());
        }
        if self.values.contains(oop) {
            return Ok(());
        }
        match judge_member(heap, tables, oop, self.units, self.recipient) {
            Ok(Member::Whole | Member::Theirs) => Ok(()),
            Ok(Member::Inside) => self.values.add(oop).map(drop).map_err(|_| Undecided),
            Err(_) => Err(Undecided),
        }
    }

    /// Goes on for about [`STEP`] objects and slots; `true` once everything has been judged.
    fn step(&mut self, heap: &Heap, tables: &AuthorityTables) -> Result<bool, Undecided> {
        let mut budget = STEP;
        while budget > 0 {
            if let Some((value, from)) = self.values.next(&mut budget) {
                if !heap.format(value).holds_oops() {
                    self.values.looked(0, 0);
                    continue;
                }
                let len = tables.boundary_kinds().judged_slots(heap, value);
                for i in self.values.paid(from, len, &mut budget) {
                    self.judge(heap, tables, heap.slot(value, i))?;
                }
                continue;
            }
            if let Some((oop, from)) = self.at.take() {
                let len = tables.boundary_kinds().judged_slots(heap, oop);
                let to = len.min(from + budget);
                for i in from..to {
                    self.judge(heap, tables, heap.slot(oop, i))?;
                }
                budget -= to - from;
                self.at = (to < len).then_some((oop, to));
                continue;
            }
            let Some(oop) = self.lying.next(heap) else {
                return Ok(true);
            };
            budget -= 1;
            let tag = heap.tag(oop);
            if tag != self.own && tables.region_of_tag(tag) != Some(self.region) {
                continue;
            }
            judge_member(heap, tables, oop, self.units, self.recipient).map_err(|_| Undecided)?;
            if heap.format(oop).holds_oops() {
                self.at = Some((oop, 0));
            }
        }
        Ok(false)
    }
}

impl Interpreter {
    /// Whether everything that lies in `regions`, and their roots in the scratch slots `roots`, may go to `recipient`
    /// together. `units` has the same regions. A GC point.
    pub(crate) fn all_regions_may_go(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        roots: &Range<usize>,
        regions: &[RegionId],
        units: &Units,
        recipient: Receiving,
    ) -> Look {
        let mut all = Look::MayGo;
        for (&region, root) in regions.iter().zip(roots.clone()) {
            match self.whole_region_may_go(heap, process, root, region, units, recipient) {
                Look::MayGo => {}
                Look::Unknown => all = Look::Unknown,
                Look::SomethingMayNot => return Look::SomethingMayNot,
            }
        }
        if all == Look::MayGo {
            self.unit_looks += regions.len() as u64;
        }
        all
    }

    /// Whether everything that lies in `region`, and the root of its unit in the scratch slot `root`, may go to
    /// `recipient` with the others of `units`. A GC point: another worker's stop is answered between two steps.
    fn whole_region_may_go(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        root: usize,
        region: RegionId,
        units: &Units,
        recipient: Receiving,
    ) -> Look {
        let look = {
            let tables = self.authority.read();
            let Some((record, Some(stretches))) = tables.region_to_allocate_in(region) else {
                return Look::Unknown;
            };
            let Some(lying) = stretches.walk(heap) else {
                return Look::Unknown;
            };
            let mut look = RegionLook {
                region,
                units,
                own: record.root_sub.tag(),
                along: record.root_sub.tag(),
                other: Tag::RUNTIME,
                recipient,
                lying,
                at: None,
                values: Found::default(),
            };
            (look.judge(heap, &tables, self.scratch[root]).is_ok()).then_some(look)
        };
        let Some(mut look) = look else {
            return Look::SomethingMayNot;
        };
        loop {
            self.authority.give_way();
            match look.step(heap, &self.authority.read()) {
                Ok(true) => break,
                Ok(false) => {}
                Err(Undecided) => return Look::SomethingMayNot,
            }
            // A run that forces collections forces one here, where another worker's could be.
            if heap.gc_stress_every() != 0 {
                return Look::Unknown;
            }
            if heap.attention() != 0 {
                process.authority.flush();
                let mut roots: [&mut dyn Roots; 2] = [process, self];
                heap.safepoint(&mut roots);
                if !look.lying.holds(heap) {
                    return Look::Unknown;
                }
            }
        }
        #[cfg(feature = "heap-verify")]
        self.assert_nothing_missed(heap, process, region);
        Look::MayGo
    }

    /// How many units went because everything in their region could, on this worker.
    #[doc(hidden)]
    pub fn unit_looks(&self) -> u64 {
        self.unit_looks
    }

    /// Goes through the whole heap for an object of `region` that the look has not seen.
    #[cfg(feature = "heap-verify")]
    fn assert_nothing_missed(&mut self, heap: &mut Heap, process: &mut Process, region: RegionId) {
        use std::collections::HashSet;
        let authority = std::sync::Arc::clone(&self.authority);
        let stop = self.stop_world(heap, process);
        let tables = authority.read();
        let mut seen = HashSet::new();
        let (_, stretches) = (tables.region_to_allocate_in(region)).expect("the region lives");
        // A collection while this worker waited for the stop leaves nothing to compare.
        let Some(mut lying) = stretches.and_then(|stretches| stretches.walk(&stop)) else {
            return;
        };
        if stretches.is_some_and(|stretches| stretches.leave_out()) {
            // Whether what was left behind is held by nobody is what `assert_everybody_agrees` finds out.
            return;
        }
        while let Some(oop) = lying.next(&stop) {
            seen.insert(oop);
        }
        stop.each_object(|oop| {
            assert!(
                tables.region_of_tag(stop.tag(oop)) != Some(region) || seen.contains(&oop),
                "{oop:?} lies in {region:?}, and nobody has noted it"
            );
        });
    }
}
