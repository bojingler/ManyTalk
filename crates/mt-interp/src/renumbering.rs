//! The code side of a changed class layout (§28.3; slice WS-LY2; ADR-005's amendment, ADR-033
//! G.4's, ADR-036's): compiled code goes on with the variables that it had, under the numbers that
//! they have now.
//!
//! A change of a class's instance variables is one event in one world stop (`mt_core::reshape` is
//! its plan; the heap copies the instances). Code is **renumbered, not recompiled**
//! (`mt_bytecode::renumber`): the slot numbers in the bytecodes of every method and block that was
//! compiled for an affected class. That serves, beside the installed methods, what no source could
//! be compiled for: the methods that running activations still execute, the blocks that exist,
//! doits, methods that only a program holds, and images without sources.
//!
//! # The steps, and who calls them
//!
//! 1. Before the stop: [`Interpreter::code_of`] finds the code that the class table reaches, and
//!    [`Interpreter::prepare_code`] makes its new bytecodes. It allocates, so it is a GC point.
//! 2. In the stop: the heap's walk finds all other code of the affected classes, by what
//!    [`CodeReader::class_of`] says. [`PreparedCode::misses_any_of`] tells whether some of it nobody has
//!    prepared; where there is some, the stop is given up and step 1 done again with that code
//!    beside the first. So what is stored covers **all** code of the affected classes.
//! 3. [`Interpreter::store_code`] stores the bytecodes, in the frozen region too, and the lists of
//!    entries; [`Interpreter::drop_compiled`] drops all machine code. A change that moves no number
//!    changes no code and no entry, whatever it renames.
//! 4. Every root is visited with the plan open, and each frame takes its code's new bytecodes
//!    (`mt_process::Frame::trace`). Its `pc` stands: no instruction has another place or length.
//!
//! The bytecodes are a completed `ByteArray`, which a program may hold: nobody writes into it. The
//! code object gets a new one.
//!
//! # Code that is not yet anyone's
//!
//! What holds of every method and block that a walk finds: it has the numbers of the layout that its
//! class has now. A method that comes with a change is compiled for the layout **after** it. Until
//! the event installs it, or for ever where the change is only checked or refused, its numbers mean
//! nothing, or other variables. So it has no class until then ([`Interpreter::disown`]), no walk takes it
//! for code of one, whoever holds it, and the install gives it its class
//! (`primitives::MethodGroup::install`).
//!
//! # Access by name
//!
//! §28.3 lets an activation go on to the fields of an instance "by name". What its code means by a
//! name is the **variable** that had it when the code was compiled, and a variable is storage: the
//! place of its contents in the instances. A name doesn't tell it from another one, for a later
//! change may give the name of a variable that is gone to one that lives.
//!
//! Where no number can say it — the variable is removed, or its number is beyond the instruction's
//! one byte —, the instruction has an entry in its place (`Instruction::by_name`), in a list that
//! the session keeps for the class the code was compiled for ([`VariableLists`]). An entry holds
//! where the instances have the variable at this moment ([`Entry`]), and every change carries it
//! along by the same maps that move the instances' contents. So it can't come to another variable,
//! whatever the names do. At each access the receiver's class decides: where its instances have the
//! variable, the access is the ordinary one, with every check of the barrier; where they don't,
//! `FieldRemoved` is signalled before any effect (F-34.3-595). A variable that is removed stays
//! removed: one that is added later under its name is another, which code compiled since reaches.
//!
//! The next save of the method makes it ordinary code. Entries that no code uses are given back at
//! each change that renumbers the class.
//!
//! Level 0 never speculates such code (`mt_bytecode::summary`), the JIT leaves the instruction to
//! the interpreter, the verifier refuses it, and no image is saved with one.
//!
//! The event that calls this is [`crate::reshaping`].

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{PoisonError, RwLock};

use mt_bytecode::layout::{block, method};
use mt_bytecode::{Instruction, RenumberError, entries_used, renumber, variables_used};
use mt_core::layout::{class_object, well_known_classes};
use mt_core::reshape::{ReshapePlan, SlotMap, To, Var};
use mt_core::{AllocationClass, ClassIndex, Oop, Tag};
use mt_heap::method_dictionary::MethodDictionary;
use mt_heap::{Heap, SharedHeap, WorldStop};
use mt_process::{DropCause, FaultCompletion, Process};

use crate::placeholders::global_names;
use crate::reshaping::Changed;
use crate::runtime::rt_bytes;
use crate::{Interpreter, Step, VmError};

/// The most entries of a class's list: an instruction's operand is one byte.
const MAX_ENTRIES: usize = 256;

/// A variable that code goes to by an entry: one and the same as long as the session lives.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    /// What it was called when the entry was given, for `FieldRemoved`'s text. Nothing is looked up
    /// by it.
    called: Var,
    /// Which instances have it and where: those of each of these classes and of all below it, at
    /// this slot. None of the classes is below another, so an instance has one place at most. There
    /// are none once no instance has it, and there will be none again.
    places: Vec<(ClassIndex, u32)>,
}

impl Entry {
    /// The old slot `slot` of `map`'s class, for the code of that class, before the change.
    fn of(map: &SlotMap, slot: u32) -> Entry {
        Entry {
            called: map.old_vars()[slot as usize].clone(),
            places: vec![(map.class(), slot)],
        }
    }

    /// The same variable after the change `plan`.
    fn after(&self, heap: &SharedHeap, plan: &ReshapePlan) -> Entry {
        let mut places = Vec::new();
        for &(class, slot) in &self.places {
            match plan.map(class).map(|map| map.named(slot)) {
                None => places.push((class, slot)),
                Some(To::At(new)) => places.push((class, new)),
                Some(To::Gone) => taken_over(heap, plan, class, slot, &mut places),
            }
        }
        Entry {
            called: self.called.clone(),
            places,
        }
    }

    /// Where the instances of `class` have the variable.
    fn slot_in(&self, heap: &SharedHeap, class: ClassIndex) -> Option<u32> {
        let mut places = self.places.iter();
        let (_, slot) = places.find(|(holder, _)| is_at_or_below(heap, class, *holder))?;
        Some(*slot)
    }
}

/// A class's entries, a free one `None`.
type Entries = Vec<Option<Entry>>;

/// The variables that code of this session goes to by an entry, by the class that the code was
/// compiled for (see the module documentation). Written in a world stop alone.
#[derive(Debug, Default)]
pub(crate) struct VariableLists(RwLock<HashMap<ClassIndex, Entries>>);

impl VariableLists {
    /// An empty one.
    pub(crate) fn new() -> VariableLists {
        VariableLists::default()
    }

    fn read<R>(&self, f: impl FnOnce(&HashMap<ClassIndex, Entries>) -> R) -> R {
        f(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// For the tests: what each entry of `class`'s list was called, and the places of its variable.
    #[cfg(debug_assertions)]
    pub(crate) fn entries_of(&self, class: ClassIndex) -> Vec<(Var, Vec<(ClassIndex, u32)>)> {
        self.read(|lists| {
            let entries = lists.get(&class).into_iter().flatten().flatten();
            entries
                .map(|entry| (entry.called.clone(), entry.places.clone()))
                .collect()
        })
    }

    fn write(&self, lists: HashMap<ClassIndex, Entries>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = lists;
    }

    /// What `f` answers for the entry `entry` of `class`'s list; `None` where the session never
    /// gave it.
    fn with_entry<R>(
        &self,
        class: ClassIndex,
        entry: u16,
        f: impl FnOnce(&Entry) -> R,
    ) -> Option<R> {
        self.read(|lists| {
            let entry = lists.get(&class)?.get(usize::from(entry))?.as_ref()?;
            Some(f(entry))
        })
    }
}

/// Tells compiled code from other objects, and for which class it was compiled: a copy of two class
/// indices, which the threads of a walk may share.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CodeReader {
    method: Option<ClassIndex>,
    block: Option<ClassIndex>,
}

/// A walk of the heap asks it on several threads at once.
const _: fn() = || {
    fn shared<T: Copy + Send + Sync>() {}
    shared::<CodeReader>();
};

impl CodeReader {
    /// The class that `code` was compiled for, where it is a method or a block that the runtime
    /// made: the method's `CLASS`, a block's through its home method. `None` for every other
    /// object. Reads only.
    pub(crate) fn class_of(&self, heap: &SharedHeap, code: Oop) -> Option<ClassIndex> {
        let class_of = |oop: Oop| oop.is_reference().then(|| heap.class_index(oop));
        let class = class_of(code)?;
        let method = if Some(class) == self.method {
            code
        } else if Some(class) == self.block && heap.tag(code) == Tag::RUNTIME {
            let home = heap.slot_checked(code, block::HOME_METHOD)?;
            (class_of(home)? == self.method?).then_some(home)?
        } else {
            return None;
        };
        if heap.tag(method) != Tag::RUNTIME {
            return None;
        }
        let compiled_for = heap.slot_checked(method, method::CLASS)?;
        let index = heap
            .slot_checked(compiled_for, class_object::CLASS_INDEX)?
            .small_integer_value()
            .and_then(|index| u32::try_from(index).ok())
            .and_then(ClassIndex::new)?;
        let record = heap.classes().get(index)?;
        (record.class_object == compiled_for).then_some(index)
    }
}

/// Why the code of a class can't be prepared for a change. Nothing has changed then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unprepared {
    /// It would have to find more than 256 variables of this class by their names.
    Names(ClassIndex),
    /// The numbers in the code of this method, `Class>>selector`, are not those of its class's layout. No
    /// such code is known to come into being.
    Numbers(String),
}

/// The new bytecodes of the code of the affected classes, made before the stop. The code and its
/// bytecodes lie in the interpreter's scratch, which the caller truncates to where it was before
/// [`Interpreter::prepare_code`].
#[derive(Debug)]
pub(crate) struct PreparedCode {
    /// Where the code objects given lie in the scratch, `count` of them, each once.
    first: usize,
    count: usize,
    /// For each that changes, its place in the scratch, that of its new bytecodes, and the class that
    /// it was compiled for.
    changed: Vec<(usize, usize, ClassIndex)>,
    /// Every class's list after the change.
    lists: HashMap<ClassIndex, Entries>,
}

impl PreparedCode {
    /// Whether `found`, all code of the affected classes that the stop's walk found, has some that was not
    /// given to [`Interpreter::prepare_code`]. Then the stop is given up, and everything prepared again with
    /// all of `found` beside the code of the dictionaries. It stays where it is until this worker's next GC
    /// point.
    pub(crate) fn misses_any_of(&self, interp: &Interpreter, found: &[Oop]) -> bool {
        let mut given: Vec<u64> = self.given(interp).iter().map(|code| code.raw()).collect();
        given.sort_unstable();
        let is_missing = |code: &Oop| given.binary_search(&code.raw()).is_err();
        found.iter().any(is_missing)
    }

    fn given<'i>(&self, interp: &'i Interpreter) -> &'i [Oop] {
        &interp.scratch[self.first..self.first + self.count]
    }

    /// How many code objects of each class get new bytecodes.
    pub(crate) fn by_class(&self) -> HashMap<ClassIndex, usize> {
        let mut counts = HashMap::new();
        for (_, _, class) in &self.changed {
            *counts.entry(*class).or_default() += 1;
        }
        counts
    }

    /// What the tests want to know, in the stop, before anything is stored.
    pub(crate) fn counts(
        &self,
        interp: &Interpreter,
        stop: &WorldStop<'_>,
        plan: &ReshapePlan,
    ) -> Changed {
        let is_frozen = |code: usize| stop.in_frozen_region(interp.scratch[code]);
        let changed = self.changed.iter();
        Changed {
            code: self.count,
            renumbered: self.changed.len(),
            frozen: changed.filter(|&&(code, ..)| is_frozen(code)).count(),
            elsewhere: self.count.saturating_sub(interp.code_of(stop, plan).len()),
            instances: 0,
        }
    }
}

/// The map of the affected class `class` where a number in its code changes.
pub(crate) fn moving(plan: &ReshapePlan, class: ClassIndex) -> Option<&SlotMap> {
    plan.map(class).filter(|map| map.moves_numbers())
}

/// Whether the class `below` is `above` or below it, by the class table.
fn is_at_or_below(heap: &SharedHeap, below: ClassIndex, above: ClassIndex) -> bool {
    let mut at = Some(below);
    while let Some(class) = at {
        if class == above {
            return true;
        }
        at = heap
            .classes()
            .get(class)
            .and_then(|record| record.superclass);
    }
    false
}

/// Adds to `places` where classes below `class` have its old slot `slot`, which `class` has lost in
/// the change `plan`: for each line of classes the topmost one that keeps it, since those below
/// that one have it at the same slot.
fn taken_over(
    heap: &SharedHeap,
    plan: &ReshapePlan,
    class: ClassIndex,
    slot: u32,
    places: &mut Vec<(ClassIndex, u32)>,
) {
    for map in plan.maps() {
        // Only a class below has this slot for certain.
        if map.class() == class || !is_at_or_below(heap, map.class(), class) {
            continue;
        }
        let To::At(new) = map.named(slot) else {
            continue;
        };
        // The class above is `class` or below it, so it had the slot too.
        let above = heap.classes().get(map.class()).and_then(|r| r.superclass);
        let above = above.and_then(|above| plan.map(above));
        if !above.is_some_and(|above| matches!(above.named(slot), To::At(_))) {
            places.push((map.class(), new));
        }
    }
}

/// The number of `variable` in `entries`: where it stands already, or a free place that it gets.
fn entry_of(entries: &mut Entries, variable: Entry) -> Option<u8> {
    let found = |entries: &Entries, wanted: Option<&Entry>| {
        entries.iter().position(|entry| entry.as_ref() == wanted)
    };
    let entry = match found(entries, Some(&variable)).or_else(|| found(entries, None)) {
        Some(entry) => entry,
        None if entries.len() < MAX_ENTRIES => {
            entries.push(None);
            entries.len() - 1
        }
        None => return None,
    };
    entries[entry] = Some(variable);
    u8::try_from(entry).ok()
}

impl Interpreter {
    /// What tells compiled code and its class, for a walk of the heap.
    pub(crate) fn code_reader(&self) -> CodeReader {
        CodeReader {
            method: self.well_known_class(well_known_classes::COMPILED_METHOD),
            block: self.well_known_class(well_known_classes::COMPILED_BLOCK),
        }
    }

    /// The class that `code` was compiled for ([`CodeReader::class_of`]).
    pub(crate) fn code_class(&self, heap: &SharedHeap, code: Oop) -> Option<ClassIndex> {
        self.code_reader().class_of(heap, code)
    }

    /// The code of the plan's classes that the class table reaches and in which a number may
    /// change: the methods of their dictionaries that were compiled for one of them, and the blocks
    /// of these at every depth. No GC point.
    ///
    /// A method is installed in the class that it was compiled for or below it (D141), and a plan
    /// holds every class below an affected one: so no dictionary of another class has any.
    pub(crate) fn code_of(&self, heap: &Heap, plan: &ReshapePlan) -> Vec<Oop> {
        let reader = self.code_reader();
        let mut code = Vec::new();
        for map in plan.maps().iter().filter(|map| map.moves_numbers()) {
            let Some(record) = heap.classes().get(map.class()) else {
                continue;
            };
            let Ok(Some(dictionary)) = MethodDictionary::of_class(heap, record.class_object) else {
                continue;
            };
            for (_, method) in dictionary.entries(heap) {
                if reader
                    .class_of(heap, method)
                    .is_some_and(|class| moving(plan, class).is_some())
                {
                    self.push_with_blocks(heap, method, &mut code);
                }
            }
        }
        code
    }

    /// Adds `method` and its blocks at every depth to `code`.
    pub(crate) fn push_with_blocks(&self, heap: &Heap, method: Oop, code: &mut Vec<Oop>) {
        let mut at = code.len();
        code.push(method);
        // The blocks are in the literal frames, each in that of the code around it.
        while at < code.len() {
            for k in method::LITERALS_START..heap.len(code[at]) {
                let literal = heap.slot(code[at], k);
                if self.is_runtime_block(heap, literal) {
                    code.push(literal);
                }
            }
            at += 1;
        }
    }

    /// The methods of classes that somebody can edit, those that `is_bound` names, which use a
    /// variable that the change `plan` takes from the class that they were compiled for, by the
    /// numbers in their code; but for the methods that `is_replaced` says the change brings anew, by
    /// class and selector. Each with the variables, as `(class, selector, names)`. No GC point.
    pub(crate) fn uses_of_removed(
        &self,
        heap: &Heap,
        plan: &ReshapePlan,
        is_bound: &dyn Fn(ClassIndex) -> bool,
        is_replaced: &dyn Fn(ClassIndex, Oop) -> bool,
    ) -> Result<Vec<(ClassIndex, String, Vec<String>)>, VmError> {
        let gone = |map: &SlotMap| (0..map.old_named()).any(|slot| map.named(slot) == To::Gone);
        if !plan.maps().iter().any(gone) {
            return Ok(Vec::new());
        }
        let reader = self.code_reader();
        let mut uses = Vec::new();
        for map in plan.maps().iter().filter(|map| map.moves_numbers()) {
            let holder = map.class();
            let Some(record) = heap.classes().get(holder).filter(|_| is_bound(holder)) else {
                continue;
            };
            let Ok(Some(dictionary)) = MethodDictionary::of_class(heap, record.class_object) else {
                continue;
            };
            for (selector, method) in dictionary.entries(heap) {
                let map = reader.class_of(heap, method);
                let Some(map) = map.and_then(|class| moving(plan, class)) else {
                    continue;
                };
                if !gone(map) || is_replaced(holder, selector) {
                    continue;
                }
                let mut code = Vec::new();
                self.push_with_blocks(heap, method, &mut code);
                let mut names = std::collections::BTreeSet::new();
                for code in code {
                    variables_used(self.bytecodes(heap, code)?, &mut |slot| {
                        if slot < map.old_named() && map.named(slot) == To::Gone {
                            names.insert(map.old_vars()[slot as usize].name.to_string());
                        }
                    });
                }
                if !names.is_empty() {
                    let selector = String::from_utf8_lossy(rt_bytes(heap, selector)?).into_owned();
                    uses.push((holder, selector, names.into_iter().collect()));
                }
            }
        }
        uses.sort();
        Ok(uses)
    }

    /// Makes what the plan changes in `code`: the new bytecodes of each method and block in which a
    /// number changes, and the lists of the variables that go by an entry. `code` may hold what the
    /// plan doesn't affect, and a code object twice. Nothing is changed yet, and on an error
    /// nothing is left behind. A GC point: `code`'s addresses are not used after it.
    ///
    /// [`Unprepared`] refuses the change. The code that it names may be one that nothing reaches any
    /// more: the caller collects first, and asks again.
    pub(crate) fn prepare_code(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        plan: &ReshapePlan,
        code: Vec<Oop>,
    ) -> Result<Result<PreparedCode, Unprepared>, VmError> {
        let reader = self.code_reader();
        let mut code: Vec<(ClassIndex, Oop)> = code
            .into_iter()
            .filter_map(|code| {
                let class = reader.class_of(heap, code)?;
                moving(plan, class).map(|_| (class, code))
            })
            .collect();
        code.sort_unstable_by_key(|(_, code)| code.raw());
        code.dedup();

        let mut lists: HashMap<ClassIndex, Entries> = self.world.variable_lists.read(|lists| {
            let after = |entry: &Option<Entry>| entry.as_ref().map(|e| e.after(heap, plan));
            lists
                .iter()
                .map(|(class, entries)| (*class, entries.iter().map(after).collect()))
                .collect()
        });
        // What no code of a renumbered class uses any more is free for the variables of this change.
        let mut used: HashMap<ClassIndex, Vec<bool>> = HashMap::new();
        for &(class, code) in &code {
            let used = used.entry(class).or_default();
            used.resize(MAX_ENTRIES, false);
            entries_used(self.bytecodes(heap, code)?, &mut |entry| {
                used[usize::from(entry) % MAX_ENTRIES] = true;
            });
        }
        for map in plan.maps().iter().filter(|map| map.moves_numbers()) {
            if let Some(entries) = lists.get_mut(&map.class()) {
                let used = used.get(&map.class());
                for (k, entry) in entries.iter_mut().enumerate() {
                    if !used.is_some_and(|used| used[k]) {
                        *entry = None;
                    }
                }
            }
        }

        let mut renumbered: Vec<(usize, ClassIndex, Vec<u8>)> = Vec::new();
        for (k, &(class, code)) in code.iter().enumerate() {
            let Some(map) = moving(plan, class) else {
                continue;
            };
            let mut by_name = |slot: u32| {
                let variable = Entry::of(map, slot).after(heap, plan);
                entry_of(lists.entry(class).or_default(), variable)
            };
            match renumber(self.bytecodes(heap, code)?, map, &mut by_name) {
                Ok(new) => renumbered.extend(new.map(|new| (k, class, new))),
                Err(RenumberError::NoEntry { .. }) => return Ok(Err(Unprepared::Names(class))),
                Err(RenumberError::Decode { .. } | RenumberError::NoSuchVariable { .. }) => {
                    return Ok(Err(Unprepared::Numbers(self.called(heap, class, code))));
                }
            }
        }

        // From here on allocations: everything lies in the scratch, which is traced.
        let first = self.scratch.len();
        let count = code.len();
        self.scratch.extend(code.into_iter().map(|(_, code)| code));
        let mut changed = Vec::with_capacity(renumbered.len());
        for (k, class, bytes) in renumbered {
            // Outside every attempt and every local space, as the lowering allocates code.
            let new = self.new_byte_value_for(
                heap,
                process,
                well_known_classes::BYTE_ARRAY,
                &bytes,
                AllocationClass::Application,
                true,
            );
            match new {
                Ok(new) => {
                    changed.push((first + k, self.scratch.len(), class));
                    self.scratch.push(new);
                }
                Err(error) => {
                    self.scratch.truncate(first);
                    return Err(error);
                }
            }
        }
        Ok(Ok(PreparedCode {
            first,
            count,
            changed,
            lists,
        }))
    }

    /// `Class>>selector` of `code`, a method of `class` or a block of one.
    fn called(&self, heap: &Heap, class: ClassIndex, code: Oop) -> String {
        let is_block = self.is_runtime_block(heap, code);
        let home = is_block.then(|| heap.slot(code, block::HOME_METHOD));
        let selector = heap.slot(home.unwrap_or(code), method::SELECTOR);
        let selector = rt_bytes(heap, selector).map(String::from_utf8_lossy);
        let selector = selector.unwrap_or("a method without a name".into());
        format!("{}>>{selector}", self.name_of(heap, class))
    }

    /// Takes the class from `method`, fresh from the assembler and compiled for a layout that its class
    /// doesn't have yet (see the module documentation).
    pub(crate) fn disown(&self, heap: &Heap, method: Oop) {
        heap.set_slot(method, method::CLASS, self.nil);
    }

    /// Stores what was prepared, with the world stopped: the new bytecodes of every code object that
    /// changes, those of the frozen region too, and the lists of the variables that go by an entry.
    /// Allocates nothing and cannot fail. The caller has asked [`PreparedCode::misses_any_of`], drops the
    /// machine code ([`drop_compiled`](Self::drop_compiled)), has every frame visited, and advances
    /// the code epoch.
    pub(crate) fn store_code(&self, stop: &mut WorldStop<'_>, prepared: &PreparedCode) {
        let mut frozen = Vec::new();
        for &(code, bytecodes, _) in &prepared.changed {
            let (code, bytecodes) = (self.scratch[code], self.scratch[bytecodes]);
            if stop.in_frozen_region(code) {
                frozen.push((code, method::BYTECODES, bytecodes));
            } else {
                stop.set_slot(code, method::BYTECODES, bytecodes);
            }
        }
        stop.patch_region(&frozen);
        self.world.variable_lists.write(prepared.lists.clone());
    }

    /// Drops all machine code in a world stop, whoever leads it: the code region flushed, so that
    /// every frame's code field, every inline cache and every worker's own table of the code goes
    /// stale by the flush count (ADR-036 A.4), and the methods that the table held forgotten. A
    /// worker that is inside a helper of compiled code — this one, where a primitive leads the
    /// stop — leaves compiled code as the helper returns.
    pub(crate) fn drop_compiled(&mut self, stop: &mut WorldStop<'_>) {
        let Some(region) = self.world.jit_region() else {
            return;
        };
        let methods = Oop::from_raw(self.world.jit_methods.load(Ordering::Acquire));
        if !methods.is_null() {
            for k in 0..stop.len(methods) {
                stop.set_slot(methods, k, self.nil);
            }
        }
        region.drop_code();
    }

    pub(crate) fn bytecodes<'h>(&self, heap: &'h Heap, code: Oop) -> Result<&'h [u8], VmError> {
        rt_bytes(heap, heap.slot(code, method::BYTECODES))
    }

    /// The number that the variable of the access by name `entry` has in the receiver of frame `fi`
    /// at this moment; `None` where it has the variable no more.
    #[cold]
    #[inline(never)]
    pub(crate) fn variable_by_name(
        &self,
        heap: &Heap,
        process: &Process,
        fi: usize,
        entry: u16,
    ) -> Result<Option<u16>, VmError> {
        let frame = &process.frames[fi];
        self.with_entry_of(heap, frame.code, entry, |variable| {
            let slot = variable.slot_in(heap, heap.class_index_of(frame.receiver)?)?;
            u16::try_from(slot).ok()
        })
    }

    fn with_entry_of<R>(
        &self,
        heap: &Heap,
        code: Oop,
        entry: u16,
        f: impl FnOnce(&Entry) -> R,
    ) -> Result<R, VmError> {
        self.code_class(heap, code)
            .and_then(|class| self.world.variable_lists.with_entry(class, entry, f))
            .ok_or(VmError::Layout(
                "an access by name whose entry this session never gave",
            ))
    }

    /// Signals `FieldRemoved` for the access by name `instruction` of frame `fi`, before any effect
    /// (§28.3, F-34.3-595). The stack is left as any refused access leaves it: a store that pops has
    /// taken its value.
    #[cold]
    #[inline(never)]
    pub(crate) fn field_removed(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        fi: usize,
        instruction: Instruction,
    ) -> Step {
        // ADR-022 B.2: nothing is signalled inside a speculative attempt.
        if process.kind.is_shell() {
            return self.level0_drop(heap, process, DropCause::Exception);
        }
        let entry = instruction.by_name().unwrap_or_default();
        let code = process.frames[fi].code;
        let var = match self.with_entry_of(heap, code, entry, |variable| variable.called.clone()) {
            Ok(var) => var,
            Err(error) => return Step::Error(error),
        };
        let declarer = heap
            .classes()
            .get(var.declarer)
            .and_then(|record| rt_bytes(heap, record.name_symbol).ok())
            .map_or_else(
                || "?".into(),
                |name| String::from_utf8_lossy(name).into_owned(),
            );
        let message = format!(
            "the variable {} of {declarer} was removed after this code was compiled",
            var.name
        );
        let completion = match instruction {
            Instruction::PushReceiverVariableByName(_) => FaultCompletion::PushValue,
            Instruction::PopStoreReceiverVariableByName(_) => {
                process.stack.pop();
                FaultCompletion::Discard
            }
            _ => FaultCompletion::Discard,
        };
        self.signal_named(
            heap,
            process,
            global_names::FIELD_REMOVED,
            &message,
            completion,
        )
        .unwrap_or(Step::Error(VmError::MissingClass(
            global_names::FIELD_REMOVED,
        )))
    }
}

#[cfg(test)]
mod tests {
    use mt_core::reshape::LayoutChange;
    use mt_core::reshape::testing::known_changes;
    use mt_core::{Branch, Format, Xorshift64Star};
    use mt_heap::{ClassRecord, HeapConfig};

    use super::*;

    /// A heap whose class table has the hierarchy of `changes`, and their plan.
    fn hierarchy(changes: &[LayoutChange]) -> (Heap, ReshapePlan) {
        let heap = Heap::new(HeapConfig::default());
        for change in changes {
            let record = ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: change.old.len() as u32,
                superclass: change.superclass,
                descriptor: None,
            };
            assert_eq!(heap.classes().define(record), Ok(change.class));
        }
        let maps = changes
            .iter()
            .map(|change| SlotMap::of(change.clone()).unwrap());
        let plan = ReshapePlan::new(maps.collect(), changes.len(), 0).unwrap();
        (heap, plan)
    }

    /// Over random hierarchies and changes, which use names again: an entry of any variable finds it,
    /// in an instance of every class at or below the code's, exactly where the generator knows it
    /// went, and nowhere where it is gone, whatever has its name there.
    #[test]
    fn an_entry_goes_where_the_variable_went() {
        let mut rng = Xorshift64Star::new(0x4C59_0203);
        let (mut found, mut gone, mut namesakes) = (0, 0, 0);
        for _ in 0..3_000 {
            let known = known_changes(&mut rng, 7);
            let changes: Vec<LayoutChange> = known.iter().map(|k| k.change.clone()).collect();
            let (heap, plan) = hierarchy(&changes);
            for map in plan.maps() {
                for slot in 0..map.old_named() {
                    let entry = Entry::of(map, slot).after(&heap, &plan);
                    let holders: Vec<ClassIndex> = entry.places.iter().map(|p| p.0).collect();
                    let nested = |&class: &ClassIndex| {
                        let mut others = holders.iter().filter(|other| **other != class);
                        others.any(|other| is_at_or_below(&heap, class, *other))
                    };
                    assert!(!holders.iter().any(nested), "{entry:?}");
                    for receiver in &known {
                        let class = receiver.change.class;
                        if !is_at_or_below(&heap, class, map.class()) {
                            continue;
                        }
                        let went = receiver.went[slot as usize];
                        let new = &receiver.change.new;
                        assert_eq!(entry.slot_in(&heap, class), went, "{entry:?} in {new:?}");
                        if map.named(slot) == To::Gone {
                            found += usize::from(went.is_some());
                            gone += usize::from(went.is_none());
                            let named = new.iter().any(|var| var.name == entry.called.name);
                            namesakes += usize::from(went.is_none() && named);
                        }
                    }
                }
            }
        }
        assert!(
            found > 200 && gone > 2_000 && namesakes > 500,
            "{found} {gone} {namesakes}"
        );
    }

    /// A variable that left a class and comes back to it from below: the instances of the class
    /// below have it still, those of the class itself get a new one.
    #[test]
    fn a_variable_that_comes_back_from_below_is_another_one_above() {
        let class = |k: u32| ClassIndex::new(k).unwrap();
        // 1 is below 0, 2 below 1, and 3 below 0.
        let above = [None, Some(0), Some(1), Some(0)];
        let changes = |old: [&[(u32, &str)]; 4], new: [&[(u32, &str)]; 4]| -> Vec<LayoutChange> {
            let vars = |layout: &[(u32, &str)]| -> Vec<Var> {
                let vars = layout.iter().map(|&(k, name)| Var::new(class(k), name));
                vars.collect()
            };
            let each = (0..4).map(|k| LayoutChange {
                class: class(k as u32),
                superclass: above[k].map(class),
                ephemeron: false,
                old: vars(old[k]),
                new: vars(new[k]),
                renamed: Vec::new(),
            });
            each.collect()
        };
        let all: &[(u32, &str)] = &[(0, "v"), (0, "w")];
        let w: &[(u32, &str)] = &[(0, "w")];
        let down = [w, w, &[(0, "w"), (2, "v")][..], &[(0, "w"), (3, "v")][..]];
        let up = [w, &[(0, "w"), (1, "v")], &[(0, "w"), (1, "v")], down[3]];
        let (heap, first) = hierarchy(&changes([all; 4], down));
        let (_, second) = hierarchy(&changes(down, up));
        let v = Entry::of(first.map(class(0)).unwrap(), 0).after(&heap, &first);
        assert_eq!(v.places, [(class(2), 1), (class(3), 1)]);
        let v = v.after(&heap, &second);
        let slots = [0, 1, 2, 3].map(|k| v.slot_in(&heap, class(k)));
        assert_eq!(slots, [None, None, Some(1), Some(1)]);
    }

    /// 256 entries and no more; a free one is taken before the list grows, and a variable has one
    /// entry.
    #[test]
    fn a_list_has_256_entries() {
        let class = ClassIndex::new(1).unwrap();
        let variable = |k: usize| Entry {
            called: Var::new(class, "v"),
            places: vec![(class, k as u32)],
        };
        let mut entries = Entries::new();
        for k in 0..MAX_ENTRIES {
            assert_eq!(entry_of(&mut entries, variable(k)), Some(k as u8));
        }
        assert_eq!(entry_of(&mut entries, variable(7)), Some(7));
        assert_eq!(entry_of(&mut entries, variable(MAX_ENTRIES)), None);
        entries[3] = None;
        assert_eq!(entry_of(&mut entries, variable(MAX_ENTRIES)), Some(3));
        assert_eq!(entries.len(), MAX_ENTRIES);
    }
}
