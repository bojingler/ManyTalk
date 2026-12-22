//! **The image's symbol table, hashed** (ADR-038 B; the administrator's decision D201; slice
//! WS-S1; image format 2): special object 5, `{ SYMBOLS. SIZE. TOMBSTONES }`
//! (`mt_core::layout::symbol_table`), whose `SYMBOLS` array is an open-addressed table of 2^k
//! slots. This module is the one place that reads and changes it for the interpreter
//! (`Interpreter::intern`, `find_symbol`), the live compiler (`LiveHeap::intern_symbol`), the
//! builder and `ImageView`; the collectors settle it (`crate::gc::settle_symbols`, the
//! compaction's and the layout oracle's own) and the image loader validates it (`validate`).
//!
//! - **The slots.** `nil` is empty, the SmallInteger 0 a tombstone, anything else a Symbol, placed
//!   by linear probing from `h & (2^k − 1)`, `h` its semantic hash ([`crate::symbol_hash`]), which
//!   its H1 holds since its completion. No collection, compaction, re-form or load changes `h`, so
//!   none of them moves an entry and no table is rehashed for one.
//! - **A lookup** passes over tombstones and ends at the name's Symbol or at an empty slot. It
//!   compares the stored hash first and the bytes where the hashes agree.
//! - **An insertion** takes the first tombstone of its probe sequence, else the empty slot that
//!   ended it. The Symbols and the tombstones together stay at most half the slots ([`has_room`]);
//!   an insertion that would pass that rehashes first, into a table of [`slots_for`] slots, where
//!   the entries fill at most a quarter: at least a quarter of the slots' insertions or drops come
//!   before the next rehash, so that an insertion costs O(1) amortised under any churn (doubling,
//!   and twice the live entries' need, do not: ADR-038 B).
//! - **The lock.** Every lookup and insertion here takes the heap's symbol lock
//!   ([`SharedHeap::symbols_lock`]) for its reads and stores alone; the Symbol and the larger
//!   table are allocated outside it by the caller, since an allocation is a GC point. **Nothing
//!   reads the table without it** but a collection, in its stop: slots are stored relaxed, so the
//!   lock alone orders a new array's header before the slot that names it (RV-S1's finding 1).

use std::sync::atomic::{AtomicU64, Ordering};

use mt_core::layout::{special_objects, symbol_table};
use mt_core::{Branch, ClassIndex, Format, Header0, Header1, Oop};

use crate::image::ImageError;
use crate::space::{Shape, shape_at};
use crate::{SharedHeap, symbol_hash};

/// The fewest slots of a symbol table (k ≥ 3).
pub const MIN_SLOTS: usize = 8;

/// The tombstone: an immediate, never a Symbol.
pub(crate) const TOMBSTONE: Oop = match Oop::small_integer(symbol_table::TOMBSTONE) {
    Some(oop) => oop,
    None => unreachable!(),
};

/// The slots of a table rehashed or built for the `symbols` live Symbols it is to take over: the
/// least 2^k ≥ 4 × `symbols`, k ≥ 3 (ADR-038 B, the rehash rule). The Symbol whose insertion asked
/// for the rehash is not among them: a table grown by insertions alone is rehashed with exactly
/// half its slots in use, and counting one more would round four times that half up twice.
pub const fn slots_for(symbols: usize) -> usize {
    let slots = (4 * symbols).next_power_of_two();
    if slots < MIN_SLOTS { MIN_SLOTS } else { slots }
}

/// Whether a table of `slots` slots holding `symbols` Symbols and `tombstones` tombstones takes one
/// more Symbol without passing half its slots.
pub const fn has_room(symbols: usize, tombstones: usize, slots: usize) -> bool {
    symbols + tombstones < slots / 2
}

/// Where the Symbols of the stored hashes `hashes`, inserted in this order into an empty table of
/// `slots` slots (2^k, more than the hashes), come to lie: the image builder's placement.
///
/// # Panics
///
/// Panics when `slots` is no power of two or holds no empty slot beside the hashes.
pub fn places(hashes: impl IntoIterator<Item = u32>, slots: usize) -> Vec<usize> {
    assert!(slots.is_power_of_two(), "a symbol table has 2^k slots");
    let mask = slots - 1;
    let mut taken = vec![false; slots];
    let mut places = Vec::new();
    for hash in hashes {
        assert!(places.len() < mask, "a symbol table keeps an empty slot");
        let mut at = hash as usize & mask;
        while taken[at] {
            at = (at + 1) & mask;
        }
        taken[at] = true;
        places.push(at);
    }
    places
}

/// A symbol table that is not laid out as [`crate::symbols`] says; the text names what is wrong.
/// No image the loader accepted and no builder's heap has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SymbolTableFault(pub &'static str);

/// What [`SharedHeap::insert_symbol`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Insertion {
    /// The table's Symbol of the spelling: the one given, inserted, or the one another worker
    /// interned meanwhile.
    Interned(Oop),
    /// The table takes no further Symbol without a rehash, and no table given holds it: the caller
    /// allocates a pointer Array of this many slots, all `nil`, outside the lock and asks again.
    Rehash {
        /// The slots the rehash rule asks for ([`slots_for`]).
        slots: usize,
    },
}

/// A symbol table's numbers ([`SharedHeap::check_symbols`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SymbolCounts {
    /// Its slots, 2^k.
    pub slots: usize,
    /// Its Symbols, `SIZE`.
    pub symbols: usize,
    /// Its tombstones, `TOMBSTONES`.
    pub tombstones: usize,
}

/// The table as an operation under the symbol lock finds it.
struct Table<'h> {
    /// `{ SYMBOLS. SIZE. TOMBSTONES }`.
    table: Oop,
    /// Its `SYMBOLS` array.
    array: Oop,
    /// The array's slots.
    slots: &'h [AtomicU64],
    size: usize,
    tombstones: usize,
}

/// Where a probe ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Probe {
    /// At the name's Symbol.
    Found(Oop),
    /// At an empty slot: the slot an insertion of the name takes.
    Absent(usize),
}

#[cfg(test)]
thread_local! {
    /// What the probes and rehashes of this thread did (ADR-038 E: counted, never timed).
    static COUNTS: std::cell::Cell<Counts> = const { std::cell::Cell::new(Counts::NONE) };
}

/// What the operations of [`counted`] did.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    /// The probe sequences walked, and the slots they read.
    pub(crate) searches: u64,
    pub(crate) probes: u64,
    /// The entries whose bytes were compared.
    pub(crate) compared: u64,
    /// The rehashes, and the entries they moved.
    pub(crate) rehashes: u64,
    pub(crate) rehashed: u64,
}

#[cfg(test)]
impl Counts {
    const NONE: Counts = Counts {
        searches: 0,
        probes: 0,
        compared: 0,
        rehashes: 0,
        rehashed: 0,
    };
}

/// What `run` did on this thread.
#[cfg(test)]
pub(crate) fn counted<R>(run: impl FnOnce() -> R) -> (R, Counts) {
    COUNTS.with(|c| c.set(Counts::NONE));
    let answer = run();
    (answer, COUNTS.with(std::cell::Cell::get))
}

#[cfg(test)]
fn count(add: impl FnOnce(&mut Counts)) {
    COUNTS.with(|c| {
        let mut counts = c.get();
        add(&mut counts);
        c.set(counts);
    });
}

impl SharedHeap {
    /// The semantic hash of the Symbol spelled `name` in this heap's image ([`symbol_hash`] under
    /// its salt).
    pub fn symbol_hash(&self, name: &[u8]) -> u32 {
        symbol_hash(self.hash_salt(), name)
    }

    /// The interned Symbol spelled `name`, whose hash is `hash` ([`SharedHeap::symbol_hash`]), if
    /// any: a probe of the symbol table under the symbol lock, held for the few slots it reads.
    /// `None` too for a heap whose image root has no symbol table.
    pub fn find_symbol(&self, hash: u32, name: &[u8]) -> Result<Option<Oop>, SymbolTableFault> {
        let _symbols = self.symbols_lock();
        let Some(t) = self.open_symbols()? else {
            return Ok(None);
        };
        Ok(match self.probe_symbols(&t, hash, name)? {
            Probe::Found(symbol) => Some(symbol),
            Probe::Absent(_) => None,
        })
    }

    /// Interns the completed Symbol `symbol` in the symbol table, in one critical section under the
    /// symbol lock: the table is searched again — a Symbol of the spelling another worker interned
    /// since the caller's lookup wins — and the Symbol inserted, first rehashing into `larger`, an
    /// Array of `nil`s the caller allocated for an earlier [`Insertion::Rehash`], where the rule
    /// asks for it. The rehash and the installation of the new array share the critical section
    /// (ADR-023 D.3): a collection, which drops entries in place, cannot come between them.
    pub fn insert_symbol(
        &self,
        symbol: Oop,
        larger: Option<Oop>,
    ) -> Result<Insertion, SymbolTableFault> {
        let (hash, name) = (self.ident_hash(symbol), self.bytes(symbol));
        debug_assert_eq!(hash, self.symbol_hash(name), "one hash function (ADR-038)");
        let _symbols = self.symbols_lock();
        let mut t = self
            .open_symbols()?
            .ok_or(SymbolTableFault("no symbol table"))?;
        let mut at = match self.probe_symbols(&t, hash, name)? {
            Probe::Found(existing) => return Ok(Insertion::Interned(existing)),
            Probe::Absent(at) => at,
        };
        if !has_room(t.size, t.tombstones, t.slots.len()) {
            let slots = slots_for(t.size);
            let Some(into) = larger.filter(|&into| self.len(into) >= slots) else {
                return Ok(Insertion::Rehash { slots });
            };
            self.rehash(&t, into)?;
            t = self
                .open_symbols()?
                .ok_or(SymbolTableFault("no symbol table"))?;
            at = match self.probe_symbols(&t, hash, name)? {
                Probe::Found(_) => return Err(SymbolTableFault("symbol table rehash")),
                Probe::Absent(at) => at,
            };
        }
        let took_tombstone = t.slots[at].load(Ordering::Relaxed) == TOMBSTONE.raw();
        self.set_slot(t.array, at, symbol);
        self.set_slot(t.table, symbol_table::SIZE, count_oop(t.size + 1));
        if took_tombstone {
            let left = count_oop(t.tombstones - 1);
            self.set_slot(t.table, symbol_table::TOMBSTONES, left);
        }
        Ok(Insertion::Interned(symbol))
    }

    /// Every Symbol of the table, in slot order, for a reader of a whole image (`ImageView`).
    pub fn symbols(&self) -> Vec<Oop> {
        let _symbols = self.symbols_lock();
        match self.open_symbols() {
            Ok(Some(t)) => t
                .slots
                .iter()
                .map(|w| Oop::from_raw(w.load(Ordering::Relaxed)))
                .filter(|o| o.is_reference() && *o != self.nil())
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The table's numbers, every invariant of this module checked against each entry in turn, not
    /// against the probe: a completed byte value holding its name's hash, no empty slot between its
    /// home slot and it nor its spelling before it, every slot nil, the tombstone or an entry, the
    /// counts the counts, and half the slots empty. For the tests and the checking builds.
    #[doc(hidden)]
    pub fn check_symbols(&self) -> Result<SymbolCounts, String> {
        let _symbols = self.symbols_lock();
        let t = self
            .open_symbols()
            .map_err(|fault| fault.0.to_string())?
            .ok_or("no symbol table")?;
        let word = |at: usize| Oop::from_raw(t.slots[at].load(Ordering::Relaxed));
        let mask = t.slots.len() - 1;
        let mut found = SymbolCounts {
            slots: t.slots.len(),
            symbols: 0,
            tombstones: 0,
        };
        for at in 0..t.slots.len() {
            let entry = word(at);
            if entry == self.nil() {
                continue;
            }
            if entry == TOMBSTONE {
                found.tombstones += 1;
                continue;
            }
            found.symbols += 1;
            let name = self
                .bytes_checked(entry)
                .filter(|_| self.is_completed(entry))
                .ok_or_else(|| format!("slot {at} holds {entry:?}, no completed byte value"))?;
            let named = || String::from_utf8_lossy(name).into_owned();
            let hash = self.ident_hash(entry);
            if hash != self.symbol_hash(name) {
                return Err(format!("#{}: the stored hash {hash:#x}", named()));
            }
            let mut probe = hash as usize & mask;
            while probe != at {
                let before = word(probe);
                if before == self.nil() {
                    return Err(format!(
                        "#{}: slot {probe}, before its own {at}, is empty",
                        named()
                    ));
                }
                if before != TOMBSTONE && self.bytes_checked(before) == Some(name) {
                    return Err(format!("#{}: at {probe} and at {at}", named()));
                }
                probe = (probe + 1) & mask;
            }
        }
        if (found.symbols, found.tombstones) != (t.size, t.tombstones) {
            return Err(format!(
                "SIZE {} and TOMBSTONES {}, counted {found:?}",
                t.size, t.tombstones
            ));
        }
        if found.symbols + found.tombstones > found.slots / 2 {
            return Err(format!("more than half in use: {found:?}"));
        }
        Ok(found)
    }

    /// The image root's symbol table; the caller holds the symbol lock.
    fn open_symbols(&self) -> Result<Option<Table<'_>>, SymbolTableFault> {
        let (root, nil) = (self.image_root(), self.nil());
        if !root.is_reference() {
            return Ok(None);
        }
        let table = self
            .slot_checked(root, special_objects::SYMBOL_TABLE)
            .ok_or(SymbolTableFault("special objects"))?;
        if !table.is_reference() || table == nil {
            return Ok(None);
        }
        let field = |index| self.slot_checked(table, index);
        let number = |index| {
            field(index)
                .and_then(Oop::small_integer_value)
                .and_then(|n| usize::try_from(n).ok())
        };
        let array = field(symbol_table::SYMBOLS).ok_or(SymbolTableFault("symbol table"))?;
        let slots = self
            .pointer_body(array)
            .ok_or(SymbolTableFault("symbol table array"))?
            .slots;
        let (size, tombstones) = number(symbol_table::SIZE)
            .zip(number(symbol_table::TOMBSTONES))
            .ok_or(SymbolTableFault("symbol table counts"))?;
        if !slots.len().is_power_of_two() || size + tombstones >= slots.len() {
            return Err(SymbolTableFault("symbol table capacity"));
        }
        Ok(Some(Table {
            table,
            array,
            slots,
            size,
            tombstones,
        }))
    }

    /// The probe of `t` for `name` of hash `hash`: from the hash's home slot over every slot whose
    /// entry is another Symbol or a tombstone. An entry's bytes are read only where its stored hash
    /// is `hash`.
    fn probe_symbols(
        &self,
        t: &Table<'_>,
        hash: u32,
        name: &[u8],
    ) -> Result<Probe, SymbolTableFault> {
        let nil = self.nil().raw();
        let mask = t.slots.len() - 1;
        let home = hash as usize & mask;
        let mut free = None;
        #[cfg(test)]
        count(|c| c.searches += 1);
        for step in 0..t.slots.len() {
            #[cfg(test)]
            count(|c| c.probes += 1);
            let at = (home + step) & mask;
            let word = t.slots[at].load(Ordering::Relaxed);
            if word == nil {
                return Ok(Probe::Absent(free.unwrap_or(at)));
            }
            if word == TOMBSTONE.raw() {
                free.get_or_insert(at);
                continue;
            }
            let entry = Oop::from_raw(word);
            if !entry.is_reference() {
                return Err(SymbolTableFault("symbol table entry"));
            }
            if self.ident_hash_inline(entry) != hash {
                continue;
            }
            #[cfg(test)]
            count(|c| c.compared += 1);
            if self.bytes_checked(entry) == Some(name) {
                return Ok(Probe::Found(entry));
            }
        }
        Err(SymbolTableFault("symbol table without an empty slot"))
    }

    /// Moves the Symbols of `t` into `into`, an Array of `nil`s, in slot order and installs it, its
    /// tombstones none; the caller holds the symbol lock. Reads each entry's stored hash once and
    /// compares no bytes.
    fn rehash(&self, t: &Table<'_>, into: Oop) -> Result<(), SymbolTableFault> {
        let nil = self.nil();
        let slots = self
            .pointer_body(into)
            .ok_or(SymbolTableFault("symbol table array"))?
            .slots;
        if !slots.len().is_power_of_two() {
            return Err(SymbolTableFault("symbol table capacity"));
        }
        let mask = slots.len() - 1;
        #[cfg(test)]
        count(|c| c.rehashes += 1);
        for word in t.slots {
            let entry = Oop::from_raw(word.load(Ordering::Relaxed));
            if !entry.is_reference() || entry == nil {
                continue;
            }
            #[cfg(test)]
            count(|c| c.rehashed += 1);
            let mut at = self.ident_hash_inline(entry) as usize & mask;
            while slots[at].load(Ordering::Relaxed) != nil.raw() {
                at = (at + 1) & mask;
            }
            self.set_slot(into, at, entry);
        }
        self.set_slot(t.table, symbol_table::SYMBOLS, into);
        self.set_slot(t.table, symbol_table::TOMBSTONES, count_oop(0));
        Ok(())
    }
}

/// A count of the table as its slot holds it.
pub(crate) fn count_oop(n: usize) -> Oop {
    i64::try_from(n)
        .ok()
        .and_then(Oop::small_integer)
        .expect("a table's count fits a SmallInteger")
}

/// Appends the bytes of the byte object at `i` to `into`, emptied first.
fn name_of(words: &[u64], i: usize, shape: &Shape, into: &mut Vec<u8>) {
    into.clear();
    for w in &words[i + shape.body_offset..i + shape.total_words()] {
        into.extend_from_slice(&w.to_le_bytes());
    }
    into.truncate(shape.len);
}

/// **The loader's validation of a completed Symbol**, one in the symbol table or not, at word `i`:
/// a byte value whose bytes are UTF-8 and whose stored hash is the hash of the image's salt and
/// those bytes. No session saves another: `mt-values` completes a Symbol, a program's own copy
/// (`Symbol basicNew:`, `complete`) too, with that hash and refuses other bytes. `name` is a buffer.
///
/// A completed Symbol **outside** the table is valid, whether the table holds its spelling or not:
/// such a copy is one. It is harmless: Symbols are `==` by their bytes (§1.1), a probe reads the
/// table's entries alone, and a name bound or interned by way of a copy is the table's Symbol
/// (slice WS-K76). A load changes none of that.
pub(crate) fn validate_symbol(
    words: &[u64],
    i: usize,
    shape: &Shape,
    salt: u64,
    name: &mut Vec<u8>,
) -> Result<(), ImageError> {
    let h0 = Header0::from_raw(words[i]);
    if shape.format != Format::Bytes || h0.branch() != Branch::Value || !h0.completed() {
        return Err(ImageError::Corrupt(
            "a completed Symbol that is no byte value",
        ));
    }
    name_of(words, i, shape, name);
    if !h0.ascii() && std::str::from_utf8(name).is_err() {
        return Err(ImageError::Corrupt("a Symbol's name is not UTF-8"));
    }
    if Header1::from_raw(words[i + 1]).ident_hash() != symbol_hash(salt, name) {
        return Err(ImageError::Corrupt(
            "a Symbol's stored hash is not its name's",
        ));
    }
    Ok(())
}

/// **The loader's validation of the symbol table** (ADR-038 B; slice WS-S1), over the saved words
/// before anything is relocated, their objects and references checked already, every ASCII kind and
/// every completed Symbol's name and hash too ([`validate_symbol`]; here where the image names no
/// class `Symbol`): the table's shape, every entry a completed byte value — of the well-known class
/// `Symbol` where the image names it —, reachable from its home slot without an empty slot between
/// and the first of its spelling there, `SIZE` and `TOMBSTONES` the counts, and the load factor. An
/// image root is the special-objects array, slot 5 its table: the array, the table and `SYMBOLS`
/// are the runtime's own mutable objects, since a value would be frozen with the code (ADR-033 G.1)
/// and its entries no longer weak. Only a heap saved without an image root has no table (the
/// tests' heaps). `index_of` answers an object's first word.
pub(crate) fn validate(
    words: &[u64],
    index_of: impl Fn(Oop) -> Option<usize>,
    nil: Oop,
    image_root: Oop,
    symbol_class: Option<ClassIndex>,
    salt: u64,
) -> Result<(), ImageError> {
    let refuse = |what| Err(ImageError::Corrupt(what));
    let pointers = |o: Oop| -> Option<&[u64]> {
        let i = (o != nil).then(|| index_of(o)).flatten()?;
        let shape = shape_at(words, i)?;
        (shape.format == Format::Pointers && shape.header.branch() == Branch::Identity)
            .then(|| &words[i + shape.body_offset..i + shape.total_words()])
    };
    if !image_root.is_reference() || image_root == nil {
        return Ok(());
    }
    let Some(root) = pointers(image_root).filter(|root| root.len() == special_objects::COUNT)
    else {
        return refuse("the image root is no special-objects array");
    };
    let Some(table) = pointers(Oop::from_raw(root[special_objects::SYMBOL_TABLE]))
        .filter(|table| table.len() == symbol_table::SLOT_COUNT)
    else {
        return refuse("symbol table: its shape");
    };
    let Some(slots) = pointers(Oop::from_raw(table[symbol_table::SYMBOLS]))
        .filter(|slots| slots.len() >= MIN_SLOTS && slots.len().is_power_of_two())
    else {
        return refuse("symbol table: its slots are no Array of 2^k, k at least 3");
    };
    let mask = slots.len() - 1;
    let (mut size, mut tombstones) = (0usize, 0usize);
    // An entry's header index and shape; `None` for an empty slot and a tombstone.
    let entry = |word: u64| -> Option<(usize, Shape)> {
        let o = Oop::from_raw(word);
        let i = (o != nil).then(|| index_of(o)).flatten()?;
        Some((i, shape_at(words, i)?))
    };
    let stored = |i: usize| Header1::from_raw(words[i + 1]).ident_hash();
    let (mut name, mut other) = (Vec::new(), Vec::new());
    for (at, &word) in slots.iter().enumerate() {
        if word == nil.raw() {
            continue;
        }
        if word == TOMBSTONE.raw() {
            tombstones += 1;
            continue;
        }
        let Some((i, shape)) = entry(word) else {
            return refuse("symbol table: an entry that is no Symbol");
        };
        let h0 = Header0::from_raw(words[i]);
        if shape.format != Format::Bytes
            || h0.branch() != Branch::Value
            || !h0.completed()
            || symbol_class.is_some_and(|class| h0.class_index() != class)
        {
            return refuse("symbol table: an entry that is no Symbol");
        }
        size += 1;
        if symbol_class.is_none() {
            validate_symbol(words, i, &shape, salt, &mut name)?;
        }
        let hash = stored(i);
        name_of(words, i, &shape, &mut name);
        let mut probe = hash as usize & mask;
        while probe != at {
            if slots[probe] == nil.raw() {
                return refuse("symbol table: a Symbol beyond an empty slot of its probe sequence");
            }
            if let Some(before) = entry(slots[probe])
                && stored(before.0) == hash
            {
                name_of(words, before.0, &before.1, &mut other);
                if other == name {
                    return refuse("symbol table: a spelling twice");
                }
            }
            probe = (probe + 1) & mask;
        }
    }
    let counted = |index: usize, n: usize| Oop::from_raw(table[index]) == count_oop(n);
    if !counted(symbol_table::SIZE, size) || !counted(symbol_table::TOMBSTONES, tombstones) {
        return refuse("symbol table: SIZE or TOMBSTONES is not its count");
    }
    if size + tombstones > slots.len() / 2 {
        return refuse("symbol table: more than half its slots in use");
    }
    Ok(())
}
