//! The class-side forms `local`, `dynamic` and `once` (ADR-021 F.1, §4.9.1; slice WS-B7.1): the
//! shortcut — a class-side name declared with a form, read and stored as a plain variable — and
//! the standard form — the same name a constant binding holding the facility, read `value` and
//! stored `value:` — compile to the same bytecode, literals, temporaries and stack depth, for
//! class variables and class-side instance variables alike. The one exception is the generated
//! class-side `initializeDeclaredBindings`, whose stores bind the facilities themselves; a store
//! into a `dynamic` binding is a compile error naming the form.

use mt_compiler::{
    ClassContext, ClassSideForm, ClassVariable, CompileError, CompiledMethod, GlobalNames,
    PolicyRule, compile_doit_source, compile_method_source,
};

fn globals() -> GlobalNames {
    GlobalNames::new([
        "Array",
        "Dictionary",
        "DynamicBinding",
        "OrderedCollection",
        "ProcessLocal",
        "Smalltalk",
        "WriteOnce",
    ])
}

/// A `Registry` context whose class variables carry the forms (the shortcut) or none (the
/// standard form, where the same names are constants holding the facilities).
fn context(is_meta: bool, with_forms: bool) -> ClassContext {
    let form = |declared: ClassSideForm| {
        if with_forms {
            declared
        } else {
            ClassSideForm::Constant
        }
    };
    let mut class = ClassContext::new("Registry", &[], &[], is_meta);
    if is_meta {
        // The metaclass's own slots after the sixteen runtime slots of a class object.
        class.instance_variables = (0..16)
            .map(|i| format!("<slot{i}>"))
            .chain(["tally".to_string(), "limit".to_string()])
            .collect();
        if with_forms {
            class
                .slot_forms
                .insert("tally".to_string(), ClassSideForm::Local);
        }
    } else {
        class.instance_variables = vec!["entries".to_string()];
    }
    for (name, declared) in [
        ("Cache", ClassSideForm::Local),
        ("Current", ClassSideForm::Dynamic),
        ("Default", ClassSideForm::Once),
        ("Limit", ClassSideForm::Constant),
        ("Hits", ClassSideForm::Var),
    ] {
        class.class_variables.push(ClassVariable {
            name: name.to_string(),
            declaring_class: "Registry".to_string(),
            form: form(declared),
        });
    }
    class
}

fn compile(source: &str, class: &ClassContext) -> CompiledMethod {
    compile_method_source(source, class, &globals())
        .unwrap_or_else(|e| panic!("{source}: {}", e.describe(source)))
}

/// Everything of a compiled method but the source spans (the texts differ in length): the
/// header, the temps, the literals with nested blocks rendered without their spans, the
/// primitive, the pragmas and the disassembly of every code body.
fn shape(method: &CompiledMethod) -> String {
    format!(
        "{} {} {} {:?} {} {:?} {:?}\n{}",
        method.num_args,
        method.num_temps,
        method.max_stack,
        method.temps,
        literals_shape(&method.literals),
        method.primitive,
        method.pragmas,
        mt_compiler::disassemble_method(method)
    )
}

fn literals_shape(literals: &[mt_bytecode::Literal]) -> String {
    literals
        .iter()
        .map(|literal| match literal {
            mt_bytecode::Literal::Block(block) => format!(
                "block({} {} {} {:?} {} {:?} {:?})",
                block.num_args,
                block.num_temps,
                block.max_stack,
                block.temps,
                literals_shape(&block.literals),
                block.bytecodes,
                block.manifest
            ),
            other => format!("{other:?}"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn assert_alike(is_meta: bool, shortcut: &str, standard: &str) {
    let with = compile(shortcut, &context(is_meta, true));
    let without = compile(standard, &context(is_meta, false));
    assert_eq!(
        shape(&with),
        shape(&without),
        "shortcut {shortcut:?} and standard form {standard:?} differ:\n{}\n---\n{}",
        shape(&with),
        shape(&without)
    );
    assert_eq!(with.bytecodes, without.bytecodes);
    assert_eq!(
        literals_shape(&with.literals),
        literals_shape(&without.literals)
    );
}

#[test]
fn a_local_class_variable_reads_and_stores_through_its_facility() {
    // F.1: `Cache at: key` is `Cache value at: key`; `Cache := aDictionary` is
    // `Cache value: aDictionary`, in statement and in value position, instance and class side.
    assert_alike(
        false,
        "at: key ^ Cache at: key",
        "at: key ^ Cache value at: key",
    );
    assert_alike(
        false,
        "reset Cache := Dictionary new. ^ self",
        "reset Cache value: Dictionary new. ^ self",
    );
    assert_alike(
        false,
        "reset ^ Cache := Dictionary new",
        "reset ^ Cache value: Dictionary new",
    );
    assert_alike(
        true,
        "fill | d | d := Cache := Dictionary new. d at: #k put: 1. ^ Cache",
        "fill | d | d := Cache value: Dictionary new. d at: #k put: 1. ^ Cache value",
    );
    assert_alike(
        false,
        "inBlock ^ [ :k | Cache at: k ]",
        "inBlock ^ [ :k | Cache value at: k ]",
    );
}

#[test]
fn a_dynamic_class_variable_reads_through_its_facility_and_refuses_a_store() {
    assert_alike(false, "current ^ Current", "current ^ Current value");
    // `value:during:` binds an extent of the facility itself (F.1: unchanged), alone and in a
    // cascade of extents; any other message goes to the value.
    assert_alike(
        true,
        "during: aBlock ^ Current value: 3 during: aBlock",
        "during: aBlock ^ Current value: 3 during: aBlock",
    );
    assert_alike(
        false,
        "twice: aBlock Current value: 1 during: aBlock; value: 2 during: aBlock",
        "twice: aBlock Current value: 1 during: aBlock; value: 2 during: aBlock",
    );
    assert_alike(false, "size ^ Current size", "size ^ Current value size");
    assert_alike(
        false,
        "mixed ^ Current size; value: 1 during: [ ]",
        "mixed ^ Current value size; value: 1 during: [ ]",
    );
    // A `local` or `once` name is always its value: the shortcut hides the facility.
    assert_alike(
        false,
        "localExtent: aBlock ^ Cache value: 3 during: aBlock",
        "localExtent: aBlock ^ Cache value value: 3 during: aBlock",
    );
    let error = compile_method_source("set Current := 3", &context(false, true), &globals())
        .expect_err("a store into a dynamic binding is refused");
    assert_eq!(
        error.kind,
        mt_compiler::CompileErrorKind::Policy(PolicyRule::StoreIntoDynamicBinding)
    );
    assert!(error.message.contains("dynamic"), "{error}");
    assert!(
        error.message.contains("Current value: x during: [ ... ]"),
        "{error}"
    );
    assert_eq!(error.span.slice("set Current := 3"), "Current");
    // The same from a doit compiled in the class's scope (`Compiler evaluate:for:`,
    // `classVarNamed:put:`): reflection respects the form.
    let doit: Result<CompiledMethod, CompileError> =
        compile_doit_source("Current := 3", &context(false, true), &globals());
    assert!(doit.is_err());
    let doit = compile_doit_source("Current", &context(false, true), &globals()).unwrap();
    let standard =
        compile_doit_source("Current value", &context(false, false), &globals()).unwrap();
    assert_eq!(doit.bytecodes, standard.bytecodes);
}

#[test]
fn a_once_class_variable_reads_and_stores_through_write_once() {
    assert_alike(true, "default ^ Default", "default ^ Default value");
    assert_alike(
        true,
        "default: anObject Default := anObject",
        "default: anObject Default value: anObject",
    );
    assert_alike(
        false,
        "useDefault ^ Default foo: (Default := self)",
        "useDefault ^ Default value foo: (Default value: self)",
    );
}

#[test]
fn constants_and_var_cells_are_unchanged() {
    for source in [
        "limit ^ Limit",
        "hit Hits := Hits + 1. ^ Hits",
        "both ^ Limit -> Hits",
    ] {
        assert_alike(false, source, source);
    }
}

#[test]
fn a_local_class_side_instance_variable_reads_and_stores_through_its_facility() {
    assert_alike(true, "tally ^ tally", "tally ^ tally value");
    assert_alike(true, "tally: n tally := n", "tally: n tally value: n");
    assert_alike(true, "limit ^ limit", "limit ^ limit");
    // Only the class side knows the slot: the instance side has no such variable.
    let error = compile_method_source("tally ^ tally", &context(false, true), &globals())
        .expect_err("undeclared on the instance side");
    assert_eq!(
        error.kind,
        mt_compiler::CompileErrorKind::UndeclaredVariable
    );
}

#[test]
fn initialize_declared_bindings_binds_the_facilities_themselves() {
    // The generated class-side method stores the facility into the binding: no desugaring
    // there, whatever the forms say — compiled with the forms, it equals the plain store.
    let source = "initializeDeclaredBindings Cache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable. Current := DynamicBinding default: nil. Default := WriteOnce rule: [ self new ] asSafeCallable. tally := ProcessLocal default: nil";
    assert_alike(true, source, source);
    let with = compile(source, &context(true, true));
    let text = mt_compiler::disassemble_method(&with);
    assert!(text.contains("popStoreGlobal"), "{text}");
    assert!(!text.contains("value:"), "{text}");
    // In a rule a name means what it means in any method (§4.9.3, §4.9.4): its own store and a read of another.
    assert_alike(
        true,
        "initializeDeclaredBindings Default := WriteOnce rule: [ Default := Cache. Current ] asSafeCallable",
        "initializeDeclaredBindings Default := WriteOnce rule: [ Default value: Cache value. Current value ] asSafeCallable",
    );
    // Any other selector, and the instance side, desugar.
    let other = compile(
        "initializeOthers Cache := ProcessLocal fresh: [ Dictionary new ]",
        &context(true, true),
    );
    assert!(mt_compiler::disassemble_method(&other).contains("value:"));
    let instance_side = compile(
        "initializeDeclaredBindings Cache := Dictionary new",
        &context(false, true),
    );
    assert!(mt_compiler::disassemble_method(&instance_side).contains("value:"));
}

#[test]
fn the_forms_name_their_symbols() {
    assert_eq!(ClassSideForm::Var.symbol(), "var");
    assert_eq!(ClassSideForm::Local.symbol(), "local");
    assert_eq!(ClassSideForm::Dynamic.symbol(), "dynamic");
    assert_eq!(ClassSideForm::Once.symbol(), "once");
    assert_eq!(ClassSideForm::Constant.marker(), None);
    assert_eq!(ClassSideForm::Local.marker(), Some("local"));
    assert!(ClassSideForm::Local.has_facility());
    assert!(ClassSideForm::Once.has_facility());
    assert!(!ClassSideForm::Var.has_facility());
    assert!(!ClassSideForm::Constant.has_facility());
    assert_eq!(
        ClassSideForm::from_marker("once"),
        Some(ClassSideForm::Once)
    );
    assert_eq!(ClassSideForm::from_marker("Once"), None);
}
