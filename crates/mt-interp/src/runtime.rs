//! Access to the runtime structures of the image: trusted slot wrappers, symbols, globals,
//! classes and the allocation helpers that create runtime objects (strings, arrays, symbols).
//!
//! **The trusted accessors under ADR-019 C.11** (slice WS-T1.4; §16.7.2, §17.2, §3.4): they skip
//! the access mode as well as the authority. `rt_slot` is a plain load — runtime state, code
//! metadata, immutable data, owner-only storage, the attempt's own objects; `rt_shared_slot`
//! reads a slot that may be a shared location through the mode in every mode, `rt_binding_value`
//! a binding's `VALUE` under the binding's own orec (WS-T2.2). `rt_set_slot`
//! stores into an object the attempt allocated, or outside attempts (debug builds panic on
//! anything else while an attempt is attached); `rt_set_bookkeeping_slot` stores runtime
//! bookkeeping a rollback must not undo, its reason beside the call; `rt_set_owned_slot` and
//! `rt_set_owned_byte` store, on the program's behalf, into storage the program could write
//! itself, through the mode's `write_owned`.

use mt_authority::{
    AccessFault, Resolution, Trusted, bytes_trusted, read_slot_trusted, write_slot_trusted_as,
};
use mt_core::layout::{class_object, globals_table, special_objects, well_known_classes};
use mt_core::{Branch, ClassIndex, Oop, Tag};
use mt_heap::symbols::Insertion;
use mt_heap::{AllocRequest, Heap};
use mt_process::Process;

use crate::{Interpreter, VmError};

/// The trusted token the interpreter's runtime paths use.
pub(crate) const T: Trusted = Trusted::primitive();

/// Why the allocation path refused an allocation ([`Interpreter::alloc_tag`],
/// [`Interpreter::alloc`]; ADR-018 A.7, C.6, G.3): the selected region is sealed, no longer the
/// execution's or lent as a whole (§4.12.2, §4.17.1), a lease tree's spent quota, the heap's
/// refusal under a lease, or a spent tag budget, which only a process without a tag credit whose
/// region does not exist yet can meet (a child holds a credit, a host's process and a turn have
/// their regions; WS-A7). It reaches the allocating primitive's caller as [`VmError::AllocFault`],
/// which the send signals in the allocating process (`Interpreter::primitive_error`, WS-A8) —
/// `RegionSealed`, `OwnershipError`, `AccessSuspended`, or `ResourceExhausted` for the others —: an
/// exception, never a fatal error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AllocFault {
    /// A transfer unit seals the selected region (§4.12.2: "allocation into a sealed region is
    /// rejected before allocation"; §4.17.1). The selection stays in force, and the allocation
    /// succeeds again once the owner dissolved the unit (§4.17.3).
    RegionSealed,
    /// The selected region is no longer the execution's: its unit was transferred, or is on its
    /// way (§4.12.2: "the caller must hold the region's allocation authority"). The selection
    /// stays in force.
    RegionNotHeld,
    /// A live grant over the whole selected region excludes the allocation (§4.12.2 "Allocation
    /// into a lent region"; [`mt_authority::AuthorityTables::growth_verdict`]), with the fault an
    /// access it excludes would meet: `Suspended` for an ordinary grant, signalled as
    /// `AccessSuspended`; `Ownership` for a grant of the execution's own transaction; and for
    /// another transaction's, `Coordinate`, or for a position that precedes a candidate's, `Turn`,
    /// after which the primitive waits and is issued again (`Interpreter::allocation_waits`). The
    /// selection stays in force.
    RegionLent(mt_authority::AccessFault),
    /// The selected allocation lease's tree has spent its quota (C.6, WS-A8): nothing was
    /// charged and nothing allocated.
    QuotaExceeded,
    /// The heap refused an allocation the program made under a selected allocation lease (C.6,
    /// WS-A8): out of memory, a length beyond the heap's limit, or an injected failure. The
    /// holder's reserved `ResourceExhausted` is signalled, so signalling needs no allocation of
    /// its exception (§27.6.5).
    HeapExhausted,
    /// The home region of a process without a tag credit could not be created: the tag space is
    /// exhausted (G.3, WS-A7; an admitted child's credit makes this impossible for it).
    TagSpaceExhausted,
}

impl AllocFault {
    /// The `messageText` of the exception a send signals for it (`Interpreter::primitive_error`).
    pub(crate) fn message(self) -> &'static str {
        match self {
            AllocFault::RegionSealed => {
                "a transfer unit seals the selected region: no allocation into it until unseal (§4.12.2)"
            }
            AllocFault::RegionNotHeld => {
                "the selected region is no longer this execution's: no allocation into it (§4.12.2)"
            }
            AllocFault::RegionLent(_) => {
                "a live grant over the whole selected region suspends allocation into it (§4.12.2)"
            }
            AllocFault::QuotaExceeded => "the allocation lease tree's quota is spent (ADR-018 C.6)",
            AllocFault::HeapExhausted => {
                "the heap refused an allocation under an allocation lease (ADR-018 C.6)"
            }
            AllocFault::TagSpaceExhausted => "the tag space is exhausted (ADR-018 G.3)",
        }
    }
}

impl std::fmt::Display for AllocFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            AllocFault::RegionSealed => "a transfer unit seals the selected region",
            AllocFault::RegionNotHeld => "the selected region is no longer the execution's",
            AllocFault::RegionLent(_) => "a grant over the whole selected region excludes it",
            AllocFault::QuotaExceeded => "the allocation lease's quota is spent",
            AllocFault::HeapExhausted => "the heap refused an allocation under an allocation lease",
            AllocFault::TagSpaceExhausted => "the tag space is exhausted",
        })
    }
}

/// Trusted slot read of a runtime structure; a wrong format or index is a layout error.
///
/// No ownership check. It serves runtime-protected objects and completed values, storage the
/// primitive has just allocated, and storage the barrier has admitted for this access. A
/// primitive that receives application storage reads it through the barrier instead
/// ([`mt_authority::Trusted`], ADR-002).
///
/// A plain load in every mode, which is the attempt's mode's own read of every location but a
/// shared one (ADR-019 C.1, C.11): runtime state, code metadata and sealed bindings (untracked,
/// C.9; a code change is B.10's), owner-only storage and the attempt's own objects. A slot that
/// may be a **shared location** is read through the mode instead, in ordinary execution too
/// (§3.4): a region-0 object's slot with [`rt_shared_slot`], a `var` binding's `VALUE` with
/// [`rt_binding_value`].
#[inline]
pub(crate) fn rt_slot(heap: &Heap, oop: Oop, index: usize) -> Result<Oop, VmError> {
    read_slot_trusted(heap, oop, index, T).map_err(|_| VmError::Layout("slot read"))
}

/// Trusted slot write of a runtime structure, under the rule of [`rt_slot`]: no ownership
/// check, no region-0 store validation and no access mode.
///
/// **ADR-019 C.11** (§16.7.2, §17.2): inside a transaction's attempt it writes only an object the
/// attempt allocated, which a discard takes away — a fresh object a primitive fills, the context
/// of one of the attempt's own frames. Application storage older than the attempt is written
/// through the mode (`AccessMode::write_owned` before the store, or `write_shared`), and runtime
/// bookkeeping through [`rt_set_bookkeeping_slot`] with its reason. Debug builds panic on a store,
/// inside an attempt attached to the worker, into an object outside the attempt's chunks
/// (`mt_authority::write_slot_trusted`); a site that runs only outside attempts keeps this
/// accessor, and the check holds it to that.
///
/// The store's post-write half is `mt_heap::ByFlag`'s (ADR-037 F.3): the runtime's form, one test
/// of the switch; [`rt_set_slot_as`] names another.
#[inline(always)]
pub(crate) fn rt_set_slot(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), VmError> {
    rt_set_slot_as::<mt_heap::ByFlag>(heap, oop, index, value)
}

/// [`rt_set_slot`] with the store's post-write half in form `F` (ADR-037 C.3, F.3; the
/// administrator's decision D195 (3); slice WS-Y2): the interpreter's own stores on behalf of a
/// bytecode in its mode's form (`Mode::Store`) — a materialised frame's temporary, a new
/// closure's slots, `doesNotUnderstand:`'s `Message` —, and `mt_heap::Unengaged` for a store of
/// an immediate (C.5: it escapes nothing), such as a return's `pc` into its `Context`.
#[inline]
pub(crate) fn rt_set_slot_as<F: mt_heap::StoreForm>(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), VmError> {
    write_slot_trusted_as::<F>(heap, oop, index, value, T).map_err(|f| match f {
        AccessFault::Immutable => VmError::Layout("write into a completed value"),
        _ => VmError::Layout("slot write"),
    })
}

/// The store of a receiver's `STATE`, or of `nil` into its `ENDPOINT`
/// ([`transfer_receiver`](mt_core::layout::transfer_receiver)), behind a release fence (ADR-011,
/// "Handle publication"). Both are read without the endpoints' lock: `STATE` by every holder, and
/// `ENDPOINT` by the recipient, which takes `nil` for a settled endpoint whose record has gone. A
/// reader with an acquire fence behind its load so sees all that was written before: with `STATE` the
/// result and what the producer did, with `ENDPOINT` the terminal `STATE` too. A settlement therefore
/// writes `RESULT` and `ORIGIN`, then `STATE`, then `ENDPOINT`.
pub fn publish_receiver_slot(heap: &mut Heap, receiver: Oop, slot: usize, value: Oop) {
    std::sync::atomic::fence(std::sync::atomic::Ordering::Release);
    let _ = rt_set_slot(heap, receiver, slot, value);
}

/// [`rt_set_slot`] for a store into **runtime bookkeeping** (ADR-019 C.11; §16.7.2), exempt from
/// the debug check because a rollback must not undo it: scheduler, ledger and table state, the
/// symbol table under its lock, a handle's outcome slots (only settlement writes them), the
/// process's state the entry checkpoint restores (C.4), an object the runtime allocated outside
/// the attempt's chunks to outlive it (C.6). Every call states its reason in a comment; it is
/// never for application storage older than an attempt, which the mode writes. The store's
/// post-write half is `mt_heap::ByFlag`'s (ADR-037 F.3); [`rt_set_bookkeeping_slot_as`] names
/// another.
#[inline(always)]
pub(crate) fn rt_set_bookkeeping_slot(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), VmError> {
    rt_set_bookkeeping_slot_as::<mt_heap::ByFlag>(heap, oop, index, value)
}

/// [`rt_set_bookkeeping_slot`] with the store's post-write half in form `F` (ADR-037 C.3, F.3;
/// slice WS-Y2): a frame's `Context` materialised on behalf of a bytecode, in its mode's form.
#[inline]
pub(crate) fn rt_set_bookkeeping_slot_as<F: mt_heap::StoreForm>(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), VmError> {
    mt_authority::write_bookkeeping_slot_trusted_as::<F>(heap, oop, index, value, T).map_err(|f| {
        match f {
            AccessFault::Immutable => VmError::Layout("write into a completed value"),
            _ => VmError::Layout("slot write"),
        }
    })
}

/// A trusted store into owner-only storage **through the mode** (ADR-019 C.2, C.3, C.11): `mode`
/// is told the slot is about to change — inside an attempt its old contents join the undo log
/// unless the attempt allocated the object, and a location the mode refuses (an object of region
/// 0 or of a shared region, whose in-place store cannot be buffered) answers its fault with the
/// slot unchanged — and the slot is stored
/// (`mt_authority::write_owned_slot_trusted`). For the stores the runtime makes on the program's
/// behalf into storage the program could write itself: an older frame's `Context`
/// (`StoreOuterTemporary`, `contextTempAt:put:`), an exception's `signalContext` (§17.4, §19.5).
/// With `Plain` it is [`rt_set_slot`]'s store. `Err` carries the fault for `raise_fault`
/// (`NoSuchSlot` for a missing slot). The store's post-write half is in form `F` (ADR-037 C.3,
/// F.3; slice WS-Y2): `StoreOuterTemporary` in its mode's form.
#[inline]
pub(crate) fn rt_set_owned_slot<A: mt_authority::AccessMode, F: mt_heap::StoreForm>(
    mode: &mut A,
    tables: &mt_authority::SharedTables,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), AccessFault> {
    mt_authority::write_owned_slot_trusted_as::<A, F>(mode, tables, heap, oop, index, value, T)
}

/// [`rt_set_owned_slot`] for byte `index` of a byte object (ADR-019 C.2, C.11): the mode is told
/// that the byte's 64-bit unit is about to change, then the byte is stored
/// (`mt_authority::write_owned_byte_trusted`) — the string builder's appends into a buffer the
/// attempt did not allocate.
#[inline]
pub(crate) fn rt_set_owned_byte<A: mt_authority::AccessMode>(
    mode: &mut A,
    tables: &mt_authority::SharedTables,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: u8,
) -> Result<(), AccessFault> {
    mt_authority::write_owned_byte_trusted(mode, tables, heap, oop, index, value, T)
}

/// A trusted read of slot `index` of `oop` that may be a **shared location** (ADR-019 C.11;
/// §3.4, §16.3): a region-0 object's slot — a slot of a `#globals` instance or of an object the
/// boot process allocated — is read through `mode`'s `read_shared`
/// (`mt_authority::read_shared_slot_trusted`): with `Plain` the ordinary protocol, which never
/// observes a commit in part (D.2), inside an attempt its view, its own redo first (D.3); any
/// other slot is [`rt_slot`]'s load. A conflict answers `Err(AccessFault::Conflict)`, which the
/// caller hands to `raise_fault` (the attempt's retry); a missing slot is `NoSuchSlot`. Since
/// WS-T2.2 the mode reads a region-0 slot under its stripe (ADR-019 D.1, D.7), and since WS-A9.4
/// a shared region's slot the same way (J.3); a binding's `VALUE` is [`rt_binding_value`]'s. No
/// runtime path of this crate reads a region-0 object's slot by trusted access since `Smalltalk
/// at:` and [`Interpreter::global`] read bindings through [`rt_binding_value`]; the accessor stays
/// the one C.11 names for such a read, and WS-A9.4's audit of `resolve_object`'s callers reads a
/// shared string builder's slots through it (`primitives::text`).
#[cfg_attr(not(test), allow(dead_code))]
#[inline]
pub(crate) fn rt_shared_slot<A: mt_authority::AccessMode>(
    mode: &mut A,
    tables: &mt_authority::SharedTables,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<Oop, AccessFault> {
    mt_authority::read_shared_slot_trusted(mode, tables, heap, oop, index, T)
}

/// A trusted read of the `VALUE` of the binding `binding` in `mode` (ADR-019 C.11, D.1, D.7;
/// `mt_authority::read_binding_trusted`): a `var` binding through the mode under the binding's
/// own `OREC` — `Plain`'s versioned read, an attempt's view with a read-set entry —, a sealed one a
/// plain load (immutable, untracked, C.9). The caller knows it holds a binding (the globals table,
/// `Smalltalk at:`); a conflict answers `Err(AccessFault::Conflict)`.
#[inline]
pub(crate) fn rt_binding_value<A: mt_authority::AccessMode>(
    mode: &mut A,
    tables: &mt_authority::SharedTables,
    heap: &Heap,
    binding: Oop,
) -> Result<Oop, AccessFault> {
    mt_authority::read_binding_trusted(mode, tables, heap, binding, T)
}

/// Trusted read of the bytes of a byte object, under the rule of [`rt_slot`].
#[inline]
pub(crate) fn rt_bytes(heap: &Heap, oop: Oop) -> Result<&[u8], VmError> {
    bytes_trusted(heap, oop, T).map_err(|_| VmError::Layout("byte object"))
}

/// A SmallInteger slot value.
#[inline]
pub(crate) fn rt_int(heap: &Heap, oop: Oop, index: usize) -> Result<i64, VmError> {
    rt_slot(heap, oop, index)?
        .small_integer_value()
        .ok_or(VmError::Layout("SmallInteger slot"))
}

/// `Oop::small_integer` for values that always fit (counts, indices, ids).
pub(crate) fn small(v: i64) -> Oop {
    Oop::small_integer(v).expect("value fits a SmallInteger")
}

/// The place of the name `name` among the first `size` keys of the globals table's `KEYS`
/// (`globals_table`), by binary search (slice WS-K76; the size audit's F7): `Ok(i)` where `i` is
/// the **first** key of those bytes, `Err(i)` where a key of them would go. `KEYS` is sorted by
/// name in byte order — the image builder writes it so (`mt_boot`'s lowering, from the plan's
/// sorted names), the insertion of `globalAtPut` and `classBind` puts a key at its sorted place
/// and the removal of `globalRemove` shifts the rest down — and every key is a Symbol, a byte
/// object. Byte order is the code-point order of `String >> compare:` (UTF-8 keeps it). Every key
/// is the interned Symbol of its name, so a name has one key; the search answers the first of a
/// run of equal names all the same, and `global_index` looks through the run for its key, so
/// that a table that held two keys of one name (none can since WS-K76's review) still answers
/// every other name.
pub(crate) fn globals_search(
    heap: &Heap,
    keys: Oop,
    size: usize,
    name: &[u8],
) -> Result<Result<usize, usize>, VmError> {
    let (mut low, mut high) = (0, size);
    while low < high {
        let middle = low + (high - low) / 2;
        let key = rt_slot(heap, keys, middle)?;
        if rt_bytes(heap, key)? < name {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    if low < size && rt_bytes(heap, rt_slot(heap, keys, low)?)? == name {
        return Ok(Ok(low));
    }
    Ok(Err(low))
}

/// Whether `oop` is a Symbol (or String) whose bytes are `name`.
pub(crate) fn symbol_is(heap: &Heap, oop: Oop, name: &[u8]) -> bool {
    oop.is_reference() && heap.format(oop) == mt_core::Format::Bytes && heap.bytes(oop) == name
}

/// Whether the class side's declarations record `declarations` — the Array of `{ name. form }`
/// pairs in `class_object::CLASS_SIDE_DECLARATIONS` of a metaclass (ADR-014 §2; ADR-021 F.1,
/// runtime layout version 8) — declares the Symbol `name` with the form `var`: a pair whose
/// first slot is `name` (Symbols are interned, so identity decides) and whose second slot is
/// the Symbol [`class_object::FORM_VAR`] — `var_form`, the interned Symbol
/// [`KnownSelectors::var_form`] compared by identity, or, when the image has no such Symbol
/// (`Oop::NULL`), the Symbol's bytes. A `local`, `dynamic` or `once` entry, once WS-B7.1 writes
/// one, is a constant binding holding its facility and answers `false`, as a name with no entry
/// does; an entry that is not a two-slot pointer Array declares nothing. Plain loads
/// ([`rt_slot`]): the record is runtime state, read by the class-side store path at every store
/// into a sealed class side and by `bindingsSeal`; the name is compared before the form, so a
/// store touches the pairs and nothing else.
pub(crate) fn declares_var(heap: &Heap, declarations: Oop, name: Oop, var_form: Oop) -> bool {
    (0..heap.len(declarations)).any(|i| {
        rt_slot(heap, declarations, i).is_ok_and(|pair| {
            pair.is_reference()
                && heap.format(pair) == mt_core::Format::Pointers
                && heap.len(pair) == 2
                && rt_slot(heap, pair, 0).is_ok_and(|n| n == name)
                && rt_slot(heap, pair, 1).is_ok_and(|form| {
                    if var_form.is_null() {
                        symbol_is(heap, form, class_object::FORM_VAR.as_bytes())
                    } else {
                        form == var_form
                    }
                })
        })
    })
}

/// The Symbols a structured child's lease handles carry (ADR-018 E.1; `plans`), in the order of
/// [`KnownSelectors::handle_symbols`]: a borrow's mode, the state of every handle, an allocation
/// lease's kind.
pub const HANDLE_SYMBOLS: [&str; 5] = [
    "exclusive",
    "readOnly",
    "active",
    "explicit",
    "nondelegable",
];

/// The selectors the runtime sends itself, resolved once from the symbol table. A missing
/// selector stays `Oop::NULL`; the paths that need it then fail with
/// [`VmError::MissingSelector`].
///
/// A traced root of every interpreter (`impl Roots for Interpreter`): since the symbol table is
/// weak on allocations (ADR-023 D.3; slice WS-W2.3), a Symbol resolved here stays interned while
/// the interpreter lives, so the runtime may look it up later without allocating.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KnownSelectors {
    /// `doesNotUnderstand:`
    pub does_not_understand: Oop,
    /// `handles:`
    pub handles: Oop,
    /// `isResumable`, sent to an exception as its signal begins (§5.5.5;
    /// `Interpreter::resolve_method`).
    pub is_resumable: Oop,
    /// `mustBeBoolean`
    pub must_be_boolean: Oop,
    /// `signal`
    pub signal: Oop,
    /// `value`
    pub value: Oop,
    /// `value:`
    pub value1: Oop,
    /// `valueWithArguments:`: a restart's block evaluated (ADR-040 E).
    pub value_with_arguments: Oop,
    /// `new:`
    pub new_sized: Oop,
    /// `at:put:`
    pub at_put: Oop,
    /// `remoteForward:arguments:to:`, sent to a stand-in's class for every selector the
    /// stand-ins' protocol does not define (ADR-T01 D.2; the decision T10; `send_at`).
    pub remote_forward: Oop,
    /// `==`: answered by the runtime before any lookup, for every receiver (the administrator's
    /// decision D190; `Interpreter::identity_send`).
    pub identical: Oop,
    /// `~~`: as [`identical`](Self::identical), negated (D190).
    pub not_identical: Oop,
    /// `=`: answered by the runtime before any lookup unless both operands are identity objects
    /// (§1.7.4; `Interpreter::equality_send`).
    pub equal: Oop,
    /// `~=`: the negation of `=`, the method of no class (§1.7.4; `Interpreter::equality_send`).
    pub not_equal: Oop,
    /// `var`, not a selector: the form Symbol of a mutable class-side binding in a metaclass's
    /// declarations record (`class_object::FORM_VAR`; ADR-021 F.1, runtime layout version 8),
    /// which the class-side store path compares by identity (`runtime::declares_var`).
    /// `Oop::NULL` in an image that interned no `var` (no class declares one): the path then
    /// compares bytes.
    pub var_form: Oop,
    /// [`HANDLE_SYMBOLS`], not selectors: the Symbols a structured child's lease handles carry,
    /// which a materialisation writes without interning (`plans`' `fill_child_authority`, two
    /// processes to keep rooted). Interned at the operation's admission
    /// (`Interpreter::intern_handle_symbols`) when the image lacks them and kept here, so that the
    /// weak symbol table (ADR-023 D.3) cannot drop one between the admission and the
    /// materialisations, which may come many collections later — `#explicit` is no literal of
    /// the corpus. `Oop::NULL` until resolved or interned.
    pub handle_symbols: [Oop; 5],
}

impl KnownSelectors {
    /// Looks every selector up in the symbol table of `interp.special`.
    pub fn resolve(heap: &Heap, interp: &Interpreter) -> KnownSelectors {
        let find = |name: &str| find_symbol(heap, interp, name).unwrap_or(Oop::NULL);
        // `==`, `~~`, `=` and `~=` as the special-selectors array holds them — the Symbols
        // `sendSpecial` sends, one object with the interned ones in every image —, else the symbol
        // table's.
        let special_selector = |s: mt_bytecode::SpecialSelector, name: &str| {
            special(heap, interp, special_objects::SPECIAL_SELECTORS)
                .ok()
                .filter(|array| array.is_reference() && *array != interp.nil)
                .and_then(|array| rt_slot(heap, array, s.index() as usize).ok())
                .filter(|symbol| symbol.is_reference() && *symbol != interp.nil)
                .unwrap_or_else(|| find(name))
        };
        KnownSelectors {
            does_not_understand: find("doesNotUnderstand:"),
            handles: find("handles:"),
            is_resumable: find("isResumable"),
            must_be_boolean: find("mustBeBoolean"),
            signal: find("signal"),
            value: find("value"),
            value1: find("value:"),
            value_with_arguments: find("valueWithArguments:"),
            new_sized: find("new:"),
            at_put: find("at:put:"),
            remote_forward: find("remoteForward:arguments:to:"),
            identical: special_selector(mt_bytecode::SpecialSelector::Identical, "=="),
            not_identical: special_selector(mt_bytecode::SpecialSelector::NotIdentical, "~~"),
            equal: special_selector(mt_bytecode::SpecialSelector::Equal, "="),
            not_equal: special_selector(mt_bytecode::SpecialSelector::NotEqual, "~="),
            var_form: find(class_object::FORM_VAR),
            handle_symbols: HANDLE_SYMBOLS.map(find),
        }
    }

    /// Visits every selector oop.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for s in [
            &mut self.does_not_understand,
            &mut self.handles,
            &mut self.is_resumable,
            &mut self.must_be_boolean,
            &mut self.signal,
            &mut self.value,
            &mut self.value1,
            &mut self.value_with_arguments,
            &mut self.new_sized,
            &mut self.at_put,
            &mut self.remote_forward,
            &mut self.identical,
            &mut self.not_identical,
            &mut self.equal,
            &mut self.not_equal,
            &mut self.var_form,
        ] {
            visitor(s);
        }
        self.handle_symbols.iter_mut().for_each(&mut *visitor);
    }
}

/// A required selector, or the error naming it.
pub(crate) fn require(selector: Oop, name: &'static str) -> Result<Oop, VmError> {
    if selector.is_null() {
        Err(VmError::MissingSelector(name))
    } else {
        Ok(selector)
    }
}

/// Slot `index` of the special-objects array.
pub(crate) fn special(heap: &Heap, interp: &Interpreter, index: usize) -> Result<Oop, VmError> {
    rt_slot(heap, interp.special, index)
}

/// Why no byte value was completed of `bytes`: they are no text, which is the program's error whose
/// bytes they are ([`VmError::NotText`]), or the heap is not as it should be.
fn refused_bytes(bytes: &[u8]) -> VmError {
    if std::str::from_utf8(bytes).is_err() {
        VmError::NotText
    } else {
        VmError::Layout("completion of a fresh byte value")
    }
}

/// The interned Symbol spelled `name`, if any: a probe of the hashed symbol table (ADR-038 B;
/// `mt_heap::symbols`) under the heap's symbol lock (`SharedHeap::symbols_lock`; another worker
/// may be inserting), held for the few slots it reads. The table is the image's of `heap`, whose
/// root `interp` runs over.
pub fn find_symbol(heap: &Heap, interp: &Interpreter, name: &str) -> Option<Oop> {
    find_symbol_bytes(heap, interp, name.as_bytes())
}

/// [`find_symbol`] for a name given as bytes.
pub(crate) fn find_symbol_bytes(heap: &Heap, interp: &Interpreter, name: &[u8]) -> Option<Oop> {
    debug_assert_eq!(interp.special, heap.image_root(), "one image, one table");
    heap.find_symbol(heap.symbol_hash(name), name).ok()?
}

/// The interned Symbol equal to the completed Symbol `symbol`, if any: a probe from the hash that its
/// completion has stored in its header, which no program can write. The characters decide all the
/// same, so that a wrong hash could only miss the Symbol, never answer another.
fn interned_equal(heap: &Heap, symbol: Oop) -> Option<Oop> {
    heap.find_symbol(heap.ident_hash(symbol), heap.bytes(symbol))
        .ok()?
}

/// The privileged value classes for `mt_values`, from the well-known classes; `None` when any
/// is missing. `ScaledDecimal`, which has no well-known position (the administrator's decision
/// D175 changed no runtime layout), is found by class, whatever global names it: the one class
/// besides the four other numeric ones whose descriptor declares the numeric domain
/// (`KnownClasses::with_scaled_decimal_of`). The image loader refuses an image with two
/// (`mt_boot::restore_values`); here such a table leaves `scaled_decimal` unset.
pub fn known_classes(heap: &Heap, interp: &Interpreter) -> Option<mt_values::KnownClasses> {
    use well_known_classes as w;
    let known = mt_values::KnownClasses {
        value_descriptor: interp.well_known_class(w::VALUE_DESCRIPTOR)?,
        array: interp.well_known_class(w::ARRAY)?,
        symbol: interp.well_known_class(w::SYMBOL)?,
        string: interp.well_known_class(w::STRING)?,
        byte_array: interp.well_known_class(w::BYTE_ARRAY)?,
        small_integer: interp.well_known_class(w::SMALL_INTEGER)?,
        large_integer: interp.well_known_class(w::LARGE_INTEGER)?,
        float: interp.well_known_class(w::FLOAT)?,
        fraction: interp.well_known_class(w::FRACTION)?,
        character: interp.well_known_class(w::CHARACTER)?,
        scaled_decimal: None,
        literal_array: interp.well_known_class(w::LITERAL_ARRAY)?,
        undefined_object: interp.well_known_class(w::UNDEFINED_OBJECT)?,
        true_class: interp.well_known_class(w::TRUE_CLASS)?,
        false_class: interp.well_known_class(w::FALSE_CLASS)?,
    };
    Some(known.with_scaled_decimal_of(heap).unwrap_or(known))
}

/// Resolves the class indices of the well-known classes from the special-objects array (each
/// entry is a class object whose `CLASS_INDEX` slot is read).
pub fn resolve_well_known(heap: &Heap, interp: &Interpreter) -> Vec<Option<ClassIndex>> {
    let Ok(array) = special(heap, interp, special_objects::WELL_KNOWN_CLASSES) else {
        return vec![None; well_known_classes::COUNT];
    };
    (0..well_known_classes::COUNT)
        .map(|i| {
            let class = rt_slot(heap, array, i).ok()?;
            if class.is_null() || class == interp.nil {
                return None;
            }
            let index = rt_int(heap, class, class_object::CLASS_INDEX).ok()?;
            ClassIndex::new(u32::try_from(index).ok()?)
        })
        .collect()
}

impl Interpreter {
    /// The class object of class `index`: the class table record, or the `CLASS_TABLE` array of
    /// the special objects when the record has none.
    pub fn class_object(&self, heap: &Heap, index: ClassIndex) -> Result<Oop, VmError> {
        if let Some(record) = heap.classes().get(index)
            && !record.class_object.is_null()
        {
            return Ok(record.class_object);
        }
        let table = special(heap, self, special_objects::CLASS_TABLE)?;
        rt_slot(heap, table, index.get() as usize)
    }

    /// The class object of any oop (§28.1 `object class`).
    pub fn class_of(&self, heap: &Heap, oop: Oop) -> Result<Oop, VmError> {
        let index = heap
            .class_index_of(oop)
            .ok_or(VmError::Layout("oop without a class"))?;
        self.class_object(heap, index)
    }

    /// The class index of a class object (its `CLASS_INDEX` slot).
    pub fn class_index_of_class(&self, heap: &Heap, class: Oop) -> Result<ClassIndex, VmError> {
        let index = rt_int(heap, class, class_object::CLASS_INDEX)?;
        u32::try_from(index)
            .ok()
            .and_then(ClassIndex::new)
            .ok_or(VmError::Layout("CLASS_INDEX"))
    }

    /// Whether `oop` is a class or metaclass the class table records (slice WS-K33; §28.3): an
    /// object of the class layout whose `CLASS_INDEX` slot names a record whose class object is
    /// `oop` itself. A forged behavior — an instance of a metaclass made by `basicNew` and filled
    /// through the barrier, which has the layout and passes [`Interpreter::is_class_object`] — has
    /// no record of its own, so a primitive that writes through a behavior's runtime structures
    /// (its method dictionary's arrays) refuses it rather than write whatever those slots name.
    ///
    /// Since slice WS-K34 every primitive that takes a behavior as its receiver or an argument
    /// asks it — the class-definition primitives (`classSeal`, `classBind`, `classUpdate`), the
    /// behavior reflection (`methodDictionary`, `classVariableNames`, `superclass`, …), `basicNew`
    /// and the compilers' scopes —, because a method may name any primitive, so a primitive's
    /// receiver is never known by the class its method is installed in (§28.2).
    pub fn is_recorded_behavior(&self, heap: &Heap, oop: Oop) -> bool {
        self.recorded_behavior_index(heap, oop).is_some()
    }

    /// The class index of `oop` when it is a recorded class or metaclass
    /// ([`Interpreter::is_recorded_behavior`]), `None` otherwise: `basicNew`'s one lookup of the
    /// class table (slice WS-K34).
    pub fn recorded_behavior_index(&self, heap: &Heap, oop: Oop) -> Option<ClassIndex> {
        if !oop.is_reference()
            || heap.format(oop) != mt_core::Format::Pointers
            || heap.len(oop) < class_object::SLOT_COUNT
        {
            return None;
        }
        let index = self.class_index_of_class(heap, oop).ok()?;
        heap.classes()
            .get(index)
            .is_some_and(|record| record.class_object == oop)
            .then_some(index)
    }

    /// Whether `oop` is a `CompiledMethod` or `CompiledBlock` the runtime made (slice WS-K34;
    /// §28.2, §28.3): runtime-protected (`Tag::RUNTIME`), as the boot's and the compilers'
    /// lowering (`mt_boot::CodeLowerer`) allocates every method and block after the verifier
    /// (`mt_bytecode::verify_method`) accepted it. A `CompiledMethod basicNew:` filled through the
    /// barrier has the class but the process's tag: the install primitive refuses it as a method
    /// (unverified code), and the compiled-code reflection as a receiver, which it would read by
    /// trusted access. The speculative column checks the same (`primitives::speculative`).
    pub fn is_runtime_code(&self, heap: &Heap, oop: Oop) -> bool {
        oop.is_reference()
            && heap.tag(oop) == Tag::RUNTIME
            && (self.is_instance_of_well_known(heap, oop, well_known_classes::COMPILED_METHOD)
                || self.is_instance_of_well_known(heap, oop, well_known_classes::COMPILED_BLOCK))
    }

    /// Whether `oop` is an instance of well-known class `position`.
    pub fn is_instance_of_well_known(&self, heap: &Heap, oop: Oop, position: usize) -> bool {
        match (heap.class_index_of(oop), self.well_known_class(position)) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        }
    }

    /// Whether `oop` is an array a primitive reads its arguments, names or elements from: an
    /// `Array`, asked first, or a `LiteralArray` (ADR-042 D). A primitive that stores into its
    /// argument asks for the `Array` alone.
    pub fn is_array(&self, heap: &Heap, oop: Oop) -> bool {
        self.is_instance_of_well_known(heap, oop, well_known_classes::ARRAY)
            || self.is_instance_of_well_known(heap, oop, well_known_classes::LITERAL_ARRAY)
    }

    /// The well-known class index or the error naming the class.
    pub fn require_class(&self, position: usize) -> Result<ClassIndex, VmError> {
        self.well_known_class(position)
            .ok_or(VmError::MissingClass(well_known_classes::NAMES[position]))
    }

    /// The value of the global `name` (`Smalltalk at: #name`), if bound. The runtime reads by
    /// name the classes and system globals it needs — bindings the boot phase seals (ADR-014),
    /// immutable and untracked (ADR-019 C.9), whose rebinding is code modification that B.10's
    /// epoch compare covers inside an attempt. An unsealed binding (the boot phase's, a hand-built
    /// image's) is a shared location under its own orec, read with `Plain`'s versioned protocol,
    /// so that the read never observes a commit in part (C.11, D.1, D.2); no attempt holds a redo
    /// entry of a binding this reads, since rebinding a global is refused inside an attempt
    /// (§28.3).
    pub fn global(&self, heap: &Heap, name: &str) -> Option<Oop> {
        let binding = self.global_binding(heap, name)?;
        rt_binding_value(&mut mt_authority::Plain, &self.authority, heap, binding).ok()
    }

    /// The binding object of the global `name`, if any: a binary search of the sorted globals
    /// table (`globals_search`; slice WS-K76, where it was a scan).
    pub fn global_binding(&self, heap: &Heap, name: &str) -> Option<Oop> {
        let globals = special(heap, self, special_objects::GLOBALS).ok()?;
        if globals.is_null() || globals == self.nil {
            return None;
        }
        let keys = rt_slot(heap, globals, globals_table::KEYS).ok()?;
        let bindings = rt_slot(heap, globals, globals_table::BINDINGS).ok()?;
        let size = rt_int(heap, globals, globals_table::SIZE).ok()? as usize;
        let i = globals_search(heap, keys, size, name.as_bytes())
            .ok()?
            .ok()?;
        rt_slot(heap, bindings, i).ok()
    }

    /// The class index of the global class `name`, if bound to a class object.
    pub fn global_class(&self, heap: &Heap, name: &str) -> Option<ClassIndex> {
        let class = self.global(heap, name)?;
        self.class_index_of_class(heap, class).ok()
    }

    /// The tag fresh application allocations of `process` receive right now (ADR-018 A.7): a
    /// dispatch on the current selection — the default domain to
    /// [`default_tag`](Self::default_tag), a structured child's default allocation lease or the
    /// home region, either created lazily (A9.1, G.3, WS-A7), a selection to `selected_target`: an
    /// explicit region's tag, refused while the region is sealed or no longer the process's, or an
    /// allocation lease's fresh subdivision's, whose quota [`alloc`](Self::alloc) charges (C.2,
    /// C.6, WS-A8).
    pub fn alloc_tag(&self, heap: &Heap, process: &mut Process) -> Result<Tag, AllocFault> {
        match process.authority.alloc_stack.last().copied() {
            None => self.default_tag(process),
            Some(selection) => Ok(self.selected_target(heap, process, selection)?.tag),
        }
    }

    /// The tag of `process`'s own region, its default allocation domain (§4.3; ADR-018 A.7,
    /// G.3). A child's region does not exist until it is needed: this hook creates it at the
    /// child's first allocation in its default domain — one predictable branch on the allocation
    /// path while it exists — so a child that only computes, writes borrowed storage or
    /// allocates under a lease never takes the authority tables' write lock. The region is
    /// created from the tag credit the child's admission secured (`Process::tag_credit`, D.2),
    /// so the creation cannot fail; a process without a credit takes a tag from what the budget
    /// has left and answers [`AllocFault::TagSpaceExhausted`] when nothing is, which an
    /// allocating primitive's send signals as `ResourceExhausted` (C.6, WS-A8). C.2 allocates the
    /// objects the runtime creates for the execution itself here under any selection
    /// ([`Interpreter::runtime_tag`], WS-A8).
    #[inline]
    pub fn home_tag(&self, process: &mut Process) -> Result<Tag, AllocFault> {
        if process.authority.has_home() {
            return Ok(process.authority.home_tag());
        }
        self.create_home(process)
    }

    /// Creates `process`'s own region and binds it (ADR-018 G.3): from its tag credit when its
    /// admission secured one — a collection's or reduction's invocation spends one of the
    /// credits its operation holds for its positions (D.2; G.4: no credit moves per invocation
    /// otherwise) —, from the budget otherwise.
    #[cold]
    fn create_home(&self, process: &mut Process) -> Result<Tag, AllocFault> {
        let domain = mt_authority::Principal::of(&process.authority).domain();
        let credited = std::mem::take(&mut process.tag_credit)
            || process
                .invocation
                .is_some_and(|(scope, _)| self.ledger.spend_scope_credit(scope));
        let (region, tag) = if credited {
            self.authority.create_region_from_credit(domain)
        } else {
            self.authority
                .try_create_region(domain)
                .map_err(|_| AllocFault::TagSpaceExhausted)?
        };
        process
            .authority
            .bind_home(region, mt_authority::SubdivisionId(tag.0));
        Ok(tag)
    }

    /// Allocates a pointer object of well-known class `position` with `len` slots in the
    /// process's allocation domain.
    pub fn new_object(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        position: usize,
        len: usize,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(position)?;
        let tag = self.alloc_tag(heap, process)?;
        self.alloc(
            heap,
            process,
            AllocRequest::pointers(class, len).with_tag(tag),
        )
    }

    /// A fresh `Array` of `len` nils in the process's allocation domain.
    pub fn new_array(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        len: usize,
    ) -> Result<Oop, VmError> {
        self.new_object(heap, process, well_known_classes::ARRAY, len)
    }

    /// As [`new_array`](Self::new_array), with the rule by which the primitive stores references
    /// it read elsewhere into the array ([`fill_slot`](Self::fill_slot); ADR-018 C.3): the
    /// allocation's one look at the selection answers both.
    pub fn new_array_to_fill(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        len: usize,
    ) -> Result<(Oop, Resolution), VmError> {
        let class = self.require_class(well_known_classes::ARRAY)?;
        let target = self.alloc_target(heap, process)?;
        let rule = self.fill_rule(target);
        let request = AllocRequest::pointers(class, len).with_tag(target.tag);
        Ok((self.alloc(heap, process, request)?, rule))
    }

    /// As [`new_object`](Self::new_object) for an object the runtime creates for the execution
    /// itself (ADR-018 C.2): in the process's home region whatever allocation domain is selected
    /// ([`Interpreter::runtime_tag`]).
    pub fn new_runtime_object(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        position: usize,
        len: usize,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(position)?;
        let tag = self.runtime_tag(process)?;
        self.alloc(
            heap,
            process,
            AllocRequest::pointers(class, len)
                .with_tag(tag)
                .for_runtime(),
        )
    }

    /// A fresh `Array` of `len` nils the runtime creates for the execution itself (ADR-018 C.2):
    /// in the home region whatever allocation domain is selected.
    pub fn new_runtime_array(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        len: usize,
    ) -> Result<Oop, VmError> {
        self.new_runtime_object(heap, process, well_known_classes::ARRAY, len)
    }

    /// A completed byte value (String, Symbol, ByteArray) of well-known class `position`. A String or a
    /// Symbol holds UTF-8: with other bytes it is [`VmError::NotText`], which a primitive passes on.
    pub fn new_byte_value(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        position: usize,
        bytes: &[u8],
    ) -> Result<Oop, VmError> {
        self.new_byte_value_in(
            heap,
            process,
            position,
            bytes,
            mt_core::AllocationClass::Application,
        )
    }

    /// As [`Interpreter::new_byte_value`], allocated with the class of the obligation it serves
    /// (ADR-011 G: the failure encoder's copies are `AllocationClass::Reporting`). The value is
    /// completed at once, so it is never fresh storage: it takes the home region's tag
    /// ([`Interpreter::runtime_tag`], ADR-018 C.2) whatever is selected and is charged to no
    /// lease's quota.
    pub fn new_byte_value_in(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        position: usize,
        bytes: &[u8],
        alloc_class: mt_core::AllocationClass,
    ) -> Result<Oop, VmError> {
        self.new_byte_value_for(heap, process, position, bytes, alloc_class, false)
    }

    /// As [`Interpreter::new_byte_value_in`], allocated outside the running attempt's chunks
    /// when `outside_attempt` holds (`AllocRequest::outside_attempt`; ADR-019 C.6): a value that
    /// must outlive the attempt, such as an interned Symbol or a text the abort boundary's export
    /// copies out (L.3). Outside an attempt the flag changes nothing.
    pub fn new_byte_value_for(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        position: usize,
        bytes: &[u8],
        alloc_class: mt_core::AllocationClass,
        outside_attempt: bool,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(position)?;
        let tag = self.runtime_tag(process)?;
        let mut request = AllocRequest::bytes(class, bytes.len())
            .in_branch(Branch::Value)
            .with_tag(tag)
            .in_class(alloc_class)
            .for_runtime();
        if outside_attempt {
            request = request.outside_attempt();
        }
        let oop = self.alloc(heap, process, request)?;
        heap.set_bytes(oop, bytes);
        if self.values.complete_bytes(heap, oop).is_err() {
            return Err(refused_bytes(bytes));
        }
        Ok(oop)
    }

    /// Completes construction storage the runtime filled — an instance of a corpus value class
    /// such as `ProjectedDescription` or `Association` — through the value semantics (§1.3,
    /// §1.9.1): the descriptor's checks, the semantic hash, COMPLETED with the reference-free
    /// mark (ADR-016 §2) and `Tag::VALUE`. Allocates nothing.
    pub fn complete_value(
        &self,
        heap: &mut Heap,
        value: Oop,
    ) -> Result<(), crate::CompletionFailure> {
        self.values.complete(heap, value)
    }

    /// A completed String.
    pub fn new_string(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        text: &str,
    ) -> Result<Oop, VmError> {
        self.new_byte_value(heap, process, well_known_classes::STRING, text.as_bytes())
    }

    /// The Symbol spelled `name`, interned in the image's symbol table and created when absent. The
    /// table is hashed by the Symbols' semantic hash (ADR-038 B, slice WS-S1; `mt_heap::symbols`):
    /// a lookup and an insertion read a few slots under the symbol lock at every size of the table,
    /// a rare rehash apart. The name is hashed once, for the probes and for the Symbol's completion
    /// alike. An interned Symbol is runtime metadata: inside a transaction's attempt it and a
    /// larger table are allocated outside the attempt's chunks (ADR-019 C.6), so an abort's discard
    /// takes no entry of the shared table with it; the Symbol survives the abort harmlessly.
    ///
    /// The table is weak on allocations (ADR-023 D.3; slice WS-W2.3): a collection drops a Symbol
    /// nothing else reaches, leaving a tombstone in its slot, so the answer stays interned exactly
    /// while something holds it, and interning the spelling again later answers a Symbol `==` to
    /// every Symbol of that spelling (§1.1).
    pub fn intern(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        name: &[u8],
    ) -> Result<Oop, VmError> {
        let fault = |f: mt_heap::symbols::SymbolTableFault| VmError::Layout(f.0);
        let hash = heap.symbol_hash(name);
        if let Some(existing) = heap.find_symbol(hash, name).map_err(fault)? {
            return Ok(existing);
        }
        // Several workers may intern at once (ADR-011 A.2), and so may the live compiler
        // (`mt_boot::LiveHeap::intern_symbol`): every lookup and insertion runs under the heap's
        // symbol lock, which `mt_heap::symbols` takes for its reads and stores and never holds
        // across an allocation (a GC point that may need every worker to park). The Symbol is
        // allocated first; the insertion then searches the table as it is, and a Symbol another
        // worker interned meanwhile wins. C.11 bookkeeping: the symbol table under its lock,
        // runtime metadata that outlives every attempt (C.6) — the Symbol and a larger table lie
        // outside the attempt's chunks, and an abort leaves the Symbol interned.
        let mark = self.scratch.len();
        let symbol = self.new_symbol(heap, process, name, hash)?;
        self.scratch.push(symbol);
        loop {
            let larger = self.scratch.get(mark + 1).copied();
            let slots = match heap.insert_symbol(self.scratch[mark], larger) {
                Ok(Insertion::Interned(symbol)) => {
                    self.scratch.truncate(mark);
                    return Ok(symbol);
                }
                Ok(Insertion::Rehash { slots }) => slots,
                Err(f) => {
                    self.scratch.truncate(mark);
                    return Err(fault(f));
                }
            };
            // The rehash rule asks for a table of `slots` slots: allocated here, outside the lock —
            // a GC point after which the table may have been rehashed, filled or lost Symbols —,
            // and offered in the next round, which finds the table as it is. The rehash into it
            // and its installation are one critical section there (ADR-023 D.3).
            let grown = match self.new_symbol_slots(heap, process, slots) {
                Ok(grown) => grown,
                Err(refused) => {
                    self.scratch.truncate(mark);
                    return Err(refused);
                }
            };
            self.scratch.truncate(mark + 1);
            self.scratch.push(grown);
        }
    }

    /// The interned Symbol equal to `value`, for whoever takes over a Symbol that a program may have
    /// made (`basicNew:`, its bytes, `complete`); `None` where `value` is no completed Symbol. No program
    /// can tell such a one from the interned one (§1.1), but it lies where the program allocates: in the
    /// chunks of a transaction's attempt, or in the storage of its process. What outlives that holds the
    /// interned one, and `value` itself is never the answer unless it is that.
    ///
    /// Allocates only where the table has no Symbol of these characters, outside every attempt, as
    /// [`intern`](Self::intern) does. That is a GC point, and a refused allocation is the error. For a
    /// Symbol that the table has, nothing is copied and nothing hashed (`interned_equal`).
    ///
    /// It bounds neither the length nor the number of what it interns; a caller that has a limit
    /// for its payload applies it first. A new Symbol takes the room of one that the heap holds
    /// already, and the table drops it once nothing else reaches it (ADR-023 D.3).
    pub fn interned_symbol(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
    ) -> Result<Option<Oop>, VmError> {
        if !self.is_instance_of_well_known(heap, value, well_known_classes::SYMBOL)
            || !heap.is_completed(value)
        {
            return Ok(None);
        }
        if let Some(interned) = interned_equal(heap, value) {
            return Ok(Some(interned));
        }
        let name = heap.bytes(value).to_vec();
        self.intern(heap, process, &name).map(Some)
    }

    /// The word by which `name`, which a program gives to choose a restart, is compared with the names of
    /// those that are established, each an interned Symbol (`Interpreter::establish_restart`): the
    /// interned Symbol equal to it where the table has one, else `name` itself, which no restart has.
    /// Allocates nothing.
    pub(crate) fn name_to_compare(&self, heap: &Heap, name: Oop) -> Oop {
        if !self.is_instance_of_well_known(heap, name, well_known_classes::SYMBOL)
            || !heap.is_completed(name)
        {
            return name;
        }
        interned_equal(heap, name).unwrap_or(name)
    }

    /// A completed Symbol spelled `name`, whose hash is `hash`, not interned: outside every
    /// attempt, as [`new_byte_value_for`](Self::new_byte_value_for) allocates it, and completed
    /// with the hash the caller's probe took (ADR-038 A: one hash a new Symbol).
    fn new_symbol(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        name: &[u8],
        hash: u32,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(well_known_classes::SYMBOL)?;
        let request = AllocRequest::bytes(class, name.len())
            .in_branch(Branch::Value)
            .with_tag(self.runtime_tag(process)?)
            .for_runtime()
            .outside_attempt();
        let symbol = self.alloc(heap, process, request)?;
        heap.set_bytes(symbol, name);
        // What `mt_values` checks before it completes a Symbol (§1.8): its bytes are UTF-8.
        if std::str::from_utf8(name).is_err() || heap.complete_value(symbol, hash).is_err() {
            return Err(refused_bytes(name));
        }
        Ok(symbol)
    }

    /// An empty `SYMBOLS` array of `slots` slots, an `Array` of the runtime's tag as the builder's
    /// and the live compiler's are, outside every attempt (ADR-019 C.6). It asks nothing of the
    /// table it is for: another worker may be installing a larger array meanwhile, whose header a
    /// reader sees by the symbol lock alone — the slot that names it is stored relaxed (ADR-038 B).
    fn new_symbol_slots(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        slots: usize,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(well_known_classes::ARRAY)?;
        let request = AllocRequest::pointers(class, slots)
            .with_tag(Tag::RUNTIME)
            .outside_attempt();
        self.alloc(heap, process, request)
    }

    /// The interned Symbol spelled `name` (under the heap's symbol lock, as every lookup).
    pub fn symbol_named(&self, heap: &Heap, name: &str) -> Option<Oop> {
        find_symbol(heap, self, name)
    }

    /// A copy of the pointer object `array` with `new_len` slots (the extra ones nil), allocated
    /// as a runtime-protected Array (tables of the image) in the current allocation frame — inside
    /// an attempt its chunks, so the fill is a store into an object the attempt allocated (ADR-019
    /// C.11).
    pub fn grow_array(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        array: Oop,
        new_len: usize,
    ) -> Result<Oop, VmError> {
        self.scratch.push(array);
        let class = heap.class_index(array);
        let tag = heap.tag(array);
        let grown = self.alloc(
            heap,
            process,
            AllocRequest::pointers(class, new_len).with_tag(tag),
        )?;
        let array = self.scratch.pop().expect("pushed above");
        for i in 0..heap.len(array).min(new_len) {
            let v = rt_slot(heap, array, i)?;
            rt_set_slot(heap, grown, i, v)?;
        }
        Ok(grown)
    }

    /// Copies `array`'s first `len` slots into a fresh application `Array` in the process's
    /// allocation domain; under a selected allocation lease each copied reference is validated for
    /// the destination (ADR-018 C.3, [`Interpreter::fill_slot`]).
    pub fn copy_array(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        array: Oop,
        len: usize,
    ) -> Result<Oop, VmError> {
        self.scratch.push(array);
        let copy = self.new_array_to_fill(heap, process, len);
        let array = self.scratch.pop().expect("pushed above");
        let (copy, rule) = copy?;
        for i in 0..len {
            let v = rt_slot(heap, array, i)?;
            self.fill_slot(heap, rule, copy, i, v)?;
        }
        Ok(copy)
    }

    /// The arity a selector Symbol implies ([`mt_bytecode::selector_arity`]): keyword selectors
    /// count their colons, binary selectors take one argument, unary selectors none.
    pub fn selector_arity(&self, heap: &Heap, selector: Oop) -> Result<usize, VmError> {
        Ok(mt_bytecode::selector_arity(rt_bytes(heap, selector)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::{AttemptId, ClassIndex, Format, WorkerId};
    use mt_heap::{HeapConfig, RootSet};

    fn heap() -> Heap {
        Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        })
    }

    fn object(heap: &mut Heap, roots: &mut RootSet, tag: Tag) -> Oop {
        let request =
            AllocRequest::new(ClassIndex::new(1).unwrap(), Format::Pointers, 2).with_tag(tag);
        let oop = heap.alloc(WorkerId(0), roots, request).unwrap();
        roots.push(oop);
        oop
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "ADR-019 C.11")]
    fn rt_set_slot_refuses_an_older_object_inside_an_attempt() {
        // ADR-019 C.11's debug assertion (WS-T1.4): inside an attempt attached to the worker, the
        // runtime's trusted store into an object outside the attempt's chunks — application
        // storage older than the attempt, which only the mode may write — panics at the store.
        let mut heap = heap();
        let mut roots = RootSet::new();
        let older = object(&mut heap, &mut roots, Tag::RUNTIME);
        heap.begin_attempt(WorkerId(0), AttemptId(1));
        let _ = rt_set_slot(&mut heap, older, 0, small(1));
    }

    #[test]
    fn inside_an_attempt_the_trusted_stores_follow_c11() {
        // ADR-019 C.11 (WS-T1.4): the attempt's own object takes the trusted store, runtime
        // bookkeeping takes `rt_set_bookkeeping_slot` whatever its age, a region-0 slot is read
        // through the mode, and an owned store through `Plain` is the trusted store.
        let mut heap = heap();
        let mut roots = RootSet::new();
        let older = object(&mut heap, &mut roots, Tag::RUNTIME);
        let shared = object(
            &mut heap,
            &mut roots,
            Tag(mt_core::layout::IMAGE_SHARED_TAG),
        );
        heap.set_slot(shared, 1, small(7));
        heap.begin_attempt(WorkerId(0), AttemptId(1));
        let own = object(&mut heap, &mut roots, Tag::RUNTIME);
        assert_eq!(rt_set_slot(&mut heap, own, 0, small(1)), Ok(()));
        assert_eq!(
            rt_set_bookkeeping_slot(&mut heap, older, 0, small(2)),
            Ok(())
        );
        assert_eq!(rt_slot(&heap, older, 0), Ok(small(2)));
        assert_eq!(
            rt_set_bookkeeping_slot(&mut heap, older, 2, small(2)),
            Err(VmError::Layout("slot write"))
        );
        let tables = mt_authority::SharedTables::new();
        assert_eq!(
            rt_shared_slot(&mut mt_authority::Plain, &tables, &heap, shared, 1),
            Ok(small(7))
        );
        heap.end_attempt(WorkerId(0), AttemptId(1)).unwrap();
        assert_eq!(
            rt_set_owned_slot::<_, mt_heap::ByFlag>(
                &mut mt_authority::Plain,
                &tables,
                &mut heap,
                older,
                1,
                small(3)
            ),
            Ok(())
        );
        assert_eq!(rt_slot(&heap, older, 1), Ok(small(3)));
    }
}
