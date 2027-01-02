//! The measuring feature `gc-census`, its first part (ADR-031 I.2, J.1, J.3; slice WS-P8.1a; never
//! shipped): interpreter steps per mode, the stores and loads a collector's barrier would see by the
//! holder's kind and the value's, and the objects and words allocated. One report per run, written
//! as the command returns under `MANYTALK_GC_CENSUS`. **Timing is never read from this build**
//! (ADR-031 J.1): every hook takes locks and looks objects up.
//!
//! # What counts (the rule, fixed before the first counted run)
//!
//! - **A store** is a call, by a mutator thread, of one of the three physical stores of an oop slot
//!   — [`SharedHeap::set_slot`], [`SharedHeap::set_slot_seqcst`] and a
//!   [`SharedHeap::compare_exchange_slot`] that succeeds —, whatever the value: where ADR-030A F.1
//!   puts its barrier, and the paths ADR-030 J.2's rows reach (the interpreter's stores, the shared
//!   protocol's, `rt_set_slot`'s, the direct stores and the compare-exchange). Not counted: the
//!   collector's own stores (the copy, the scan, the weak and ephemeron clears, the symbol table's
//!   compaction: a thread inside a collection counts nothing), an allocation's own fill and the
//!   image load (raw stores in this crate, F.2's "fills of `alloc_with`"), the orec words a shared
//!   access updates through [`crate::PointerBody`] (immediates outside F.1's barrier). A failed
//!   compare-exchange stores nothing and is counted apart.
//! - **An initialising store** is one into an object the same operation created: the holder was
//!   allocated during the interpreter step that stores into it (on any thread, the same step). It is
//!   counted apart from the stores a barrier sees.
//! - **A load** is a call, by a mutator thread, of [`SharedHeap::slot`] or
//!   [`SharedHeap::slot_seqcst`], or the versioned read of a shared location's value word through
//!   [`crate::PointerBody`] (`mt_authority`'s `load_location`, reported by [`versioned_load`]):
//!   every load of a word from an oop slot (ADR-030A I.5's check, I.11's value bit). Loads of a
//!   reference (`nil` included) are told apart from loads of an immediate.
//! - **Byte and word accesses** (`byte`, `set_byte`, `word`, `set_word` and the units of a shared
//!   byte or word object) are counted apart, by holder: no store barrier sees them (ADR-030A F.2 row
//!   3), the compactor's flag would (I.5). Headers are never counted.
//! - **Allocations**: every object `Heap::alloc_with` carves and its words, headers included,
//!   and since slice WS-P8.0c the same by the class axis (`Context`, `BlockClosure`, `other`).
//! - **Steps**: every interpreter step `mt_interp`'s `exec::step` counts in `Process.steps`, by its
//!   mode, and by the instruction it executes (`native` for a native frame's).
//! - **Method lookups** (slice WS-R1P.1; ADR-032 A.1 item 1): every fill of the interpreter's
//!   method cache after a miss — the lookup through the class chain and the primitive's resolution
//!   ([`lookup_begins`]) — is counted (`lookups`), and the slot loads it makes, of the image's
//!   methods and classes, are counted apart from the loads of execution: path `lookup` on their
//!   lines and `lookuploads` in the totals, never in `loads` or `refloads`. Until 0.6.0 the cache
//!   was direct-mapped by the selector's address, so a copy's layout decided which sends shared an
//!   entry (two ways by the identity hash since 0.7.0, ADR-026 B.5 as amended); a pair that does
//!   misses at every send, which the execution counts must not see (J.3's counts: every send hits).
//!
//! # Kinds (what today's runtime can say exactly)
//!
//! A heap object's kind has four axes: its **region**, from its H1 tag — `own` (the running
//! process's home region, its default allocation lease's subdivision, or any region of the running
//! process's domain), `runtime` (tag 0), `immutable` (tag 1: completed values, literals, sealed
//! bindings, code), `region0` (tag 2, the image's shared domain), `shared` (a shared region of
//! ordinary objects), `process` (another process's domain), `actor`, `other` (escrow, discarded, a
//! runtime domain), `unknown` (a retired tag, or the tables' lock was busy) —; its **age** (`young`:
//! allocated since the last collection, or since the image load; `old` otherwise); **who
//! allocated it** (`self`: the running process, in one of its steps; `process`: another process's
//! step; `runtime`: outside any step; `before`: no record, the image's objects); and, since slice
//! WS-P8.0c (ADR-031 I.2, H row 4), its **class**, read from its header's class index for every
//! object: `VariableEnvironment` (a materialised frame, `mt_core::layout::environment`; the class of a
//! `Context` until runtime layout 18), `BlockClosure`, or `other`
//! — the two classes `mt_interp` registers with [`set_classes`] (the image's well-known classes;
//! every object is `other` before it does). A kind is written `region/age/allocator/class`
//! (`runtime/old/self/VariableEnvironment`). ADR-030's three holder kinds follow only in part: a `global` holder
//! is every one not `own`; a plain level-one holder is an `own` one that has not escaped, which
//! needs ADR-030 D.2's escape tracking and its routing (D.1), neither of which this census
//! simulates; its one exception to the global route, a materialised frame (D.1), the class axis tells apart.
//!
//! # Every class by name (slice WS-P8.0d; ADR-031 I.2, H row 11)
//!
//! Real code stores into many classes, which `other` would hide. Beside the kind lines, whose class
//! axis stays `VariableEnvironment`, `BlockClosure` or `other`, the census counts the stores a barrier sees
//! and the initialising ones by the **holder's class**, its age, the **value's class** (for a
//! reference other than `nil`; else the word's class, `imm`, `nil`, `null`) and the word
//! overwritten, and the objects and words allocated by **class**, each class by its index. A name
//! is read once, when the census first meets the class, from the class table's name Symbol
//! (`ClassRecord::name_symbol`, its bytes through the bulk view, which no hook counts) and kept for
//! the report; a class whose record has no name yet, or met inside a settlement zone (where the
//! read would allocate), is asked again at its next meeting, and one never named is reported as
//! `class#N`. A metaclass's name is `Foo class` in the image; a report
//! writes every space of a name as `_` (`Foo_class`), so that its fields still split on spaces.
//!
//! The default build compiles none of this: every hook is `#[cfg(feature = "gc-census")]`, and the
//! machine code of a build without it is byte for byte main's (`__TEXT,__text`, ADR-029 H.3's
//! check, slice WS-P8.1a's notes).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use mt_core::{Format, Oop, OopKind};

use crate::SharedHeap;

pub mod zones;

pub use zones::{GcKind, detach_worker, register_worker};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A tag's owning domain, as the authority tables tell it (`mt_authority`'s classifier).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TagDomain {
    /// A region of the process with this pid (live or retired).
    Process(u64),
    /// An actor's region (live or retired).
    Actor,
    /// A shared region of ordinary objects.
    Shared,
    /// Escrow, discarded, a runtime domain.
    Other,
    /// Unknown, or the tables' lock was held.
    Unknown,
}

/// The region axis of a kind (the module's documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Region {
    /// The running process's own domain.
    Own,
    /// Tag 0.
    Runtime,
    /// Tag 1.
    Immutable,
    /// Tag 2, region 0.
    Region0,
    /// A shared region of ordinary objects.
    Shared,
    /// Another process's domain.
    Process,
    /// An actor's.
    Actor,
    /// Escrow, discarded, a runtime domain.
    Other,
    /// A retired tag, or the tables' lock was busy.
    Unknown,
}

impl Region {
    fn name(self) -> &'static str {
        match self {
            Region::Own => "own",
            Region::Runtime => "runtime",
            Region::Immutable => "immutable",
            Region::Region0 => "region0",
            Region::Shared => "shared",
            Region::Process => "process",
            Region::Actor => "actor",
            Region::Other => "other",
            Region::Unknown => "unknown",
        }
    }
}

/// Who allocated an object (the module's documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum By {
    /// The running process.
    Running,
    /// Another process.
    Process,
    /// The runtime, outside any step.
    Runtime,
    /// No record: the image's objects.
    Before,
}

impl By {
    fn name(self) -> &'static str {
        match self {
            By::Running => "self",
            By::Process => "process",
            By::Runtime => "runtime",
            By::Before => "before",
        }
    }
}

/// The class axis of a kind (slice WS-P8.0c; ADR-031 I.2, H row 4): what ADR-030 routes apart
/// (D.1: a materialised frame is its one exception to the global route) and what pins a block in ADR-030A.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Class {
    /// A `VariableEnvironment`: a materialised frame (`mt_core::layout::environment`).
    Environment,
    /// A `BlockClosure`.
    BlockClosure,
    /// Any other class, and every object before the classes are registered.
    Other,
}

impl Class {
    fn name(self) -> &'static str {
        match self {
            Class::Environment => "VariableEnvironment",
            Class::BlockClosure => "BlockClosure",
            Class::Other => "other",
        }
    }
}

/// No class registered.
const NO_CLASS: u32 = u32::MAX;

/// The class indices of `VariableEnvironment` and `BlockClosure` ([`set_classes`]).
static CLASSES: [AtomicU32; 2] = [AtomicU32::new(NO_CLASS), AtomicU32::new(NO_CLASS)];

/// Registers the class indices of `VariableEnvironment` and `BlockClosure` for the class axis: `mt_interp`
/// passes the image's well-known classes when its interpreter is made (slice WS-P8.0c).
pub fn set_classes(environment: Option<u32>, block_closure: Option<u32>) {
    CLASSES[0].store(environment.unwrap_or(NO_CLASS), Ordering::Relaxed);
    CLASSES[1].store(block_closure.unwrap_or(NO_CLASS), Ordering::Relaxed);
}

/// The class axis of the heap object `oop`, from its header's class index.
fn class_of(heap: &SharedHeap, oop: Oop) -> Class {
    heap.class_index_of(oop)
        .map_or(Class::Other, |index| class_by_index(index.get()))
}

/// The class axis of class index `index`.
fn class_by_index(index: u32) -> Class {
    if index == CLASSES[0].load(Ordering::Relaxed) {
        Class::Environment
    } else if index == CLASSES[1].load(Ordering::Relaxed) {
        Class::BlockClosure
    } else {
        Class::Other
    }
}

/// A heap object's kind: its region, its age, who allocated it and its class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Kind {
    /// The region axis.
    pub region: Region,
    /// Allocated since the last collection (or the image load).
    pub young: bool,
    /// Who allocated it.
    pub by: By,
    /// Its class: `Context`, `BlockClosure` or another (slice WS-P8.0c).
    pub class: Class,
}

impl Kind {
    fn text(self) -> String {
        format!(
            "{}/{}/{}/{}",
            self.region.name(),
            if self.young { "young" } else { "old" },
            self.by.name(),
            self.class.name()
        )
    }
}

/// A word's class: what a store's value and old value, or a load's value, are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Word {
    /// A SmallInteger, Character or SmallFloat.
    Immediate,
    /// The heap's `nil`.
    Nil,
    /// The null word (never initialised).
    Null,
    /// A reference to a heap object other than `nil`.
    Reference,
}

impl Word {
    fn of(heap: &SharedHeap, w: Oop) -> Word {
        match w.kind() {
            OopKind::Reference if w == heap.nil() => Word::Nil,
            OopKind::Reference => Word::Reference,
            OopKind::Null | OopKind::Deferred => Word::Null,
            _ => Word::Immediate,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Word::Immediate => "imm",
            Word::Nil => "nil",
            Word::Null => "null",
            Word::Reference => "ref",
        }
    }

    /// A reference word, `nil` included (I.11's value bit sees both).
    fn is_reference(self) -> bool {
        matches!(self, Word::Nil | Word::Reference)
    }
}

/// The physical path of a store or load.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Path {
    /// `slot` / `set_slot`: relaxed, owner-only storage.
    Plain,
    /// `slot_seqcst` / `set_slot_seqcst`: a shared location's word.
    SeqCst,
    /// `compare_exchange_slot`.
    Cas,
    /// A shared location's value read through `PointerBody` (the versioned protocol).
    Versioned,
    /// Any load a method lookup makes while it fills the method cache (slice WS-R1P.1;
    /// [`lookup_begins`]).
    Lookup,
}

impl Path {
    fn name(self) -> &'static str {
        match self {
            Path::Plain => "plain",
            Path::SeqCst => "seqcst",
            Path::Cas => "cas",
            Path::Versioned => "versioned",
            Path::Lookup => "lookup",
        }
    }
}

/// What a named line says a store's value is (slice WS-P8.0d): a heap object of a class, by its
/// index, or a word that is none — an immediate, `nil`, the null word, a reference the active space
/// does not hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Named {
    /// A reference other than `nil` to a heap object of this class index.
    Class(u32),
    /// Any other word, by its class.
    Word(Word),
}

/// What a per-instruction counter counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum What {
    Steps,
    Loads,
    RefLoads,
    Stores,
    RefStores,
    InitStores,
    Units,
    Objects,
    Words,
    Lookups,
    LookupLoads,
}

impl What {
    const ALL: [What; 11] = [
        What::Steps,
        What::Loads,
        What::RefLoads,
        What::Stores,
        What::RefStores,
        What::InitStores,
        What::Units,
        What::Objects,
        What::Words,
        What::Lookups,
        What::LookupLoads,
    ];

    fn name(self) -> &'static str {
        match self {
            What::Steps => "steps",
            What::Loads => "loads",
            What::RefLoads => "refloads",
            What::Stores => "stores",
            What::RefStores => "refstores",
            What::InitStores => "initstores",
            What::Units => "units",
            What::Objects => "objects",
            What::Words => "words",
            What::Lookups => "lookups",
            What::LookupLoads => "lookuploads",
        }
    }
}

/// One counter of the report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Key {
    Steps(&'static str),
    Op(&'static str, What),
    Load {
        path: Path,
        holder: Kind,
        value: Word,
    },
    Store {
        path: Path,
        init: bool,
        holder: Kind,
        value: Word,
        value_kind: Option<Kind>,
        old: Word,
    },
    Unit {
        store: bool,
        holder: Kind,
    },
    /// Objects (`words` false) or words allocated, by the class axis (slice WS-P8.0c).
    Alloc {
        class: Class,
        words: bool,
    },
    CasFailed,
    /// A store by class (slice WS-P8.0d): initialising or not, the holder's class index (or
    /// [`NO_CLASS`]) and age, the value's class or word, the word overwritten.
    NamedStore {
        init: bool,
        holder: u32,
        young: bool,
        value: Named,
        old: Word,
    },
    /// Objects (`words` false) or words allocated, by class index (slice WS-P8.0d).
    NamedAlloc {
        class: u32,
        words: bool,
    },
    /// A store by the holder's survival count and the value's (slice WS-Z1; ADR-033 D.2;
    /// [`zones`]): initialising or not, the holder's class (`0`, `1`, `2`, `image`), whether an
    /// open attempt labelled it at its last collection, the value's class (`imm`, `nil`, `null`,
    /// a survival count, `image`, `ref`).
    ZStore {
        init: bool,
        holder: &'static str,
        labelled: bool,
        value: &'static str,
    },
}

/// What the thread is doing: the step it runs, if any.
#[derive(Clone, Copy, Debug)]
struct Ctx {
    in_gc: bool,
    /// Inside a method lookup that fills the cache ([`lookup_begins`]).
    lookup: bool,
    pid: u64,
    op: u64,
    mode: &'static str,
    opcode: &'static str,
    home: u32,
    default: u32,
}

const NO_TAG: u32 = u32::MAX;

const OUTSIDE: Ctx = Ctx {
    in_gc: false,
    lookup: false,
    pid: 0,
    op: 0,
    mode: "",
    opcode: "outside",
    home: NO_TAG,
    default: NO_TAG,
};

type Counts = HashMap<Key, u64>;

/// The keys a thread's table holds before it grows (slice WS-P8.0d): more than a whole suite's
/// run meets on one thread.
const COUNTS_CAPACITY: usize = 1 << 15;

/// Every thread's counters, summed by the report.
static BLOCKS: Mutex<Vec<Arc<Mutex<Counts>>>> = Mutex::new(Vec::new());

thread_local! {
    static CTX: Cell<Ctx> = const { Cell::new(OUTSIDE) };
    static COUNTS: Arc<Mutex<Counts>> = {
        // Room for every key a thread meets, reserved before its first count (slice WS-P8.0d): a
        // count inside a settlement zone (a `NoAllocZone`, §27.6.8) must not grow the table, which
        // a debug build's allocator refuses there.
        let block = Arc::new(Mutex::new(Counts::with_capacity(COUNTS_CAPACITY)));
        lock(&BLOCKS).push(Arc::clone(&block));
        block
    };
    /// The class indices whose names [`NAMES`] holds, as this thread knows (slice WS-P8.0d), so
    /// that a class met again takes no lock.
    static NAMED: RefCell<HashSet<u32>> = RefCell::new(HashSet::new());
}

/// Every class's name the census has met, by class index (slice WS-P8.0d; the module's
/// documentation, "Every class by name").
static NAMES: Mutex<Option<HashMap<u32, String>>> = Mutex::new(None);

/// Notes the name of class index `index` when the census first meets it ([`NAMES`]): read from
/// the class table's name Symbol, through no counted accessor. A class whose record has no name
/// yet, or met inside a settlement zone (a `NoAllocZone`, §27.6.8, where reading it would allocate
/// and a debug build's allocator refuses), is asked again at its next meeting.
fn note_name(heap: &SharedHeap, index: u32) {
    if index == NO_CLASS
        || mt_core::no_alloc::is_active()
        || NAMED.with(|n| n.borrow().contains(&index))
    {
        return;
    }
    let mut names = lock(&NAMES);
    let names = names.get_or_insert_with(HashMap::new);
    if let std::collections::hash_map::Entry::Vacant(entry) = names.entry(index) {
        let Some(name) = read_name(heap, index) else {
            return;
        };
        entry.insert(name);
    }
    NAMED.with(|n| n.borrow_mut().insert(index));
}

/// The name of class index `index` from its record's name Symbol, every space written `_`; `None`
/// when the record or its name is missing (a class being defined).
fn read_name(heap: &SharedHeap, index: u32) -> Option<String> {
    let record = heap.classes().get(mt_core::ClassIndex::new(index)?)?;
    let symbol = record.name_symbol;
    (heap.contains(symbol) && heap.format(symbol) == Format::Bytes)
        .then(|| String::from_utf8_lossy(heap.bytes(symbol)).replace(' ', "_"))
}

/// The report's text of class index `index`: its name, `class#N` when it was never named, `-` for
/// none.
fn name_text(names: &HashMap<u32, String>, index: u32) -> String {
    if index == NO_CLASS {
        return "-".to_string();
    }
    names
        .get(&index)
        .cloned()
        .unwrap_or_else(|| format!("class#{index}"))
}

/// Operation ids: one per step, never 0.
static OPS: AtomicU64 = AtomicU64::new(1);

/// The record of an object allocated in this run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Birth {
    /// The allocating process's pid, 0 outside a step.
    pid: u64,
    /// The operation (step) it was allocated in, 0 outside a step.
    op: u64,
    /// Allocated since the last collection.
    young: bool,
    /// The collections it survived, at most 2 for "two or more", as stage T ages it (slice WS-Z1;
    /// ADR-033 D.2, A.4; [`zones`]): a collection the threshold or the nursery knob placed adds
    /// one, a requested one tenures an unlabelled survivor (2).
    survivals: u8,
    /// An open attempt labelled it at its last collection (ADR-033 A.4: never tenured).
    labelled: bool,
}

/// Every object allocated in this run and still known to be live, by its address: allocations
/// enter it, and each collection keeps exactly what it copied, at its new address, aged.
static BIRTHS: Mutex<Option<HashMap<u64, Birth, zones::Mix>>> = Mutex::new(None);

/// A tag classifier the authority's owner registers (`mt_interp`'s interpreter).
type Classifier = Box<dyn Fn(u32) -> TagDomain + Send + Sync>;
static CLASSIFIER: RwLock<Option<Classifier>> = RwLock::new(None);

/// The classifier's answers, per tag, until the next collection (a tag's domain changes rarely,
/// and a busy lock's `Unknown` is not cached).
static TAG_CACHE: Mutex<Option<HashMap<u32, TagDomain>>> = Mutex::new(None);

/// Registers how a subdivision tag (3 and up) is classified: `mt_interp` passes the authority
/// tables' answer, which must never block (`SharedTables::census_tag_domain` takes `try_read`).
pub fn set_classifier(classify: impl Fn(u32) -> TagDomain + Send + Sync + 'static) {
    *CLASSIFIER.write().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(classify));
    *lock(&TAG_CACHE) = None;
}

/// Adds `by` to a counter, wrapping: `u64::MAX` takes one away (a step undone or moved to its
/// instruction's row).
fn bump(key: Key, by: u64) {
    COUNTS.with(|c| {
        let mut counts = lock(c);
        let e = counts.entry(key).or_insert(0);
        *e = e.wrapping_add(by);
    });
}

fn bump_op(ctx: &Ctx, what: What, by: u64) {
    bump(Key::Op(ctx.opcode, what), by);
}

fn tag_domain(tag: u32) -> TagDomain {
    if let Some(d) = lock(&TAG_CACHE).as_ref().and_then(|m| m.get(&tag)) {
        return *d;
    }
    let d = CLASSIFIER
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map_or(TagDomain::Unknown, |classify| classify(tag));
    if d != TagDomain::Unknown {
        lock(&TAG_CACHE)
            .get_or_insert_with(HashMap::new)
            .insert(tag, d);
    }
    d
}

fn region_of(ctx: &Ctx, tag: u32) -> Region {
    match tag {
        0 => Region::Runtime,
        1 => Region::Immutable,
        t if t == mt_core::layout::IMAGE_SHARED_TAG => Region::Region0,
        t if t == ctx.home || t == ctx.default => Region::Own,
        t => match tag_domain(t) {
            TagDomain::Process(pid) if pid == ctx.pid && pid != 0 => Region::Own,
            TagDomain::Process(_) => Region::Process,
            TagDomain::Actor => Region::Actor,
            TagDomain::Shared => Region::Shared,
            TagDomain::Other => Region::Other,
            TagDomain::Unknown => Region::Unknown,
        },
    }
}

/// The kind of the heap object `oop` (a reference into the active space), and whether the
/// running step created it.
fn kind_of(heap: &SharedHeap, ctx: &Ctx, oop: Oop) -> (Kind, bool) {
    let (kind, init, _) = kind_and_birth(heap, ctx, oop);
    (kind, init)
}

/// [`kind_of`], and the object's birth record (`None`: the image's).
fn kind_and_birth(heap: &SharedHeap, ctx: &Ctx, oop: Oop) -> (Kind, bool, Option<Birth>) {
    let region = region_of(ctx, heap.tag(oop).0);
    let birth = lock(&BIRTHS)
        .as_ref()
        .and_then(|m| m.get(&oop.raw()).copied());
    let (young, by, init) = match birth {
        None => (false, By::Before, false),
        Some(b) => (
            b.young,
            if b.pid == 0 {
                By::Runtime
            } else if b.pid == ctx.pid {
                By::Running
            } else {
                By::Process
            },
            b.op != 0 && b.op == ctx.op,
        ),
    };
    let class = class_of(heap, oop);
    (
        Kind {
            region,
            young,
            by,
            class,
        },
        init,
        birth,
    )
}

/// The value's kind and birth record, for a reference other than `nil` the active space holds.
fn value_kind(
    heap: &SharedHeap,
    ctx: &Ctx,
    value: Oop,
    class: Word,
) -> Option<(Kind, Option<Birth>)> {
    (class == Word::Reference && heap.contains(value)).then(|| {
        let (kind, _, birth) = kind_and_birth(heap, ctx, value);
        (kind, birth)
    })
}

/// A load of `value` from an oop slot of `holder` (the rule's loads).
#[inline(never)]
pub(crate) fn load(heap: &SharedHeap, holder: Oop, value: Oop, path: Path) {
    let ctx = CTX.with(Cell::get);
    if ctx.in_gc {
        return;
    }
    let (holder, _) = kind_of(heap, &ctx, holder);
    let value = Word::of(heap, value);
    // Slice WS-R1P.1: a lookup's loads apart from execution's.
    let path = if ctx.lookup { Path::Lookup } else { path };
    bump(
        Key::Load {
            path,
            holder,
            value,
        },
        1,
    );
    if ctx.lookup {
        bump_op(&ctx, What::LookupLoads, 1);
        return;
    }
    bump_op(&ctx, What::Loads, 1);
    if value.is_reference() {
        bump_op(&ctx, What::RefLoads, 1);
    }
}

/// A method lookup that fills the interpreter's method cache after a miss begins on this thread
/// (slice WS-R1P.1; the module's documentation, "Method lookups"): it is counted, and every load
/// until the answer's guard is dropped is the lookup's. Outside a step it counts nothing apart.
pub fn lookup_begins() -> LookupGuard {
    CTX.with(|c| {
        let mut ctx = c.get();
        if ctx.in_gc || ctx.op == 0 {
            return LookupGuard(false);
        }
        bump_op(&ctx, What::Lookups, 1);
        ctx.lookup = true;
        c.set(ctx);
        LookupGuard(true)
    })
}

/// Ends a method lookup ([`lookup_begins`]).
#[must_use]
pub struct LookupGuard(bool);

impl Drop for LookupGuard {
    fn drop(&mut self) {
        if self.0 {
            CTX.with(|c| {
                let mut ctx = c.get();
                ctx.lookup = false;
                c.set(ctx);
            });
        }
    }
}

/// [`load`] for `mt_authority`'s versioned read of a shared location's value word through
/// [`crate::PointerBody`] (the rule's loads).
pub fn versioned_load(heap: &SharedHeap, holder: Oop, value: Oop) {
    load(heap, holder, value, Path::Versioned);
}

/// A store of `value` over `old` into oop slot `slot` of `holder` (the rule's stores). The slot's
/// index is the store site's (ADR-033 B.2), for a record that names the slot of a holder of more
/// than 256 slots (B.4; slice WS-Z1).
#[inline(never)]
pub(crate) fn store(heap: &SharedHeap, holder: Oop, slot: usize, old: Oop, value: Oop, path: Path) {
    let ctx = CTX.with(Cell::get);
    if ctx.in_gc {
        return;
    }
    let holder_oop = holder;
    let holder_index = heap.class_index_of(holder).map_or(NO_CLASS, |c| c.get());
    let (holder, init, holder_birth) = kind_and_birth(heap, &ctx, holder);
    let class = Word::of(heap, value);
    let value_kind = value_kind(heap, &ctx, value, class);
    let value_birth = value_kind.and_then(|(_, birth)| birth);
    let value_kind = value_kind.map(|(kind, _)| kind);
    let old = Word::of(heap, old);
    // Slice WS-Z1 (ADR-033 D.2): the store by survivals, and the records B.4 would make.
    zones::store(
        heap,
        holder_oop,
        slot,
        init,
        holder_birth,
        class,
        value_kind.is_some(),
        value_birth,
    );
    bump(
        Key::Store {
            path,
            init,
            holder,
            value: class,
            value_kind,
            old,
        },
        1,
    );
    // Slice WS-P8.0d: the same store by the holder's class and the value's.
    let named = if value_kind.is_some() {
        let index = heap.class_index(value).get();
        note_name(heap, index);
        Named::Class(index)
    } else {
        Named::Word(class)
    };
    note_name(heap, holder_index);
    bump(
        Key::NamedStore {
            init,
            holder: holder_index,
            young: holder.young,
            value: named,
            old,
        },
        1,
    );
    if init {
        bump_op(&ctx, What::InitStores, 1);
    } else {
        bump_op(&ctx, What::Stores, 1);
        if class.is_reference() {
            bump_op(&ctx, What::RefStores, 1);
        }
    }
}

/// A compare-exchange of an oop slot that found another word: nothing stored.
pub(crate) fn cas_failed() {
    if CTX.with(Cell::get).in_gc {
        return;
    }
    bump(Key::CasFailed, 1);
}

/// A byte or word access (no store barrier sees it; I.5's flag would).
#[inline(never)]
pub(crate) fn unit(heap: &SharedHeap, holder: Oop, store: bool) {
    let ctx = CTX.with(Cell::get);
    if ctx.in_gc {
        return;
    }
    let (holder, _) = kind_of(heap, &ctx, holder);
    bump(Key::Unit { store, holder }, 1);
    bump_op(&ctx, What::Units, 1);
}

/// An object of `words` words of class index `class` allocated at `oop` by a mutator of `heap`.
#[inline(never)]
pub(crate) fn allocated(heap: &SharedHeap, oop: Oop, words: usize, class: mt_core::ClassIndex) {
    let ctx = CTX.with(Cell::get);
    if ctx.in_gc {
        return;
    }
    // Slice WS-P8.0d: by the class's index, named.
    note_name(heap, class.get());
    bump(
        Key::NamedAlloc {
            class: class.get(),
            words: false,
        },
        1,
    );
    bump(
        Key::NamedAlloc {
            class: class.get(),
            words: true,
        },
        words as u64,
    );
    let class = class_by_index(class.get());
    bump(
        Key::Alloc {
            class,
            words: false,
        },
        1,
    );
    bump(Key::Alloc { class, words: true }, words as u64);
    lock(&BIRTHS)
        .get_or_insert_with(|| HashMap::with_hasher(zones::Mix::default()))
        .insert(
            oop.raw(),
            Birth {
                pid: ctx.pid,
                op: ctx.op,
                young: true,
                survivals: 0,
                labelled: false,
            },
        );
    bump_op(&ctx, What::Objects, 1);
    bump_op(&ctx, What::Words, words as u64);
}

/// A collection starts on this thread: nothing it does is counted.
pub(crate) fn collection_begins() {
    CTX.with(|c| {
        let mut ctx = c.get();
        ctx.in_gc = true;
        c.set(ctx);
    });
}

/// The collection ends: `moves` names every object it copied, from its old address to its new,
/// with its words (since slice WS-Z1); `to_base` is the to-space's base and `labelled` the word
/// ranges of its chunks an open attempt labels. The records of the copied objects follow them,
/// aged ([`zones`]: their survivals counted, the collection's line written); every other record is
/// dropped (its object is dead). A copy of the count-up's scratch heap leaves them as they are
/// ([`zones::collection_starts`]). The tags' answers are asked again.
pub(crate) fn collection_ends(
    moves: &[(u64, u64, u64)],
    to_base: u64,
    labelled: &[(usize, usize)],
) {
    zones::collection_ends(&mut lock(&BIRTHS), moves, to_base, labelled);
    *lock(&TAG_CACHE) = None;
    CTX.with(|c| {
        let mut ctx = c.get();
        ctx.in_gc = false;
        c.set(ctx);
    });
}

/// The running process's own tags, for the region axis.
#[derive(Clone, Copy, Debug)]
pub struct Own {
    /// Its home region's tag, `None` before it exists.
    pub home: Option<u32>,
    /// Its default allocation lease's subdivision tag, if it has one.
    pub default: Option<u32>,
}

/// An interpreter step of process `pid` in mode `mode` begins on this thread: a new operation.
/// Answers a guard that ends it (on every return of the step).
pub fn step_begins(mode: &'static str, pid: u64, own: Own) -> StepGuard {
    let op = OPS.fetch_add(1, Ordering::Relaxed);
    let ctx = Ctx {
        in_gc: false,
        lookup: false,
        pid,
        op,
        mode,
        opcode: "native",
        home: own.home.unwrap_or(NO_TAG),
        default: own.default.unwrap_or(NO_TAG),
    };
    CTX.with(|c| c.set(ctx));
    bump(Key::Steps(mode), 1);
    bump_op(&ctx, What::Steps, 1);
    zones::step(1);
    StepGuard(())
}

/// The instruction the running step executes (its counters' row).
pub fn executes(opcode: &'static str) {
    CTX.with(|c| {
        let mut ctx = c.get();
        if ctx.op == 0 {
            return;
        }
        bump_op(&ctx, What::Steps, u64::MAX);
        ctx.opcode = opcode;
        bump_op(&ctx, What::Steps, 1);
        c.set(ctx);
    });
}

/// The running step is undone (`Process.steps` goes back: an attention yield, a mode switch).
pub fn step_undone() {
    let ctx = CTX.with(Cell::get);
    if ctx.op == 0 {
        return;
    }
    bump(Key::Steps(ctx.mode), u64::MAX);
    bump_op(&ctx, What::Steps, u64::MAX);
    zones::step(-1);
}

/// Ends a step ([`step_begins`]): what the thread does next is outside any step.
#[must_use]
pub struct StepGuard(());

impl Drop for StepGuard {
    fn drop(&mut self) {
        CTX.with(|c| c.set(OUTSIDE));
    }
}

/// The counters summed over every thread.
fn totals() -> Counts {
    let mut sum = Counts::new();
    for block in lock(&BLOCKS).iter() {
        for (k, v) in lock(block).iter() {
            let e = sum.entry(*k).or_insert(0);
            *e = e.wrapping_add(*v);
        }
    }
    sum
}

/// The report: `gc-census: command <label>`, then one line per counter, in a fixed order —
/// `steps mode=…`, `op name=… steps=… loads=… …`, `load path=… holder=… value=… n=…`,
/// `store path=… init=… holder=… value=… vkind=… old=… n=…`, `unit access=… holder=… n=…`,
/// since slice WS-P8.0c `alloc class=… what=objects|words n=…` (the allocations by the class
/// axis), `cas-failed n=…`, since slice WS-P8.0d the named lines `cstore init=… holder=NAME
/// age=old|young value=NAME|imm|nil|null|ref old=… n=…` (the stores by the holder's class and the
/// value's) and `calloc class=NAME what=objects|words n=…` (the allocations by class) — and last
/// `totals steps=… loads=… refloads=… stores=… refstores=… initstores=… units=… objects=…
/// words=… lookups=… lookuploads=…` (the last two since slice WS-R1P.1: the method lookups and
/// their loads, apart from `loads`).
/// A kind is `region/age/allocator/class`. Fields split on spaces (a name's spaces are
/// written `_`).
pub fn report(label: &str) -> String {
    let counts = totals();
    let names = lock(&NAMES).clone().unwrap_or_default();
    let mut text = format!("gc-census: command {label}\n");
    let mut keys: Vec<(&Key, &u64)> = counts.iter().filter(|(_, n)| **n != 0).collect();
    keys.sort();
    let mut ops: std::collections::BTreeMap<&'static str, [u64; 11]> = Default::default();
    let mut total = [0u64; 11];
    for (key, n) in &keys {
        match key {
            Key::Steps(mode) => text.push_str(&format!("gc-census: steps mode={mode} n={n}\n")),
            Key::Op(name, what) => {
                let i = What::ALL.iter().position(|w| w == what).unwrap_or(0);
                ops.entry(name).or_default()[i] = **n;
                total[i] = total[i].wrapping_add(**n);
            }
            _ => {}
        }
    }
    for (name, row) in &ops {
        let fields: Vec<String> = What::ALL
            .iter()
            .zip(row)
            .map(|(w, n)| format!("{}={n}", w.name()))
            .collect();
        text.push_str(&format!("gc-census: op name={name} {}\n", fields.join(" ")));
    }
    for (key, n) in &keys {
        let line = match key {
            Key::Load {
                path,
                holder,
                value,
            } => format!(
                "load path={} holder={} value={} n={n}",
                path.name(),
                holder.text(),
                value.name()
            ),
            Key::Store {
                path,
                init,
                holder,
                value,
                value_kind,
                old,
            } => format!(
                "store path={} init={} holder={} value={} vkind={} old={} n={n}",
                path.name(),
                u8::from(*init),
                holder.text(),
                value.name(),
                value_kind.map_or("-".to_string(), Kind::text),
                old.name()
            ),
            Key::Unit { store, holder } => format!(
                "unit access={} holder={} n={n}",
                if *store { "store" } else { "load" },
                holder.text()
            ),
            Key::Alloc { class, words } => format!(
                "alloc class={} what={} n={n}",
                class.name(),
                if *words { "words" } else { "objects" }
            ),
            Key::CasFailed => format!("cas-failed n={n}"),
            Key::NamedStore {
                init,
                holder,
                young,
                value,
                old,
            } => format!(
                "cstore init={} holder={} age={} value={} old={} n={n}",
                u8::from(*init),
                name_text(&names, *holder),
                if *young { "young" } else { "old" },
                match value {
                    Named::Class(index) => name_text(&names, *index),
                    Named::Word(word) => word.name().to_string(),
                },
                old.name()
            ),
            Key::NamedAlloc { class, words } => format!(
                "calloc class={} what={} n={n}",
                name_text(&names, *class),
                if *words { "words" } else { "objects" }
            ),
            Key::ZStore {
                init,
                holder,
                labelled,
                value,
            } => format!(
                "zstore init={} holder={holder} lab={} value={value} n={n}",
                u8::from(*init),
                u8::from(*labelled)
            ),
            Key::Steps(_) | Key::Op(..) => continue,
        };
        text.push_str("gc-census: ");
        text.push_str(&line);
        text.push('\n');
    }
    // Slice WS-Z1 (ADR-033 D.2): the collections' and the intervals' lines.
    zones::report_lines(&mut text);
    let fields: Vec<String> = What::ALL
        .iter()
        .zip(&total)
        .map(|(w, n)| format!("{}={n}", w.name()))
        .collect();
    text.push_str(&format!("gc-census: totals {}\n", fields.join(" ")));
    text
}

/// Writes the report as the command returns, as `gc-log` does: `MANYTALK_GC_CENSUS=1` (or
/// `stderr`) to standard error, any other value names a file the lines are appended to, nothing
/// when unset. `label` is the command line.
pub fn report_from_env(label: &str) {
    let Some(target) = std::env::var_os("MANYTALK_GC_CENSUS") else {
        return;
    };
    let text = report(label);
    let target = target.to_string_lossy();
    if target == "1" || target == "stderr" {
        eprint!("{text}");
    } else if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(target.as_ref())
    {
        let _ = file.write_all(text.as_bytes());
    } else {
        eprintln!("gc-census: cannot append to {target}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AllocRequest, ClassRecord, Heap, HeapConfig, RootSet};
    use mt_core::{Branch, Format};

    fn pointer_class(heap: &Heap) -> mt_core::ClassIndex {
        heap.classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap()
    }

    /// Held by each test that allocates: the records ([`BIRTHS`]) are the process's, by an
    /// object's address, and every heap gives out its addresses from the same virtual base. A test
    /// that allocated beside another's store took over the other's record.
    static ONE_HEAP: Mutex<()> = Mutex::new(());

    /// This thread's counters (the tests run on threads of their own).
    fn mine() -> Counts {
        COUNTS.with(|c| lock(c).clone())
    }

    fn sum(c: &Counts, f: impl Fn(&Key) -> bool) -> u64 {
        c.iter().filter(|(k, _)| f(k)).map(|(_, n)| *n).sum()
    }

    /// J.3's rule on a heap without an interpreter: a store into an object the same step
    /// allocated is initialising; one in a later step is a store a barrier sees, of a reference
    /// over `nil`; a load is counted with its value's class; after a collection the holder is
    /// old, and the collector's own copying counts nothing (ADR-031 J.3, I.2).
    #[test]
    fn initialising_ageing_and_the_collectors_exclusion() {
        let _alone = lock(&ONE_HEAP);
        let mut heap = Heap::new(HeapConfig {
            initial_words: 64 * 1024,
            max_words: 1024 * 1024,
            ..HeapConfig::default()
        });
        let class = pointer_class(&heap);
        let mut roots = RootSet::new();
        let worker = heap.worker();
        let own = Own {
            home: Some(7),
            default: None,
        };
        let before = mine();
        let (holder, value) = {
            let _step = step_begins("plain", 42, own);
            executes("test-alloc");
            let holder = heap
                .alloc(worker, &mut roots, AllocRequest::pointers(class, 2))
                .unwrap();
            roots.push(holder);
            let value = heap
                .alloc(worker, &mut roots, AllocRequest::pointers(class, 1))
                .unwrap();
            roots.push(value);
            // The same step: initialising.
            heap.set_slot(holder, 0, Oop::small_integer(3).unwrap());
            (holder, value)
        };
        {
            let _step = step_begins("plain", 42, own);
            executes("test-store");
            heap.set_slot(holder, 1, value);
            assert_eq!(heap.slot(holder, 1), value);
        }
        let c = mine();
        let delta = |f: &dyn Fn(&Key) -> bool| sum(&c, f) - sum(&before, f);
        assert_eq!(
            delta(&|k| matches!(k, Key::Store { init: true, .. })),
            1,
            "one initialising store"
        );
        // This heap has no `nil` installed (the boot installs it), so a fresh slot holds the null
        // word.
        assert_eq!(
            delta(&|k| matches!(
                k,
                Key::Store {
                    init: false,
                    value: Word::Reference,
                    old: Word::Null,
                    holder: Kind {
                        young: true,
                        by: By::Running,
                        ..
                    },
                    ..
                }
            )),
            1,
            "one store a barrier sees, a reference into a young holder of the process"
        );
        assert_eq!(
            delta(&|k| matches!(
                k,
                Key::Load {
                    value: Word::Reference,
                    ..
                }
            )),
            1
        );
        assert_eq!(
            delta(&|k| matches!(k, Key::Op("test-alloc", What::Objects))),
            2
        );
        assert_eq!(
            delta(&|k| matches!(k, Key::Op("test-store", What::Steps))),
            1
        );
        // A collection copies both; nothing of it is counted, and the holder is old afterwards.
        let quiet = mine();
        heap.collect(&mut [&mut roots]);
        assert_eq!(mine(), quiet, "the collector's own work counts nothing");
        let holder = roots[0];
        {
            let _step = step_begins("plain", 42, own);
            executes("test-old");
            heap.set_slot(holder, 0, Oop::small_integer(4).unwrap());
        }
        let c = mine();
        assert_eq!(
            sum(&c, |k| matches!(
                k,
                Key::Store {
                    init: false,
                    value: Word::Immediate,
                    old: Word::Immediate,
                    holder: Kind {
                        young: false,
                        by: By::Running,
                        ..
                    },
                    ..
                }
            )) - sum(&quiet, |k| matches!(
                k,
                Key::Store {
                    init: false,
                    value: Word::Immediate,
                    old: Word::Immediate,
                    holder: Kind {
                        young: false,
                        by: By::Running,
                        ..
                    },
                    ..
                }
            )),
            1,
            "an immediate over an immediate into an aged holder"
        );
        let report = report("test");
        assert!(
            report.contains("gc-census: op name=test-old steps=1 "),
            "{report}"
        );
        assert!(
            report
                .lines()
                .last()
                .unwrap()
                .starts_with("gc-census: totals steps=")
        );
    }

    /// The class axis (slice WS-P8.0c): an object of the class registered as `Context` is a
    /// `Context`, one of the class registered as `BlockClosure` a `BlockClosure`, any other
    /// `other`, read from each object's header.
    #[test]
    fn the_class_axis_reads_the_header() {
        let _alone = lock(&ONE_HEAP);
        let mut heap = Heap::new(HeapConfig {
            initial_words: 64 * 1024,
            max_words: 1024 * 1024,
            ..HeapConfig::default()
        });
        let (frame, closure, plain) = (
            pointer_class(&heap),
            pointer_class(&heap),
            pointer_class(&heap),
        );
        let mut roots = RootSet::new();
        let worker = heap.worker();
        let objects: Vec<Oop> = [frame, closure, plain]
            .into_iter()
            .map(|class| {
                heap.alloc(worker, &mut roots, AllocRequest::pointers(class, 1))
                    .unwrap()
            })
            .collect();
        set_classes(Some(frame.get()), Some(closure.get()));
        let classes: Vec<Class> = objects.iter().map(|o| class_of(&heap, *o)).collect();
        let before = mine();
        heap.alloc(worker, &mut roots, AllocRequest::pointers(frame, 3))
            .unwrap();
        let after = mine();
        set_classes(None, None);
        let alloc = |c: &Counts, words: bool| {
            sum(c, |k| {
                *k == Key::Alloc {
                    class: Class::Environment,
                    words,
                }
            })
        };
        assert_eq!(alloc(&after, false) - alloc(&before, false), 1);
        assert_eq!(alloc(&after, true) - alloc(&before, true), 5);
        assert_eq!(
            classes,
            [Class::Environment, Class::BlockClosure, Class::Other],
            "the class axis"
        );
        assert_eq!(class_of(&heap, objects[0]), Class::Other, "none registered");
        let kind = Kind {
            region: Region::Runtime,
            young: false,
            by: By::Running,
            class: Class::Environment,
        };
        assert_eq!(kind.text(), "runtime/old/self/VariableEnvironment");
    }
}
