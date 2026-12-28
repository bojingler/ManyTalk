//! The compiled-code reflection of ADR-021 B.2 (slice WS-B6.2): the conversions between the
//! heap's `CompiledMethod` and `CompiledBlock` objects, the in-image compiler's `MethodModel`
//! values (`corpus/Kernel-Compiler`) and `mt_bytecode`'s model.
//!
//! Two directions, both pure reads of the heap:
//!
//! - **Heap → model** ([`method_from_heap`], [`block_from_heap`]): an installed method read back
//!   into a [`CompiledMethod`], the inverse of `mt-boot`'s lowering, for `methodDisassemble` (the
//!   Rust disassembler's text of a method of the image). The heap keeps no literal texts, so a
//!   numeric literal's text is its value (`255`, never `16rFF`), and a literal frame entry is a
//!   binding when a `pushGlobal`, `storeGlobal` or `popStoreGlobal` names its index — the
//!   compiler emits no unreferenced literal — resolved to `Literal::Global` through the globals
//!   table and to `Literal::ClassVariable` through the declaring class's `CLASS_VARIABLES`; a
//!   `CapturePlan` value is a capture-plan literal (`Literal::CapturePlan`, ADR-022 J row 3; slice
//!   WS-B8.1), its snapshot names read back, its request facets required empty.
//! - **Model → `mt_bytecode`** ([`method_from_model`]): a `MethodModel` value — selector, class
//!   name, header counts, `TempDecl`s, the literal frame with `BindingReference`s, nested
//!   `BlockModel`s and the `CapturePlan`s of literal plans (ADR-022 J row 3), the bytecodes, the
//!   `PrimitiveModel` and `PragmaModel`s, the source span — as
//!   the [`CompiledMethod`] the Rust compiler would have produced, for `compiledMethodAssemble`,
//!   which verifies it with `mt_bytecode::verify_method` and lowers it through the host. The
//!   model and everything it holds are values (completed, `Tag::VALUE`) or immediates: the walk
//!   refuses anything else before it reads a slot, so no authority question arises (§4.1: a
//!   value is readable by every execution).
//!
//! Neither direction exposes an address (§31): the texts carry names and values only.
//!
//! Blocks and literal arrays nest as deep as a program makes them, so both directions read what
//! nests in a loop ([`read_nested`]) and take no native stack for a level. And the parts of a model
//! may be shared: an Array that holds one literal array twice is two literals in the code, so that a
//! model of some thirty Arrays, each holding the next twice, is a method of gigabytes. How large a
//! model is written out is computed before anything is ([`check_shared`]).

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;

use mt_bytecode::layout::{block, method};
use mt_bytecode::{
    CaptureEntry, CaptureKind, CaptureManifest, CompiledBlock, CompiledMethod, EffectCategory,
    HomeDescriptor, Instruction, Literal, PragmaDecl, PrimitiveDecl, SourceSpan, TempDecl,
    TempKind,
};
use mt_core::layout::{class_object, global_binding, special_objects, well_known_classes};
use mt_core::{Format, Oop, Tag};
use mt_heap::Heap;
use mt_values::Integer;

use crate::placeholders::{
    capture_manifest_object, manifest_entry, pragma_object, primitive_declaration,
};
use crate::runtime::{rt_bytes, rt_int, rt_slot};
use crate::{Interpreter, VmError};

/// A conversion's failure, worded for a `CompilationError`.
pub type Converted<T> = Result<T, String>;

fn layout(e: VmError) -> String {
    format!("unexpected compiled-code layout: {e}")
}

fn slot(heap: &Heap, oop: Oop, index: usize) -> Converted<Oop> {
    rt_slot(heap, oop, index).map_err(layout)
}

fn int(heap: &Heap, oop: Oop, index: usize) -> Converted<i64> {
    rt_int(heap, oop, index).map_err(layout)
}

fn u16_of(value: i64, what: &str) -> Converted<u16> {
    u16::try_from(value).map_err(|_| format!("{what} {value} does not fit a 16-bit operand"))
}

fn is_nil(interp: &Interpreter, oop: Oop) -> bool {
    oop.is_null() || oop == interp.nil
}

/// The text of a Symbol or String.
fn text(interp: &Interpreter, heap: &Heap, oop: Oop, what: &str) -> Converted<String> {
    if !(interp.is_instance_of_well_known(heap, oop, well_known_classes::SYMBOL)
        || interp.is_instance_of_well_known(heap, oop, well_known_classes::STRING))
    {
        return Err(format!("{what} is not a Symbol"));
    }
    Ok(String::from_utf8_lossy(rt_bytes(heap, oop).map_err(layout)?).into_owned())
}

/// The elements of a pointer object.
fn elements(heap: &Heap, oop: Oop, what: &str) -> Converted<Vec<Oop>> {
    if !oop.is_reference() || !heap.format(oop).holds_oops() {
        return Err(format!("{what} is not an Array"));
    }
    Ok((0..heap.len(oop)).map(|i| heap.slot(oop, i)).collect())
}

/// `Foo` or `Foo class`: the method class name of a class or metaclass object.
pub(crate) fn behavior_name(interp: &Interpreter, heap: &Heap, class: Oop) -> Converted<String> {
    if !class.is_reference() || heap.len(class) < class_object::SLOT_COUNT {
        return Err("the scope is not a class or metaclass object".to_string());
    }
    let name = slot(heap, class, class_object::NAME)?;
    if !is_nil(interp, name) {
        return text(interp, heap, name, "the class name");
    }
    let this_class = slot(heap, class, class_object::THIS_CLASS)?;
    if is_nil(interp, this_class) {
        return Err("the scope is neither a class nor a metaclass".to_string());
    }
    let base = slot(heap, this_class, class_object::NAME)?;
    Ok(format!(
        "{} class",
        text(interp, heap, base, "the class name")?
    ))
}

/// The decimal text of a `LargeInteger`'s two's-complement little-endian bytes, and its value
/// when it fits an `i64`. The work grows with the square of the length, nine digits at a time.
fn large_integer_text(bytes: &[u8]) -> (String, Option<i64>) {
    let number = Integer::from_le_twos_complement(bytes);
    (number.to_string(), number.to_i64())
}

/// A model's `LargeInteger`, whose text the lowering alone reads: in radix 16, where text and
/// number are made of each other without arithmetic, however long they are.
fn large_integer_literal(bytes: &[u8]) -> Literal {
    let number = Integer::from_le_twos_complement(bytes);
    if let Some(value) = number.to_i64() {
        return Literal::Integer {
            text: value.to_string(),
            value: Some(value),
        };
    }
    let sign = if number.is_negative() { "-" } else { "" };
    let mut text = format!("{sign}16r");
    for byte in number.abs().to_le_twos_complement().iter().rev() {
        let _ = write!(text, "{byte:02X}");
    }
    Literal::Integer { text, value: None }
}

fn temp_kind(name: &str) -> Converted<TempKind> {
    match name {
        "argument" => Ok(TempKind::Argument),
        "temporary" => Ok(TempKind::Temporary),
        "binding" => Ok(TempKind::Binding),
        other => Err(format!("unknown temporary kind #{other}")),
    }
}

fn capture_kind(name: &str) -> Converted<CaptureKind> {
    match name {
        "immutableBinding" => Ok(CaptureKind::ImmutableBinding),
        "mutableCell" => Ok(CaptureKind::MutableCell),
        "self" => Ok(CaptureKind::SelfReference),
        other => Err(format!("unknown capture kind #{other}")),
    }
}

/// Sorts entries as the compiler's manifests are sorted: by `(scope_level, index, kind)`, the
/// `self` entry last.
fn sort_entries(entries: &mut [CaptureEntry]) {
    entries.sort_by_key(|e| {
        (
            e.kind == CaptureKind::SelfReference,
            e.scope_level,
            e.index,
            e.kind,
        )
    });
}

// ----- heap → model ---------------------------------------------------------------------

/// The literal indices the code reads or writes as bindings.
fn binding_literal_indices(bytecodes: &[u8]) -> BTreeSet<u16> {
    let mut indices = BTreeSet::new();
    let mut pc = 0;
    while pc < bytecodes.len() {
        match Instruction::decode(bytecodes, pc) {
            Ok((instruction, next)) => {
                if let Instruction::PushGlobal(i)
                | Instruction::StoreGlobal(i)
                | Instruction::PopStoreGlobal(i) = instruction
                {
                    indices.insert(i);
                }
                pc = next;
            }
            Err(_) => break,
        }
    }
    indices
}

/// An installed `CompiledMethod` object as the model it was lowered from (texts of numeric
/// literals are their values; the source span is empty).
pub(crate) fn method_from_heap(
    interp: &Interpreter,
    heap: &Heap,
    m: Oop,
) -> Converted<CompiledMethod> {
    if !interp.is_instance_of_well_known(heap, m, well_known_classes::COMPILED_METHOD) {
        return Err("not a CompiledMethod".to_string());
    }
    let selector = text(
        interp,
        heap,
        slot(heap, m, method::SELECTOR)?,
        "the selector",
    )?;
    let class_name = behavior_name(interp, heap, slot(heap, m, method::CLASS)?)?;
    let num_args = u16_of(int(heap, m, method::NUM_ARGS)?, "numArgs")?;
    let num_temps = u16_of(int(heap, m, method::NUM_TEMPS)?, "numTemps")?;
    let max_stack = u16_of(int(heap, m, method::MAX_STACK)?, "maxStack")?;
    let temps = temps_from_heap(interp, heap, slot(heap, m, method::TEMPS)?)?;
    let bytecodes = rt_bytes(heap, slot(heap, m, method::BYTECODES)?)
        .map_err(layout)?
        .to_vec();
    let bindings = binding_literal_indices(&bytecodes);
    let mut literals = Vec::new();
    for (i, entry) in (method::LITERALS_START..heap.len(m)).enumerate() {
        let is_binding = u16::try_from(i).is_ok_and(|i| bindings.contains(&i));
        literals.push(literal_from_heap(
            interp,
            heap,
            heap.slot(m, entry),
            is_binding,
        )?);
    }
    let declaration = slot(heap, m, method::PRIMITIVE)?;
    let primitive = if is_nil(interp, declaration) {
        None
    } else {
        Some(primitive_from_heap(interp, heap, declaration, &temps)?)
    };
    let pragmas = slot(heap, m, method::PRAGMAS)?;
    let pragmas = if is_nil(interp, pragmas) {
        Vec::new()
    } else {
        pragmas_from_heap(interp, heap, pragmas)?
    };
    Ok(CompiledMethod {
        selector,
        class_name,
        num_args,
        num_temps,
        max_stack,
        temps,
        literals,
        bytecodes,
        primitive,
        pragmas,
        source_span: SourceSpan::default(),
    })
}

/// An installed `CompiledBlock` object as the model it was lowered from, a [`Literal::Block`].
pub(crate) fn block_from_heap(interp: &Interpreter, heap: &Heap, b: Oop) -> Converted<Literal> {
    if !interp.is_instance_of_well_known(heap, b, well_known_classes::COMPILED_BLOCK) {
        return Err("not a CompiledBlock".to_string());
    }
    literal_from_heap(interp, heap, b, false)
}

/// The parts of an installed `CompiledBlock` that come before its literals, and those.
fn open_block_from_heap(interp: &Interpreter, heap: &Heap, b: Oop) -> Converted<Read> {
    let num_args = u16_of(int(heap, b, block::NUM_ARGS)?, "numArgs")?;
    let num_temps = u16_of(int(heap, b, block::NUM_TEMPS)?, "numTemps")?;
    let max_stack = u16_of(int(heap, b, block::MAX_STACK)?, "maxStack")?;
    let home_depth = u16_of(int(heap, b, block::HOME_DEPTH)?, "homeDepth")?;
    let contains_lexical_nlr = slot(heap, b, block::CONTAINS_NLR)? == interp.true_object;
    let temps = temps_from_heap(interp, heap, slot(heap, b, block::TEMPS)?)?;
    let bytecodes = rt_bytes(heap, slot(heap, b, block::BYTECODES)?)
        .map_err(layout)?
        .to_vec();
    let bindings = binding_literal_indices(&bytecodes);
    let mut literals = Vec::new();
    for (i, entry) in (block::LITERALS_START..heap.len(b)).enumerate() {
        let is_binding = u16::try_from(i).is_ok_and(|i| bindings.contains(&i));
        literals.push((heap.slot(b, entry), is_binding));
    }
    let block = CompiledBlock {
        num_args,
        num_temps,
        max_stack,
        temps,
        literals: Vec::new(),
        bytecodes,
        manifest: CaptureManifest::default(),
        contains_lexical_nlr,
        home_depth,
        source_span: SourceSpan::default(),
    };
    Ok(Read::Block(block, literals))
}

/// The parts of an installed `CompiledBlock` that come after its literals.
fn close_block_from_heap(
    interp: &Interpreter,
    heap: &Heap,
    model: &mut CompiledBlock,
    b: Oop,
) -> Converted<()> {
    model.manifest = manifest_from_heap(interp, heap, slot(heap, b, block::MANIFEST)?)?;
    let source = slot(heap, b, block::SOURCE)?;
    model.source_span = if is_nil(interp, source) {
        SourceSpan::default()
    } else {
        let start = int(heap, source, 0)?;
        let end = int(heap, source, 1)?;
        SourceSpan::new(
            usize::try_from(start).unwrap_or_default(),
            usize::try_from(end).unwrap_or_default(),
        )
    };
    Ok(())
}

fn temps_from_heap(interp: &Interpreter, heap: &Heap, temps: Oop) -> Converted<Vec<TempDecl>> {
    let mut out = Vec::new();
    for pair in elements(heap, temps, "the TEMPS slot")? {
        let name = text(interp, heap, slot(heap, pair, 0)?, "a temporary's name")?;
        let kind = text(interp, heap, slot(heap, pair, 1)?, "a temporary's kind")?;
        out.push(TempDecl::new(name, temp_kind(&kind)?));
    }
    Ok(out)
}

fn primitive_from_heap(
    interp: &Interpreter,
    heap: &Heap,
    declaration: Oop,
    temps: &[TempDecl],
) -> Converted<PrimitiveDecl> {
    let name = text(
        interp,
        heap,
        slot(heap, declaration, primitive_declaration::PLACEHOLDER_NAME)?,
        "the primitive name",
    )?;
    let module = slot(heap, declaration, primitive_declaration::PLACEHOLDER_MODULE)?;
    let module = if is_nil(interp, module) {
        None
    } else {
        Some(text(interp, heap, module, "the primitive module")?)
    };
    let effect = text(
        interp,
        heap,
        slot(heap, declaration, primitive_declaration::PLACEHOLDER_EFFECT)?,
        "the effect category",
    )?;
    let error = slot(
        heap,
        declaration,
        primitive_declaration::PLACEHOLDER_ERROR_VARIABLE,
    )?;
    let error_variable = error
        .small_integer_value()
        .and_then(|i| usize::try_from(i).ok())
        .and_then(|i| temps.get(i))
        .map(|t| t.name.clone());
    Ok(PrimitiveDecl {
        name,
        module,
        effect: EffectCategory::from_symbol(&effect).unwrap_or(EffectCategory::Unclassified),
        error_variable,
    })
}

fn pragmas_from_heap(
    interp: &Interpreter,
    heap: &Heap,
    pragmas: Oop,
) -> Converted<Vec<PragmaDecl>> {
    let mut out = Vec::new();
    for pragma in elements(heap, pragmas, "the PRAGMAS slot")? {
        let selector = text(
            interp,
            heap,
            slot(heap, pragma, pragma_object::PLACEHOLDER_SELECTOR)?,
            "a pragma selector",
        )?;
        let arguments = elements(
            heap,
            slot(heap, pragma, pragma_object::PLACEHOLDER_ARGUMENTS)?,
            "a pragma's arguments",
        )?
        .into_iter()
        .map(|a| literal_from_heap(interp, heap, a, false))
        .collect::<Converted<Vec<Literal>>>()?;
        out.push(PragmaDecl {
            selector,
            arguments,
        });
    }
    Ok(out)
}

fn manifest_from_heap(
    interp: &Interpreter,
    heap: &Heap,
    manifest: Oop,
) -> Converted<CaptureManifest> {
    let mut entries = Vec::new();
    for (slot_index, kind) in [
        (
            capture_manifest_object::PLACEHOLDER_IMMUTABLE_BINDINGS,
            CaptureKind::ImmutableBinding,
        ),
        (
            capture_manifest_object::PLACEHOLDER_MUTABLE_CELLS,
            CaptureKind::MutableCell,
        ),
    ] {
        for triple in elements(heap, slot(heap, manifest, slot_index)?, "manifest entries")? {
            entries.push(CaptureEntry {
                name: text(
                    interp,
                    heap,
                    slot(heap, triple, manifest_entry::PLACEHOLDER_NAME)?,
                    "a capture's name",
                )?,
                kind,
                scope_level: u16_of(
                    int(heap, triple, manifest_entry::PLACEHOLDER_LEVEL)?,
                    "a capture's level",
                )?,
                index: u16_of(
                    int(heap, triple, manifest_entry::PLACEHOLDER_INDEX)?,
                    "a capture's index",
                )?,
            });
        }
    }
    sort_entries(&mut entries);
    if slot(
        heap,
        manifest,
        capture_manifest_object::PLACEHOLDER_REFERENCES_SELF,
    )? == interp.true_object
    {
        entries.push(CaptureEntry::self_reference());
    }
    let home = slot(
        heap,
        manifest,
        capture_manifest_object::PLACEHOLDER_HOME_DESCRIPTOR,
    )?;
    let home_descriptor = HomeDescriptor {
        class_name: text(interp, heap, slot(heap, home, 0)?, "the home class")?,
        selector: text(interp, heap, slot(heap, home, 1)?, "the home selector")?,
        depth: u16_of(int(heap, home, 2)?, "the home depth")?,
        has_non_local_return: slot(heap, home, 3)? == interp.true_object,
    };
    Ok(CaptureManifest {
        entries,
        home_descriptor,
    })
}

/// A binding object of the literal frame as `Literal::Global` or `Literal::ClassVariable`: the
/// globals table's binding of its KEY, else the binding of the class whose `CLASS_VARIABLES`
/// holds it.
fn binding_from_heap(interp: &Interpreter, heap: &Heap, binding: Oop) -> Converted<Literal> {
    if !binding.is_reference() || heap.len(binding) < global_binding::SLOT_COUNT {
        return Err("a binding literal is not a binding object".to_string());
    }
    let name = text(
        interp,
        heap,
        slot(heap, binding, global_binding::KEY)?,
        "a binding's key",
    )?;
    if interp.global_binding(heap, &name) == Some(binding) {
        return Ok(Literal::Global(name));
    }
    let table = heap.slot(heap.image_root(), special_objects::CLASS_TABLE);
    if table.is_reference() {
        for i in 0..heap.len(table) {
            let class = heap.slot(table, i);
            if !class.is_reference() || heap.len(class) < class_object::SLOT_COUNT {
                continue;
            }
            let variables = heap.slot(class, class_object::CLASS_VARIABLES);
            if !variables.is_reference() || !heap.format(variables).holds_oops() {
                continue;
            }
            if (0..heap.len(variables)).any(|k| heap.slot(variables, k) == binding) {
                let class_name = behavior_name(interp, heap, class)?;
                return Ok(Literal::ClassVariable { class_name, name });
            }
        }
    }
    Ok(Literal::Global(name))
}

/// A literal frame entry of an installed method or block as a model literal.
fn literal_from_heap(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
    is_binding: bool,
) -> Converted<Literal> {
    read_nested(
        oop,
        is_binding,
        |oop, is_binding| read_from_heap(interp, heap, oop, is_binding),
        |model, block| close_block_from_heap(interp, heap, model, block),
    )
}

/// One object of a literal frame, without what nests in it.
fn read_from_heap(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
    is_binding: bool,
) -> Converted<Read> {
    if !is_binding && oop.is_reference() {
        let known = |position: usize| interp.is_instance_of_well_known(heap, oop, position);
        if known(well_known_classes::COMPILED_BLOCK) {
            return open_block_from_heap(interp, heap, oop);
        }
        if known(well_known_classes::LITERAL_ARRAY) {
            return elements(heap, oop, "a literal array").map(Read::Array);
        }
    }
    flat_from_heap(interp, heap, oop, is_binding).map(Read::Flat)
}

/// A literal in which none nests.
fn flat_from_heap(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
    is_binding: bool,
) -> Converted<Literal> {
    if let Some(value) = oop.small_integer_value() {
        return Ok(Literal::Integer {
            text: value.to_string(),
            value: Some(value),
        });
    }
    if let Some(c) = oop.character_value().and_then(char::from_u32) {
        return Ok(Literal::Character(c));
    }
    if is_nil(interp, oop) {
        return Ok(Literal::Nil);
    }
    if oop == interp.true_object {
        return Ok(Literal::True);
    }
    if oop == interp.false_object {
        return Ok(Literal::False);
    }
    if !oop.is_reference() {
        return Err("an unexpected immediate literal".to_string());
    }
    if is_binding {
        return binding_from_heap(interp, heap, oop);
    }
    let known = |position: usize| interp.is_instance_of_well_known(heap, oop, position);
    if known(well_known_classes::SYMBOL) {
        return Ok(Literal::Symbol(text(interp, heap, oop, "a symbol")?));
    }
    if known(well_known_classes::STRING) {
        return Ok(Literal::String(text(interp, heap, oop, "a string")?));
    }
    if known(well_known_classes::BYTE_ARRAY) {
        return Ok(Literal::ByteArray(
            rt_bytes(heap, oop).map_err(layout)?.to_vec(),
        ));
    }
    if known(well_known_classes::FLOAT) && heap.format(oop) == Format::Words && heap.len(oop) > 0 {
        let value = f64::from_bits(heap.word(oop, 0));
        return Ok(Literal::Float {
            text: format!("{value:?}"),
            value,
        });
    }
    if known(well_known_classes::LARGE_INTEGER) && heap.format(oop) == Format::Bytes {
        let (text, value) = large_integer_text(rt_bytes(heap, oop).map_err(layout)?);
        return Ok(Literal::Integer { text, value });
    }
    if let Ok(plan) = ModelClass::resolve(interp, heap, "CapturePlan")
        && plan.is(interp, heap, oop)
    {
        return plan_literal(interp, heap, &plan, oop);
    }
    if let Some(literal) = scaled_decimal_literal(interp, heap, oop) {
        return literal;
    }
    Err(format!(
        "an unexpected literal: a {}",
        interp.class_name_of(heap, oop)
    ))
}

/// A completed `ScaledDecimal` of a literal frame or a model as `Literal::ScaledDecimal` (slice
/// WS-L1a2; the administrator's decisions D175 and D176): its text the value with the fewest
/// fraction digits that hold it, then `s` and the scale (`Number::scaled_decimal_text`,
/// `1.5s2`), which the lowering reads back to the same value and scale, computed without any
/// power of ten beyond those digits. One whose value needs more fraction digits than its scale
/// (`1s2 / 3`) has no literal text and is refused. `None` for anything that is no number,
/// among them a crafted `ScaledDecimal` whose scale exceeds `Number::MAX_SCALE`
/// (`Values::number_of`), which the caller refuses as an unexpected literal.
fn scaled_decimal_literal(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
) -> Option<Converted<Literal>> {
    let number = interp.numeric_values(heap)?.number_of(heap, oop)?;
    let mt_values::Number::ScaledDecimal(_, scale) = &number else {
        return None;
    };
    Some(
        match (number.scaled_decimal_text(), u32::try_from(*scale)) {
            (Some(text), Ok(scale)) => Ok(Literal::ScaledDecimal { text, scale }),
            _ => {
                Err("a scaled-decimal literal with more fraction digits than its scale".to_string())
            }
        },
    )
}

/// A `CapturePlan` value of a literal frame as `Literal::CapturePlan` (ADR-022 J row 3; slice
/// WS-B8.1): the Symbols of its `snapshotting` Array. Its request facets must be empty — the
/// compilers make plan literals of snapshot names only —, else the conversion refuses it.
fn plan_literal(
    interp: &Interpreter,
    heap: &Heap,
    plan: &ModelClass,
    oop: Oop,
) -> Converted<Literal> {
    if heap.tag(oop) != Tag::VALUE {
        return Err("a capture-plan literal is not a completed value".to_string());
    }
    for facet in ["borrowing", "allocating"] {
        let requests = plan.field(heap, oop, facet)?;
        if !interp.is_array(heap, requests) || heap.len(requests) != 0 {
            return Err(format!(
                "a capture-plan literal holds snapshot names only, not {facet} requests"
            ));
        }
    }
    let names = plan.field(heap, oop, "snapshotting")?;
    if !interp.is_array(heap, names) {
        return Err("a capture-plan literal's names are not an Array".to_string());
    }
    let names = elements(heap, names, "a capture-plan literal's names")?
        .into_iter()
        .map(|name| symbol(interp, heap, name, "a capture-plan literal's name"))
        .collect::<Converted<Vec<String>>>()?;
    Ok(Literal::CapturePlan(names))
}

/// What the reading of one object of a literal frame found.
enum Read {
    /// A literal in which none nests.
    Flat(Literal),
    /// A literal array, and its elements to read.
    Array(Vec<Oop>),
    /// A block without its literals, and those: each with whether it is a binding.
    Block(CompiledBlock, Vec<(Oop, bool)>),
}

/// A literal in which literals nest, while these are read.
struct Nesting {
    /// The block and the object it is read from; `None` for a literal array.
    block: Option<(CompiledBlock, Oop)>,
    left: std::vec::IntoIter<(Oop, bool)>,
    literals: Vec<Literal>,
}

/// Reads the literal `oop` with what nests in it, depth first in literal order: `read` one object,
/// and `close` a block with the parts that are read after its literals.
fn read_nested(
    oop: Oop,
    is_binding: bool,
    read: impl Fn(Oop, bool) -> Converted<Read>,
    close: impl Fn(&mut CompiledBlock, Oop) -> Converted<()>,
) -> Converted<Literal> {
    let mut open: Vec<Nesting> = Vec::new();
    let mut next = (oop, is_binding);
    loop {
        let mut done = None;
        match read(next.0, next.1)? {
            Read::Flat(literal) => done = Some(literal),
            Read::Array(items) => {
                let items: Vec<_> = items.into_iter().map(|item| (item, false)).collect();
                open.push(Nesting {
                    block: None,
                    literals: Vec::with_capacity(items.len()),
                    left: items.into_iter(),
                });
            }
            Read::Block(block, literals) => open.push(Nesting {
                block: Some((block, next.0)),
                literals: Vec::with_capacity(literals.len()),
                left: literals.into_iter(),
            }),
        }
        next = loop {
            let Some(innermost) = open.last_mut() else {
                return done.ok_or_else(|| "no literal".to_string());
            };
            innermost.literals.extend(done.take());
            if let Some(literal) = innermost.left.next() {
                break literal;
            }
            let literals = std::mem::take(&mut innermost.literals);
            done = Some(match innermost.block.take() {
                None => Literal::Array(literals),
                Some((mut block, object)) => {
                    block.literals = literals;
                    close(&mut block, object)?;
                    Literal::Block(Box::new(block))
                }
            });
            open.pop();
        };
    }
}

// ----- model → mt_bytecode --------------------------------------------------------------

/// The most bytes that a model written out may take beyond those that it takes itself.
const MOST_SHARED: u64 = 32 << 20;

/// What an element of an object takes written out, with a small text or number that it refers to.
const ELEMENT: u64 = 64;

/// Refuses a model whose parts are shared so often that it is far larger written out
/// ([`MOST_SHARED`]). Each object is looked at once, whatever holds it: its size is that of its
/// elements and of what they refer to.
fn check_shared(interp: &Interpreter, heap: &Heap, model: Oop) -> Converted<()> {
    // What is no value, `true` for one, has no parts here.
    let holds_parts = |oop: Oop| heap.format(oop).holds_oops() && heap.tag(oop) == Tag::VALUE;
    let own = |oop: Oop| {
        let bytes = match heap.format(oop) {
            Format::Bytes => heap.len(oop) as u64,
            Format::Words => 8 * heap.len(oop) as u64,
            _ if holds_parts(oop) => return ELEMENT * heap.len(oop) as u64,
            _ => 0,
        };
        // The Symbols of a method, which every model shares, count with what refers to them.
        if bytes <= ELEMENT { 0 } else { bytes }
    };
    // The size of each object written out; `None` while its elements are being looked at.
    let mut sizes: HashMap<Oop, Option<u64>> = HashMap::from([(model, None)]);
    let mut once = own(model);
    let mut open = vec![(model, 0, once)];
    let mut written_out = 0;
    while let Some((object, next, size)) = open.last_mut() {
        if *next == heap.len(*object) {
            written_out = *size;
            sizes.insert(*object, Some(written_out));
            open.pop();
            if let Some((_, _, outer)) = open.last_mut() {
                *outer = outer.saturating_add(written_out);
            }
            continue;
        }
        let part = heap.slot(*object, *next);
        *next += 1;
        if !part.is_reference() || is_nil(interp, part) {
            continue;
        }
        match sizes.entry(part) {
            Entry::Occupied(known) => {
                let known = known.get().ok_or("a part of the model holds itself")?;
                *size = size.saturating_add(known);
            }
            Entry::Vacant(new) => {
                let own = own(part);
                once += own;
                if holds_parts(part) {
                    new.insert(None);
                    open.push((part, 0, own));
                } else {
                    new.insert(Some(own));
                    *size = size.saturating_add(own);
                }
            }
        }
    }
    if written_out - once > MOST_SHARED {
        return Err(format!(
            "the parts of the model are shared too often: written out, they take more than {} MiB \
             beyond the model itself",
            MOST_SHARED >> 20
        ));
    }
    Ok(())
}

/// The instance variable names of a class, whole chain, root first.
fn field_names(interp: &Interpreter, heap: &Heap, class: Oop) -> Vec<String> {
    let mut chain = Vec::new();
    let mut current = class;
    while current.is_reference()
        && !is_nil(interp, current)
        && heap.len(current) >= class_object::SLOT_COUNT
        && !chain.contains(&current)
    {
        chain.push(current);
        current = heap.slot(current, class_object::SUPERCLASS);
    }
    let mut names = Vec::new();
    for c in chain.iter().rev() {
        let array = heap.slot(*c, class_object::INSTANCE_VARIABLE_NAMES);
        if array.is_reference() && heap.format(array).holds_oops() {
            for i in 0..heap.len(array) {
                let name = heap.slot(array, i);
                if let Ok(name) = rt_bytes(heap, name) {
                    names.push(String::from_utf8_lossy(name).into_owned());
                }
            }
        }
    }
    names
}

/// One model class of `Kernel-Compiler`: its class object and the slot of each field.
struct ModelClass {
    class: Oop,
    fields: Vec<String>,
}

impl ModelClass {
    fn resolve(interp: &Interpreter, heap: &Heap, name: &str) -> Converted<ModelClass> {
        let class = interp
            .global_class_object(heap, name)
            .ok_or_else(|| format!("the image has no class {name}"))?;
        Ok(ModelClass {
            class,
            fields: field_names(interp, heap, class),
        })
    }

    fn is(&self, interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
        oop.is_reference() && interp.class_of(heap, oop).is_ok_and(|c| c == self.class)
    }

    /// The field `name` of `object`, an instance of the class.
    fn field(&self, heap: &Heap, object: Oop, name: &str) -> Converted<Oop> {
        let index = self
            .fields
            .iter()
            .position(|f| f == name)
            .ok_or_else(|| format!("the model class has no field {name}"))?;
        if index >= heap.len(object) {
            return Err(format!("the model has no slot for {name}"));
        }
        Ok(heap.slot(object, index))
    }
}

/// The seven model classes, and `CapturePlan`, the value of a capture-plan literal (ADR-022 J
/// row 3), when the image has it.
struct ModelClasses {
    method: ModelClass,
    block: ModelClass,
    manifest: ModelClass,
    temp: ModelClass,
    pragma: ModelClass,
    primitive: ModelClass,
    binding: ModelClass,
    plan: Option<ModelClass>,
}

impl ModelClasses {
    fn resolve(interp: &Interpreter, heap: &Heap) -> Converted<ModelClasses> {
        Ok(ModelClasses {
            method: ModelClass::resolve(interp, heap, "MethodModel")?,
            block: ModelClass::resolve(interp, heap, "BlockModel")?,
            manifest: ModelClass::resolve(interp, heap, "ManifestModel")?,
            temp: ModelClass::resolve(interp, heap, "TempDecl")?,
            pragma: ModelClass::resolve(interp, heap, "PragmaModel")?,
            primitive: ModelClass::resolve(interp, heap, "PrimitiveModel")?,
            binding: ModelClass::resolve(interp, heap, "BindingReference")?,
            plan: ModelClass::resolve(interp, heap, "CapturePlan").ok(),
        })
    }
}

/// Refuses a pointer object that is not a completed value: the model is a value and holds
/// values (B.5), so nothing but immediates, `nil`, `true`, `false` and `Tag::VALUE` objects is
/// read.
fn value(interp: &Interpreter, heap: &Heap, oop: Oop, what: &str) -> Converted<Oop> {
    if oop.is_reference()
        && !is_nil(interp, oop)
        && oop != interp.true_object
        && oop != interp.false_object
        && heap.tag(oop) != Tag::VALUE
    {
        return Err(format!("{what} of the model is not a value"));
    }
    Ok(oop)
}

fn small(interp: &Interpreter, heap: &Heap, oop: Oop, what: &str) -> Converted<u16> {
    let _ = (interp, heap);
    let value = oop
        .small_integer_value()
        .ok_or_else(|| format!("{what} is not a SmallInteger"))?;
    u16_of(value, what)
}

fn symbol(interp: &Interpreter, heap: &Heap, oop: Oop, what: &str) -> Converted<String> {
    if !interp.is_instance_of_well_known(heap, oop, well_known_classes::SYMBOL) {
        return Err(format!("{what} is not a Symbol"));
    }
    Ok(String::from_utf8_lossy(rt_bytes(heap, oop).map_err(layout)?).into_owned())
}

/// The characters, beside white space and control characters, that end a name in the text of a method
/// or begin something else there.
const NO_PART_OF_A_NAME: &str = "();'<>";

/// The Symbol `oop` as a name that the code keeps and [`mt_bytecode::disassemble_method`] writes as
/// it is, without quotes.
///
/// A name from source is an identifier, and one that the compiler makes, such as `limit#1`, has a `#`
/// besides; a model made by hand may hold anything. So a name that is empty or has one of `refused` is
/// an error: two methods with other code could have one text, and TESSERA names code by its text. The
/// method's own selector and class are not asked, for TESSERA's name has them beside the text. Nor is
/// an image that is loaded: every command refuses one of another format or runtime layout, and the
/// names in the others' methods came from a compiler or through this assembly.
fn plain_name(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
    what: &str,
    refused: &str,
) -> Converted<String> {
    let name = symbol(interp, heap, oop, what)?;
    let ends = |c: char| c.is_whitespace() || c.is_control() || refused.contains(c);
    if name.is_empty() || name.contains(ends) {
        return Err(format!(
            "{what} is empty or has white space, a control character or one of {refused}"
        ));
    }
    Ok(name)
}

fn value_elements(interp: &Interpreter, heap: &Heap, oop: Oop, what: &str) -> Converted<Vec<Oop>> {
    value(interp, heap, oop, what)?;
    if !interp.is_array(heap, oop) {
        return Err(format!("{what} is not an Array"));
    }
    elements(heap, oop, what)
}

/// A `MethodModel` value as the `CompiledMethod` the Rust compiler would have produced.
pub(crate) fn method_from_model(
    interp: &Interpreter,
    heap: &Heap,
    model: Oop,
) -> Converted<CompiledMethod> {
    let classes = ModelClasses::resolve(interp, heap)?;
    if !classes.method.is(interp, heap, model) {
        return Err("the receiver is not a MethodModel".to_string());
    }
    value(interp, heap, model, "the method model")?;
    check_shared(interp, heap, model)?;
    let m = &classes.method;
    let selector = symbol(
        interp,
        heap,
        m.field(heap, model, "selector")?,
        "the selector",
    )?;
    let class_name = symbol(
        interp,
        heap,
        m.field(heap, model, "className")?,
        "the class name",
    )?;
    let num_args = small(interp, heap, m.field(heap, model, "numArgs")?, "numArgs")?;
    let num_temps = small(interp, heap, m.field(heap, model, "numTemps")?, "numTemps")?;
    let max_stack = small(interp, heap, m.field(heap, model, "maxStack")?, "maxStack")?;
    let temps = temps_from_model(interp, heap, &classes, m.field(heap, model, "temps")?)?;
    let literals = value_elements(
        interp,
        heap,
        m.field(heap, model, "literals")?,
        "the literals",
    )?
    .into_iter()
    .map(|l| literal_from_model(interp, heap, &classes, l))
    .collect::<Converted<Vec<Literal>>>()?;
    let bytecodes = bytes_from_model(interp, heap, m.field(heap, model, "bytecodes")?)?;
    let primitive = m.field(heap, model, "primitive")?;
    let primitive = if is_nil(interp, primitive) {
        None
    } else {
        Some(primitive_from_model(interp, heap, &classes, primitive)?)
    };
    let pragmas = value_elements(
        interp,
        heap,
        m.field(heap, model, "pragmas")?,
        "the pragmas",
    )?
    .into_iter()
    .map(|p| pragma_from_model(interp, heap, &classes, p))
    .collect::<Converted<Vec<PragmaDecl>>>()?;
    let source_span = span_from_model(
        m.field(heap, model, "sourceStart")?,
        m.field(heap, model, "sourceEnd")?,
    );
    Ok(CompiledMethod {
        selector,
        class_name,
        num_args,
        num_temps,
        max_stack,
        temps,
        literals,
        bytecodes,
        primitive,
        pragmas,
        source_span,
    })
}

fn span_from_model(start: Oop, end: Oop) -> SourceSpan {
    let position = |oop: Oop| {
        oop.small_integer_value()
            .and_then(|v| usize::try_from(v).ok())
            .unwrap_or_default()
    };
    SourceSpan::new(position(start), position(end))
}

fn bytes_from_model(interp: &Interpreter, heap: &Heap, oop: Oop) -> Converted<Vec<u8>> {
    value(interp, heap, oop, "the bytecodes")?;
    if !interp.is_instance_of_well_known(heap, oop, well_known_classes::BYTE_ARRAY) {
        return Err("the bytecodes are not a ByteArray".to_string());
    }
    Ok(rt_bytes(heap, oop).map_err(layout)?.to_vec())
}

fn temps_from_model(
    interp: &Interpreter,
    heap: &Heap,
    classes: &ModelClasses,
    temps: Oop,
) -> Converted<Vec<TempDecl>> {
    let mut out = Vec::new();
    for decl in value_elements(interp, heap, temps, "the temps")? {
        if !classes.temp.is(interp, heap, decl) {
            return Err("a temps entry is not a TempDecl".to_string());
        }
        value(interp, heap, decl, "a TempDecl")?;
        let name = plain_name(
            interp,
            heap,
            classes.temp.field(heap, decl, "name")?,
            "a temporary's name",
            NO_PART_OF_A_NAME,
        )?;
        let kind = symbol(
            interp,
            heap,
            classes.temp.field(heap, decl, "kind")?,
            "a temporary's kind",
        )?;
        out.push(TempDecl::new(name, temp_kind(&kind)?));
    }
    Ok(out)
}

fn primitive_from_model(
    interp: &Interpreter,
    heap: &Heap,
    classes: &ModelClasses,
    model: Oop,
) -> Converted<PrimitiveDecl> {
    let p = &classes.primitive;
    if !p.is(interp, heap, model) {
        return Err("the primitive is not a PrimitiveModel".to_string());
    }
    value(interp, heap, model, "the primitive model")?;
    let name = plain_name(
        interp,
        heap,
        p.field(heap, model, "name")?,
        "the primitive name",
        NO_PART_OF_A_NAME,
    )?;
    let module = p.field(heap, model, "module")?;
    let module = if is_nil(interp, module) {
        None
    } else {
        Some(plain_name(
            interp,
            heap,
            module,
            "the primitive module",
            NO_PART_OF_A_NAME,
        )?)
    };
    let effect = symbol(
        interp,
        heap,
        p.field(heap, model, "effect")?,
        "the effect category",
    )?;
    let effect = EffectCategory::from_symbol(&effect)
        .ok_or_else(|| format!("unknown effect category #{effect}"))?;
    let error = p.field(heap, model, "errorVariable")?;
    let error_variable = if is_nil(interp, error) {
        None
    } else {
        Some(plain_name(
            interp,
            heap,
            error,
            "the error variable",
            NO_PART_OF_A_NAME,
        )?)
    };
    Ok(PrimitiveDecl {
        name,
        module,
        effect,
        error_variable,
    })
}

fn pragma_from_model(
    interp: &Interpreter,
    heap: &Heap,
    classes: &ModelClasses,
    model: Oop,
) -> Converted<PragmaDecl> {
    let p = &classes.pragma;
    if !p.is(interp, heap, model) {
        return Err("a pragma is not a PragmaModel".to_string());
    }
    value(interp, heap, model, "a pragma model")?;
    // A binary one may be `<` or `>=`. It stands right behind the bracket that opens the pragma, and a
    // space ends it, or the bracket with which the line ends.
    let selector = plain_name(
        interp,
        heap,
        p.field(heap, model, "selector")?,
        "a pragma selector",
        "();'",
    )?;
    let arguments = value_elements(
        interp,
        heap,
        p.field(heap, model, "arguments")?,
        "a pragma's arguments",
    )?
    .into_iter()
    .map(|a| literal_from_model(interp, heap, classes, a))
    .collect::<Converted<Vec<Literal>>>()?;
    Ok(PragmaDecl {
        selector,
        arguments,
    })
}

/// The parts of a `BlockModel` that come before its literals, and those.
fn open_block_from_model(
    interp: &Interpreter,
    heap: &Heap,
    classes: &ModelClasses,
    model: Oop,
) -> Converted<Read> {
    let b = &classes.block;
    value(interp, heap, model, "a block model")?;
    let num_args = small(
        interp,
        heap,
        b.field(heap, model, "numArgs")?,
        "a block's numArgs",
    )?;
    let num_temps = small(
        interp,
        heap,
        b.field(heap, model, "numTemps")?,
        "a block's numTemps",
    )?;
    let max_stack = small(
        interp,
        heap,
        b.field(heap, model, "maxStack")?,
        "a block's maxStack",
    )?;
    let temps = temps_from_model(interp, heap, classes, b.field(heap, model, "temps")?)?;
    let literals = value_elements(
        interp,
        heap,
        b.field(heap, model, "literals")?,
        "a block's literals",
    )?
    .into_iter()
    .map(|literal| (literal, false))
    .collect();
    let block = CompiledBlock {
        num_args,
        num_temps,
        max_stack,
        temps,
        literals: Vec::new(),
        bytecodes: Vec::new(),
        manifest: CaptureManifest::default(),
        contains_lexical_nlr: false,
        home_depth: 0,
        source_span: SourceSpan::default(),
    };
    Ok(Read::Block(block, literals))
}

/// The parts of a `BlockModel` that come after its literals.
fn close_block_from_model(
    interp: &Interpreter,
    heap: &Heap,
    classes: &ModelClasses,
    block: &mut CompiledBlock,
    model: Oop,
) -> Converted<()> {
    let b = &classes.block;
    block.bytecodes = bytes_from_model(interp, heap, b.field(heap, model, "bytecodes")?)?;
    block.manifest = manifest_from_model(interp, heap, classes, b.field(heap, model, "manifest")?)?;
    block.contains_lexical_nlr = b.field(heap, model, "hasNonLocalReturn")? == interp.true_object;
    block.home_depth = small(
        interp,
        heap,
        b.field(heap, model, "homeDepth")?,
        "a block's homeDepth",
    )?;
    block.source_span = span_from_model(
        b.field(heap, model, "sourceStart")?,
        b.field(heap, model, "sourceEnd")?,
    );
    Ok(())
}

fn manifest_from_model(
    interp: &Interpreter,
    heap: &Heap,
    classes: &ModelClasses,
    model: Oop,
) -> Converted<CaptureManifest> {
    let m = &classes.manifest;
    if !m.is(interp, heap, model) {
        return Err("a block's manifest is not a ManifestModel".to_string());
    }
    value(interp, heap, model, "a manifest model")?;
    let mut entries = Vec::new();
    for entry in value_elements(
        interp,
        heap,
        m.field(heap, model, "entries")?,
        "the manifest entries",
    )? {
        let parts = value_elements(interp, heap, entry, "a manifest entry")?;
        if parts.len() != 4 {
            return Err("a manifest entry is not { name. kind. level. index }".to_string());
        }
        let name = plain_name(
            interp,
            heap,
            parts[0],
            "a capture's name",
            NO_PART_OF_A_NAME,
        )?;
        let kind = capture_kind(&symbol(interp, heap, parts[1], "a capture's kind")?)?;
        let scope_level = small(interp, heap, parts[2], "a capture's level")?;
        let index = small(interp, heap, parts[3], "a capture's index")?;
        entries.push(CaptureEntry {
            name,
            kind,
            scope_level,
            index,
        });
    }
    let home_descriptor = HomeDescriptor {
        class_name: symbol(
            interp,
            heap,
            m.field(heap, model, "homeClassName")?,
            "the home class",
        )?,
        selector: symbol(
            interp,
            heap,
            m.field(heap, model, "homeSelector")?,
            "the home selector",
        )?,
        depth: small(
            interp,
            heap,
            m.field(heap, model, "homeDepth")?,
            "the home depth",
        )?,
        has_non_local_return: m.field(heap, model, "hasNonLocalReturn")? == interp.true_object,
    };
    Ok(CaptureManifest {
        entries,
        home_descriptor,
    })
}

/// A literal of a model's frame as a model literal: immediates and the well-known values as
/// themselves, a read-only Array recursively, a `BindingReference` as a binding, a `BlockModel`
/// as a nested block.
fn literal_from_model(
    interp: &Interpreter,
    heap: &Heap,
    classes: &ModelClasses,
    oop: Oop,
) -> Converted<Literal> {
    read_nested(
        oop,
        false,
        |oop, _| read_from_model(interp, heap, classes, oop),
        |block, model| close_block_from_model(interp, heap, classes, block, model),
    )
}

/// One object of a model's frame, without what nests in it.
fn read_from_model(
    interp: &Interpreter,
    heap: &Heap,
    classes: &ModelClasses,
    oop: Oop,
) -> Converted<Read> {
    if oop.is_reference() {
        if classes.block.is(interp, heap, oop) {
            value(interp, heap, oop, "a literal")?;
            return open_block_from_model(interp, heap, classes, oop);
        }
        if interp.is_instance_of_well_known(heap, oop, well_known_classes::LITERAL_ARRAY) {
            value(interp, heap, oop, "a literal")?;
            return elements(heap, oop, "a literal array").map(Read::Array);
        }
    }
    flat_from_model(interp, heap, classes, oop).map(Read::Flat)
}

/// A literal in which none nests.
fn flat_from_model(
    interp: &Interpreter,
    heap: &Heap,
    classes: &ModelClasses,
    oop: Oop,
) -> Converted<Literal> {
    if let Some(v) = oop.small_integer_value() {
        return Ok(Literal::Integer {
            text: v.to_string(),
            value: Some(v),
        });
    }
    if let Some(c) = oop.character_value().and_then(char::from_u32) {
        return Ok(Literal::Character(c));
    }
    if is_nil(interp, oop) {
        return Ok(Literal::Nil);
    }
    if oop == interp.true_object {
        return Ok(Literal::True);
    }
    if oop == interp.false_object {
        return Ok(Literal::False);
    }
    if !oop.is_reference() {
        return Err("an unexpected immediate literal".to_string());
    }
    value(interp, heap, oop, "a literal")?;
    if classes.binding.is(interp, heap, oop) {
        let b = &classes.binding;
        let name = plain_name(
            interp,
            heap,
            b.field(heap, oop, "name")?,
            "a binding's name",
            NO_PART_OF_A_NAME,
        )?;
        let class_name = b.field(heap, oop, "className")?;
        return Ok(if is_nil(interp, class_name) {
            Literal::Global(name)
        } else {
            Literal::ClassVariable {
                class_name: plain_name(
                    interp,
                    heap,
                    class_name,
                    "a binding's class",
                    NO_PART_OF_A_NAME,
                )?,
                name,
            }
        });
    }
    let known = |position: usize| interp.is_instance_of_well_known(heap, oop, position);
    if known(well_known_classes::SYMBOL) {
        return Ok(Literal::Symbol(symbol(interp, heap, oop, "a symbol")?));
    }
    if known(well_known_classes::STRING) {
        return Ok(Literal::String(
            String::from_utf8_lossy(rt_bytes(heap, oop).map_err(layout)?).into_owned(),
        ));
    }
    if known(well_known_classes::BYTE_ARRAY) {
        return Ok(Literal::ByteArray(
            rt_bytes(heap, oop).map_err(layout)?.to_vec(),
        ));
    }
    if known(well_known_classes::FLOAT) && heap.format(oop) == Format::Words && heap.len(oop) > 0 {
        let value = f64::from_bits(heap.word(oop, 0));
        return Ok(Literal::Float {
            text: format!("{value:?}"),
            value,
        });
    }
    if known(well_known_classes::LARGE_INTEGER) && heap.format(oop) == Format::Bytes {
        return Ok(large_integer_literal(rt_bytes(heap, oop).map_err(layout)?));
    }
    if let Some(plan) = &classes.plan
        && plan.is(interp, heap, oop)
    {
        return plan_literal(interp, heap, plan, oop);
    }
    if let Some(literal) = scaled_decimal_literal(interp, heap, oop) {
        return literal;
    }
    Err(format!(
        "an unexpected literal in the model: a {}",
        interp.class_name_of(heap, oop)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_integers_print_in_decimal() {
        // 2^64 = 18446744073709551616: little-endian bytes with a zero sign byte.
        let mut bytes = vec![0u8; 8];
        bytes.push(1);
        bytes.push(0);
        assert_eq!(
            large_integer_text(&bytes),
            ("18446744073709551616".to_string(), None)
        );
        // -2^63 - 1 in two's complement.
        let bytes = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F, 0xFF];
        assert_eq!(
            large_integer_text(&bytes),
            ("-9223372036854775809".to_string(), None)
        );
        assert_eq!(large_integer_text(&[0x7B]), ("123".to_string(), Some(123)));
        assert_eq!(large_integer_text(&[]), ("0".to_string(), Some(0)));
    }

    #[test]
    fn a_models_large_integers_are_read_back_as_they_are() {
        let longest: Vec<u8> = (0..=255).cycle().take(100_001).chain([0x7F]).collect();
        for bytes in [
            &[0, 0, 0, 0, 0, 0, 0, 0x80, 0][..],
            &[0, 0, 0, 0, 0, 0, 0, 0, 1],
            &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F, 0xFF],
            &[1, 0, 0, 0, 0, 0, 0, 0, 0x80],
            &longest,
        ] {
            let literal = large_integer_literal(bytes);
            let Literal::Integer { text, value: None } = &literal else {
                panic!("{literal} fits no i64");
            };
            let read = mt_boot::bigint::BigInt::parse_literal(text).expect(text);
            assert_eq!(read.to_twos_complement_le(), bytes);
        }
        let small = large_integer_literal(&[0x7B]);
        assert!(matches!(
            small,
            Literal::Integer {
                value: Some(123),
                ..
            }
        ));
    }

    #[test]
    fn binding_indices_come_from_the_global_instructions() {
        let mut code = Vec::new();
        Instruction::PushGlobal(2).encode(&mut code);
        Instruction::PushLiteral(1).encode(&mut code);
        Instruction::PopStoreGlobal(300).encode(&mut code);
        Instruction::ReturnMethod.encode(&mut code);
        assert_eq!(
            binding_literal_indices(&code),
            BTreeSet::from([2u16, 300u16])
        );
        assert_eq!(temp_kind("binding"), Ok(TempKind::Binding));
        assert!(temp_kind("cell").is_err());
        assert_eq!(capture_kind("self"), Ok(CaptureKind::SelfReference));
        assert!(capture_kind("outer").is_err());
        let mut entries = vec![
            CaptureEntry::self_reference(),
            CaptureEntry {
                name: "b".into(),
                kind: CaptureKind::MutableCell,
                scope_level: 2,
                index: 0,
            },
            CaptureEntry {
                name: "a".into(),
                kind: CaptureKind::ImmutableBinding,
                scope_level: 1,
                index: 3,
            },
        ];
        sort_entries(&mut entries);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "self"]);
    }
}
