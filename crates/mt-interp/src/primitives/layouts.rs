//! The primitives of a changed class layout (§28.3; slice WS-LY3; ADR-021's amendment): what the
//! image asks of the event ([`crate::reshaping`]), and the answer.

use mt_bytecode::layout::method;
use mt_bytecode::variables_used;
use mt_core::layout::{class_object, well_known_classes};
use mt_core::reshape::ClassAfter;
use mt_core::{ClassIndex, Oop};
use mt_heap::Heap;
use mt_heap::method_dictionary::MethodDictionary;
use mt_process::Process;

use super::objects::{MethodGroup, protected_selector};
use super::system::{
    PreparedUpdate, authorize_definition_reads, elements, is_array, names_of, pairs_of,
    prepare_update, refuse_update, text_of, with_host,
};
use super::{PrimCall, PrimResult};
use crate::placeholders::global_names;
use crate::reshaping::{LayoutRequest, ReshapeRefusal};
use crate::runtime::{rt_bytes, rt_slot, small};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// A method that comes with the change: its parts as the argument names them, in the scratch.
struct NewMethod {
    /// Where the class or metaclass lies, and after it the model.
    at: usize,
    source: Option<String>,
    category: Option<String>,
}

/// The argument of `classReshape`, read.
struct Parsed {
    request: LayoutRequest,
    /// `{ behavior. model. source. category }` of each, the first two as they lie in the argument.
    methods: Vec<[Oop; 4]>,
    /// The classes whose header changes too, each with what `classUpdate` takes.
    updates: Vec<(ClassIndex, [Oop; 2])>,
}

/// `RuntimeDiagnostics class >> layoutEpoch`: the code-modification epoch that the last change of a
/// class's layout made, 0 before the first: what a compiler notes before it reads a layout, and
/// `classReshape` compares.
pub fn layout_epoch(
    interp: &mut Interpreter,
    _heap: &mut Heap,
    _process: &mut Process,
    _call: &PrimCall,
) -> Out {
    let epoch = interp.asked_layout_epoch().min(1 << 60) as i64;
    Ok(PrimResult::Return(small(epoch)))
}

/// `Behavior class >> methodsUsingInstanceVariables: someNames of: aClass` (§28.3; slice WS-LY5):
/// which methods read or store the variables `someNames` that `aClass` itself declares, by the
/// numbers in their code and in that of their blocks: what a change that takes one of them away, or
/// gives it another name, has to bring anew. A flat `Array` of `behavior, selector, name` triples,
/// a method once for each name, over the classes at and below `aClass`, bound to a name or not. Reads
/// only, and no change of code comes in between. Fails for a class that is none or whose names are
/// no Array of Symbols or Strings.
pub fn methods_using_variables(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (names, class) = (call.arg(process, 0), call.arg(process, 1));
    if let Some(refused) = authorize_definition_reads(interp, heap, process, call, names, None) {
        return Ok(refused);
    }
    let Ok(names) = names_of(interp, heap, names, "names") else {
        return Ok(PrimResult::Fail);
    };
    let Some(index) = interp
        .recorded_behavior_index(heap, class)
        .filter(|_| interp.is_class_object(heap, class))
    else {
        return Ok(PrimResult::Fail);
    };
    let declared = rt_slot(heap, class, class_object::INSTANCE_VARIABLE_NAMES)?;
    let mut wanted: Vec<(u32, Oop)> = Vec::new();
    if declared.is_reference() && declared != interp.nil {
        for k in 0..heap.len(declared) {
            let name = heap.slot(declared, k);
            let text = rt_bytes(heap, name)?;
            if names.iter().any(|name| name.as_bytes() == text)
                && let Some(slot) = interp.slot_of_variable(heap, index, text, None)
            {
                wanted.push((slot as u32, name));
            }
        }
    }
    let mark = interp.scratch.len();
    let below = Interpreter::at_or_below(heap, &std::iter::once(index).collect());
    let reader = interp.code_reader();
    for &holder in below.iter().filter(|_| !wanted.is_empty()) {
        let holder = interp.class_object(heap, holder)?;
        let Ok(Some(dictionary)) = MethodDictionary::of_class(heap, holder) else {
            continue;
        };
        for (selector, method) in dictionary.entries(heap) {
            // One that was compiled for a class above has no number of this one's.
            if !reader
                .class_of(heap, method)
                .is_some_and(|class| below.binary_search(&class).is_ok())
            {
                continue;
            }
            let (mut code, mut used) = (Vec::new(), vec![false; wanted.len()]);
            interp.push_with_blocks(heap, method, &mut code);
            for code in code {
                variables_used(interp.bytecodes(heap, code)?, &mut |slot| {
                    if let Some(k) = wanted.iter().position(|(wanted, _)| *wanted == slot) {
                        used[k] = true;
                    }
                });
            }
            for (_, (_, name)) in used.iter().zip(&wanted).filter(|(used, _)| **used) {
                interp.scratch.extend([holder, selector, *name]);
            }
        }
    }
    let count = interp.scratch.len() - mark;
    let filled = interp
        .new_array_to_fill(heap, process, count)
        .and_then(|(result, rule)| {
            for k in 0..count {
                interp.fill_slot(heap, rule, result, k, interp.scratch[mark + k])?;
            }
            Ok(result)
        });
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(filled?))
}

/// `Behavior class >> privateReshape: aLayoutChange` (§28.3, "Layout modification of identity
/// classes"): changes the named instance variables of ordinary identity classes while instances of
/// them exist, all of them in one event, with the methods that belong to it. The argument is an
/// Array of pairs, as `classUpdate`'s:
///
/// - `#classes`: `{ aClass. names }` for each changed class, its own variables after the change, in
///   order. Classes below are found and not listed;
/// - `#layoutEpoch`: what `layoutEpoch` answered before the caller read the layouts;
/// - `#renamed`: `{ aClass. old. new }` for each variable that gets another name;
/// - `#methods`: `{ aBehavior. aMethodModel. aSourceOrNil. aCategoryOrNil }`, compiled for the layout
///   after the change, assembled and verified here and installed in the event;
/// - `#update`: `{ aClass. anUpdate }` for each class whose header changes in the same event, with
///   what `classUpdate` takes. The methods see the class variables that it adds;
/// - `#check`: `true` to change nothing and hear what would be refused, how many instances there
///   are, and how many of them hold something in what they would lose;
/// - `#agreed`: for a change of one class, how many instances at most may hold something in each variable that
///   it loses, in the order of its variables. More of them refuse it. A `#check` counts and doesn't compare.
///
/// Answers `{ aClass. instances. renumbered }` for each class at or below a changed one, bound to a
/// name or not; for a `#check` with a fourth element, the numbers of instances with something other than
/// `nil` in each variable that goes, in the variables' order. Every refusal comes before any effect: `InvalidDeclaration` for the change itself,
/// `CompilationError` for a method, `CodeChangeConflict` where another change of a layout or of an
/// updated class came between, `ResourceExhausted` where the heap has no room, and in a transaction the effect gate's. Fails for
/// an argument of another shape.
pub fn class_reshape(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // §16.8.2 (`crate::progress`): a change of code that keeps discarding a transaction waits.
    if let Some(waits) = interp.code_change_waits(process) {
        return Ok(waits);
    }
    // ADR-035 K.2: a private primitive method changes code only for an announcing caller.
    if !super::code_change_permitted(interp, heap, process, call) {
        return Ok(PrimResult::Fail);
    }
    let change = call.arg(process, 0);
    if process.txn.is_some() || !is_array(interp, heap, change) {
        return Ok(PrimResult::Fail);
    }
    // A method's model is a value through and through, or refused as it is read.
    let models = interp.global_class(heap, "MethodModel");
    if let Some(refused) = authorize_definition_reads(interp, heap, process, call, change, models) {
        return Ok(refused);
    }
    #[cfg_attr(not(feature = "reshape-stress"), allow(unused_mut))]
    let mut parsed = match parse(interp, heap, change) {
        Ok(parsed) => parsed,
        Err(message) => return invalid(interp, heap, process, call, &message),
    };
    // Each by itself, so that the depth that is authorized is the one that is read.
    for &(_, [_, update]) in &parsed.updates {
        let refused = authorize_definition_reads(interp, heap, process, call, update, None);
        if let Some(refused) = refused {
            return Ok(refused);
        }
    }
    let mark = interp.scratch.len();
    #[cfg(feature = "reshape-stress")]
    let _quiet = {
        // What was read from the argument goes along with the collections of these events.
        let at = interp.scratch.len();
        interp.scratch.push(change);
        let quiet = interp.without_hidden_variables(heap, process);
        let change = interp.scratch[at];
        parsed = match parse(interp, heap, change) {
            Ok(parsed) => parsed,
            Err(message) => {
                interp.scratch.truncate(mark);
                return invalid(interp, heap, process, call, &message);
            }
        };
        quiet
    };
    let answer = reshape(interp, heap, process, call, parsed);
    interp.scratch.truncate(mark);
    // Every error comes before any effect: nobody's process ends for a change that could not be prepared.
    answer.or_else(|error| {
        let refusal = ReshapeRefusal::unprepared(&error);
        refused(interp, heap, process, call, &refusal)
    })
}

fn invalid(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    message: &str,
) -> Out {
    let class = global_names::INVALID_DECLARATION;
    interp.signal_from_primitive(heap, process, call, class, message)
}

fn refused(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    refusal: &ReshapeRefusal,
) -> Out {
    match refusal {
        ReshapeRefusal::Change(message) => invalid(interp, heap, process, call, message),
        ReshapeRefusal::Uses(uses) => {
            let message = uses_text(interp, heap, uses);
            uncompiled(interp, heap, process, call, &message)
        }
        ReshapeRefusal::Held => {
            let message = "more objects have a value in a variable that goes than the change says";
            invalid(interp, heap, process, call, message)
        }
        ReshapeRefusal::Stale => interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::CODE_CHANGE_CONFLICT,
            "a class has changed since this change was made up: read the classes again",
        ),
        ReshapeRefusal::Room(message) => interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            message,
        ),
    }
}

/// The change of `parsed`, its oops read from the argument since the last allocation.
fn reshape(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    parsed: Parsed,
) -> Out {
    let Parsed {
        request,
        methods,
        updates,
    } = parsed;
    let at_updates = interp.scratch.len();
    let updated: Vec<ClassIndex> = updates.iter().map(|(class, _)| *class).collect();
    for (_, parts) in updates {
        interp.scratch.extend(parts);
    }
    let methods: Vec<NewMethod> = methods
        .into_iter()
        .map(|[behavior, model, source, category]| {
            let at = interp.scratch.len();
            interp.scratch.extend([behavior, model]);
            NewMethod {
                at,
                source: text_of(interp, heap, source),
                category: text_of(interp, heap, category),
            }
        })
        .collect();
    // The change is asked before anything is compiled for it.
    let variables = match interp.variables_after(heap, &request)? {
        Ok(variables) => variables,
        Err(refusal) => return refused(interp, heap, process, call, &refusal),
    };
    let mut updates = Vec::new();
    for k in 0..updated.len() {
        let at = at_updates + 2 * k;
        let (class, update) = (interp.scratch[at], interp.scratch[at + 1]);
        match prepare_update(interp, heap, process, class, update)? {
            Ok(update) => updates.push(update),
            Err(refusal) => return refuse_update(interp, heap, process, call, refusal),
        }
    }
    let mut groups: Vec<(ClassIndex, MethodGroup)> = Vec::new();
    for new in &methods {
        let (behavior, model) = (interp.scratch[new.at], interp.scratch[new.at + 1]);
        let Some(class) = interp.recorded_behavior_index(heap, behavior) else {
            return Ok(PrimResult::Fail);
        };
        let compiled = match crate::compiled_code::method_from_model(interp, heap, model) {
            Ok(compiled) => compiled,
            Err(message) => return uncompiled(interp, heap, process, call, &message),
        };
        // The class variables that the change adds where the method sees them.
        let side = rt_slot(heap, behavior, class_object::THIS_CLASS)?;
        let sees = interp.recorded_behavior_index(heap, side).unwrap_or(class);
        let mut added = Vec::new();
        for (owner, update) in updated.iter().zip(&updates) {
            if is_at_or_below(heap, sees, *owner) {
                let name = interp.name_of(heap, *owner);
                let bindings = update.added();
                added.extend(bindings.map(|(variable, at)| {
                    (name.clone(), variable.to_string(), interp.scratch[at])
                }));
            }
        }
        let after = ClassAfter {
            variables: variables.get(&class).copied(),
            class_variables: &added,
        };
        let assembled = with_host(interp, heap, process, |host, heap, roots| {
            host.assemble_method(
                heap,
                roots,
                &compiled,
                behavior,
                new.source.as_deref(),
                new.category.as_deref(),
                after,
            )
        });
        let method = match assembled {
            Ok(method) => method,
            Err(crate::traits::HostError::Compilation(message)) => {
                return uncompiled(interp, heap, process, call, &message);
            }
            Err(_) => return Ok(PrimResult::Fail),
        };
        // It has the numbers of the layout after the change, which may never come.
        interp.disown(heap, method);
        let at = interp.scratch.len();
        interp.scratch.push(method);
        let behavior = interp.scratch[new.at];
        let selector = rt_slot(heap, method, method::SELECTOR)?;
        if let Some(message) = protected_selector(interp, heap, behavior, selector)? {
            return invalid(interp, heap, process, call, message);
        }
        add_method(&mut groups, class, new.at, at);
    }
    for (behavior, method) in updates.iter().filter_map(PreparedUpdate::generated) {
        let class = interp.recorded_behavior_index(heap, interp.scratch[behavior]);
        let Some(class) = class else {
            return Ok(PrimResult::Fail);
        };
        interp.disown(heap, interp.scratch[method]);
        add_method(&mut groups, class, behavior, method);
    }
    let mut groups: Vec<MethodGroup> = groups.into_iter().map(|(_, group)| group).collect();
    match interp.reshape(heap, process, &request, &mut groups, &updates) {
        Ok(answer) => Ok(PrimResult::Return(answer)),
        Err(refusal) => refused(interp, heap, process, call, &refusal),
    }
}

/// Whether `class` is `above` or has it among its superclasses.
fn is_at_or_below(heap: &Heap, class: ClassIndex, above: ClassIndex) -> bool {
    let superclass = |class: &ClassIndex| heap.classes().get(*class)?.superclass;
    std::iter::successors(Some(class), superclass).any(|class| class == above)
}

/// The method at `method` of the scratch into the group of `class`, whose object lies at `behavior`.
fn add_method(
    groups: &mut Vec<(ClassIndex, MethodGroup)>,
    class: ClassIndex,
    behavior: usize,
    method: usize,
) {
    match groups.iter_mut().find(|(known, _)| *known == class) {
        Some((_, group)) => group.add(method),
        None => groups.push((class, MethodGroup::new(behavior, method))),
    }
}

fn uncompiled(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    message: &str,
) -> Out {
    interp.signal_from_primitive(heap, process, call, "CompilationError", message)
}

/// Which methods use a removed variable, one line each.
fn uses_text(
    interp: &Interpreter,
    heap: &Heap,
    uses: &[(ClassIndex, String, Vec<String>)],
) -> String {
    let uses = uses.iter().map(|(class, selector, variables)| {
        let class = interp.name_of(heap, *class);
        format!("{class}>>{selector} uses {}", variables.join(", "))
    });
    let uses: Vec<String> = uses.collect();
    format!(
        "methods use what the change removes, and it doesn't bring them anew:\n{}",
        uses.join("\n")
    )
}

fn parse(interp: &Interpreter, heap: &Heap, change: Oop) -> Result<Parsed, String> {
    let mut request = LayoutRequest::default();
    let mut methods = Vec::new();
    let mut updates: Vec<(ClassIndex, [Oop; 2])> = Vec::new();
    let mut epoch = None;
    let class_of = |oop: Oop, what: &str| -> Result<ClassIndex, String> {
        interp
            .recorded_behavior_index(heap, oop)
            .filter(|_| interp.is_class_object(heap, oop))
            .ok_or_else(|| format!("{what}: an entry names no class"))
    };
    let parts = |oop: Oop, count: usize, what: &str| -> Result<Vec<Oop>, String> {
        let parts = elements(interp, heap, oop, what)?;
        if parts.len() == count {
            Ok(parts)
        } else {
            Err(format!("{what}: an entry has {count} elements"))
        }
    };
    let name_of = |oop: Oop, what: &str| {
        text_of(interp, heap, oop).ok_or_else(|| format!("{what}: a name is not a Symbol"))
    };
    for (key, value) in pairs_of(interp, heap, change, "a layout change")? {
        match key.as_str() {
            "classes" => {
                for entry in elements(interp, heap, value, "classes")? {
                    let entry = parts(entry, 2, "classes")?;
                    let class = class_of(entry[0], "classes")?;
                    let names = names_of(interp, heap, entry[1], "classes")?;
                    request.classes.push((class, names));
                }
            }
            "layoutEpoch" => {
                epoch = value
                    .small_integer_value()
                    .and_then(|epoch| u64::try_from(epoch).ok());
            }
            "renamed" => {
                let renamed = request.renamed.get_or_insert_default();
                for entry in elements(interp, heap, value, "renamed")? {
                    let entry = parts(entry, 3, "renamed")?;
                    renamed.push((
                        class_of(entry[0], "renamed")?,
                        name_of(entry[1], "renamed")?,
                        name_of(entry[2], "renamed")?,
                    ));
                }
            }
            "methods" => {
                for entry in elements(interp, heap, value, "methods")? {
                    let entry = parts(entry, 4, "methods")?;
                    if interp.recorded_behavior_index(heap, entry[0]).is_none() {
                        return Err("methods: an entry names no class or metaclass".into());
                    }
                    for text in [entry[2], entry[3]] {
                        if text != interp.nil && text_of(interp, heap, text).is_none() {
                            return Err("methods: a source or a category is no String".into());
                        }
                    }
                    methods.push([entry[0], entry[1], entry[2], entry[3]]);
                }
            }
            "update" => {
                for entry in elements(interp, heap, value, "update")? {
                    let entry = parts(entry, 2, "update")?;
                    let class = class_of(entry[0], "update")?;
                    if updates.iter().any(|(known, _)| *known == class) {
                        return Err("update: a class is listed twice".into());
                    }
                    updates.push((class, [entry[0], entry[1]]));
                }
            }
            "check" => request.check = value == interp.true_object,
            "agreed" => {
                let counts = elements(interp, heap, value, "agreed")?.into_iter();
                let counts = counts.map(|count| u64::try_from(count.small_integer_value()?).ok());
                let counts: Option<Vec<u64>> = counts.collect();
                request.agreed = Some(counts.ok_or("agreed: a number of objects is none")?);
            }
            other => return Err(format!("unknown key #{other} in a layout change")),
        }
    }
    request.epoch = epoch.ok_or("layoutEpoch: what RuntimeDiagnostics layoutEpoch answered")?;
    if request.agreed.is_some() && request.classes.len() != 1 {
        return Err("agreed: the change is one of a single class".into());
    }
    Ok(Parsed {
        request,
        methods,
        updates,
    })
}

impl Interpreter {
    /// How many named slots an instance of each class at or below a changed one has after `request`,
    /// or why it is refused.
    fn variables_after(
        &self,
        heap: &Heap,
        request: &LayoutRequest,
    ) -> Result<Result<std::collections::HashMap<ClassIndex, u32>, ReshapeRefusal>, VmError> {
        let plan = self.plan_of(heap, request)?;
        Ok(plan.map(|plan| {
            let maps = plan.maps().iter();
            maps.map(|map| (map.class(), map.new_named())).collect()
        }))
    }
}
