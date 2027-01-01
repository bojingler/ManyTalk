//! Idle actors in the image (ADR-017 H, amended in M4 slice 0; ADR-014 §5, assumption A7).
//!
//! An image is saved only when every actor is idle — no active turn, an empty queue, no waiting
//! sender — after `manytalk build` ran the executor to quiescence. [`Interpreter::persist_actors`]
//! then builds two persisted roots beside the value-domain state (root 0):
//!
//! - **root 1**, the actor table: a runtime-protected Array with one [`actor_table_entry`] per
//!   idle accepting actor, in spawn order — the reference (whose `ACTOR` slot holds the actor's
//!   id, slot and generation), the behaviour, the root tags of the actor's regions, state,
//!   mailbox and scheduling fields, name, reporter, environment. Terminated actors do not travel
//!   (layout version 4): a reference to one that the image keeps restores as the reference of a
//!   terminated actor, because its id names nobody in the restored table.
//! - **root 2**, the session's high-water marks ([`session_marks`]) `{ regionCount. nextTag.
//!   actorSlots. footprintCount }`: every region id and tag the saving session issued, so that the
//!   restore retires them all — an id or a tag a saved object may carry (a stale descriptor, a
//!   retained alias) is never issued again —; per slot of the actor table the generation its next
//!   actor takes (`nil` for a retired slot), so that an actor id a saved reference or control
//!   carries never names a later actor; and the number of footprints it issued, so that a saved
//!   `FootprintDescriptor` stays invalid: no registration travels.
//!
//! The roots exist whenever the session ever had an actor or issued a footprint; an image of
//! another session carries root 0 only. Objects keep their region's subdivision tag in H1 across
//! the save, so [`Interpreter::restore_actors`] recreates each actor region with its root tag
//! (`AuthorityTables::restore_region`) after retiring the saved ids, and rebuilds the actor
//! table (`Ledger::restore_actors`) with every actor at its saved id. M3 persists plain regions
//! only: a save refuses an actor region that is sealed or in escrow, was made by `OwnedRegion
//! create` (its descriptor and control name it by an id the restore does not keep), or has
//! registered subregions or ranges. A restored actor has no spawner, so only its own turns may
//! close it.
//!
//! Outside transactions only (ADR-019 C.11; assumption A7): a save runs once the session is
//! quiescent, and `Heap::save` refuses while an attempt is open; a restore runs before any process
//! does. The trusted stores fill the runtime-protected Arrays the save allocates; the trusted reads
//! are of the persisted tables and of runtime-protected references.

use mt_authority::{Domain, NUMBER_LIMIT, RegionId};
use mt_core::layout::{actor_reference, actor_table_entry, session_marks, well_known_classes};
use mt_core::{ActorId, Oop, Pid, PoolId, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_ledger::{ActorInit, ActorState, Admission};

use crate::actors::read_actor_id;
use crate::placeholders::global_names;
use crate::runtime::{rt_bytes, rt_int, rt_set_slot, rt_slot, small};
use crate::{Interpreter, VmError};

/// Index of the actor table among the persisted roots (root 0 is the value-domain state).
pub const ACTOR_TABLE_ROOT: usize = 1;
/// Index of the session marks `{ regionCount. nextTag. actorSlots. footprintCount }`.
pub const AUTHORITY_MARKS_ROOT: usize = 2;

/// What one travelling actor carries into the image, decided before anything is allocated.
struct Plan {
    aid: ActorId,
    tags: Vec<u32>,
}

impl Interpreter {
    /// "actor 'name'", or "an unnamed actor (identity hash N)" (no table index, §31).
    pub fn actor_label(&self, heap: &Heap, aid: ActorId) -> String {
        let fields = self.ledger.with_actor(aid, |r| (r.name, r.reference));
        let Some((name, reference)) = fields else {
            return "an unknown actor".to_owned();
        };
        if name.is_reference()
            && let Ok(bytes) = rt_bytes(heap, name)
        {
            return format!("actor '{}'", String::from_utf8_lossy(bytes));
        }
        if reference.is_reference() {
            format!(
                "an unnamed actor (identity hash {})",
                heap.ident_hash(reference)
            )
        } else {
            "an unnamed actor".to_owned()
        }
    }

    /// Builds persisted roots 1 and 2 of an image save (see the module documentation), or
    /// answers `None` when the session never had an actor and never issued a footprint — the image
    /// then carries root 0 only, as before M3. Refuses, before allocating anything, an actor that is not idle ("actor 'X'
    /// is not idle") or holds a region the image cannot carry; a terminated actor does not
    /// travel. Allocates with the interpreter as its roots (no process runs any more); the
    /// answered oops are valid until the next allocation, which the caller makes with them
    /// rooted (`mt_boot::save_heap`).
    pub fn persist_actors(&mut self, heap: &mut Heap) -> Result<Option<[Oop; 2]>, String> {
        let marks = self.ledger.actor_slot_marks();
        if marks.is_empty() && self.authority.next_footprint_id() == 0 {
            return Ok(None);
        }
        // The session marks record the tag high-water mark: the workers' batches of reserved
        // subdivision records give their unused tails at the top back first (ADR-021 E.4 f; no
        // process runs any more), so the mark counts the tags issued.
        self.authority.close_batches();
        let ids = self.ledger.actor_ids();
        let mut plans = Vec::with_capacity(ids.len());
        for aid in ids {
            let Some((state, idle, initialized, regions)) = self.ledger.with_actor(aid, |r| {
                (r.state, r.is_idle(), r.initialized, r.regions.clone())
            }) else {
                // Reclaimed since the ids were listed: it has terminated, it does not travel.
                continue;
            };
            match state {
                ActorState::Terminated => {}
                ActorState::Accepting if idle && initialized => {
                    let mut tags = Vec::with_capacity(regions.len());
                    for raw in regions {
                        let region = RegionId(raw);
                        // Regions that left the actor (a transfer out, escrow) stay behind.
                        if self.authority.region(region).map(|r| r.domain)
                            != Some(Domain::Actor(aid))
                        {
                            continue;
                        }
                        let tag = self.authority.persistable_region(region).map_err(|what| {
                            format!(
                                "{} holds {what}, which an image cannot carry: it saves plain actor regions only",
                                self.actor_label(heap, aid)
                            )
                        })?;
                        tags.push(tag.0);
                    }
                    plans.push(Plan { aid, tags });
                }
                _ => return Err(format!("{} is not idle", self.actor_label(heap, aid))),
            }
        }
        let base = self.scratch.len();
        let built = self.build_actor_roots(heap, &plans, &marks, base);
        let roots = built.map(|()| [self.scratch[base], self.scratch[base + 1]]);
        self.scratch.truncate(base);
        roots.map(Some).map_err(|e| e.to_string())
    }

    /// Allocates the roots for `plans` and the actor table's slot `marks` and leaves them on
    /// the scratch holder at `base` (the table, then the session marks).
    fn build_actor_roots(
        &mut self,
        heap: &mut Heap,
        plans: &[Plan],
        marks: &[Option<u32>],
        base: usize,
    ) -> Result<(), VmError> {
        let array = self.require_class(well_known_classes::ARRAY)?;
        let runtime_array = |len: usize| AllocRequest::pointers(array, len).with_tag(Tag::RUNTIME);
        let table = self.alloc_rooted(heap, &mut [], runtime_array(plans.len()))?;
        self.scratch.push(table);
        for (i, plan) in plans.iter().enumerate() {
            let tags = self.alloc_rooted(heap, &mut [], runtime_array(plan.tags.len()))?;
            for (k, tag) in plan.tags.iter().enumerate() {
                rt_set_slot(heap, tags, k, small(i64::from(*tag)))?;
            }
            self.scratch.push(tags);
            let entry =
                self.alloc_rooted(heap, &mut [], runtime_array(actor_table_entry::SLOT_COUNT))?;
            let tags = self.scratch.pop().expect("pushed above");
            // The record's oops, read after the allocations (the collector updates them).
            let aid = plan.aid;
            let nil = self.nil;
            let fields = self.ledger.with_actor(aid, |r| {
                (
                    r.reference,
                    r.behaviour,
                    r.capacity,
                    r.admission,
                    r.pool,
                    r.band,
                    r.name,
                    r.reporter,
                    r.environment,
                )
            });
            let Some((reference, behaviour, capacity, admission, pool, band, name, reporter, env)) =
                fields
            else {
                return Err(VmError::Layout("an actor record vanished during the save"));
            };
            let or_nil = |oop: Oop| if oop.is_null() { nil } else { oop };
            use actor_table_entry as e;
            rt_set_slot(heap, entry, e::REFERENCE, reference)?;
            rt_set_slot(heap, entry, e::BEHAVIOUR, or_nil(behaviour))?;
            rt_set_slot(heap, entry, e::REGION_TAGS, tags)?;
            rt_set_slot(heap, entry, e::STATE, small(ActorState::Accepting as i64))?;
            let capacity = capacity.map_or(nil, |c| small(i64::from(c)));
            rt_set_slot(heap, entry, e::CAPACITY, capacity)?;
            let admission = match admission {
                Admission::Reject => 0,
                Admission::Wait => 1,
            };
            rt_set_slot(heap, entry, e::ADMISSION, small(admission))?;
            rt_set_slot(heap, entry, e::POOL, small(i64::from(pool.0)))?;
            rt_set_slot(heap, entry, e::BAND, small(i64::from(band)))?;
            rt_set_slot(heap, entry, e::NAME, or_nil(name))?;
            rt_set_slot(heap, entry, e::REPORTER, or_nil(reporter))?;
            rt_set_slot(heap, entry, e::ENVIRONMENT, or_nil(env))?;
            let table = self.scratch[base];
            rt_set_slot(heap, table, i, entry)?;
        }
        let slots = self.alloc_rooted(heap, &mut [], runtime_array(marks.len()))?;
        for (i, mark) in marks.iter().enumerate() {
            let mark = mark.map_or(self.nil, |generation| small(i64::from(generation)));
            rt_set_slot(heap, slots, i, mark)?;
        }
        self.scratch.push(slots);
        let session = self.alloc_rooted(heap, &mut [], runtime_array(session_marks::SLOT_COUNT))?;
        let slots = self.scratch.pop().expect("pushed above");
        // The region high-water mark, not the live regions: ids are never reissued, and since
        // M4.0 the tables hold regions by id (ADR-018 A.7, G.3), so a retired region leaves a gap.
        let regions = self.authority.next_region_id() as i64;
        rt_set_slot(heap, session, session_marks::REGION_COUNT, small(regions))?;
        rt_set_slot(
            heap,
            session,
            session_marks::NEXT_TAG,
            small(i64::from(self.authority.next_tag())),
        )?;
        rt_set_slot(heap, session, session_marks::ACTOR_SLOTS, slots)?;
        rt_set_slot(
            heap,
            session,
            session_marks::FOOTPRINT_COUNT,
            small(self.authority.next_footprint_id() as i64),
        )?;
        self.scratch.push(session);
        Ok(())
    }

    /// Takes from every footprint descriptor of an opened image what it covered: the registrations have
    /// ended with the saved session, so whoever has kept a descriptor holds nothing by it (§4.12.4;
    /// ADR-018's amendment on what a descriptor holds). Not at the save, since that session goes on.
    /// Walks the image once; [`restore_actors`](Self::restore_actors) asks for it only if the saved
    /// session had issued footprints. Allocates nothing.
    fn release_saved_descriptors(&self, heap: &Heap) {
        let Some(class) = self.global_class(heap, global_names::FOOTPRINT_DESCRIPTOR) else {
            return;
        };
        for chunk in heap.chunks() {
            let mut at = chunk.start;
            while at < chunk.top {
                let object = Oop::from_address(heap.base() + 8 * at as u64);
                at += heap.object_words(object);
                if heap.class_index(object) == class {
                    crate::primitives::release_saved(heap.shared(), object);
                }
            }
        }
    }

    /// Restores the actors of an opened image from its persisted roots (see the module
    /// documentation) into this interpreter's fresh ledger and authority tables: the saved
    /// region ids retired, every actor region recreated with its root tag (ascending), the
    /// remaining saved tags retired, the actor table rebuilt with every actor at its saved id and
    /// every other slot at its saved mark. Answers the number of actors; 0 for an image without
    /// root 1. Allocates nothing.
    pub fn restore_actors(&mut self, heap: &Heap, roots: &[Oop]) -> Result<usize, String> {
        let (Some(&table), Some(&marks)) =
            (roots.get(ACTOR_TABLE_ROOT), roots.get(AUTHORITY_MARKS_ROOT))
        else {
            return Ok(0);
        };
        let bad = |what: &str| format!("the persisted actor table is malformed: {what}");
        if self.ledger.actor_count() != 0 || self.authority.next_region_id() != 1 {
            return Err("actors are restored into a fresh session only".to_owned());
        }
        if !table.is_reference()
            || !marks.is_reference()
            || heap.len(marks) < session_marks::SLOT_COUNT
        {
            return Err(bad("roots 1 and 2"));
        }
        let int = |oop: Oop, index: usize| rt_int(heap, oop, index).map_err(|_| bad("a field"));
        let count = |index: usize, whose: &str| {
            let count = int(marks, index)?;
            u64::try_from(count)
                .ok()
                .filter(|&count| count <= NUMBER_LIMIT / 2)
                .ok_or_else(|| bad(&format!("the {whose} count")))
        };
        let regions = count(session_marks::REGION_COUNT, "region")?;
        let next_tag =
            u32::try_from(int(marks, session_marks::NEXT_TAG)?).map_err(|_| bad("the next tag"))?;
        let slots =
            rt_slot(heap, marks, session_marks::ACTOR_SLOTS).map_err(|_| bad("the actor slots"))?;
        if !slots.is_reference() {
            return Err(bad("the actor slots"));
        }
        let footprints = count(session_marks::FOOTPRINT_COUNT, "footprint")?;
        let mut slot_marks = Vec::with_capacity(heap.len(slots));
        for k in 0..heap.len(slots) {
            let mark = rt_slot(heap, slots, k).map_err(|_| bad("an actor slot"))?;
            slot_marks.push(if mark == self.nil {
                None
            } else {
                Some(
                    mark.small_integer_value()
                        .and_then(|m| u32::try_from(m).ok())
                        .ok_or_else(|| bad("an actor slot"))?,
                )
            });
        }
        let count = heap.len(table);
        let mut entries = Vec::with_capacity(count);
        let mut by_tag = Vec::new();
        for i in 0..count {
            let entry = rt_slot(heap, table, i).map_err(|_| bad("an entry"))?;
            if !entry.is_reference() || heap.len(entry) < actor_table_entry::SLOT_COUNT {
                return Err(bad("an entry"));
            }
            let reference = rt_slot(heap, entry, actor_table_entry::REFERENCE)
                .map_err(|_| bad("a reference"))?;
            if !reference.is_reference() || heap.len(reference) < actor_reference::SLOT_COUNT {
                return Err(bad("a reference"));
            }
            let aid = read_actor_id(heap, reference, actor_reference::ACTOR)
                .ok_or_else(|| bad("a reference's actor id"))?;
            let tags = rt_slot(heap, entry, actor_table_entry::REGION_TAGS)
                .map_err(|_| bad("the region tags"))?;
            for k in 0..heap.len(tags) {
                let tag = u32::try_from(int(tags, k)?).map_err(|_| bad("a region tag"))?;
                by_tag.push((tag, i));
            }
            entries.push((entry, reference, aid));
        }
        self.authority.retire_regions(regions);
        self.authority.retire_footprints(footprints);
        if footprints > 0 {
            self.release_saved_descriptors(heap);
        }
        by_tag.sort_unstable();
        let mut restored: Vec<Vec<(u32, u64)>> = vec![Vec::new(); count];
        for (tag, i) in by_tag {
            let region = self
                .authority
                .restore_region(Domain::Actor(entries[i].2), Tag(tag))
                .map_err(|e| bad(&e.to_string()))?;
            restored[i].push((tag, region.0));
        }
        self.authority.retire_tags(next_tag);
        let mut actors = Vec::with_capacity(count);
        for (i, (entry, reference, aid)) in entries.into_iter().enumerate() {
            use actor_table_entry as e;
            let field = |index: usize| rt_slot(heap, entry, index).map_err(|_| bad("a field"));
            // Only idle accepting actors travel (layout version 4).
            if int(entry, e::STATE)? != ActorState::Accepting as i64 {
                return Err(bad("a state"));
            }
            let capacity = match field(e::CAPACITY)? {
                c if c == self.nil => None,
                c => Some(
                    c.small_integer_value()
                        .and_then(|c| u32::try_from(c).ok())
                        .ok_or_else(|| bad("a capacity"))?,
                ),
            };
            let admission = match int(entry, e::ADMISSION)? {
                0 => Admission::Reject,
                1 => Admission::Wait,
                _ => return Err(bad("an admission")),
            };
            let pool = u8::try_from(int(entry, e::POOL)?).map_err(|_| bad("a pool"))?;
            let band = u8::try_from(int(entry, e::BAND)?).map_err(|_| bad("a band"))?;
            // The home region first: the entry's own tag order.
            let tags = field(e::REGION_TAGS)?;
            let mut regions = Vec::with_capacity(restored[i].len());
            for k in 0..heap.len(tags) {
                let tag = int(tags, k)? as u32;
                if let Some((_, region)) = restored[i].iter().find(|(t, _)| *t == tag) {
                    regions.push(*region);
                }
            }
            let init = ActorInit {
                reference,
                name: field(e::NAME)?,
                behaviour: field(e::BEHAVIOUR)?,
                capacity,
                admission,
                pool: PoolId(pool),
                band,
                reporter: field(e::REPORTER)?,
                // It has started, and nothing else asks.
                reporter_named: true,
                environment: field(e::ENVIRONMENT)?,
                spawner: Pid(0),
            };
            actors.push((aid, init, regions));
        }
        self.ledger
            .restore_actors(&slot_marks, actors)
            .map_err(|e| bad(&e))
    }
}
