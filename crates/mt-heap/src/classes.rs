//! The class table: `ClassIndex → ClassRecord` (ADR-001: the record holds the optional value
//! descriptor).
//!
//! Since M2 slice 2 (ADR-011 A.2 step 5, the spike's recommendation 8) the table is
//! append-only over atomics and every method takes `&self`: a send reads
//! [`ClassTable::get`] without a lock (one `Relaxed` load per word of the record), class
//! definition appends under a small mutex and publishes the new length with a `Release` store,
//! and record mutation (`set`) is a reflective modification that runs under the structured-op
//! discipline of the caller. The collector traces the three oops of every record in place while
//! the world is stopped. Capacity is reserved at creation ([`CLASS_CAPACITY`] records, zeroed
//! lazily by the operating system); the 24-bit class index of ADR-001 remains the hard bound.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use mt_core::{Branch, ClassIndex, Format, Oop};

/// Records a class table reserves (zeroed virtual memory until touched).
pub const CLASS_CAPACITY: usize = 1 << 20;

/// What the heap knows about a class. The Smalltalk-level class object and the value descriptor
/// (built by `mt-values`) are heap objects referenced from here and traced as roots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassRecord {
    /// The class name as a Symbol (a heap object), or [`Oop::NULL`] while booting.
    pub name_symbol: Oop,
    /// The class object itself, or [`Oop::NULL`] while booting.
    pub class_object: Oop,
    /// Format of the instances.
    pub format: Format,
    /// Branch of the instances (§1).
    pub branch: Branch,
    /// Number of named instance variables (fixed slots) of an instance.
    pub instance_size: u32,
    /// The superclass, or `None` for a root class.
    pub superclass: Option<ClassIndex>,
    /// The value descriptor object for a value class (§1.7); `None` for identity classes and
    /// until `mt-values` installs one.
    pub descriptor: Option<Oop>,
}

/// What a program may do to the instances of a class beside the class's own protocol (§28.2): make one
/// without a creation operation, copy one field for field, store into one by reflection. A class has
/// the rule of its superclass or a stricter one ([`ClassTable::set_raw_rules`]), and no rule is ever
/// loosened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum RawRule {
    /// All of them, as the instance's own state allows.
    #[default]
    Open,
    /// No instance is made without a creation operation: the runtime alone completes the values of the
    /// class, or has made all there are.
    NoRawInstance,
    /// None of them: the instances are protected runtime objects.
    Protected,
}

/// Class indices of the immediate kinds, so that `class_index_of` can answer for any oop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImmediateClasses {
    /// Class of SmallInteger immediates.
    pub small_integer: Option<ClassIndex>,
    /// Class of Character immediates.
    pub character: Option<ClassIndex>,
    /// Class of SmallFloat immediates, which is that of every Float.
    pub small_float: Option<ClassIndex>,
}

impl ImmediateClasses {
    /// Each index is packed as `index + 1` in 21 bits (0 = none), so the three fit one word.
    /// The 24-bit index bound of ADR-001 exceeds 21 bits, but the table this build reserves
    /// ([`CLASS_CAPACITY`], 2²⁰ records) stays within it; a larger reservation widens the
    /// fields.
    const FIELD_BITS: u32 = 21;
    const FIELD_MASK: u64 = (1 << Self::FIELD_BITS) - 1;

    fn pack(self) -> u64 {
        let field = |c: Option<ClassIndex>| match c {
            Some(c) => (u64::from(c.get()) + 1) & Self::FIELD_MASK,
            None => 0,
        };
        field(self.small_integer)
            | field(self.character) << Self::FIELD_BITS
            | field(self.small_float) << (2 * Self::FIELD_BITS)
    }

    fn unpack(word: u64) -> ImmediateClasses {
        let field = |shift: u32| {
            let v = (word >> shift) & Self::FIELD_MASK;
            (v != 0).then(|| ClassIndex::new((v - 1) as u32).expect("packed from an index"))
        };
        ImmediateClasses {
            small_integer: field(0),
            character: field(Self::FIELD_BITS),
            small_float: field(2 * Self::FIELD_BITS),
        }
    }
}

/// Class table failures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassTableError {
    /// All indices of the reservation (or the 2²⁴ of the header field) are taken.
    Full,
    /// The index has no record.
    NoSuchClass(ClassIndex),
}

impl std::fmt::Display for ClassTableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClassTableError::Full => f.write_str("the class table is full"),
            ClassTableError::NoSuchClass(i) => write!(f, "class index {} has no record", i.get()),
        }
    }
}

impl std::error::Error for ClassTableError {}

/// One record as five atomic words: the three oops, `format | branch | superclass present | raw rule`,
/// and `instance_size | superclass << 32`. The raw rule is no part of the record: who stores a record
/// keeps the rule.
#[repr(C)]
struct Slot {
    name_symbol: AtomicU64,
    class_object: AtomicU64,
    descriptor: AtomicU64,
    meta: AtomicU64,
    sizes: AtomicU64,
}

const META_BRANCH: u64 = 1 << 8;
const META_SUPER_PRESENT: u64 = 1 << 9;
const META_NO_RAW_INSTANCE: u64 = 1 << 10;
const META_PROTECTED: u64 = 1 << 11;
const META_RAW_RULE: u64 = META_NO_RAW_INSTANCE | META_PROTECTED;

impl Slot {
    fn load(&self) -> ClassRecord {
        let meta = self.meta.load(Ordering::Relaxed);
        let sizes = self.sizes.load(Ordering::Relaxed);
        let descriptor = self.descriptor.load(Ordering::Relaxed);
        ClassRecord {
            name_symbol: Oop::from_raw(self.name_symbol.load(Ordering::Relaxed)),
            class_object: Oop::from_raw(self.class_object.load(Ordering::Relaxed)),
            format: Format::from_u8((meta & 0xFF) as u8).unwrap_or(Format::Pointers),
            branch: if meta & META_BRANCH != 0 {
                Branch::Value
            } else {
                Branch::Identity
            },
            instance_size: sizes as u32,
            superclass: (meta & META_SUPER_PRESENT != 0)
                .then(|| ClassIndex::new((sizes >> 32) as u32))
                .flatten(),
            descriptor: (descriptor != 0).then(|| Oop::from_raw(descriptor)),
        }
    }

    fn raw_rule(&self) -> RawRule {
        match self.meta.load(Ordering::Relaxed) & META_RAW_RULE {
            0 => RawRule::Open,
            META_NO_RAW_INSTANCE => RawRule::NoRawInstance,
            _ => RawRule::Protected,
        }
    }

    /// Makes the rule `rule`, where that is stricter.
    fn restrict(&self, rule: RawRule) {
        let bits = match rule {
            RawRule::Open => 0,
            RawRule::NoRawInstance => META_NO_RAW_INSTANCE,
            RawRule::Protected => META_RAW_RULE,
        };
        self.meta.fetch_or(bits, Ordering::Relaxed);
    }

    fn store(&self, r: &ClassRecord) {
        let mut meta = u64::from(r.format as u8);
        meta |= self.meta.load(Ordering::Relaxed) & META_RAW_RULE;
        if r.branch == Branch::Value {
            meta |= META_BRANCH;
        }
        let mut sizes = u64::from(r.instance_size);
        if let Some(s) = r.superclass {
            meta |= META_SUPER_PRESENT;
            sizes |= u64::from(s.get()) << 32;
        }
        self.name_symbol
            .store(r.name_symbol.raw(), Ordering::Relaxed);
        self.class_object
            .store(r.class_object.raw(), Ordering::Relaxed);
        self.descriptor
            .store(r.descriptor.map_or(0, |d| d.raw()), Ordering::Relaxed);
        self.meta.store(meta, Ordering::Relaxed);
        self.sizes.store(sizes, Ordering::Relaxed);
    }
}

/// The class table. Indices are dense and handed out in definition order.
pub struct ClassTable {
    slots: Box<[Slot]>,
    len: AtomicUsize,
    define: Mutex<()>,
    immediates: AtomicU64,
}

impl std::fmt::Debug for ClassTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClassTable")
            .field("len", &self.len())
            .field("immediates", &self.immediates())
            .finish()
    }
}

impl Default for ClassTable {
    fn default() -> ClassTable {
        ClassTable::with_capacity(CLASS_CAPACITY)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ClassTable {
    /// An empty table able to hold `capacity` records (bounded by the 24-bit index).
    pub fn with_capacity(capacity: usize) -> ClassTable {
        let capacity = capacity.min(ClassIndex::MAX as usize + 1);
        let words = crate::space::zeroed_words(capacity * 5);
        let len = words.len() / 5;
        let raw: *mut AtomicU64 = Box::into_raw(words).cast::<AtomicU64>();
        // SAFETY: `Slot` is `repr(C)` of five `AtomicU64`s with no padding, so `5 * capacity`
        // zeroed atomics are exactly `capacity` zeroed slots at the same allocation; the box is
        // reconstructed once with the matching length, and zero is a valid state of every field.
        let slots =
            unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(raw.cast::<Slot>(), len)) };
        let table = ClassTable {
            slots,
            len: AtomicUsize::new(0),
            define: Mutex::new(()),
            immediates: AtomicU64::new(0),
        };
        drop(lock(&table.define));
        table
    }

    /// Number of defined classes.
    pub fn len(&self) -> usize {
        self.len.load(Ordering::Acquire)
    }

    /// `true` when no class is defined.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Records the table can hold.
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// The record of `index`, if defined (a copy; the table is shared by every worker).
    #[inline]
    pub fn get(&self, index: ClassIndex) -> Option<ClassRecord> {
        let i = index.get() as usize;
        if i >= self.len() {
            return None;
        }
        Some(self.slots[i].load())
    }

    /// The raw rule of `index` (§28.2); [`RawRule::Open`] without a record.
    #[inline]
    pub fn raw_rule(&self, index: ClassIndex) -> RawRule {
        let i = index.get() as usize;
        if i >= self.len() {
            return RawRule::Open;
        }
        self.slots[i].raw_rule()
    }

    /// Gives each of `classes` its rule, and every class below it: once, when the session knows its
    /// kernel classes. An image says nothing about the rules. One walk of the table, and another as often
    /// as a class stands before its superclass in it.
    pub fn set_raw_rules(&self, classes: impl IntoIterator<Item = (ClassIndex, RawRule)>) {
        let _guard = lock(&self.define);
        for (index, rule) in classes {
            if let Some(slot) = self.slots[..self.len()].get(index.get() as usize) {
                slot.restrict(rule);
            }
        }
        let mut changed = true;
        while changed {
            changed = false;
            for slot in &self.slots[..self.len()] {
                let above = self.rule_above(slot.load().superclass);
                if above > slot.raw_rule() {
                    slot.restrict(above);
                    changed = true;
                }
            }
        }
    }

    fn rule_above(&self, superclass: Option<ClassIndex>) -> RawRule {
        superclass.map_or(RawRule::Open, |index| self.raw_rule(index))
    }

    /// Appends a class and returns its index. It has the raw rule of its superclass.
    pub fn define(&self, record: ClassRecord) -> Result<ClassIndex, ClassTableError> {
        let _guard = lock(&self.define);
        let i = self.len.load(Ordering::Acquire);
        if i >= self.slots.len() || i > ClassIndex::MAX as usize {
            return Err(ClassTableError::Full);
        }
        let index = ClassIndex::new(i as u32).ok_or(ClassTableError::Full)?;
        self.slots[i].store(&record);
        self.slots[i].restrict(self.rule_above(record.superclass));
        self.len.store(i + 1, Ordering::Release);
        Ok(index)
    }

    /// Replaces the record of an existing class (a reflective modification; the caller runs it
    /// under the structured-op discipline, one writer at a time).
    pub fn set(&self, index: ClassIndex, record: ClassRecord) -> Result<(), ClassTableError> {
        let i = index.get() as usize;
        if i >= self.len() {
            return Err(ClassTableError::NoSuchClass(index));
        }
        self.slots[i].store(&record);
        self.slots[i].restrict(self.rule_above(record.superclass));
        Ok(())
    }

    /// The immediate class indices.
    #[inline]
    pub fn immediates(&self) -> ImmediateClasses {
        ImmediateClasses::unpack(self.immediates.load(Ordering::Relaxed))
    }

    /// Sets the immediate class indices (once, at boot).
    pub fn set_immediates(&self, immediates: ImmediateClasses) {
        self.immediates.store(immediates.pack(), Ordering::Relaxed);
    }

    /// Every `(index, record)` pair in index order (copies).
    pub fn iter(&self) -> impl Iterator<Item = (ClassIndex, ClassRecord)> + '_ {
        (0..self.len()).map(|i| {
            (
                ClassIndex::new(i as u32).expect("dense indices"),
                self.slots[i].load(),
            )
        })
    }

    /// Visits every oop held by the table (the collector's root enumeration; the world is
    /// stopped, so load-visit-store is exclusive).
    pub(crate) fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        for i in 0..self.len() {
            let slot = &self.slots[i];
            for word in [&slot.name_symbol, &slot.class_object] {
                let mut oop = Oop::from_raw(word.load(Ordering::Relaxed));
                visitor(&mut oop);
                word.store(oop.raw(), Ordering::Relaxed);
            }
            let raw = slot.descriptor.load(Ordering::Relaxed);
            if raw != 0 {
                let mut oop = Oop::from_raw(raw);
                visitor(&mut oop);
                slot.descriptor.store(oop.raw(), Ordering::Relaxed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(size: u32) -> ClassRecord {
        ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: Format::Pointers,
            branch: Branch::Identity,
            instance_size: size,
            superclass: None,
            descriptor: None,
        }
    }

    #[test]
    fn define_get_set_and_iterate() {
        let t = ClassTable::with_capacity(8);
        assert!(t.is_empty());
        let a = t.define(record(1)).unwrap();
        let b = t.define(record(2)).unwrap();
        assert_eq!((a.get(), b.get(), t.len()), (0, 1, 2));
        assert_eq!(t.get(b).unwrap().instance_size, 2);
        assert_eq!(t.get(ClassIndex::new(2).unwrap()), None);
        t.set(a, record(7)).unwrap();
        assert_eq!(t.get(a).unwrap().instance_size, 7);
        assert_eq!(
            t.set(ClassIndex::new(9).unwrap(), record(0)),
            Err(ClassTableError::NoSuchClass(ClassIndex::new(9).unwrap()))
        );
        assert_eq!(
            t.iter()
                .map(|(i, r)| (i.get(), r.instance_size))
                .collect::<Vec<_>>(),
            vec![(0, 7), (1, 2)]
        );
        assert_eq!(ClassTableError::Full.to_string(), "the class table is full");
        let mut visited = 0;
        t.trace(&mut |_| visited += 1);
        assert_eq!(
            visited, 4,
            "name and class object of each record; no descriptors"
        );
        for _ in 2..8 {
            t.define(record(0)).unwrap();
        }
        assert_eq!(t.define(record(0)), Err(ClassTableError::Full));
        assert_eq!(t.capacity(), 8);
        assert!(format!("{t:?}").contains("len: 8"));
    }

    /// §28.2: a class below a protected one is protected, whether it stood in the table before the rules
    /// were given or came later, in whatever order, and no later record of it changes that.
    #[test]
    fn a_class_has_the_raw_rule_of_the_one_above_or_a_stricter_one() {
        let below = |superclass: u32| ClassRecord {
            superclass: ClassIndex::new(superclass),
            ..record(0)
        };
        let t = ClassTable::with_capacity(16);
        let root = t.define(record(0)).unwrap();
        // Class 1 stands before its superclass 2, and 2 before 3.
        let (low, middle) = (t.define(below(2)).unwrap(), t.define(below(3)).unwrap());
        let high = t.define(below(0)).unwrap();
        let (number, beside) = (t.define(below(0)).unwrap(), t.define(below(0)).unwrap());
        t.set_raw_rules([(high, RawRule::Protected), (number, RawRule::NoRawInstance)]);
        let later = t.define(below(low.get())).unwrap();
        let special = t.define(below(number.get())).unwrap();
        for class in [high, middle, low, later] {
            assert_eq!(t.raw_rule(class), RawRule::Protected, "{class:?}");
        }
        for class in [number, special] {
            assert_eq!(t.raw_rule(class), RawRule::NoRawInstance, "{class:?}");
        }
        for class in [root, beside, ClassIndex::new(15).unwrap()] {
            assert_eq!(t.raw_rule(class), RawRule::Open, "{class:?}");
        }
        t.set(later, below(root.get())).unwrap();
        assert_eq!(t.raw_rule(later), RawRule::Protected);
        t.set(beside, below(low.get())).unwrap();
        assert_eq!(t.raw_rule(beside), RawRule::Protected);
        t.set_raw_rules([(high, RawRule::NoRawInstance), (high, RawRule::Open)]);
        assert_eq!(t.raw_rule(high), RawRule::Protected);
        assert_eq!(t.get(high), Some(below(0)), "the record says nothing of it");
    }

    #[test]
    fn records_round_trip_through_the_packed_words() {
        let t = ClassTable::with_capacity(4);
        let sup = t.define(record(0)).unwrap();
        let full = ClassRecord {
            name_symbol: Oop::from_raw(0x1000),
            class_object: Oop::from_raw(0x2000),
            format: Format::Bytes,
            branch: Branch::Value,
            instance_size: 0xFFFF_FFFF,
            superclass: Some(sup),
            descriptor: Some(Oop::from_raw(0x3000)),
        };
        let i = t.define(full).unwrap();
        assert_eq!(t.get(i), Some(full));
        let imm = ImmediateClasses {
            small_integer: Some(ClassIndex::new(5).unwrap()),
            character: None,
            small_float: Some(ClassIndex::new(0).unwrap()),
        };
        t.set_immediates(imm);
        assert_eq!(t.immediates(), imm);
        assert_eq!(
            ClassTable::default().immediates(),
            ImmediateClasses::default()
        );
        let mut visited = 0;
        t.trace(&mut |o| {
            visited += 1;
            *o = Oop::from_raw(o.raw() + 8);
        });
        assert_eq!(visited, 5);
        assert_eq!(t.get(i).unwrap().descriptor, Some(Oop::from_raw(0x3008)));
    }
}
