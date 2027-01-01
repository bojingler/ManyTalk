//! The **representation size** of values, to which every size limit applies (§1.4 "Shared
//! components", §19.8), and the walk that measures it.
//!
//! A value is counted by what it is, not by how it was built: each distinct representation among
//! the value and its components counts once, however many paths reach it and however often it was
//! built, so that two values that are `==` count alike. The count is a pair:
//!
//! | | Counts |
//! |---|---|
//! | **nodes** | one for each field of each distinct representation, and one for each position the holder of the set declares ([`Representations::position`]) |
//! | **bytes** | the elements of each distinct representation without fields: a text's UTF-8 bytes, a byte sequence's bytes, a word value's words of eight bytes, a character's UTF-8 bytes, a number's bits ([`number_bytes`]) |
//!
//! **A number** counts by the bits of its representation, eight to a byte, rounded up (§1.4's
//! table): an integer by the bits of its magnitude, at least one; a fraction by those of its
//! numerator and of its denominator; a scaled decimal by those of its scale besides; a float by its
//! 64. Neither the immediate form of a small integer nor the sign adds anything, and the numerator,
//! the denominator and the scale are elements of their number, no components of their own.
//!
//! [`Representations`] holds the distinct representations found so far, as records in an order in
//! which every component comes before its container. [`Representations::add`] brings a value in: a
//! walk with a stack of its own, which visits each component of the value once whatever its sharing
//! and nesting, and finds the record of a component by its class and its content or the records of
//! its fields. Two components are therefore told apart or merged by one look at their own fields:
//! no comparison descends, and the cost is linear in the stored size of what is added.
//!
//! **Limits nest.** [`Representations::open`] starts one, [`Representations::close`] ends it, and an
//! addition counts under every open limit that has not counted the representation yet. A value that
//! does not fit under one of them is refused as a whole ([`Refusal`]) and leaves nothing behind.
//!
//! The set holds one reference for each record. Its holder traces them
//! ([`Representations::trace`]) and may put a copy in the place of the value a record was made from
//! ([`Representations::replace`]), which is the same value (§1.2).

use std::collections::HashMap;
use std::hash::BuildHasherDefault;

use mt_core::{AllocationClass, Branch, ClassIndex, Format, Oop, OopKind};
use mt_heap::{Heap, mix64};

use crate::KnownClasses;
use crate::bigint::magnitude_bits;
use crate::compare::OopHasher;

/// Why a value cannot be added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It would exceed an open limit's nodes.
    Nodes,
    /// It would exceed an open limit's bytes.
    Bytes,
    /// The walk's working storage could not be had.
    Exhausted,
}

/// A value brought into the set ([`Representations::add`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Added {
    /// The record of the value itself.
    pub root: usize,
    /// The first record this addition made; it made every one from here on.
    pub first_new: usize,
}

/// A part of a record that is no completed value: an identity object, or a word that is no value.
const NO_RECORD: u32 = u32::MAX;

/// One distinct representation.
#[derive(Clone, Copy, Debug)]
struct Record {
    /// Its class; `None` for an immediate without a class.
    class: Option<ClassIndex>,
    /// The hash of its class and its content or parts.
    shape: u64,
    /// The record made before this one with the same shape, or [`NO_RECORD`].
    earlier: u32,
    /// Where the records of its fields begin in `parts`, and how many there are.
    first_part: u32,
    part_count: u32,
    /// The bytes of its content; 0 for a value with fields.
    bytes: usize,
    /// When a limit counted it last; 0 for not yet.
    counted: u32,
}

/// How far a set had come ([`Representations::mark`]).
#[derive(Clone, Debug)]
pub struct Mark {
    records: usize,
    limits: Vec<Limit>,
}

/// One open limit.
#[derive(Clone, Copy, Debug)]
struct Limit {
    /// When it was opened: it has counted exactly the records counted since.
    opened: u32,
    nodes: usize,
    bytes: usize,
    max_nodes: usize,
    max_bytes: usize,
}

/// A value with fields whose components are being brought in.
struct Open {
    value: Oop,
    /// Its next field.
    next: usize,
    /// Where the records of its fields begin among the operands.
    first: usize,
}

/// What one look at a component says.
enum Look {
    /// Its record, or [`NO_RECORD`].
    Part(u32),
    /// A value whose fields come first.
    Fields,
}

/// The distinct representations of what one holder carries, and its limits (the module's text).
#[derive(Debug, Default)]
pub struct Representations {
    known: Option<KnownClasses>,
    /// The value of each record.
    values: Vec<Oop>,
    records: Vec<Record>,
    parts: Vec<u32>,
    /// The latest record of each shape.
    by_shape: HashMap<u64, u32, BuildHasherDefault<OopHasher>>,
    /// The record of each object met since the last collection: a component that several paths reach
    /// is one word. Only a shortcut: whatever is missing is found by its shape.
    places: HashMap<Oop, u32, BuildHasherDefault<OopHasher>>,
    limits: Vec<Limit>,
    clock: u32,
}

impl Representations {
    /// Empties the set and gives it the classes of the numbers.
    pub fn begin(&mut self, known: Option<KnownClasses>) {
        *self = Representations {
            known,
            ..Representations::default()
        };
    }

    /// Hands every reference of the set to `visitor`, which may move it.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.values.iter_mut().for_each(visitor);
        self.collected();
    }

    /// A collection ran: an address may name another object now.
    pub fn collected(&mut self) {
        self.places.clear();
    }

    /// Opens a limit of `max_nodes` and `max_bytes` on what is added until it is closed. What was
    /// added before counts under it once it is added again.
    pub fn open(&mut self, max_nodes: usize, max_bytes: usize) {
        self.clock += 1;
        self.limits.push(Limit {
            opened: self.clock,
            nodes: 0,
            bytes: 0,
            max_nodes,
            max_bytes,
        });
    }

    /// Closes the limit opened last.
    pub fn close(&mut self) {
        self.limits.pop();
    }

    /// The nodes every open limit still admits.
    pub fn nodes_left(&self) -> usize {
        let left = |limit: &Limit| limit.max_nodes - limit.nodes;
        self.limits.iter().map(left).min().unwrap_or(usize::MAX)
    }

    /// The bytes every open limit still admits.
    pub fn bytes_left(&self) -> usize {
        let left = |limit: &Limit| limit.max_bytes - limit.bytes;
        self.limits.iter().map(left).min().unwrap_or(usize::MAX)
    }

    /// Where the set stands, for [`back_to`](Self::back_to).
    pub fn mark(&self) -> Mark {
        Mark {
            records: self.records.len(),
            limits: self.limits.clone(),
        }
    }

    /// Takes back everything added and counted since `mark`, under the one limit that was open
    /// then and is now: it had counted every record of the time.
    pub fn back_to(&mut self, mark: Mark) {
        debug_assert!(
            mark.limits.len() == 1 && self.limits.len() == 1,
            "a mark is taken and used under one limit"
        );
        self.limits = mark.limits;
        self.forget_from(mark.records);
    }

    /// Counts one node for a position of the holder's own — a field of a payload, an element of a
    /// sequence, a description. `false`, and nothing counted, where a limit is spent.
    #[must_use]
    pub fn position(&mut self) -> bool {
        let room = self.nodes_left() > 0;
        if room {
            self.limits.iter_mut().for_each(|limit| limit.nodes += 1);
        }
        room
    }

    /// Whether `value` itself, this very object, was added since the last collection.
    pub fn holds(&self, value: Oop) -> bool {
        self.places.contains_key(&value)
    }

    /// The value of `class` in the set whose content is `bytes`. Looks at every record.
    pub fn with_bytes(&self, heap: &Heap, class: ClassIndex, bytes: &[u8]) -> Option<Oop> {
        let holds = |&value: &Oop| {
            value.is_reference()
                && heap.class_index(value) == class
                && heap.format(value) == Format::Bytes
                && heap.bytes(value) == bytes
        };
        self.values.iter().copied().find(|value| holds(value))
    }

    /// How many distinct representations the set holds.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The value of `record`.
    pub fn value(&self, record: usize) -> Oop {
        self.values[record]
    }

    /// Puts `copy`, which is `==` to it, in the place of the value of `record`.
    pub fn replace(&mut self, record: usize, copy: Oop) {
        self.values[record] = copy;
    }

    /// What field `index` of the value of `record` holds, with a component as its record's value.
    pub fn field(&self, heap: &Heap, record: usize, index: usize) -> Oop {
        match self.parts_of(record)[index] {
            NO_RECORD => heap.slot(self.values[record], index),
            component => self.values[component as usize],
        }
    }

    /// How many fields the value of `record` has; 0 for one without fields, a number included.
    pub fn field_count(&self, record: usize) -> usize {
        self.records[record].part_count as usize
    }

    /// Adds `value` with all its components and counts them under every open limit; `Ok(None)` for
    /// anything but a completed value, which counts nothing. Its working storage is native memory
    /// in proportion to the stored size of `value`; it allocates nothing in the heap.
    ///
    /// # Errors
    ///
    /// The [`Refusal`]; the set and its counts are as they were.
    pub fn add(&mut self, heap: &Heap, value: Oop) -> Result<Option<Added>, Refusal> {
        let first_new = self.records.len();
        let added = self.bring_in(heap, value).and_then(|root| {
            if root == NO_RECORD {
                return Ok(None);
            }
            self.count(root)?;
            Ok(Some(Added {
                root: root as usize,
                first_new,
            }))
        });
        if added.is_err() {
            self.forget_from(first_new);
        }
        added
    }

    /// The record of `value`, made with those of its components where there is none.
    fn bring_in(&mut self, heap: &Heap, value: Oop) -> Result<u32, Refusal> {
        let mut fresh = Fresh {
            nodes: self.nodes_left(),
            bytes: self.bytes_left(),
        };
        let mut open: Vec<Open> = Vec::new();
        // The records of the fields looked at so far, those of the innermost open value last.
        let mut operands: Vec<u32> = Vec::new();
        let mut look = self.look(heap, value, &mut fresh)?;
        let mut current = value;
        loop {
            match look {
                Look::Part(part) => {
                    room(heap, &mut operands)?;
                    operands.push(part);
                }
                Look::Fields => {
                    // No record of so many fields exists under the first limit, which counted all.
                    if self
                        .limits
                        .first()
                        .is_some_and(|l| heap.len(current) > l.max_nodes)
                    {
                        return Err(Refusal::Nodes);
                    }
                    room(heap, &mut open)?;
                    open.push(Open {
                        value: current,
                        next: 0,
                        first: operands.len(),
                    });
                }
            }
            loop {
                let Some(innermost) = open.last_mut() else {
                    return Ok(operands[0]);
                };
                if innermost.next < heap.len(innermost.value) {
                    current = heap.slot(innermost.value, innermost.next);
                    innermost.next += 1;
                    look = self.look(heap, current, &mut fresh)?;
                    break;
                }
                let Open { value, first, .. } = open.pop().expect("the innermost open value");
                let record = self.with_fields(heap, value, &operands[first..], &mut fresh)?;
                self.place(heap, value, record)?;
                operands.truncate(first);
                operands.push(record);
            }
        }
    }

    /// One look at `value`: its record where it is known or has no fields.
    fn look(&mut self, heap: &Heap, value: Oop, fresh: &mut Fresh) -> Result<Look, Refusal> {
        match value.kind() {
            OopKind::Null | OopKind::Deferred => {
                return Ok(Look::Part(NO_RECORD));
            }
            OopKind::SmallInteger | OopKind::Character | OopKind::SmallFloat => {}
            OopKind::Reference => {
                if let Some(&record) = self.places.get(&value) {
                    return Ok(Look::Part(record));
                }
                if heap.branch(value) != Branch::Value || !heap.is_completed(value) {
                    return Ok(Look::Part(NO_RECORD));
                }
            }
        }
        let Some(bytes) = content_bytes(self.known.as_ref(), heap, value) else {
            return Ok(Look::Fields);
        };
        let class = heap.class_index_of(value);
        let content = if value.is_reference() {
            u64::from(heap.ident_hash(value))
        } else {
            value.raw()
        };
        let shape = mix64(class_word(class) ^ mix64(content));
        let known = self.find(shape, |set, record| {
            set.records[record].class == class && same_content(heap, set.values[record], value)
        });
        let record = match known {
            Some(record) => record,
            None => self.make(heap, value, shape, &[], bytes, fresh)?,
        };
        if value.is_reference() {
            self.place(heap, value, record)?;
        }
        Ok(Look::Part(record))
    }

    /// The record of `value`, whose fields have the records `parts`.
    fn with_fields(
        &mut self,
        heap: &Heap,
        value: Oop,
        parts: &[u32],
        fresh: &mut Fresh,
    ) -> Result<u32, Refusal> {
        let class = heap.class_index_of(value);
        let mut shape = class_word(class);
        for (index, &part) in parts.iter().enumerate() {
            let part = if part != NO_RECORD {
                u64::from(part) | 1 << 33
            } else {
                // An address may change, an identity hash does not (§2.4).
                let field = heap.slot(value, index);
                if field.is_reference() {
                    u64::from(heap.ident_hash(field)) | 1 << 32
                } else {
                    field.raw()
                }
            };
            shape = mix64(shape).wrapping_add(part);
        }
        let shape = mix64(shape);
        let known = self.find(shape, |set, record| {
            set.records[record].class == class
                && set.parts_of(record) == parts
                && parts.iter().enumerate().all(|(index, &part)| {
                    part != NO_RECORD
                        || heap.slot(set.values[record], index) == heap.slot(value, index)
                })
        });
        match known {
            Some(record) => Ok(record),
            None => self.make(heap, value, shape, parts, 0, fresh),
        }
    }

    /// The record of `shape` that is `same`.
    fn find(&self, shape: u64, same: impl Fn(&Self, usize) -> bool) -> Option<u32> {
        let mut candidate = self.by_shape.get(&shape).copied()?;
        while candidate != NO_RECORD {
            if same(self, candidate as usize) {
                return Some(candidate);
            }
            candidate = self.records[candidate as usize].earlier;
        }
        None
    }

    /// Makes the record of `value`, unless the records made by this addition do not fit any more: no
    /// open limit has counted one of them.
    fn make(
        &mut self,
        heap: &Heap,
        value: Oop,
        shape: u64,
        parts: &[u32],
        bytes: usize,
        fresh: &mut Fresh,
    ) -> Result<u32, Refusal> {
        fresh.nodes = fresh.nodes.checked_sub(parts.len()).ok_or(Refusal::Nodes)?;
        fresh.bytes = fresh.bytes.checked_sub(bytes).ok_or(Refusal::Bytes)?;
        let number = |n: usize| u32::try_from(n).ok().filter(|&n| n != NO_RECORD);
        let (Some(record), Some(first_part)) =
            (number(self.records.len()), number(self.parts.len()))
        else {
            return Err(Refusal::Exhausted);
        };
        room(heap, &mut self.records)?;
        room(heap, &mut self.values)?;
        if self.parts.try_reserve(parts.len()).is_err() || self.by_shape.try_reserve(1).is_err() {
            return Err(Refusal::Exhausted);
        }
        self.parts.extend_from_slice(parts);
        self.values.push(value);
        self.records.push(Record {
            class: heap.class_index_of(value),
            shape,
            earlier: self.by_shape.insert(shape, record).unwrap_or(NO_RECORD),
            first_part,
            part_count: parts.len() as u32,
            bytes,
            counted: 0,
        });
        Ok(record)
    }

    /// Remembers the record of the object `value`.
    fn place(&mut self, heap: &Heap, value: Oop, record: u32) -> Result<(), Refusal> {
        if self.places.len() == self.places.capacity()
            && (heap.working_storage_fault(AllocationClass::Reporting)
                || self.places.try_reserve(1).is_err())
        {
            return Err(Refusal::Exhausted);
        }
        self.places.insert(value, record);
        Ok(())
    }

    /// Counts `root` and its components under each open limit that has not counted them. A limit
    /// that has counted a record has counted its components, and so has every limit around it.
    fn count(&mut self, root: u32) -> Result<(), Refusal> {
        let Some(innermost) = self.limits.last().map(|limit| limit.opened) else {
            return Ok(());
        };
        let before = self.limits.clone();
        // The records counted here with the time they were counted before.
        let mut counted: Vec<(u32, u32)> = Vec::new();
        let mut waiting = vec![root];
        let mut exhausted = false;
        while let Some(index) = waiting.pop() {
            let record = &mut self.records[index as usize];
            if record.counted >= innermost {
                continue;
            }
            if counted.try_reserve(1).is_err()
                || waiting.try_reserve(record.part_count as usize).is_err()
            {
                exhausted = true;
                break;
            }
            for limit in self.limits.iter_mut().rev() {
                if limit.opened <= record.counted {
                    break;
                }
                limit.nodes += record.part_count as usize;
                limit.bytes += record.bytes;
            }
            counted.push((index, record.counted));
            record.counted = self.clock;
            let spent =
                |limit: &Limit| limit.nodes > limit.max_nodes || limit.bytes > limit.max_bytes;
            if self.limits.iter().any(spent) {
                break;
            }
            let parts =
                record.first_part as usize..(record.first_part + record.part_count) as usize;
            waiting.extend(self.parts[parts].iter().filter(|&&part| part != NO_RECORD));
        }
        let refusal = if exhausted {
            Refusal::Exhausted
        } else if self.limits.iter().any(|l| l.nodes > l.max_nodes) {
            Refusal::Nodes
        } else if self.limits.iter().any(|l| l.bytes > l.max_bytes) {
            Refusal::Bytes
        } else {
            return Ok(());
        };
        self.limits = before;
        for (index, earlier) in counted {
            self.records[index as usize].counted = earlier;
        }
        Err(refusal)
    }

    /// Takes back the records from `first` on.
    fn forget_from(&mut self, first: usize) {
        if first == self.records.len() {
            return;
        }
        while self.records.len() > first {
            let record = self.records.pop().expect("a record to take back");
            self.parts.truncate(record.first_part as usize);
            match record.earlier {
                NO_RECORD => self.by_shape.remove(&record.shape),
                earlier => self.by_shape.insert(record.shape, earlier),
            };
        }
        self.values.truncate(first);
        self.places.clear();
    }

    fn parts_of(&self, record: usize) -> &[u32] {
        let record = &self.records[record];
        &self.parts[record.first_part as usize..(record.first_part + record.part_count) as usize]
    }
}

/// What the records one addition makes may still take.
struct Fresh {
    nodes: usize,
    bytes: usize,
}

fn class_word(class: Option<ClassIndex>) -> u64 {
    class.map_or(0, |class| u64::from(class.get()) + 1)
}

/// Room for one more element, fallibly: a failure injected for the reporting allocations falls on
/// such a request too.
fn room<T>(heap: &Heap, vec: &mut Vec<T>) -> Result<(), Refusal> {
    if vec.len() == vec.capacity()
        && (heap.working_storage_fault(AllocationClass::Reporting) || vec.try_reserve(1).is_err())
    {
        return Err(Refusal::Exhausted);
    }
    Ok(())
}

/// The bytes the completed value or immediate `value` counts for its content, or `None` for a value
/// with fields (the module's table).
fn content_bytes(known: Option<&KnownClasses>, heap: &Heap, value: Oop) -> Option<usize> {
    if let Some(bytes) = number_bytes(known, heap, value) {
        return Some(bytes);
    }
    if !value.is_reference() {
        let character = value.character_value().and_then(char::from_u32);
        return Some(character.map_or(4, char::len_utf8));
    }
    match heap.format(value) {
        Format::Bytes => Some(heap.len(value)),
        Format::Words => Some(heap.len(value) * 8),
        _ => None,
    }
}

/// The size of the number `value` in bytes: the bits §1.4's table gives its representation, divided
/// by eight and rounded up. `None` for anything but a number.
pub fn number_bytes(known: Option<&KnownClasses>, heap: &Heap, value: Oop) -> Option<usize> {
    let bits = if value.is_small_integer() {
        integer_bits(heap, value)
    } else if value.is_small_float() {
        64
    } else {
        let known = known?;
        if !value.is_reference() || !heap.is_completed(value) {
            return None;
        }
        let class = heap.class_index(value);
        if class == known.float {
            64
        } else if class == known.large_integer {
            integer_bits(heap, value)
        } else if class == known.fraction || known.scaled_decimal == Some(class) {
            (0..heap.len(value))
                .map(|index| integer_bits(heap, heap.slot(value, index)))
                .sum()
        } else {
            return None;
        }
    };
    Some(usize::try_from(bits.div_ceil(8)).unwrap_or(usize::MAX))
}

/// The bits of the magnitude of an integer, at least one.
fn integer_bits(heap: &Heap, integer: Oop) -> u64 {
    let bits = match integer.small_integer_value() {
        Some(value) => u64::from(u64::BITS - value.unsigned_abs().leading_zeros()),
        None if integer.is_reference() && heap.format(integer) == Format::Bytes => {
            magnitude_bits(heap.bytes(integer))
        }
        None => 0,
    };
    bits.max(1)
}

/// Whether two values of one class without fields, or two numbers of one class, are `==`.
fn same_content(heap: &Heap, a: Oop, b: Oop) -> bool {
    if a == b {
        return true;
    }
    if !a.is_reference() || !b.is_reference() || heap.format(a) != heap.format(b) {
        return false;
    }
    match heap.format(a) {
        Format::Bytes => heap.bytes(a) == heap.bytes(b),
        Format::Words => {
            heap.len(a) == heap.len(b)
                && (0..heap.len(a)).all(|index| heap.word(a, index) == heap.word(b, index))
        }
        // A fraction or a scaled decimal: integers, one level down.
        _ => {
            heap.len(a) == heap.len(b)
                && (0..heap.len(a))
                    .all(|index| same_content(heap, heap.slot(a, index), heap.slot(b, index)))
        }
    }
}

#[cfg(test)]
#[path = "representation_tests.rs"]
mod tests;
