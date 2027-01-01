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
//!    [`CodeReader::class_of`] says. [`PreparedCode::missing`] tells which of it nobody has
//!    prepared; where there is some, the stop is given up and step 1 done again with that code
//!    beside the first. So what is stored covers **all** code of the affected classes.
//! 3. [`Interpreter::store_code`] stores the bytecodes, in the frozen region too, and the lists of
//!    names; [`Interpreter::drop_compiled`] drops all machine code. A change that moves no number
//!    has no code to look for and still takes steps 1 and 3: a list may name a variable that it
//!    renames.
//! 4. Every root is visited with the plan open, and each frame takes its code's new bytecodes
//!    (`mt_process::Frame::trace`). Its `pc` stands: no instruction has another place or length.
//!
//! The bytecodes are a completed `ByteArray`, which a program may hold: nobody writes into it. The
//! code object gets a new one.
//!
//! # Access by name
//!
//! Where no number can name a variable — it is removed, or its number is beyond the instruction's
//! one byte —, the instruction goes by name (`Instruction::by_name`): its operand is an entry in a
//! list that the session keeps for the class the code was compiled for ([`VariableLists`]). At each
//! access the variable is looked up in the receiver's layout of that moment: found, the access is
//! the ordinary one, with every check of the barrier; not found, `FieldRemoved` is signalled before
//! any effect (F-34.3-595). An entry follows its variable through later changes ([`Names`]), so a
//! variable that is added again is found again, and one that moved down is found where it is. The
//! next save of the method makes it ordinary code. Entries that no code uses are given back at each
//! change that renumbers the class.
//!
//! Level 0 never speculates such code (`mt_bytecode::summary`), the JIT leaves the instruction to
//! the interpreter, the verifier refuses it, and no image is saved with one.
//!
//! **Nothing calls this yet** but the tests, through [`by_hand`]: the event is slice WS-LY3's.

#![cfg_attr(not(debug_assertions), allow(dead_code))]

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{PoisonError, RwLock};

use mt_bytecode::layout::{block, method};
use mt_bytecode::{Instruction, RenumberError, entries_used, renumber};
use mt_core::layout::{class_object, well_known_classes};
use mt_core::reshape::{ReshapePlan, SlotMap, To, Var};
use mt_core::{AllocationClass, ClassIndex, Oop, Tag};
use mt_heap::method_dictionary::MethodDictionary;
use mt_heap::{Heap, SharedHeap, WorldStop};
use mt_process::{DropCause, FaultCompletion, Process};

use crate::placeholders::global_names;
use crate::runtime::rt_bytes;
use crate::{Interpreter, Step, VmError};

/// The most entries of a class's list: an instruction's operand is one byte.
const MAX_ENTRIES: usize = 256;

/// What an entry names: one variable, by every name and declaring class that it may be found under
/// in the layout of a receiver. The first is the variable as the code knew it, or as it is called
/// since; the others are where classes below took it over when their superclass lost it. A layout
/// holds at most one of them, unless the superclass got a variable of the first name again: then
/// that one is meant.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Names(Vec<Var>);

/// A class's entries, a free one `None`.
type Entries = Vec<Option<Names>>;

/// The variables that code of this session goes to by name, by the class that the code was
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

    fn write(&self, lists: HashMap<ClassIndex, Entries>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = lists;
    }

    /// What `f` answers for the names of the entry `entry` of `class`'s list; `None` where the
    /// session never gave it.
    fn with_names<R>(
        &self,
        class: ClassIndex,
        entry: u16,
        f: impl FnOnce(&Names) -> R,
    ) -> Option<R> {
        self.read(|lists| {
            let names = lists.get(&class)?.get(usize::from(entry))?.as_ref()?;
            Some(f(names))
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

/// The new bytecodes of the code of the affected classes, made before the stop. The code and its
/// bytecodes lie in the interpreter's scratch, which the caller truncates to where it was before
/// [`Interpreter::prepare_code`].
#[derive(Debug)]
pub(crate) struct PreparedCode {
    /// Where the code objects given lie in the scratch, `count` of them, each once.
    first: usize,
    count: usize,
    /// For each that changes, its place in the scratch and that of its new bytecodes.
    changed: Vec<(usize, usize)>,
    /// Every class's list after the change.
    lists: HashMap<ClassIndex, Entries>,
}

impl PreparedCode {
    /// Of `found`, all code of the affected classes that the stop's walk found, what was not given
    /// to [`Interpreter::prepare_code`]. What is stored is right only where this answers nothing:
    /// else the stop is given up, and everything prepared again with these beside the code of the
    /// dictionaries. They stay where they are until this worker's next GC point.
    pub(crate) fn missing(&self, interp: &Interpreter, found: &[Oop]) -> Vec<Oop> {
        let mut given: Vec<u64> = self.given(interp).iter().map(|code| code.raw()).collect();
        given.sort_unstable();
        found
            .iter()
            .copied()
            .filter(|code| given.binary_search(&code.raw()).is_err())
            .collect()
    }

    fn given<'i>(&self, interp: &'i Interpreter) -> &'i [Oop] {
        &interp.scratch[self.first..self.first + self.count]
    }

    /// How many code objects get new bytecodes.
    pub(crate) fn changed(&self) -> usize {
        self.changed.len()
    }
}

/// The map of the affected class `class` where a number in its code changes.
fn moving(plan: &ReshapePlan, class: ClassIndex) -> Option<&SlotMap> {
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

/// Where the classes of the plan below `class` have the variable that is the old slot `slot` of
/// all of them, now that `class` has lost it.
fn taken_over(heap: &SharedHeap, plan: &ReshapePlan, class: ClassIndex, slot: u32) -> Vec<Var> {
    let mut names = Vec::new();
    for map in plan.maps() {
        // Only a class below has this slot for certain.
        if map.class() != class
            && is_at_or_below(heap, map.class(), class)
            && let To::At(new) = map.named(slot)
        {
            let var = &map.new_vars()[new as usize];
            if !names.contains(var) {
                names.push(var.clone());
            }
        }
    }
    names
}

/// What an entry names after the change `plan`.
fn followed(heap: &SharedHeap, plan: &ReshapePlan, names: &Names) -> Names {
    let mut after: Vec<Var> = Vec::new();
    let mut add = |var: &Var| {
        if !after.contains(var) {
            after.push(var.clone());
        }
    };
    for var in &names.0 {
        // Where the class that declares it stays as it is, so do all layouts that hold it there.
        let slot = plan
            .map(var.declarer)
            .and_then(|map| Some((map, map.old_vars().iter().position(|old| old == var)?)));
        match slot {
            None => add(var),
            Some((map, slot)) => match map.named(slot as u32) {
                To::At(new) => add(&map.new_vars()[new as usize]),
                To::Gone => {
                    add(var);
                    taken_over(heap, plan, map.class(), slot as u32)
                        .iter()
                        .for_each(&mut add);
                }
            },
        }
    }
    Names(after)
}

/// The names of the old slot `slot` of `map`'s class after the change, for an entry of its own.
fn names_of(heap: &SharedHeap, plan: &ReshapePlan, map: &SlotMap, slot: u32) -> Names {
    match map.named(slot) {
        To::At(new) => Names(vec![map.new_vars()[new as usize].clone()]),
        To::Gone => {
            let mut names = vec![map.old_vars()[slot as usize].clone()];
            names.extend(taken_over(heap, plan, map.class(), slot));
            Names(names)
        }
    }
}

/// The entry of `names` in `entries`: the one that has them, or a free one that gets them.
fn entry_of(entries: &mut Entries, names: Names) -> Option<u8> {
    let found = |entries: &Entries, wanted: Option<&Names>| {
        entries.iter().position(|entry| entry.as_ref() == wanted)
    };
    let entry = match found(entries, Some(&names)).or_else(|| found(entries, None)) {
        Some(entry) => entry,
        None if entries.len() < MAX_ENTRIES => {
            entries.push(None);
            entries.len() - 1
        }
        None => return None,
    };
    entries[entry] = Some(names);
    u8::try_from(entry).ok()
}

/// The number of `var` in the instances of `class` as they are now, where their layout has it.
fn slot_of(heap: &SharedHeap, class: ClassIndex, var: &Var) -> Option<u16> {
    if !is_at_or_below(heap, class, var.declarer) {
        return None;
    }
    let record = heap.classes().get(var.declarer)?;
    let names = heap.slot_checked(record.class_object, class_object::INSTANCE_VARIABLE_NAMES)?;
    if !names.is_reference() || names == heap.nil() {
        return None;
    }
    let own = heap.len(names);
    let at = (0..own).find(|&k| {
        let name = heap.slot(names, k);
        name.is_reference() && heap.bytes(name) == var.name.as_bytes()
    })?;
    // A class's own variables are the last of its layout.
    let slot = (record.instance_size as usize).checked_sub(own)? + at;
    u16::try_from(slot).ok()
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
                    code.push(method);
                    let mut at = code.len() - 1;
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
            }
        }
        code
    }

    /// Makes what the plan changes in `code`: the new bytecodes of each method and block in which a
    /// number changes, and the lists of the variables that go by name. `code` may hold what the
    /// plan doesn't affect, and a code object twice. Nothing is changed yet, and on an error
    /// nothing is left behind. A GC point: `code`'s addresses are not used after it.
    ///
    /// [`VmError::NamesExhausted`] refuses the change: a class would need more than 256 variables
    /// that its code has to find by name.
    pub(crate) fn prepare_code(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        plan: &ReshapePlan,
        code: Vec<Oop>,
    ) -> Result<PreparedCode, VmError> {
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
            let after = |entry: &Option<Names>| entry.as_ref().map(|n| followed(heap, plan, n));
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

        let mut renumbered: Vec<(usize, Vec<u8>)> = Vec::new();
        for (k, &(class, code)) in code.iter().enumerate() {
            let Some(map) = moving(plan, class) else {
                continue;
            };
            let mut by_name = |slot: u32| {
                let names = names_of(heap, plan, map, slot);
                entry_of(lists.entry(class).or_default(), names)
            };
            let new =
                renumber(self.bytecodes(heap, code)?, map, &mut by_name).map_err(|error| {
                    match error {
                        RenumberError::NoEntry { .. } => VmError::NamesExhausted(class),
                        // No verified code has either.
                        RenumberError::Decode { .. } | RenumberError::NoSuchVariable { .. } => {
                            VmError::Layout("bytecodes that name no variable of their class")
                        }
                    }
                })?;
            renumbered.extend(new.map(|new| (k, new)));
        }

        // From here on allocations: everything lies in the scratch, which is traced.
        let first = self.scratch.len();
        let count = code.len();
        self.scratch.extend(code.into_iter().map(|(_, code)| code));
        let mut changed = Vec::with_capacity(renumbered.len());
        for (k, bytes) in renumbered {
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
                    changed.push((first + k, self.scratch.len()));
                    self.scratch.push(new);
                }
                Err(error) => {
                    self.scratch.truncate(first);
                    return Err(error);
                }
            }
        }
        Ok(PreparedCode {
            first,
            count,
            changed,
            lists,
        })
    }

    /// Stores what was prepared, with the world stopped: the new bytecodes of every code object that
    /// changes, those of the frozen region too, and the lists of the variables that go by name.
    /// Allocates nothing and cannot fail. The caller has asked [`PreparedCode::missing`], drops the
    /// machine code ([`drop_compiled`](Self::drop_compiled)), has every frame visited, and advances
    /// the code epoch.
    pub(crate) fn store_code(&self, stop: &mut WorldStop<'_>, prepared: &PreparedCode) {
        let mut frozen = Vec::new();
        for &(code, bytecodes) in &prepared.changed {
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

    fn bytecodes<'h>(&self, heap: &'h Heap, code: Oop) -> Result<&'h [u8], VmError> {
        rt_bytes(heap, heap.slot(code, method::BYTECODES))
    }

    /// The number that the variable of the access by name `entry` has in the receiver of frame `fi`
    /// at this moment; `None` where its layout has it no more.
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
        self.with_names_of(heap, frame.code, entry, |names| {
            let class = heap.class_index_of(frame.receiver)?;
            names.0.iter().find_map(|var| slot_of(heap, class, var))
        })
    }

    fn with_names_of<R>(
        &self,
        heap: &Heap,
        code: Oop,
        entry: u16,
        f: impl FnOnce(&Names) -> R,
    ) -> Result<R, VmError> {
        self.code_class(heap, code)
            .and_then(|class| self.world.variable_lists.with_names(class, entry, f))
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
        let var = match self.with_names_of(heap, code, entry, |names| names.0[0].clone()) {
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
            "{declarer} has no variable {} any more; this code is from before it was removed",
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

/// Debug builds, for the tests: a whole change of class layouts as the event makes it, in a session
/// of one worker, with the instances changed where they lie instead of copied. So a changed class
/// keeps the number of its variables.
#[cfg(debug_assertions)]
pub mod by_hand {
    use std::collections::{HashSet, VecDeque};

    use mt_core::reshape::{LayoutChange, ReshapePlan, SlotMap};
    use mt_heap::{AllocRequest, Roots, Visit, open_plan};

    use super::*;

    /// What a change went through.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Changed {
        /// The code objects of the affected classes in the whole heap.
        pub code: usize,
        /// Those of them that got new bytecodes.
        pub renumbered: usize,
        /// Those with new bytecodes that lie in the frozen region.
        pub frozen: usize,
        /// The code that no dictionary led to.
        pub elsewhere: usize,
        /// The instances.
        pub instances: usize,
    }

    /// Every object that the roots of `process` and `interp` reach. Nothing moves meanwhile.
    fn reachable(interp: &mut Interpreter, heap: &Heap, process: &mut Process) -> Vec<Oop> {
        let mut seen = HashSet::new();
        let mut found = Vec::new();
        let mut waiting = VecDeque::new();
        let mut meet = |oop: Oop, waiting: &mut VecDeque<Oop>| {
            if oop.is_reference() && seen.insert(oop.raw()) {
                waiting.push_back(oop);
            }
        };
        process.trace(Visit::Read, &mut |oop| meet(*oop, &mut waiting));
        interp.trace(Visit::Read, &mut |oop| meet(*oop, &mut waiting));
        for (_, record) in heap.classes().iter() {
            meet(record.class_object, &mut waiting);
        }
        while let Some(oop) = waiting.pop_front() {
            found.push(oop);
            if heap.format(oop).holds_oops() {
                (0..heap.len(oop)).for_each(|k| meet(heap.slot(oop, k), &mut waiting));
            }
        }
        found
    }

    /// Changes the layouts as `changes` says, one for every class at or below a changed one.
    ///
    /// # Panics
    ///
    /// Where the plan is refused, and where a class gets more variables or fewer.
    pub fn change(
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        changes: Vec<LayoutChange>,
    ) -> Result<Changed, VmError> {
        let maps = changes
            .into_iter()
            .map(|change| SlotMap::of(change).unwrap());
        let plan = ReshapePlan::new(maps.collect(), heap.classes().len(), interp.code_epoch());
        let plan = plan.unwrap();
        let mark = interp.scratch.len();
        // Each changed class's own names, before anything is changed.
        for map in plan.maps() {
            let own: Vec<&Var> = map
                .new_vars()
                .iter()
                .filter(|var| var.declarer == map.class())
                .collect();
            let array = interp.require_class(well_known_classes::ARRAY)?;
            let names = interp.alloc(
                heap,
                process,
                AllocRequest::pointers(array, own.len()).with_tag(Tag::RUNTIME),
            )?;
            interp.scratch.push(names);
            for (k, var) in own.into_iter().enumerate() {
                let name = interp.intern(heap, process, var.name.as_bytes())?;
                heap.set_slot(*interp.scratch.last().unwrap(), k, name);
            }
        }
        let mut elsewhere = Vec::new();
        loop {
            let prepared = interp.scratch.len();
            let mut code = interp.code_of(heap, &plan);
            code.append(&mut elsewhere);
            let new = interp.prepare_code(heap, process, &plan, code)?;
            let mut stop = interp.stop_world(heap, process);
            assert!(plan.still_holds(stop.classes().len(), interp.code_epoch()));
            let all = reachable(interp, &stop, process);
            let reader = interp.code_reader();
            let found: Vec<Oop> = all
                .iter()
                .copied()
                .filter(|oop| {
                    reader
                        .class_of(&stop, *oop)
                        .is_some_and(|class| moving(&plan, class).is_some())
                })
                .collect();
            elsewhere = new.missing(interp, &found);
            if !elsewhere.is_empty() {
                drop(stop);
                interp.scratch.truncate(prepared);
                continue;
            }
            let dictionaries = interp.code_of(&stop, &plan).len();
            let mut changed = Changed {
                code: found.len(),
                renumbered: new.changed(),
                elsewhere: found.len().saturating_sub(dictionaries),
                frozen: new
                    .changed
                    .iter()
                    .filter(|(code, _)| stop.in_frozen_region(interp.scratch[*code]))
                    .count(),
                instances: 0,
            };
            interp.store_code(&mut stop, &new);
            {
                let _open = open_plan::open(stop.shared(), &plan);
                process.trace(Visit::Read, &mut |_| {});
                interp.trace(Visit::Read, &mut |_| {});
            }
            for instance in all {
                let Some(map) = plan.map(stop.class_index(instance)) else {
                    continue;
                };
                changed.instances += 1;
                let was: Vec<Oop> = (0..stop.len(instance))
                    .map(|k| stop.slot(instance, k))
                    .collect();
                assert_eq!(map.len(was.len()), was.len(), "{instance:?} keeps its size");
                for (new, old) in map.from().iter().enumerate() {
                    let value = old.map_or(interp.nil, |old| was[old as usize]);
                    stop.set_slot(instance, new, value);
                }
            }
            for (k, map) in plan.maps().iter().enumerate() {
                let mut record = stop.classes().get(map.class()).unwrap();
                let names = interp.scratch[mark + k];
                stop.set_slot(
                    record.class_object,
                    class_object::INSTANCE_VARIABLE_NAMES,
                    names,
                );
                record.instance_size = map.new_named();
                stop.classes_mut().set(map.class(), record).unwrap();
            }
            interp.drop_compiled(&mut stop);
            interp.bump_code_epoch();
            drop(stop);
            interp.scratch.truncate(mark);
            return Ok(changed);
        }
    }

    /// The class `name`, by the class table alone.
    fn class_named(heap: &Heap, name: &str) -> ClassIndex {
        let mut classes = heap.classes().iter();
        let is_it = |oop: Oop| oop.is_reference() && heap.bytes(oop) == name.as_bytes();
        classes
            .find(|(_, record)| is_it(record.name_symbol))
            .unwrap()
            .0
    }

    /// The class `name`, its superclass and its whole layout, as they are now.
    pub fn layout(heap: &Heap, name: &str) -> (ClassIndex, Option<ClassIndex>, Vec<Var>) {
        let class = class_named(heap, name);
        let mut line = vec![class];
        while let Some(above) = heap.classes().get(line[line.len() - 1]).unwrap().superclass {
            line.push(above);
        }
        let mut vars = Vec::new();
        for class in line.iter().rev() {
            let object = heap.classes().get(*class).unwrap().class_object;
            let names = heap.slot(object, class_object::INSTANCE_VARIABLE_NAMES);
            if names != heap.nil() {
                for k in 0..heap.len(names) {
                    let name = String::from_utf8_lossy(heap.bytes(heap.slot(names, k)));
                    vars.push(Var::new(*class, name.as_ref()));
                }
            }
        }
        (class, line.get(1).copied(), vars)
    }

    /// The names that the code compiled for `name` goes by, free entries left out: each entry's
    /// variables as `name of declarer`.
    pub fn names(interp: &Interpreter, heap: &Heap, name: &str) -> Vec<Vec<String>> {
        let class = class_named(heap, name);
        let text = |var: &Var| {
            let declarer = heap.classes().get(var.declarer).unwrap().name_symbol;
            format!(
                "{} of {}",
                var.name,
                String::from_utf8_lossy(heap.bytes(declarer))
            )
        };
        interp.world.variable_lists.read(|lists| {
            let entries = lists.get(&class).into_iter().flatten().flatten();
            entries.map(|n| n.0.iter().map(text).collect()).collect()
        })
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

    /// Over random hierarchies and changes: code of a class that has lost a variable finds it, in an
    /// instance of every class at or below its own, exactly where the generator knows it went, and
    /// nowhere where it is gone, also where a class below has a variable of its own of that name.
    #[test]
    fn a_name_is_found_where_the_variable_went() {
        let mut rng = Xorshift64Star::new(0x4C59_0203);
        let (mut found, mut gone, mut namesakes) = (0, 0, 0);
        for _ in 0..3_000 {
            let known = known_changes(&mut rng, 7);
            let changes: Vec<LayoutChange> = known.iter().map(|k| k.change.clone()).collect();
            let (heap, plan) = hierarchy(&changes);
            for map in plan.maps() {
                for slot in (0..map.old_named()).filter(|&slot| map.named(slot) == To::Gone) {
                    let names = names_of(&heap, &plan, map, slot);
                    // An entry that the code had before, of the variable as it was, follows alike.
                    let before = Names(vec![map.old_vars()[slot as usize].clone()]);
                    assert_eq!(followed(&heap, &plan, &before).0[0], names.0[0]);
                    for receiver in &known {
                        let class = receiver.change.class;
                        if !is_at_or_below(&heap, class, map.class()) {
                            continue;
                        }
                        let new = &receiver.change.new;
                        let at = |var: &Var| new.iter().position(|v| v == var);
                        let went = names.0.iter().find_map(at).map(|slot| slot as u32);
                        assert_eq!(went, receiver.went[slot as usize], "{names:?} in {new:?}");
                        found += usize::from(went.is_some());
                        gone += usize::from(went.is_none());
                        let named = new.iter().any(|var| var.name == names.0[0].name);
                        namesakes += usize::from(went.is_none() && named);
                    }
                }
            }
        }
        assert!(
            found > 200 && gone > 2_000 && namesakes > 20,
            "{found} {gone} {namesakes}"
        );
    }

    /// 256 entries and no more; a free one is taken before the list grows, and names have one entry.
    #[test]
    fn a_list_has_256_entries() {
        let names = |k: usize| Names(vec![Var::new(ClassIndex::new(1).unwrap(), format!("v{k}"))]);
        let mut entries = Entries::new();
        for k in 0..MAX_ENTRIES {
            assert_eq!(entry_of(&mut entries, names(k)), Some(k as u8));
        }
        assert_eq!(entry_of(&mut entries, names(7)), Some(7));
        assert_eq!(entry_of(&mut entries, names(MAX_ENTRIES)), None);
        entries[3] = None;
        assert_eq!(entry_of(&mut entries, names(MAX_ENTRIES)), Some(3));
        assert_eq!(entries.len(), MAX_ENTRIES);
    }
}
