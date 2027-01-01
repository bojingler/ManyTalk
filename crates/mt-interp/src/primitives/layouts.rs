//! The primitives of a changed class layout (§28.3; slice WS-LY3; ADR-021's amendment): what the
//! image asks of the event ([`crate::reshaping`]), and the answer.

use mt_bytecode::layout::method;
use mt_core::layout::{class_object, well_known_classes};
use mt_core::reshape::ClassAfter;
use mt_core::{ClassIndex, Oop};
use mt_heap::Heap;
use mt_process::Process;

use super::objects::{MethodGroup, protected_selector};
use super::system::{
    PreparedUpdate, authorize_definition_reads, elements, is_array, names_of, pairs_of,
    prepare_update, refuse_update, text_of, with_host,
};
use super::{PrimCall, PrimResult};
use crate::placeholders::global_names;
use crate::reshaping::{LayoutRequest, ReshapeRefusal};
use crate::runtime::{rt_slot, small};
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
/// - `#check`: `true` to change nothing and hear what would be refused, and how many instances there
///   are.
///
/// Answers `{ aClass. instances. renumbered }` for each class at or below a changed one, bound to a
/// name or not. Every refusal comes before any effect: `InvalidDeclaration` for the change itself,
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
    answer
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
        add_method(&mut groups, class, behavior, method);
    }
    let mut groups: Vec<MethodGroup> = groups.into_iter().map(|(_, group)| group).collect();
    let classes = match interp.reshape(heap, process, &request, &mut groups, &updates)? {
        Ok(classes) => classes,
        Err(refusal) => return refused(interp, heap, process, call, &refusal),
    };
    let answer = interp.scratch.len();
    let array = interp.new_array(heap, process, classes.len())?;
    interp.scratch.push(array);
    for (k, each) in classes.iter().enumerate() {
        let entry = interp.new_array(heap, process, 3)?;
        let class = interp.class_object(heap, each.class)?;
        let counts = [each.instances as i64, each.renumbered as i64].map(small);
        for (slot, value) in [class, counts[0], counts[1]].into_iter().enumerate() {
            heap.set_slot(entry, slot, value);
        }
        heap.set_slot(interp.scratch[answer], k, entry);
    }
    Ok(PrimResult::Return(interp.scratch[answer]))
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
                for entry in elements(interp, heap, value, "renamed")? {
                    let entry = parts(entry, 3, "renamed")?;
                    request.renamed.push((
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
            other => return Err(format!("unknown key #{other} in a layout change")),
        }
    }
    request.epoch = epoch.ok_or("layoutEpoch: what RuntimeDiagnostics layoutEpoch answered")?;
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
