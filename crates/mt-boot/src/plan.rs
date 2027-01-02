//! The boot plan: class hierarchy, layouts and compiled methods of a dependency-ordered set
//! of Tonel packages, without any heap.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use mt_bytecode::{CompiledMethod, EffectCategory, Literal};
use mt_compiler::boundaries::{BoundaryContext, BoundaryTable, ReceiverKind, method_warnings};
use mt_compiler::{
    ClassContext, ClassVariable, CompileError, CompileErrorKind, CompileOptions,
    DECLARED_BINDINGS_SELECTOR, GlobalNames, compile_doit_source, compile_method_with,
};
use mt_syntax::tonel::{
    ClassDef, ClassKind, ClassSideForm, ClassSideList, ClassVariablesPolicy, DeclaredRule,
    EscapeSchema, ExportProjectionDecl, InstanceShape, MethodDef, TemporariesPolicy, TonelError,
    TonelPackage, WEAK_INSTANCE_VARIABLES_REFUSED, extension_package, read_corpus, read_roots,
    unsubclassable_message,
};
use mt_syntax::{Span, line_columns};

use mt_core::layout::class_object;
use mt_core::layout::exception_escape_schema::{ANSWER_KINDS, SUMMARY_ALTERNATIVES};

use crate::sha256::{Sha256, hex};

/// Knowledge the planner and the image builder cannot take from the sources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootOptions {
    /// Global names defined outside the corpus (besides class names and the packages'
    /// `#globals`).
    pub extra_globals: Vec<String>,
    /// The primitive table's effect categories, used when a `<primitive:>` pragma declares
    /// none and checked against those it declares (ADR-006 hook 9).
    pub primitive_effects: BTreeMap<String, EffectCategory>,
    /// The salt of semantic hashing (§1.7.5), written into the image header; it also seeds
    /// the identity-hash streams, so two builds with the same salt and ID key produce
    /// byte-identical images.
    pub hash_salt: u64,
    /// The key of the per-image object-ID bijection (ADR-001).
    pub id_key: u64,
    /// Whether every `CompiledMethod` keeps its source text (`SOURCE` slot); `false` for
    /// `manytalk build --no-sources`.
    pub include_sources: bool,
}

impl Default for BootOptions {
    /// No extra globals or primitive effects, the heap's default salt and ID key, sources
    /// included.
    fn default() -> Self {
        let heap = mt_heap::HeapConfig::default();
        Self {
            extra_globals: Vec::new(),
            primitive_effects: BTreeMap::new(),
            hash_salt: heap.hash_salt,
            id_key: heap.id_key,
            include_sources: true,
        }
    }
}

/// Names of the runtime slots every class and metaclass object starts with, in the order of
/// `mt_core::layout::class_object`. They are not identifiers, so no source can name them; the
/// planner puts them in front of the instance layouts of `Behavior`, `Class` and `Metaclass`
/// and of every class-side layout, so that a class-instance variable compiled as
/// `pushReceiverVariable i` addresses slot `i` of the class object.
pub const CLASS_OBJECT_SLOT_NAMES: [&str; class_object::SLOT_COUNT] = [
    "<superclass>",
    "<methodDictionary>",
    "<format>",
    "<name>",
    "<instanceVariableNames>",
    "<classVariables>",
    "<category>",
    "<comment>",
    "<thisClass>",
    "<classIndex>",
    "<kind>",
    "<descriptor>",
    "<subclasses>",
    "<package>",
    "<domain>",
    "<exportProjection>",
];

/// The classes whose instances are class or metaclass objects and therefore start with the
/// runtime slots.
const CLASS_LIKE: [&str; 3] = ["Behavior", "Class", "Metaclass"];

fn starts_with_runtime_slots(layout: &[String]) -> bool {
    layout.len() >= CLASS_OBJECT_SLOT_NAMES.len()
        && layout
            .iter()
            .zip(CLASS_OBJECT_SLOT_NAMES)
            .all(|(slot, name)| slot == name)
}

/// A class-side variable declared with a form (ADR-014 §2; ADR-021 F.1, §4.9.1): one
/// `{ name. form }` pair of the metaclass's declarations record (runtime layout version 8) and,
/// for `local`, `dynamic` and `once`, one binding of the generated class-side
/// `initializeDeclaredBindings` ([`PlannedClass::declarations`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedDeclaration {
    /// `#classVars` or `#classInstVars`.
    pub list: ClassSideList,
    /// The variable name.
    pub name: String,
    /// `var`, `local`, `dynamic` or `once` — never a constant, which has no entry.
    pub form: ClassSideForm,
    /// The declared rule of a `local`, `dynamic` or `once` binding, as written.
    pub rule: Option<DeclaredRule>,
}

/// A package manifest as the image carries it (ADR-021 C.1): the data of the `Package` value
/// the lowering binds, with every other manifest's, into `Smalltalk packages`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedPackage {
    /// `#name`.
    pub name: String,
    /// `#requires`, in manifest order.
    pub requires: Vec<String>,
    /// `#temporaries` (ADR-012 §6).
    pub temporaries: TemporariesPolicy,
    /// `#classVariables` (ADR-014 §6).
    pub class_variables: ClassVariablesPolicy,
    /// The package comment.
    pub comment: Option<String>,
}

/// Instance-variable layouts of a class and of its metaclass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClassLayout {
    /// Named slots of an instance, whole superclass chain, in layout order.
    pub instance: Vec<String>,
    /// Named slots of the class object itself: the runtime slots
    /// ([`CLASS_OBJECT_SLOT_NAMES`]), the instance variables of `Class` (when the corpus
    /// declares any) and the class-instance variables of the superclass chain.
    pub class_side: Vec<String>,
}

/// A class of the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct PlannedClass {
    /// The class name.
    pub name: String,
    /// The superclass, `None` for the root.
    pub superclass: Option<String>,
    /// Identity, value or abstract value class.
    pub kind: ClassKind,
    /// The instance shape.
    pub shape: InstanceShape,
    /// The defining package.
    pub package: String,
    /// `#category`
    pub category: Option<String>,
    /// The class comment.
    pub comment: Option<String>,
    /// Layouts along the superclass chain.
    pub layout: ClassLayout,
    /// The slots this class adds (instance variables or value fields).
    pub own_slots: Vec<String>,
    /// Class variables this class declares.
    pub class_vars: Vec<String>,
    /// Class-instance variables this class declares.
    pub class_inst_vars: Vec<String>,
    /// The class-side variables this class declares with a form (ADR-014 §2; ADR-021 F.1),
    /// class variables first, in header order: `var` — a mutable binding that sealing leaves
    /// alone; under the package policy `#classVariables : #classic` every class-side variable of
    /// the class without a form (ADR-014 §6) —, `local`, `dynamic` and `once` — constant bindings
    /// holding a facility, bound by the generated class-side `initializeDeclaredBindings`
    /// (`Planner::generate_declared_bindings`). The image keeps them as the class side's
    /// declarations record (`mt_core::layout::class_object::CLASS_SIDE_DECLARATIONS` of the
    /// metaclass), one `{ name. form }` pair each (runtime layout version 8); a constant has no
    /// entry.
    pub declarations: Vec<PlannedDeclaration>,
    /// The fields a value class declares (`#fields`), without the inherited ones, which
    /// [`PlannedClass::layout`] has before them.
    pub fields: Vec<String>,
    /// The equality key (§1.7.1): the header's `#equalityKey`, which may name inherited fields, or
    /// every representation field in declaration order, the inherited ones first. Empty for an
    /// identity class.
    pub equality_key: Vec<String>,
    /// The constraints of the representation fields, those of the inherited fields first, as the
    /// superclasses' headers declare them: a field keeps its constraint in a subclass.
    pub constraints: Vec<(String, String)>,
    /// The privileged equality domain (`#domain`) of a value class, whose descriptor the
    /// runtime provides (§1.8).
    pub domain: Option<String>,
    /// The escape schema of an exception class (§19.11.1).
    pub escape_schema: Option<EscapeSchema>,
    /// The class's declared export projection (ADR-016 §3), validated by the plan
    /// ([`crate::projection::validate_projection`]); a kernel collection or stream gets its
    /// built-in one from the lowering instead ([`crate::projection::KERNEL_PROJECTIONS`]).
    pub export_projection: Option<ExportProjectionDecl>,
    /// Distance from the root (0 for the root).
    pub depth: usize,
    /// The defining file.
    pub path: PathBuf,
}

impl PlannedClass {
    /// The names this class declares `var` (ADR-014 §2), in record order.
    pub fn var_declarations(&self) -> Vec<String> {
        self.declarations
            .iter()
            .filter(|d| d.form.is_var())
            .map(|d| d.name.clone())
            .collect()
    }
}

/// A compiled method of the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct PlannedMethod {
    /// The class the method is installed in.
    pub class_name: String,
    /// Whether it is installed in the metaclass.
    pub class_side: bool,
    /// The selector.
    pub selector: String,
    /// The method category.
    pub category: Option<String>,
    /// The package that defines the method (for extensions, not the class's package).
    pub package: String,
    /// Whether the method comes from an `.extension.st` file.
    pub extension: bool,
    /// The method source (`pattern body`).
    pub source: String,
    /// The defining file.
    pub path: PathBuf,
    /// The line of the pattern in the file.
    pub line: usize,
    /// The compiled method.
    pub method: CompiledMethod,
}

/// What kind of problem a [`BootError`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootErrorKind {
    /// A superclass that does not exist, a cycle, or an inherited name declared twice.
    Hierarchy,
    /// A class or method defined twice in the corpus.
    Duplicate,
    /// A value class's declaration that the runtime would reject: an `#equalityKey` entry that
    /// names no field of the class, its own or inherited (§1.7.1), or a constraint outside the
    /// vocabulary (§1.9.2).
    Value,
    /// An escape schema that names a field the class does not store, declares a runtime-handled
    /// field as payload, leaves a stored field unaccounted for or declares an unsupported
    /// representation kind (§19.11.1, §19.11.4, ADR-011 F.2).
    Schema,
    /// An export projection that is not complete and sound (ADR-016 §3): an unknown key, a
    /// field that is not an instance variable or is named twice, an unsupported kind, an
    /// unknown, repeated or out-of-range limit, or a declaration on a kernel class.
    Projection,
    /// A method that does not compile.
    Compile(CompileErrorKind),
    /// A method `=` or `hash` of a class of the value branch, or of `Object` above both branches
    /// (§1.7.4, §28.3): operations of the runtime, which would never activate the method. The
    /// method installation refuses it at run time (`behaviorInstallMethod`'s
    /// `ProtectedSemanticsError`); `==`, `~~`, `~=` and `identityHash` the compiler refuses, in
    /// any class.
    ProtectedSemantics,
    /// A class outside the roots of `Object` (Foundation §1: "Its only direct subclasses are
    /// `ValueObject` and `IdentityObject`"; ADR-021 F.7; and `RemoteObject` since ADR-T01's
    /// decision T10, B.1, whose wording of §1 is the administrator's to give): every class but
    /// `Object` is a subclass of one of the roots. So a fourth direct subclass of `Object` is
    /// refused, and since
    /// slice WS-K10, in a corpus that defines `Object`, a second class without a superclass: a
    /// root beside `Object`, which no walk from `Object` reaches (ADR-022's notes of slice C9.1,
    /// "A row for WS-B (B8)").
    Branch,
    /// A subclass of `WeakArray` or `Ephemeron`, which take none in M8 (ADR-023 A.6; slice
    /// WS-W1.1), or since slice WS-W2.1 a `#weak` class whose layout names a slot, its own or an
    /// inherited one, with the Tonel reader's texts ([`mt_syntax::tonel::unsubclassable_message`],
    /// [`mt_syntax::tonel::WEAK_INSTANCE_VARIABLES_REFUSED`]). The shapes themselves were refused
    /// until the collector handled them — `#weak` until slice WS-W2.1, `#ephemeron` until
    /// WS-W2.2 —, and every shape is planned since.
    Shape,
    /// A method whose category does not name the package in whose directory it stands. In the
    /// image the category alone says to which package a method belongs, so a method on a class
    /// of another package has to stand in `*Package` or `*Package-protocol`
    /// ([`mt_syntax::tonel::extension_package`]), and a star on a method of its own class may not name
    /// another package, or none.
    Category,
    /// A warning, not an error: a block literal sent to a boundary operation captures a `var`
    /// cell without a snapshot or a process-owned `self` (slice A13,
    /// [`mt_compiler::boundaries`]).
    BoundaryCapture,
}

/// The runtime exception-control fields of `Exception` (§19.11.1; `mt_core::layout::
/// exception_object`): handled by the runtime alone, never declared as schema payload, and not
/// required among a schema's omissions (ADR-011 F.2). Listing one under `#omitting` is accepted
/// and redundant.
pub const RUNTIME_HANDLED_EXCEPTION_FIELDS: [&str; 3] =
    mt_core::layout::exception_object::RUNTIME_HANDLED;

/// The refusal of an `#equalityKey` entry of the class `class_name` that names none of its fields
/// (§1.7.1): the boot planner's for a header, and [`crate::live::define_class`]'s for a class
/// defined at run time.
pub(crate) fn unknown_key_field(class_name: &str, entry: &str) -> String {
    format!(
        "#equalityKey entry #{entry} is not a declared field of {class_name}, its own or inherited"
    )
}

/// The refusal of the constraint a header gives the field `field` of the class `class_name`, or
/// `None` for one of the vocabulary (§1.9.2; [`mt_values::Constraint`]): the boot planner's and
/// [`crate::live::define_class`]'s, as [`unknown_key_field`].
pub(crate) fn unsupported_constraint(
    class_name: &str,
    field: &str,
    constraint: &str,
) -> Option<String> {
    mt_values::Constraint::from_name(constraint.as_bytes())
        .is_none()
        .then(|| {
            format!(
                "#constraints entry #{field} of {class_name} has the unsupported constraint #{constraint} (#number, #integer, #text, #value or #identity)"
            )
        })
}

/// The problems of the escape schema `schema` of the class `class_name`, whose instances store
/// the named slots `layout` (inherited first); empty when the schema may be established
/// (`BootErrorKind::Schema`'s rules, §19.11.1, §19.11.4; ADR-011 F.2): every declared field and
/// omission names a stored instance variable, no runtime-handled field
/// ([`RUNTIME_HANDLED_EXCEPTION_FIELDS`]) is payload, nothing is both a field and an omission,
/// every other stored variable is a field or an explicit omission, every field's kind is one of the
/// representation kinds, and what it says for restart offers is in their vocabulary (ADR-041 H.2).
/// The boot planner applies them to every header; `classDefine` applies them to a class defined at
/// run time (ADR-021 C.3, `crate::live::define_class`).
pub fn escape_schema_problems(
    class_name: &str,
    layout: &[String],
    schema: &EscapeSchema,
) -> Vec<String> {
    let name = class_name;
    let is_runtime_handled = |field: &str| RUNTIME_HANDLED_EXCEPTION_FIELDS.contains(&field);
    let mut problems = Vec::new();
    for (field, _) in &schema.fields {
        if is_runtime_handled(field) {
            problems.push(format!(
                "escape schema of {name} declares the runtime-handled field {field} as payload"
            ));
        } else if !layout.iter().any(|slot| slot == field) {
            problems.push(format!(
                "escape schema of {name} declares the field {field}, which is not an instance variable"
            ));
        }
        if schema.omitting.iter().any(|(omitted, _)| omitted == field) {
            problems.push(format!(
                "escape schema of {name} both declares and omits {field}"
            ));
        }
    }
    for (field, _) in &schema.omitting {
        if !layout.iter().any(|slot| slot == field) {
            problems.push(format!(
                "escape schema of {name} omits {field}, which is not an instance variable"
            ));
        }
    }
    for slot in layout {
        let accounted = is_runtime_handled(slot)
            || schema.fields.iter().any(|(field, _)| field == slot)
            || schema.omitting.iter().any(|(field, _)| field == slot);
        if !accounted {
            problems.push(format!(
                "escape schema of {name} does not account for the instance variable {slot}: declare it as a field or omit it explicitly"
            ));
        }
    }
    problems.extend(crate::projection::validate_schema_kinds(
        name,
        &schema.fields,
    ));
    problems.extend(offer_problems(name, schema));
    problems
}

/// The problems of what `schema` says for the offers of `class_name` (§19.11.2, §19.12.3; ADR-041
/// H.2): the resumption kind is one that an answer may have, and `#summary` gives an alternative of
/// the fixed vocabulary to fields that the schema declares.
fn offer_problems(class_name: &str, schema: &EscapeSchema) -> Vec<String> {
    let one_of = |names: &[&str]| {
        let names: Vec<String> = names.iter().map(|name| format!("#{name}")).collect();
        names.join(" ")
    };
    let mut problems = Vec::new();
    if let Some(kind) = &schema.resumption
        && !ANSWER_KINDS.contains(&kind.as_str())
    {
        problems.push(format!(
            "escape schema of {class_name} declares the unsupported resumption kind #{kind} (one of {})",
            one_of(&ANSWER_KINDS)
        ));
    }
    for (field, alternative) in &schema.summary {
        if !schema.fields.iter().any(|(declared, _)| declared == field) {
            problems.push(format!(
                "escape schema of {class_name} gives an alternative for a summary to {field}, which is not among its #fields"
            ));
        }
        if !SUMMARY_ALTERNATIVES.contains(&alternative.as_str()) {
            problems.push(format!(
                "escape schema of {class_name} gives {field} the unsupported alternative #{alternative} (one of {})",
                one_of(&SUMMARY_ALTERNATIVES)
            ));
        }
    }
    problems
}

/// A problem found while planning; the plan continues past it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootError {
    /// The kind.
    pub kind: BootErrorKind,
    /// The file.
    pub path: PathBuf,
    /// One-based line, 0 when unknown.
    pub line: usize,
    /// One-based column, 0 when unknown. For a compile error on the first line of a method
    /// it counts from the start of the method pattern.
    pub column: usize,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for BootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.path.display())?;
        if self.line > 0 {
            write!(f, ":{}", self.line)?;
            if self.column > 0 {
                write!(f, ":{}", self.column)?;
            }
        }
        write!(f, ": {}", self.message)
    }
}

impl std::error::Error for BootError {}

/// Counts over a plan.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BootSummary {
    /// Packages planned.
    pub packages: usize,
    /// Classes planned (value and identity).
    pub classes: usize,
    /// Value and abstract value classes among them.
    pub value_classes: usize,
    /// Methods compiled.
    pub methods: usize,
    /// Class-side methods among them.
    pub class_side_methods: usize,
    /// Extension methods among them.
    pub extension_methods: usize,
    /// Compiled blocks nested in the methods.
    pub blocks: usize,
    /// Literals over all methods and blocks.
    pub literals: usize,
    /// Bytecode bytes over all methods and blocks.
    pub bytecode_bytes: usize,
    /// Distinct symbols (class names, selectors, variable names, symbol literals).
    pub symbols: usize,
    /// Distinct global names.
    pub globals: usize,
    /// Errors found.
    pub errors: usize,
    /// Warnings found ([`BootPlan::warnings`]).
    pub warnings: usize,
}

impl fmt::Display for BootSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} packages, {} classes ({} value classes), {} methods ({} class-side, {} extensions), {} blocks, {} literals, {} bytecode bytes, {} symbols, {} globals, {} errors, {} warnings",
            self.packages,
            self.classes,
            self.value_classes,
            self.methods,
            self.class_side_methods,
            self.extension_methods,
            self.blocks,
            self.literals,
            self.bytecode_bytes,
            self.symbols,
            self.globals,
            self.errors,
            self.warnings
        )
    }
}

/// The heap-independent result of planning a corpus.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BootPlan {
    /// Package names in load order.
    pub packages: Vec<String>,
    /// The package manifests in load order (ADR-021 C.1): what the lowering binds as `Package`
    /// values into `Smalltalk packages`.
    pub package_records: Vec<PlannedPackage>,
    /// Classes in hierarchy order: every class follows its superclass; siblings keep their
    /// package and file order.
    pub classes: Vec<PlannedClass>,
    /// Compiled methods in package, file and source order.
    pub methods: Vec<PlannedMethod>,
    /// Every symbol the image needs: class names, selectors, variable names and symbol
    /// literals.
    pub symbols: BTreeSet<String>,
    /// Every global name: class names, package `#globals` and the options' extras.
    pub globals: BTreeSet<String>,
    /// Globals that the boot binds to a fresh instance of a class (`#globals : { #Processor :
    /// #ProcessorScheduler }`), in package order.
    pub global_instances: Vec<(String, String)>,
    /// SHA-256 over the sources that were planned (see [`BootPlan::corpus_hash`]), recorded
    /// in the image header for `manytalk verify`.
    pub corpus_hash: [u8; 32],
    /// Problems found; an image is built only from a plan without errors.
    pub errors: Vec<BootError>,
    /// Warnings (kind [`BootErrorKind::BoundaryCapture`]): reported, never fatal.
    pub warnings: Vec<BootError>,
    /// Counts.
    pub summary: BootSummary,
}

impl BootPlan {
    /// Plans dependency-ordered packages (see [`mt_syntax::tonel::read_corpus`]).
    pub fn build(packages: &[TonelPackage], options: &BootOptions) -> BootPlan {
        Planner::new(packages, options).run()
    }

    /// Whether the plan has no errors.
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }

    /// Checks an expression that is to run on `nil` in this plan's image, before there is one: what
    /// [`compile_doit_into_image`](crate::compile_doit_into_image) would refuse there. `#run` of a
    /// project is checked so, at the build (the administrator's decision D273).
    pub fn check_doit(&self, source: &str) -> Result<(), CompileError> {
        let nil = ClassContext::new("UndefinedObject", &[], &[], false);
        let globals = GlobalNames::new(self.globals.iter().cloned());
        compile_doit_source(source, &nil, &globals).map(|_| ())
    }

    /// The corpus hash in lower-case hexadecimal.
    pub fn corpus_hash_hex(&self) -> String {
        hex(&self.corpus_hash)
    }

    /// SHA-256 over the sources of `packages` in load order, independent of file paths:
    /// for every package a `P` tag, its name and its `package.st` text; for every class a `C`
    /// tag, its name and its file text; for every extension an `E` tag, the extended class
    /// name and its file text; each string as a length-prefixed field.
    pub fn corpus_hash(packages: &[TonelPackage]) -> [u8; 32] {
        let mut hasher = Sha256::new();
        for package in packages {
            hasher.update(b"P");
            hasher.update_field(package.name.as_bytes());
            hasher.update_field(package.manifest_source.as_bytes());
            for class in &package.classes {
                hasher.update(b"C");
                hasher.update_field(class.name.as_bytes());
                hasher.update_field(class.source.as_bytes());
            }
            for extension in &package.extensions {
                hasher.update(b"E");
                hasher.update_field(extension.class_name.as_bytes());
                hasher.update_field(extension.source.as_bytes());
            }
        }
        hasher.finish()
    }

    /// The planned class with a name.
    pub fn class(&self, name: &str) -> Option<&PlannedClass> {
        self.classes.iter().find(|c| c.name == name)
    }

    /// The methods of one side of a class, in plan order.
    pub fn methods_of<'a>(
        &'a self,
        class_name: &'a str,
        class_side: bool,
    ) -> impl Iterator<Item = &'a PlannedMethod> + 'a {
        self.methods
            .iter()
            .filter(move |m| m.class_name == class_name && m.class_side == class_side)
    }
}

/// Reads the corpus under `root` and plans it.
pub fn plan_corpus(root: &Path, options: &BootOptions) -> Result<BootPlan, TonelError> {
    let packages = read_corpus(root)?;
    Ok(BootPlan::build(&packages, options))
}

/// Reads the packages of several sources roots — the kernel's corpus, then an application's
/// sources root (ADR-035 B.3; slice WS-AP1) — ordered together by their requirements
/// ([`mt_syntax::tonel::read_roots`]: the first root's packages first, in their own order) and
/// plans them as one corpus: a package name two roots define is a read error, a class or a
/// method two files define a plan error ([`BootErrorKind::Duplicate`]), as within one root. The
/// corpus hash ([`BootPlan::corpus_hash`]) is the one definition over the packages in this load
/// order, so with one root it is [`plan_corpus`]'s, and with two it covers both.
///
/// Two rules bind the packages of every root after the first, an application's, to the first
/// root's, the kernel's (ADR-035 B.3, B.5; the administrator's decision D119, question 4, as the
/// integrator's ruling on the review of slice WS-AP1 reads it), each a [`BootErrorKind::Duplicate`]
/// naming both sides:
///
/// - **No kernel global rebound**: an application's class or `#globals` entry may not name a
///   global the kernel binds — one of its classes or `#globals` (`Transcript`, `Processor`) —,
///   which would replace the kernel's binding in the image.
/// - **No kernel method overridden**: an application's extension of a kernel class may add only
///   a selector the class does not already understand from the kernel: one the class defines is a
///   method two files define, as before, and one a kernel superclass defines — along the
///   superclass chain, and for a class-side extension along the metaclass chain, then `Class` and
///   its superclasses — is an override in effect, refused as well. An application class's own
///   methods override its kernel superclass's as any subclass does.
pub fn plan_roots(roots: &[&Path], options: &BootOptions) -> Result<BootPlan, TonelError> {
    let packages = read_roots(roots)?;
    let mut plan = BootPlan::build(&packages, options);
    if let [kernel, _, ..] = roots {
        check_application_roots(&mut plan, &packages, kernel);
    }
    Ok(plan)
}

/// The rules of [`plan_roots`] for the packages of the roots after `kernel`: their errors added to
/// `plan`.
fn check_application_roots(plan: &mut BootPlan, packages: &[TonelPackage], kernel: &Path) {
    let is_kernel = |package: &TonelPackage| package.dir.parent() == Some(kernel);
    let kernel_packages: BTreeSet<&str> = packages
        .iter()
        .filter(|p| is_kernel(p))
        .map(|p| p.name.as_str())
        .collect();
    // Every global the kernel binds: its classes and its packages' `#globals`, with the package.
    let mut kernel_globals: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
    for package in packages.iter().filter(|p| is_kernel(p)) {
        for class in &package.classes {
            kernel_globals.insert(&class.name, (package.name.as_str(), "class"));
        }
        for global in &package.globals {
            kernel_globals.insert(&global.name, (package.name.as_str(), "#globals entry"));
        }
    }
    let mut errors = Vec::new();
    for package in packages.iter().filter(|p| !is_kernel(p)) {
        let manifest = package.dir.join("package.st");
        let mut check = |name: &str, what: &str, path: &Path| {
            if let Some((owner, kind)) = kernel_globals.get(name) {
                // A class named like a kernel class is the planner's own `already defined`.
                if what == "class" && *kind == "class" {
                    return;
                }
                errors.push(BootError {
                    kind: BootErrorKind::Duplicate,
                    path: path.to_path_buf(),
                    line: 0,
                    column: 0,
                    message: format!(
                        // ADR-035 B.3.
                        "the {what} {name} of the application's package {} names the global {name}, the kernel's package {owner}'s {kind}: an application never rebinds a global of the kernel",
                        package.name
                    ),
                });
            }
        };
        for class in &package.classes {
            check(&class.name, "class", &class.path);
        }
        for global in &package.globals {
            check(&global.name, "#globals entry", &manifest);
        }
    }
    // The selectors the kernel defines, by class and side.
    let kernel_methods: BTreeMap<(&str, bool, &str), &str> = plan
        .methods
        .iter()
        .filter(|m| kernel_packages.contains(m.package.as_str()))
        .map(|m| {
            (
                (m.class_name.as_str(), m.class_side, m.selector.as_str()),
                m.package.as_str(),
            )
        })
        .collect();
    let superclasses = |name: &str| -> Vec<String> {
        let mut chain = Vec::new();
        let mut current = plan.class(name).and_then(|c| c.superclass.clone());
        while let Some(class) = current {
            current = plan.class(&class).and_then(|c| c.superclass.clone());
            chain.push(class);
        }
        chain
    };
    for method in &plan.methods {
        if !method.extension || kernel_packages.contains(method.package.as_str()) {
            continue;
        }
        let Some(class) = plan.class(&method.class_name) else {
            continue;
        };
        if !kernel_packages.contains(class.package.as_str()) {
            continue;
        }
        // The lookup chain past the class itself: its superclasses on its side, and for the class
        // side then `Class` and its superclasses' instance sides.
        let mut chain: Vec<(String, bool)> = superclasses(&method.class_name)
            .into_iter()
            .map(|c| (c, method.class_side))
            .collect();
        if method.class_side && plan.class("Class").is_some() {
            chain.push(("Class".to_string(), false));
            chain.extend(superclasses("Class").into_iter().map(|c| (c, false)));
        }
        if let Some(((owner, owner_side, _), package)) = chain.iter().find_map(|(c, side)| {
            kernel_methods
                .get_key_value(&(c.as_str(), *side, method.selector.as_str()))
                .map(|(k, v)| (*k, *v))
        }) {
            let side = |class_side: bool| if class_side { " class" } else { "" };
            errors.push(BootError {
                kind: BootErrorKind::Duplicate,
                path: method.path.clone(),
                line: method.line,
                column: 0,
                message: format!(
                    // ADR-035 B.5, D119.
                    "{}{} >> {} would override {owner}{} >> {}, a method of the kernel's package {package}: an application's extension of a kernel class adds only a selector the class does not understand from the kernel",
                    method.class_name,
                    side(method.class_side),
                    method.selector,
                    side(owner_side),
                    method.selector
                ),
            });
        }
    }
    plan.errors.extend(errors);
    plan.summary.errors = plan.errors.len();
}

// ----- planner ----------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    Visiting,
    Done(usize),
    Invalid,
}

struct Planner<'a> {
    packages: &'a [TonelPackage],
    options: &'a BootOptions,
    /// Every class by name with its package name (first definition wins).
    defs: BTreeMap<&'a str, (&'a ClassDef, &'a str)>,
    /// Hierarchy validity and depth.
    visits: BTreeMap<&'a str, Visit>,
    instance_layouts: BTreeMap<&'a str, Vec<String>>,
    class_side_layouts: BTreeMap<&'a str, Vec<String>>,
    class_variables: BTreeMap<&'a str, Vec<ClassVariable>>,
    errors: Vec<BootError>,
    warnings: Vec<BootError>,
    /// The boundary operations the corpus declares (`<boundaryBlock:kind:>`, slice A13).
    boundaries: BoundaryTable,
}

impl<'a> Planner<'a> {
    fn new(packages: &'a [TonelPackage], options: &'a BootOptions) -> Self {
        Self {
            packages,
            options,
            defs: BTreeMap::new(),
            visits: BTreeMap::new(),
            instance_layouts: BTreeMap::new(),
            class_side_layouts: BTreeMap::new(),
            class_variables: BTreeMap::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
            boundaries: BoundaryTable::new(),
        }
    }

    fn error(&mut self, kind: BootErrorKind, path: &Path, message: impl Into<String>) {
        self.errors.push(BootError {
            kind,
            path: path.to_path_buf(),
            line: 0,
            column: 0,
            message: message.into(),
        });
    }

    fn run(mut self) -> BootPlan {
        self.collect_definitions();
        let names: Vec<&'a str> = self.defs.keys().copied().collect();
        for name in &names {
            self.resolve(name);
            self.refuse_subclass_of_a_weak_class(name);
        }
        for name in &names {
            if self.is_valid(name) {
                let layout = self.instance_layout(name);
                self.refuse_named_weak_slots(name, &layout);
                self.validate_value_declaration(name, &layout);
                self.class_side_layout(name);
                self.class_variables(name);
                self.validate_class_side_names(name);
                self.validate_escape_schema(name);
                self.validate_export_projection(name);
            }
        }
        let classes = self.planned_classes();
        let globals = self.global_names();
        let methods = self.compile_methods(&globals);
        let mut symbols = BTreeSet::new();
        for class in &classes {
            symbols.insert(class.name.clone());
            symbols.extend(class.own_slots.iter().cloned());
            symbols.extend(class.class_vars.iter().cloned());
            symbols.extend(class.class_inst_vars.iter().cloned());
            symbols.extend(
                class
                    .declarations
                    .iter()
                    .map(|d| d.form.symbol().to_string()),
            );
        }
        let mut summary = BootSummary {
            packages: self.packages.len(),
            classes: classes.len(),
            value_classes: classes
                .iter()
                .filter(|c| c.kind != ClassKind::Identity)
                .count(),
            methods: methods.len(),
            class_side_methods: methods.iter().filter(|m| m.class_side).count(),
            extension_methods: methods.iter().filter(|m| m.extension).count(),
            ..BootSummary::default()
        };
        for planned in &methods {
            symbols.insert(planned.selector.clone());
            collect_symbols(&planned.method.literals, &mut symbols);
            summary.literals += planned.method.literals.len();
            summary.bytecode_bytes += planned.method.bytecodes.len();
            for block in planned.method.blocks() {
                summary.blocks += 1;
                summary.literals += block.literals.len();
                summary.bytecode_bytes += block.bytecodes.len();
            }
        }
        summary.symbols = symbols.len();
        summary.globals = globals.len();
        summary.errors = self.errors.len();
        summary.warnings = self.warnings.len();
        let global_instances = self
            .packages
            .iter()
            .flat_map(|p| p.globals.iter())
            .filter_map(|g| g.class_name.clone().map(|class| (g.name.clone(), class)))
            .collect();
        BootPlan {
            packages: self.packages.iter().map(|p| p.name.clone()).collect(),
            package_records: self
                .packages
                .iter()
                .map(|p| PlannedPackage {
                    name: p.name.clone(),
                    requires: p.requires.clone(),
                    temporaries: p.temporaries,
                    class_variables: p.class_variables,
                    comment: p.comment.clone(),
                })
                .collect(),
            classes,
            methods,
            symbols,
            globals,
            global_instances,
            corpus_hash: BootPlan::corpus_hash(self.packages),
            errors: self.errors,
            warnings: self.warnings,
            summary,
        }
    }

    fn collect_definitions(&mut self) {
        for package in self.packages {
            for class in &package.classes {
                if let Some((first, first_package)) = self.defs.get(class.name.as_str()) {
                    let message = format!(
                        "class {} is already defined in package {} ({})",
                        class.name,
                        first_package,
                        first.path.display()
                    );
                    self.error(BootErrorKind::Duplicate, &class.path, message);
                    continue;
                }
                self.defs
                    .insert(class.name.as_str(), (class, package.name.as_str()));
            }
        }
    }

    fn def(&self, name: &str) -> &'a ClassDef {
        self.defs[name].0
    }

    fn is_valid(&self, name: &str) -> bool {
        matches!(self.visits.get(name), Some(Visit::Done(_)))
    }

    /// Validates the superclass chain of `name`, recording its depth or marking it invalid, and
    /// refuses a class outside the roots of `Object` ([`BootErrorKind::Branch`]; Foundation
    /// §1, ADR-021 F.7) — `ValueObject`, `IdentityObject` and, since slice tessera-hood-standin,
    /// `RemoteObject` (ADR-T01 B.1, the decision T10) —: a fourth direct subclass of `Object`, and
    /// since slice WS-K10 a second
    /// class without a superclass — `#superclass : nil` on any class but `Object` — in a corpus
    /// that defines `Object`. A corpus without `Object` has no roots to be under, so its roots
    /// are not refused (the unit tests' small corpora). The class stays planned — at depth 0 for
    /// a second root, its methods compiled and its subclasses planned, its other problems
    /// reported — but the plan has an error, so `manytalk build`, the corpus test and
    /// `manytalk lint` fail on it. The Tonel reader's default of a missing `#kind` to `Identity`
    /// is untouched: it is right for every class under `IdentityObject`.
    fn resolve(&mut self, name: &'a str) -> Visit {
        if let Some(visit) = self.visits.get(name) {
            return *visit;
        }
        self.visits.insert(name, Visit::Visiting);
        let def = self.def(name);
        if def.superclass.as_deref() == Some("Object")
            && !matches!(name, "ValueObject" | "IdentityObject" | "RemoteObject")
        {
            let message = format!(
                "`{name}` is a direct subclass of `Object`; allowed are only `ValueObject`, `IdentityObject` and `RemoteObject` (declare `#superclass : #IdentityObject`, or `#superclass : #ValueObject` with `#kind : #value` or `#kind : #abstract`)"
            );
            self.error(BootErrorKind::Branch, &def.path, message);
        }
        // Slice WS-K10 (ADR-022's notes of slice C9.1, "A row for WS-B (B8)"): a second root
        // would plan at depth 0 beside `Object`, and `Smalltalk allClasses` (`Object
        // withAllSubclasses`) would never list it.
        if def.superclass.is_none() && name != "Object" && self.defs.contains_key("Object") {
            let message = format!(
                "`{name}` has no superclass (`#superclass : nil`), a second root beside `Object`; `Object` is the one root, every other class under `ValueObject`, `IdentityObject` or `RemoteObject` (declare `#superclass : #IdentityObject`, or `#superclass : #ValueObject` with `#kind : #value` or `#kind : #abstract`)"
            );
            self.error(BootErrorKind::Branch, &def.path, message);
        }
        let visit = match def.superclass.as_deref() {
            None => Visit::Done(0),
            Some(superclass) => match self.defs.get(superclass) {
                None => {
                    let message =
                        format!("superclass {superclass} of {name} is not defined in the corpus");
                    self.error(BootErrorKind::Hierarchy, &def.path, message);
                    Visit::Invalid
                }
                Some((super_def, _)) => {
                    let super_name: &'a str = super_def.name.as_str();
                    match self.resolve(super_name) {
                        Visit::Done(depth) => Visit::Done(depth + 1),
                        Visit::Visiting => {
                            let message = format!(
                                "the superclass chain of {name} is a cycle through {superclass}"
                            );
                            self.error(BootErrorKind::Hierarchy, &def.path, message);
                            Visit::Invalid
                        }
                        Visit::Invalid => Visit::Invalid,
                    }
                }
            },
        };
        self.visits.insert(name, visit);
        visit
    }

    /// Refuses, for ADR-023 A.6 (slice WS-W1.1), a subclass of `WeakArray` or `Ephemeron`, which
    /// take none in M8 ([`BootErrorKind::Shape`]): `#type` is per class, so a subclass would not
    /// follow their shapes. The Tonel reader refuses it in every header it reads; the planner
    /// refuses it in a `ClassDef` that reached it otherwise, with the reader's text. As with
    /// [`BootErrorKind::Branch`], the class stays planned and the plan is not ok. Until slice
    /// WS-W2.2 this also refused the shapes the collector did not handle yet (`#weak` until
    /// WS-W2.1, `#ephemeron` until WS-W2.2). Since slice WS-K93 (the administrator's decision
    /// D190 (4)) it refuses a subclass of `UndefinedObject`, `True` or `False` alike, with the
    /// reader's text, which says why.
    fn refuse_subclass_of_a_weak_class(&mut self, name: &'a str) {
        let def = self.def(name);
        if let Some(message) = def.superclass.as_deref().and_then(unsubclassable_message) {
            self.error(
                BootErrorKind::Shape,
                &def.path,
                format!("{name}: {message}"),
            );
        }
    }

    /// Refuses, for ADR-023 A.6 (slice WS-W2.1), a `#weak` class whose instance layout — its own
    /// instance variables and every inherited one — names a slot ([`BootErrorKind::Shape`], the
    /// Tonel reader's text [`mt_syntax::tonel::WEAK_INSTANCE_VARIABLES_REFUSED`]): every slot of a
    /// weak object is weak, so a named one would be weak without saying so. The reader sees a
    /// header's own `#instVars` only; the planner sees the chain. The class stays planned and the
    /// plan is not ok.
    fn refuse_named_weak_slots(&mut self, name: &'a str, layout: &[String]) {
        let def = self.def(name);
        if def.shape == InstanceShape::Weak && !layout.is_empty() {
            self.error(
                BootErrorKind::Shape,
                &def.path,
                format!("{name}: {WEAK_INSTANCE_VARIABLES_REFUSED}"),
            );
        }
    }

    /// Refuses an `#equalityKey` entry that names no representation field of the class (§1.7.1:
    /// "Key entries must identify declared fields") and a constraint outside the vocabulary
    /// (§1.9.2: "Unsupported constraints are rejected"), an abstract value class's too, whose
    /// subclasses would have it ([`BootErrorKind::Value`]). The Tonel reader sees a header's own
    /// `#fields` only; the planner sees the inherited ones too. Reported where the reader reports a
    /// header's problems ([`ClassDef::position`]). The class stays planned and the plan is not ok.
    fn validate_value_declaration(&mut self, name: &'a str, layout: &[String]) {
        let def = self.def(name);
        let key = def.equality_key.as_deref().unwrap_or_default();
        let unknown = key
            .iter()
            .filter(|entry| !layout.contains(entry))
            .map(|entry| unknown_key_field(name, entry));
        let unsupported = def
            .constraints
            .iter()
            .filter_map(|(field, constraint)| unsupported_constraint(name, field, constraint));
        let (line, column) = def.position;
        self.errors
            .extend(unknown.chain(unsupported).map(|message| BootError {
                kind: BootErrorKind::Value,
                path: def.path.clone(),
                line,
                column,
                message,
            }));
    }

    fn valid_superclass(&self, name: &str) -> Option<&'a str> {
        let def = self.def(name);
        let superclass = def.superclass.as_deref()?;
        self.is_valid(superclass)
            .then(|| self.defs[superclass].0.name.as_str())
    }

    fn instance_layout(&mut self, name: &'a str) -> Vec<String> {
        if let Some(layout) = self.instance_layouts.get(name) {
            return layout.clone();
        }
        let mut layout = match self.valid_superclass(name) {
            Some(superclass) => self.instance_layout(superclass),
            None => Vec::new(),
        };
        let def = self.def(name);
        if CLASS_LIKE.contains(&name) && !starts_with_runtime_slots(&layout) {
            // Instances of Behavior, Class and Metaclass are class and metaclass objects,
            // which start with the runtime slots of `mt_core::layout::class_object`.
            if !layout.is_empty() {
                let message = format!(
                    "{name} inherits instance variables, but class objects start with the runtime slots"
                );
                self.error(BootErrorKind::Hierarchy, &def.path, message);
            }
            let mut prefixed: Vec<String> = CLASS_OBJECT_SLOT_NAMES
                .iter()
                .map(|s| s.to_string())
                .collect();
            prefixed.append(&mut layout);
            layout = prefixed;
        }
        for slot in def.slot_names() {
            if layout.contains(slot) {
                let message = format!(
                    "instance variable {slot} of {name} is already defined in a superclass"
                );
                self.error(BootErrorKind::Hierarchy, &def.path, message);
            }
            layout.push(slot.clone());
        }
        self.instance_layouts.insert(name, layout.clone());
        layout
    }

    fn class_side_layout(&mut self, name: &'a str) -> Vec<String> {
        if let Some(layout) = self.class_side_layouts.get(name) {
            return layout.clone();
        }
        let mut layout = match self.valid_superclass(name) {
            Some(superclass) => self.class_side_layout(superclass),
            None if self.is_valid("Class") => self.instance_layout("Class"),
            None => CLASS_OBJECT_SLOT_NAMES
                .iter()
                .map(|s| s.to_string())
                .collect(),
        };
        let def = self.def(name);
        for slot in &def.class_inst_vars {
            if layout.contains(slot) {
                let message = format!(
                    "class-instance variable {slot} of {name} is already defined in a superclass"
                );
                self.error(BootErrorKind::Hierarchy, &def.path, message);
            }
            layout.push(slot.clone());
        }
        self.class_side_layouts.insert(name, layout.clone());
        layout
    }

    fn class_variables(&mut self, name: &'a str) -> Vec<ClassVariable> {
        if let Some(variables) = self.class_variables.get(name) {
            return variables.clone();
        }
        let mut variables = match self.valid_superclass(name) {
            Some(superclass) => self.class_variables(superclass),
            None => Vec::new(),
        };
        let def = self.def(name);
        for variable in &def.class_vars {
            if let Some(existing) = variables.iter().find(|v| v.name == *variable) {
                let message = format!(
                    "class variable {variable} of {name} is already defined in {}",
                    existing.declaring_class
                );
                self.error(BootErrorKind::Hierarchy, &def.path, message);
            }
            variables.push(ClassVariable {
                name: variable.clone(),
                declaring_class: name.to_string(),
                form: def.form_of(variable).unwrap_or_default(),
            });
        }
        self.class_variables.insert(name, variables.clone());
        variables
    }

    /// A class variable and a class-side instance variable of one name, of which `name` has one and a
    /// class above it the other, as far as their forms go together
    /// ([`class_object::class_side_names_agree`]).
    fn validate_class_side_names(&mut self, name: &'a str) {
        let def = self.def(name);
        let mut problems = Vec::new();
        for above in self.chain(name) {
            if above == name {
                continue;
            }
            for own in &def.class_side {
                let mut declared = self.def(above).class_side.iter();
                let Some(other) = declared.find(|d| d.name == own.name && d.list != own.list)
                else {
                    continue;
                };
                let variable_above = other.list == ClassSideList::ClassVars;
                let (variable, slot) = if variable_above {
                    (other.form, own.form)
                } else {
                    (own.form, other.form)
                };
                if class_object::class_side_names_agree(
                    variable.has_facility(),
                    slot.has_facility(),
                    variable_above,
                ) {
                    continue;
                }
                let kind = |list| match list {
                    ClassSideList::ClassVars => "class variable",
                    ClassSideList::ClassInstVars => "class-side instance variable",
                };
                problems.push(format!(
                    "{} {} of {name}: {above} above it has a {} of this name, and the two do not go \
                     together where one is local, dynamic or once: give one of them another name",
                    kind(own.list),
                    own.name,
                    kind(other.list),
                ));
            }
        }
        for message in problems {
            self.error(BootErrorKind::Hierarchy, &def.path, message);
        }
    }

    /// The forms of the class-side instance variables a class-side method of `name` sees
    /// (ADR-021 F.1): every `#classInstVars` declaration with a facility form along the valid
    /// superclass chain, by name. Each class of the chain has a slot of its own for such a
    /// variable, bound by its own generated `initializeDeclaredBindings`.
    fn class_side_forms(&self, name: &'a str) -> BTreeMap<String, ClassSideForm> {
        let mut forms = BTreeMap::new();
        for class in self.chain(name) {
            for declaration in &self.def(class).class_side {
                if declaration.list == ClassSideList::ClassInstVars
                    && declaration.form.has_facility()
                {
                    forms.insert(declaration.name.clone(), declaration.form);
                }
            }
        }
        forms
    }

    /// The compiler's view of one side of `name`: the instance or class-side layout, the class
    /// variables with their forms and, on the class side, the forms of the class-side instance
    /// variables.
    fn context(&mut self, name: &'a str, class_side: bool) -> ClassContext {
        ClassContext {
            class_name: name.to_string(),
            instance_variables: if class_side {
                self.class_side_layout(name)
            } else {
                self.instance_layout(name)
            },
            class_variables: self.class_variables(name),
            is_meta: class_side,
            slot_forms: if class_side {
                self.class_side_forms(name)
            } else {
                BTreeMap::new()
            },
        }
    }

    /// Valid classes in hierarchy order.
    fn planned_classes(&mut self) -> Vec<PlannedClass> {
        // Definition order: package order, then file order.
        let mut order: Vec<&'a str> = Vec::new();
        for package in self.packages {
            for class in &package.classes {
                if self
                    .defs
                    .get(class.name.as_str())
                    .is_some_and(|(d, _)| std::ptr::eq(*d, class))
                    && self.is_valid(&class.name)
                {
                    order.push(class.name.as_str());
                }
            }
        }
        let mut children: BTreeMap<Option<&'a str>, Vec<&'a str>> = BTreeMap::new();
        for name in &order {
            children
                .entry(self.valid_superclass(name))
                .or_default()
                .push(name);
        }
        let mut result = Vec::with_capacity(order.len());
        let mut stack: Vec<&'a str> = children
            .remove(&None)
            .unwrap_or_default()
            .into_iter()
            .rev()
            .collect();
        while let Some(name) = stack.pop() {
            result.push(self.planned_class(name));
            if let Some(subclasses) = children.remove(&Some(name)) {
                stack.extend(subclasses.into_iter().rev());
            }
        }
        result
    }

    /// Checks an exception class's `#escapeSchema` against its instance layout (§19.11.1): every
    /// declared field and omission names a stored instance variable, no runtime-handled field
    /// ([`RUNTIME_HANDLED_EXCEPTION_FIELDS`]) is payload, nothing is both a field and an omission,
    /// and every other stored variable is a field or an explicit omission.
    fn validate_escape_schema(&mut self, name: &'a str) {
        let def = self.def(name);
        let Some(schema) = &def.escape_schema else {
            return;
        };
        let layout = self.instance_layout(name);
        let path = def.path.clone();
        for message in escape_schema_problems(name, &layout, schema) {
            self.error(BootErrorKind::Schema, &path, message);
        }
    }

    /// Validates a class's `#exportProjection` completely (ADR-016 §3) against its instance
    /// layout: see [`crate::projection::validate_projection`].
    fn validate_export_projection(&mut self, name: &'a str) {
        let def = self.def(name);
        let Some(projection) = &def.export_projection else {
            return;
        };
        let layout = self.instance_layout(name);
        let path = def.path.clone();
        for message in crate::projection::validate_projection(name, &layout, projection) {
            self.error(BootErrorKind::Projection, &path, message);
        }
    }

    fn planned_class(&mut self, name: &'a str) -> PlannedClass {
        let (def, package) = self.defs[name];
        let depth = match self.visits[name] {
            Visit::Done(depth) => depth,
            _ => unreachable!("only valid classes are planned"),
        };
        // ADR-014 §2, §6; ADR-021 F.1: every declaration with a form, and under the classic
        // policy every constant as a `var` cell (a declared form keeps its form: the marker is
        // explicit).
        let classic = self
            .packages
            .iter()
            .find(|p| p.name == package)
            .is_some_and(|p| p.class_variables == ClassVariablesPolicy::Classic);
        let declarations = def
            .class_side
            .iter()
            .filter_map(|d| {
                let form = match d.form {
                    ClassSideForm::Constant if classic => ClassSideForm::Var,
                    ClassSideForm::Constant => return None,
                    form => form,
                };
                Some(PlannedDeclaration {
                    list: d.list,
                    name: d.name.clone(),
                    form,
                    rule: d.rule.clone(),
                })
            })
            .collect();
        // §1.7.1: the default key is every representation field; a header shows its own alone.
        let instance = self.instance_layout(name);
        let equality_key = match &def.equality_key {
            Some(key) => key.clone(),
            None if def.is_value_class() => instance.clone(),
            None => Vec::new(),
        };
        let constraints = self
            .chain(name)
            .into_iter()
            .rev()
            .flat_map(|class| self.def(class).constraints.iter().cloned())
            .collect();
        PlannedClass {
            name: def.name.clone(),
            superclass: def.superclass.clone(),
            kind: def.kind,
            shape: def.shape,
            package: package.to_string(),
            category: def.category.clone(),
            comment: def.comment.clone(),
            layout: ClassLayout {
                instance,
                class_side: self.class_side_layout(name),
            },
            own_slots: def.slot_names().to_vec(),
            class_vars: def.class_vars.clone(),
            class_inst_vars: def.class_inst_vars.clone(),
            declarations,
            fields: def.fields.clone(),
            equality_key,
            constraints,
            domain: def.domain.clone(),
            escape_schema: def.escape_schema.clone(),
            export_projection: def.export_projection.clone(),
            depth,
            path: def.path.clone(),
        }
    }

    fn global_names(&self) -> BTreeSet<String> {
        let mut globals: BTreeSet<String> = self.defs.keys().map(|k| k.to_string()).collect();
        for package in self.packages {
            globals.extend(package.globals.iter().map(|g| g.name.clone()));
        }
        globals.extend(self.options.extra_globals.iter().cloned());
        globals
    }

    fn compile_methods(&mut self, globals: &BTreeSet<String>) -> Vec<PlannedMethod> {
        let mut scope = GlobalNames::new(globals.iter().cloned());
        for (name, effect) in &self.options.primitive_effects {
            scope.declare_primitive(name.clone(), *effect);
        }
        let mut methods = Vec::new();
        let mut seen: BTreeMap<(String, bool, String), PathBuf> = BTreeMap::new();
        self.boundaries = BoundaryTable::from_pragmas(self.packages.iter().flat_map(|package| {
            package
                .classes
                .iter()
                .flat_map(|class| class.methods.iter())
                .chain(package.extensions.iter().flat_map(|e| e.methods.iter()))
                .map(|def| (def.selector.as_str(), def.node.pragmas.as_slice()))
        }));
        for package in self.packages {
            for class in &package.classes {
                if !self
                    .defs
                    .get(class.name.as_str())
                    .is_some_and(|(d, _)| std::ptr::eq(*d, class))
                    || !self.is_valid(&class.name)
                {
                    continue;
                }
                for def in &class.methods {
                    self.compile_one(
                        &class.name,
                        def,
                        package,
                        &class.path,
                        false,
                        &scope,
                        &mut seen,
                        &mut methods,
                    );
                }
            }
            for extension in &package.extensions {
                if !self.is_valid(&extension.class_name) {
                    let message = format!(
                        "extension of {}, which is not a valid class of the corpus",
                        extension.class_name
                    );
                    self.error(BootErrorKind::Hierarchy, &extension.path, message);
                    continue;
                }
                let class_name = self.defs[extension.class_name.as_str()].0.name.as_str();
                for def in &extension.methods {
                    self.compile_one(
                        class_name,
                        def,
                        package,
                        &extension.path,
                        true,
                        &scope,
                        &mut seen,
                        &mut methods,
                    );
                }
            }
        }
        self.generate_declared_bindings(&scope, &mut seen, &mut methods);
        methods
    }

    /// For a method `def` in the file `path` of `package` that the file `first` defines too: `:` and the line
    /// of that one, and which of the two stays. It is the one in the package that its own category names: a
    /// save may have written it there and left the other. Where both are right, a save in another category
    /// was ended between its two files, for the new one is written before the old one gives the method up.
    fn first_definition(
        &self,
        class_name: &str,
        def: &MethodDef,
        package: &str,
        path: &Path,
        first: &Path,
    ) -> (String, String) {
        let other = self
            .packages
            .iter()
            .flat_map(|package| {
                let classes = package.classes.iter().map(|c| (&c.path, &c.methods));
                let extensions = package.extensions.iter();
                classes
                    .chain(extensions.map(|e| (&e.path, &e.methods)))
                    .map(|(path, methods)| (package.name.as_str(), path, methods))
            })
            .filter(|(_, path, _)| *path == first)
            .flat_map(|(package, _, methods)| methods.iter().map(move |m| (package, m)))
            .find(|(_, m)| m.class_side == def.class_side && m.selector == def.selector);
        let Some((other_package, other)) = other else {
            return (String::new(), String::new());
        };
        let category = |def: &MethodDef| match &def.category {
            Some(category) => format!("in `{category}`"),
            None => "in no category".to_string(),
        };
        let texts = if other.source.trim_end() == def.source.trim_end() {
            "with the same text"
        } else {
            "with another text"
        };
        let right = |def, package| self.category_problem(class_name, def, package).is_none();
        let has_star = |def: &MethodDef| {
            let category = def.category.as_deref().unwrap_or("");
            category.starts_with('*')
        };
        let keep_of = |keep: &Path, why: String, delete: &Path| {
            format!(
                "Keep it in {}, {why}, and delete it in {}",
                keep.display(),
                delete.display()
            )
        };
        let what_to_do = match (right(other, other_package), right(def, package)) {
            // A class's own file and its package's extension file of it. Both take such a category, and the
            // tools write one with a star into the second.
            (true, true) if other_package == package && has_star(other) == has_star(def) => {
                let is_extension =
                    |path: &Path| path.to_string_lossy().ends_with(".extension.st");
                let why = format!(
                    "where the tools write a method with {} star",
                    if has_star(def) { "a" } else { "no" }
                );
                if is_extension(first) == has_star(def) {
                    keep_of(first, why, path)
                } else {
                    keep_of(path, why, first)
                }
            }
            (true, true) => "Each is where its category puts it, so a save in another category was interrupted between the two files. Delete it in the one whose category you don't want".to_string(),
            (false, false) => "Delete it in one of the two, and give the other one a category that names its package".to_string(),
            (first_is_right, _) => {
                let (keep, named, delete) = if first_is_right {
                    (first, other_package, path)
                } else {
                    (path, package, first)
                };
                let why = format!("for its category there is one of {named}");
                keep_of(keep, why, delete)
            }
        };
        (
            format!(":{}", other.line),
            format!(
                ", {texts}: there {}, here {}. {what_to_do}",
                category(other),
                category(def)
            ),
        )
    }

    /// Why the category of `def`, a method in the directory of `package` on `class_name`, does not say
    /// that the method is of that package ([`BootErrorKind::Category`]), with the one to write.
    fn category_problem(&self, class_name: &str, def: &MethodDef, package: &str) -> Option<String> {
        let is_package = |name: &str| self.packages.iter().any(|p| p.name == name);
        let category = def.category.as_deref().unwrap_or("");
        let named = extension_package(category, is_package);
        let owner = self.defs.get(class_name).map(|(_, owner)| *owner)?;
        let own = owner == package;
        if named == Some(package) || own && !category.starts_with('*') {
            return None;
        }
        // What the category says beside a package: all of a plain one, and behind a star what
        // follows the package it names, or this package written with other capitals.
        let protocol = match (category.strip_prefix('*'), named) {
            (None, _) => category,
            (Some(rest), Some(named)) => rest[named.len()..].trim_start_matches('-'),
            (Some(rest), None) => (rest.get(..package.len()))
                .filter(|start| start.eq_ignore_ascii_case(package))
                .map(|_| &rest[package.len()..])
                .filter(|rest| rest.is_empty() || rest.starts_with('-'))
                .map_or("", |rest| rest.trim_start_matches('-')),
        };
        let longest =
            named.filter(|named| named.len() > package.len() && named.starts_with(package));
        let says = match named {
            Some(named) if longest.is_some() => {
                format!("`{category}` names {named}, the longest name of a package that is there")
            }
            Some(named) => format!("`{category}` names {named}"),
            None if category.is_empty() => "it has none".to_string(),
            None if category.starts_with('*') => {
                format!("`{category}` names no package (capitals count)")
            }
            None => format!("`{category}` names none"),
        };
        let side = if def.class_side { " class" } else { "" };
        let method = format!("{class_name}{side} >> {}", def.selector);
        if own {
            let write = if protocol.is_empty() {
                "a protocol without a star".to_string()
            } else {
                format!("#'{protocol}'")
            };
            return Some(format!(
                "{method}: {class_name} is a class of {package} itself, and {says}. Write {write}"
            ));
        }
        let with_protocol = format!("*{package}-{protocol}");
        let write = if protocol.is_empty()
            || extension_package(&with_protocol, is_package) != Some(package)
        {
            format!("*{package}")
        } else {
            with_protocol
        };
        let or = longest.map_or(String::new(), |named| {
            format!(", or move the method into the folder of {named} if it is that one's")
        });
        Some(format!(
            "{method}: {package} adds this method to a class of {owner}, so its category has to name {package}, and {says}. Write {{ #category : #'{write}' }}{or}"
        ))
    }

    /// Compiles one method under its package's policy for plain temporaries (ADR-012 §6; an
    /// extension method follows the package that defines it).
    #[allow(clippy::too_many_arguments)]
    fn compile_one(
        &mut self,
        class_name: &'a str,
        def: &MethodDef,
        package: &TonelPackage,
        path: &Path,
        extension: bool,
        scope: &GlobalNames,
        seen: &mut BTreeMap<(String, bool, String), PathBuf>,
        methods: &mut Vec<PlannedMethod>,
    ) {
        let path = path.to_path_buf();
        let key = (class_name.to_string(), def.class_side, def.selector.clone());
        if let Some(first) = seen.get(&key) {
            let side = if def.class_side { " class" } else { "" };
            let (line, advice) =
                self.first_definition(class_name, def, &package.name, &path, first);
            let message = format!(
                "{class_name}{side} >> {} is already defined in {}{line}{advice}",
                def.selector,
                first.display()
            );
            // Which of the two stays is said here: that the other's category names another package says
            // no more, and would have something else done.
            let method = format!("{class_name}{side} >> {}: ", def.selector);
            self.errors.retain(|e| {
                e.kind != BootErrorKind::Category
                    || e.path != *first
                    || !e.message.starts_with(&method)
            });
            self.errors.push(BootError {
                kind: BootErrorKind::Duplicate,
                path,
                line: def.line,
                column: 1,
                message,
            });
            return;
        }
        seen.insert(key, path.clone());
        if let Some(message) = self.category_problem(class_name, def, &package.name) {
            self.errors.push(BootError {
                kind: BootErrorKind::Category,
                path: path.clone(),
                line: def.line,
                column: 1,
                message,
            });
        }
        if !def.class_side
            && ["=", "hash"].contains(&def.selector.as_str())
            && self.defines_no_equality(class_name)
        {
            self.errors.push(BootError {
                kind: BootErrorKind::ProtectedSemantics,
                path,
                line: def.line,
                column: 1,
                message: format!(
                    "{class_name} >> {}: = and hash of a value are operations of the runtime: no class of the value branch defines them, nor does Object",
                    def.selector
                ),
            });
            return;
        }
        let context = self.context(class_name, def.class_side);
        let options = CompileOptions::with_temporaries(package.temporaries);
        match compile_method_with(&def.node, &context, scope, options) {
            Ok(method) => {
                self.boundary_warnings(class_name, def, &path, &context, &method);
                methods.push(PlannedMethod {
                    class_name: class_name.to_string(),
                    class_side: def.class_side,
                    selector: def.selector.clone(),
                    category: def.category.clone(),
                    package: package.name.clone(),
                    extension,
                    source: def.source.clone(),
                    path,
                    line: def.line,
                    method,
                })
            }
            Err(error) => {
                let (line, column) = method_position(def, error.span);
                let side = if def.class_side { " class" } else { "" };
                self.errors.push(BootError {
                    kind: BootErrorKind::Compile(error.kind),
                    path,
                    line,
                    column,
                    message: format!("{class_name}{side} >> {}: {}", def.selector, error.message),
                });
            }
        }
    }
}

impl<'a> Planner<'a> {
    /// The class names from `name` up its valid superclass chain.
    fn chain(&self, name: &'a str) -> Vec<&'a str> {
        let mut chain = vec![name];
        let mut current = name;
        while let Some(superclass) = self.valid_superclass(current) {
            if chain.contains(&superclass) {
                break;
            }
            chain.push(superclass);
            current = superclass;
        }
        chain
    }

    /// Whether `name` is `Object`, `ValueObject` or a class below it, abstract ones included: the
    /// classes that define neither `=` nor `hash` (§1.7.4).
    fn defines_no_equality(&self, name: &'a str) -> bool {
        name == "Object" || self.chain(name).contains(&"ValueObject")
    }

    /// Records the boundary-capture warnings of a compiled method (slice A13).
    fn boundary_warnings(
        &mut self,
        class_name: &'a str,
        def: &MethodDef,
        path: &Path,
        context: &ClassContext,
        method: &CompiledMethod,
    ) {
        let receiver = ReceiverKind::of_chain(def.class_side, self.chain(class_name));
        let found = method_warnings(
            &def.node,
            method,
            &BoundaryContext {
                table: &self.boundaries,
                receiver,
                class_name,
                instance_variables: &context.instance_variables,
            },
        );
        let side = if def.class_side { " class" } else { "" };
        let found = match found {
            Ok(found) => found,
            Err(no_stack) => {
                self.warnings.push(BootError {
                    kind: BootErrorKind::BoundaryCapture,
                    path: path.to_path_buf(),
                    line: def.line,
                    column: 1,
                    message: format!(
                        "{class_name}{side} >> {}: not checked for captures: {no_stack}",
                        def.selector
                    ),
                });
                return;
            }
        };
        // The warnings' positions in one pass over the method's source, not one each: a method
        // of many capturing blocks costs its size once (slice WS-K78).
        let starts: Vec<usize> = found.iter().map(|warning| warning.span.start).collect();
        let positions = line_columns(&def.source, &starts);
        for (warning, (line, column)) in found.into_iter().zip(positions) {
            self.warnings.push(BootError {
                kind: BootErrorKind::BoundaryCapture,
                path: path.to_path_buf(),
                line: def.line + line - 1,
                column,
                message: format!(
                    "{class_name}{side} >> {}: {}",
                    def.selector, warning.message
                ),
            });
        }
    }
}

/// The text of a generated class-side `initializeDeclaredBindings` (ADR-021 F.1) with, for
/// every rule it quotes, the rule's byte range in that text and its span in the class's file,
/// so that a compile error inside a rule is reported where the rule is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredBindingsSource {
    /// The method source (`pattern body`), ready for `parse_method`.
    pub source: String,
    /// `(start, end, file span)` of every rule's text in `source`, in statement order.
    pub rules: Vec<(usize, usize, Span)>,
}

/// The one-line comment the generated `initializeDeclaredBindings` carries (ADR-021 F.1).
pub const DECLARED_BINDINGS_COMMENT: &str = "Generated from the class header: the facilities of the class-side bindings declared local, dynamic or once, bound before the class-side initialize runs. Regenerated by the boot and by classDefine; not for editing.";

/// The message a block rule is sent before the facility takes it: a rule runs in the accessing
/// process — the first reader of a `local`, the first reader of a `once` —, so it crosses a
/// process boundary and must be a safe callable (§6.9; ADR-021 F.1 says so of the `WriteOnce`
/// rule); an ordinary block stored into the facility, a region-0 object, is refused by the
/// boundary rule at boot (`BoundaryViolation`), which is how this slice found the departure from
/// F.1's table, whose text omits the conversion.
pub const RULE_CONVERSION: &str = " asSafeCallable";

/// The statement that binds one declared facility (ADR-021 F.1's table): `name := ProcessLocal
/// fresh: [ ... ] asSafeCallable` for a `local` with a block rule, `ProcessLocal default: value`
/// for a `local` with a value rule or none (`nil`), `DynamicBinding default: value` for a
/// `dynamic`, `WriteOnce rule: [ ... ] asSafeCallable` for a `once` and `WriteOnce rule: nil` for
/// one that declares no rule (§4.9.4); `None` for `var` and constants. The reader admits only the combinations listed ([`mt_syntax::tonel`]'s module
/// documentation).
pub fn declared_binding_statement(
    name: &str,
    form: ClassSideForm,
    rule: Option<&DeclaredRule>,
) -> Option<String> {
    declared_binding_statement_parts(name, form, rule).map(|(statement, _)| statement)
}

/// [`declared_binding_statement`] with the byte offset of the rule's text in the statement.
fn declared_binding_statement_parts(
    name: &str,
    form: ClassSideForm,
    rule: Option<&DeclaredRule>,
) -> Option<(String, usize)> {
    let facility = form.facility_class()?;
    let (selector, argument) = match (form, rule) {
        (ClassSideForm::Local, Some(rule)) if rule.is_block => {
            ("fresh:", format!("{}{RULE_CONVERSION}", rule.source))
        }
        (ClassSideForm::Local | ClassSideForm::Dynamic, Some(rule)) => {
            ("default:", rule.source.clone())
        }
        (ClassSideForm::Local | ClassSideForm::Dynamic, None) => ("default:", "nil".to_string()),
        (ClassSideForm::Once, Some(rule)) => ("rule:", format!("{}{RULE_CONVERSION}", rule.source)),
        (ClassSideForm::Once, None) => ("rule:", "nil".to_string()),
        (ClassSideForm::Constant | ClassSideForm::Var, _) => return None,
    };
    let prefix = format!("{name} := {facility} {selector} ");
    let offset = prefix.len();
    Some((prefix + &argument, offset))
}

/// The generated `initializeDeclaredBindings` for the bindings `bindings` — `(name, form, rule,
/// the rule's file span)` in statement order —, or `None` when nothing is to be bound. The text
/// is deterministic: the pattern, a newline, a tab and the comment, then one tab-indented
/// statement per binding, separated by `.` and newlines, the last without a period (shown here
/// with the tabs as four spaces):
///
/// ```text
/// initializeDeclaredBindings
///     "Generated from the class header: …"
///     Cache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable.
///     Current := DynamicBinding default: nil
/// ```
pub fn declared_bindings_source(
    bindings: &[(&str, ClassSideForm, Option<&DeclaredRule>, Option<Span>)],
) -> Option<DeclaredBindingsSource> {
    let mut source = format!("{DECLARED_BINDINGS_SELECTOR}\n\t\"{DECLARED_BINDINGS_COMMENT}\"");
    let mut rules = Vec::new();
    let mut any = false;
    for (name, form, rule, file_span) in bindings {
        let Some((statement, offset)) = declared_binding_statement_parts(name, *form, *rule) else {
            continue;
        };
        if any {
            source.push('.');
        }
        any = true;
        source.push_str("\n\t");
        if let (Some(rule), Some(file_span)) = (rule, file_span) {
            let start = source.len() + offset;
            rules.push((start, start + rule.source.len(), *file_span));
        }
        source.push_str(&statement);
    }
    any.then_some(DeclaredBindingsSource { source, rules })
}

impl<'a> Planner<'a> {
    /// Plans the generated class-side `initializeDeclaredBindings` of every valid class with a
    /// `local`, `dynamic` or `once` binding to bind (ADR-021 F.1): the class's own class
    /// variables of those forms in header order, then the class-side instance variables of those
    /// forms declared along the superclass chain, root first — every class of the hierarchy has
    /// a slot of its own for each, so every class binds its own facility. Compiled in the
    /// class-side scope under the class's package policy (the rule blocks run in the class's
    /// scope: `self` is the class), category `class initialization`, source text kept, after the
    /// corpus's methods in plan order. A hand-written method of that selector is a
    /// [`BootErrorKind::Duplicate`]; a rule that does not compile is reported at the rule's
    /// position in the class's file.
    fn generate_declared_bindings(
        &mut self,
        scope: &GlobalNames,
        seen: &mut BTreeMap<(String, bool, String), PathBuf>,
        methods: &mut Vec<PlannedMethod>,
    ) {
        for package in self.packages {
            for class in &package.classes {
                if !self
                    .defs
                    .get(class.name.as_str())
                    .is_some_and(|(d, _)| std::ptr::eq(*d, class))
                    || !self.is_valid(&class.name)
                {
                    continue;
                }
                let name: &'a str = class.name.as_str();
                let Some(generated) = self.declared_bindings_of(name) else {
                    continue;
                };
                let key = (
                    name.to_string(),
                    true,
                    DECLARED_BINDINGS_SELECTOR.to_string(),
                );
                if let Some(first) = seen.get(&key) {
                    let message = format!(
                        // ADR-021 F.1.
                        "{name} class >> {DECLARED_BINDINGS_SELECTOR} is generated from the class header and cannot be defined in the source ({})",
                        first.display()
                    );
                    self.error(BootErrorKind::Duplicate, &class.path, message);
                    continue;
                }
                seen.insert(key, class.path.clone());
                let context = self.context(name, true);
                let options = CompileOptions::with_temporaries(package.temporaries);
                let compiled = mt_syntax::parse_method(&generated.source)
                    .map_err(|e| (CompileErrorKind::Syntax, e.message, e.span))
                    .and_then(|node| {
                        compile_method_with(&node, &context, scope, options)
                            .map_err(|e| (e.kind, e.message, e.span))
                    });
                match compiled {
                    Ok(method) => methods.push(PlannedMethod {
                        class_name: name.to_string(),
                        class_side: true,
                        selector: DECLARED_BINDINGS_SELECTOR.to_string(),
                        category: Some("class initialization".to_string()),
                        package: package.name.clone(),
                        extension: false,
                        source: generated.source,
                        path: class.path.clone(),
                        line: 0,
                        method,
                    }),
                    Err((kind, message, span)) => {
                        // Inside a quoted rule the position is the rule's in the file.
                        let (line, column) = generated
                            .rules
                            .iter()
                            .find(|(start, end, _)| span.start >= *start && span.start <= *end)
                            .map_or((0, 0), |(start, _, file_span)| {
                                let at = file_span.start + (span.start - start);
                                Span::new(at, at).line_column(&class.source)
                            });
                        self.errors.push(BootError {
                            kind: BootErrorKind::Compile(kind),
                            path: class.path.clone(),
                            line,
                            column,
                            message: format!(
                                // ADR-021 F.1.
                                "{name} class >> {DECLARED_BINDINGS_SELECTOR} (generated from the class header): {message}"
                            ),
                        });
                    }
                }
            }
        }
    }

    /// The generated `initializeDeclaredBindings` of `name` (see
    /// [`Planner::generate_declared_bindings`]), or `None` when the class binds no facility.
    fn declared_bindings_of(&self, name: &'a str) -> Option<DeclaredBindingsSource> {
        let def = self.def(name);
        let mut bindings = Vec::new();
        for d in &def.class_side {
            if d.list == ClassSideList::ClassVars && d.form.has_facility() {
                bindings.push((d.name.as_str(), d.form, d.rule.as_ref(), d.rule_span));
            }
        }
        for class in self.chain(name).into_iter().rev() {
            for d in &self.def(class).class_side {
                if d.list == ClassSideList::ClassInstVars && d.form.has_facility() {
                    let file_span = (class == name).then_some(d.rule_span).flatten();
                    bindings.push((d.name.as_str(), d.form, d.rule.as_ref(), file_span));
                }
            }
        }
        declared_bindings_source(&bindings)
    }
}

/// The file position of a span of a method's source: the method's first line is
/// `def.line`; on that line the column counts from the start of the pattern. Counts from the
/// source's start: for one position (a compile error); the boundary warnings take theirs in one
/// pass ([`line_columns`]).
fn method_position(def: &MethodDef, span: Span) -> (usize, usize) {
    let (line, column) = span.line_column(&def.source);
    (def.line + line - 1, column)
}

/// The Symbols in `literals` and in what nests in them.
fn collect_symbols(literals: &[Literal], symbols: &mut BTreeSet<String>) {
    let mut left: Vec<&Literal> = literals.iter().collect();
    while let Some(literal) = left.pop() {
        match literal {
            Literal::Symbol(name) => {
                symbols.insert(name.clone());
            }
            Literal::Array(items) => left.extend(items),
            // A capture-plan literal's names are Symbols of its snapshot Array (ADR-022 J row 3).
            Literal::CapturePlan(names) => symbols.extend(names.iter().cloned()),
            Literal::Block(block) => left.extend(&block.literals),
            Literal::Global(name) => {
                symbols.insert(name.clone());
            }
            Literal::ClassVariable { class_name, name } => {
                symbols.insert(class_name.clone());
                symbols.insert(name.clone());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_syntax::tonel::{GlobalDecl, parse_class, parse_extension};

    fn package(
        name: &str,
        requires: &[&str],
        globals: &[&str],
        classes: &[&str],
        extensions: &[&str],
    ) -> TonelPackage {
        let dir = PathBuf::from(format!("corpus/{name}"));
        let classes = classes
            .iter()
            .map(|text| {
                let class_name = text
                    .split("#name : #")
                    .nth(1)
                    .and_then(|rest| rest.split([',', ' ', '}']).next())
                    .unwrap();
                parse_class(&dir.join(format!("{class_name}.class.st")), text)
                    .unwrap_or_else(|e| panic!("{e}"))
            })
            .collect();
        let extensions = extensions
            .iter()
            .map(|text| {
                let class_name = text
                    .split("#name : #")
                    .nth(1)
                    .and_then(|rest| rest.split([',', ' ', '}']).next())
                    .unwrap();
                parse_extension(&dir.join(format!("{class_name}.extension.st")), text)
                    .unwrap_or_else(|e| panic!("{e}"))
            })
            .collect();
        TonelPackage {
            name: name.to_string(),
            requires: requires.iter().map(|s| s.to_string()).collect(),
            temporaries: mt_syntax::TemporariesPolicy::default(),
            class_variables: ClassVariablesPolicy::default(),
            globals: globals
                .iter()
                .map(|s| GlobalDecl {
                    name: s.trim_end_matches('!').to_string(),
                    class_name: s
                        .ends_with('!')
                        .then(|| format!("{}Class", s.trim_end_matches('!'))),
                })
                .collect(),
            comment: None,
            classes,
            extensions,
            manifest_source: format!("Package {{ #name : #'{name}' }}"),
            dir,
        }
    }

    fn kernel() -> Vec<TonelPackage> {
        vec![
            package(
                "Kernel-Objects",
                &[],
                &["Transcript!", "Smalltalk"],
                &[
                    "\"The root.\"\nClass { #name : #Object, #superclass : nil }\nObject >> yourself [ ^ self ]\nObject >> isPoint [ ^ false ]\nObject class >> describe [ ^ Transcript show: self name ]",
                    "Class { #name : #IdentityObject, #superclass : #Object }",
                    "Class { #name : #Behavior, #superclass : #IdentityObject, #instVars : [ 'superclass', 'methodDict', 'format' ] }\nBehavior >> superclass [ ^ superclass ]",
                    "Class { #name : #ClassDescription, #superclass : #Behavior, #instVars : [ 'organization' ] }",
                    "Class { #name : #Class, #superclass : #ClassDescription, #instVars : [ 'name', 'classPool' ] }\nClass >> name [ ^ name ]",
                    "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
                    "Class { #name : #Registry, #superclass : #IdentityObject, #instVars : [ 'entries' ], #classVars : [ 'Default' ], #classInstVars : [ 'instanceCount' ] }\nRegistry class >> default [ ^ Default ifNil: [ Default := self new ] ]\nRegistry class >> noteInstance [ instanceCount := (instanceCount ifNil: [ 0 ]) + 1. ^ instanceCount ]\nRegistry >> entries [ ^ entries ]\nRegistry >> resetter [ ^ [ Default := nil ] ]",
                ],
                &[],
            ),
            package(
                "Kernel-Values",
                &["Kernel-Objects"],
                &[],
                &[
                    "\"A pair.\"\nClass { #name : #Point, #superclass : #ValueObject, #kind : #value, #fields : [ #x, #y ], #equalityKey : [ #x ], #constraints : { #x : #number }, #category : 'Kernel-Values' }\n{ #category : #accessing }\nPoint >> x [ ^ x ]\nPoint >> + aPoint [ ^ Point x: x + aPoint x y: y + aPoint y ]\nPoint class >> x: ax y: ay [ ^ self basicNew setX: ax y: ay ]\nPoint >> setX: ax y: ay [ x := ax. y := ay ]\nPoint >> isPoint [ ^ true ]\nPoint >> symbols [ ^ #(#alpha beta) , { #gamma } ]",
                    "Class { #name : #Point3 , #superclass : #Point, #kind : #value, #fields : [ #z ] }\nPoint3 >> z [ ^ z + x ]",
                    "Class { #name : #Text, #superclass : #ValueObject, #kind : #value, #domain : #text, #type : #variableByte }",
                ],
                &[
                    "Extension { #name : #Object }\n{ #category : #'*Kernel-Values' }\nObject >> asPoint [ ^ Point x: 0 y: 0 ]\n{ #category : #'*Kernel-Values-points' }\nObject class >> pointClass [ ^ Point ]",
                ],
            ),
        ]
    }

    #[test]
    fn methods_compile_under_their_package_policy() {
        // ADR-012 §6: #immutable by default, #classic as the package's choice; an extension
        // follows the package that defines it.
        let reassigning = "Class { #name : #Counter, #superclass : nil, #instVars : [ 'n' ] }
Counter >> bump [ | t | t := n. t := t + 1. n := t ]";
        let extension = "Extension { #name : #Counter }
{ #category : #'*Native-Extension' }
Counter >> twice [ | t | t := 1. t := t + 1. ^ t ]";
        let mut classic = package("Legacy-Thing", &[], &[], &[reassigning], &[]);
        classic.temporaries = mt_syntax::TemporariesPolicy::Classic;
        let plan = BootPlan::build(std::slice::from_ref(&classic), &BootOptions::default());
        assert!(plan.is_ok(), "{:#?}", plan.errors);
        let method = &plan.methods[0].method;
        assert_eq!(method.temps[0].kind, mt_bytecode::TempKind::Temporary);

        let immutable = package("Native-Thing", &[], &[], &[reassigning], &[]);
        let plan = BootPlan::build(std::slice::from_ref(&immutable), &BootOptions::default());
        assert_eq!(plan.errors.len(), 1, "{:#?}", plan.errors);
        let error = &plan.errors[0];
        assert_eq!(
            error.kind,
            BootErrorKind::Compile(CompileErrorKind::Policy(
                mt_compiler::PolicyRule::ReassignedBinding
            ))
        );
        assert!(error.message.contains("declare `| var t |`"), "{error}");

        let host = package("Legacy-Thing", &[], &[], &[reassigning], &[]);
        let mut host = host;
        host.temporaries = mt_syntax::TemporariesPolicy::Classic;
        let extending = package(
            "Native-Extension",
            &["Legacy-Thing"],
            &[],
            &[],
            &[extension],
        );
        let plan = BootPlan::build(&[host, extending], &BootOptions::default());
        assert_eq!(plan.errors.len(), 1, "{:#?}", plan.errors);
        assert!(
            plan.errors[0].message.contains("Counter >> twice"),
            "{}",
            plan.errors[0]
        );
    }

    #[test]
    fn var_declarations_follow_the_markers_and_the_package_policy() {
        // ADR-014 §2: only the entries marked `var` stay mutable; §6: under
        // `#classVariables : #classic` every class-side variable does.
        let fixture = "Class { #name : #Fixture, #superclass : nil, #classVars : [ 'Limit', 'var Hits' ], #classInstVars : [ 'origin', 'var visits' ] }
Fixture class >> initialize [ Limit := 10. Hits := 0. origin := #boot. visits := 0 ]
Fixture class >> hit [ Hits := Hits + 1. visits := visits + 1 ]";
        let native = package("Native-Thing", &[], &[], &[fixture], &[]);
        let plan = BootPlan::build(std::slice::from_ref(&native), &BootOptions::default());
        assert!(plan.is_ok(), "{:#?}", plan.errors);
        let class = plan.class("Fixture").unwrap();
        assert_eq!(class.class_vars, ["Limit", "Hits"]);
        assert_eq!(class.class_inst_vars, ["origin", "visits"]);
        assert_eq!(class.var_declarations(), ["Hits", "visits"]);
        assert!(plan.symbols.contains("Hits") && plan.symbols.contains("visits"));
        assert!(plan.symbols.contains("var"));

        let mut classic = package("Legacy-Thing", &[], &[], &[fixture], &[]);
        classic.class_variables = ClassVariablesPolicy::Classic;
        let plan = BootPlan::build(std::slice::from_ref(&classic), &BootOptions::default());
        assert!(plan.is_ok(), "{:#?}", plan.errors);
        assert_eq!(
            plan.class("Fixture").unwrap().var_declarations(),
            ["Limit", "Hits", "origin", "visits"]
        );
    }

    #[test]
    fn plans_hierarchy_layouts_and_methods() {
        let plan = BootPlan::build(&kernel(), &BootOptions::default());
        assert!(plan.is_ok(), "{:#?}", plan.errors);
        assert_eq!(plan.packages, ["Kernel-Objects", "Kernel-Values"]);
        let names: Vec<&str> = plan.classes.iter().map(|c| c.name.as_str()).collect();
        // Depth first from the root; siblings in definition order.
        assert_eq!(
            names,
            [
                "Object",
                "IdentityObject",
                "Behavior",
                "ClassDescription",
                "Class",
                "Registry",
                "ValueObject",
                "Point",
                "Point3",
                "Text"
            ]
        );
        let text = plan.class("Text").unwrap();
        assert_eq!(text.domain.as_deref(), Some("text"));
        assert_eq!(text.shape, InstanceShape::Bytes);
        assert!(text.layout.instance.is_empty());
        // Class-like layouts start with the runtime slots of a class object.
        let runtime_slots: Vec<String> = CLASS_OBJECT_SLOT_NAMES
            .iter()
            .map(|s| s.to_string())
            .collect();
        let with_runtime_slots = |names: &[&str]| -> Vec<String> {
            runtime_slots
                .iter()
                .cloned()
                .chain(names.iter().map(|s| s.to_string()))
                .collect()
        };
        let behavior = plan.class("Behavior").unwrap();
        assert_eq!(
            behavior.layout.instance,
            with_runtime_slots(&["superclass", "methodDict", "format"])
        );
        assert_eq!(behavior.own_slots, ["superclass", "methodDict", "format"]);
        let class = plan.class("Class").unwrap();
        assert_eq!(
            class.layout.instance,
            with_runtime_slots(&[
                "superclass",
                "methodDict",
                "format",
                "organization",
                "name",
                "classPool"
            ])
        );
        assert_eq!(class.depth, 4);
        // Metaclass layout: Class's instance layout, then class-instance variables.
        let registry = plan.class("Registry").unwrap();
        assert_eq!(
            registry.layout.class_side,
            with_runtime_slots(&[
                "superclass",
                "methodDict",
                "format",
                "organization",
                "name",
                "classPool",
                "instanceCount"
            ])
        );
        assert_eq!(registry.layout.instance, ["entries"]);
        assert_eq!(registry.class_vars, ["Default"]);
        assert!(registry.declarations.is_empty());
        // Value classes use their fields as slots and keep descriptor data.
        let point3 = plan.class("Point3").unwrap();
        assert_eq!(point3.layout.instance, ["x", "y", "z"]);
        assert_eq!(point3.own_slots, ["z"]);
        assert_eq!(point3.kind, ClassKind::Value);
        let point = plan.class("Point").unwrap();
        assert_eq!(point.equality_key, ["x"]);
        assert_eq!(point.constraints, [("x".to_string(), "number".to_string())]);
        assert_eq!(point.domain, None);
        assert_eq!(point.package, "Kernel-Values");
        assert_eq!(point.comment.as_deref(), Some("A pair."));
        assert_eq!(point.depth, 2);
        assert_eq!(
            plan.class("Object").unwrap().layout.class_side,
            class.layout.instance
        );

        // Methods: all compiled, with the right contexts.
        assert_eq!(plan.summary.methods, 18);
        assert_eq!(plan.summary.class_side_methods, 5);
        assert_eq!(plan.summary.extension_methods, 2);
        let z = plan
            .methods_of("Point3", false)
            .find(|m| m.selector == "z")
            .unwrap();
        let text = mt_bytecode::disassemble_method(&z.method);
        assert!(text.contains("pushReceiverVariable 2"), "{text}");
        assert!(text.contains("pushReceiverVariable 0"), "{text}");
        let note = plan
            .methods_of("Registry", true)
            .find(|m| m.selector == "noteInstance")
            .unwrap();
        let text = mt_bytecode::disassemble_method(&note.method);
        assert!(text.contains("pushReceiverVariable 22"), "{text}");
        assert_eq!(note.method.class_name, "Registry class");
        let as_point = plan
            .methods_of("Object", false)
            .find(|m| m.selector == "asPoint")
            .unwrap();
        assert!(as_point.extension);
        assert_eq!(as_point.package, "Kernel-Values");
        assert!(as_point.path.ends_with("Object.extension.st"));
        assert_eq!(as_point.category.as_deref(), Some("*Kernel-Values"));
        let describe = plan
            .methods_of("Object", true)
            .find(|m| m.selector == "describe")
            .unwrap();
        assert!(
            describe
                .method
                .literals
                .contains(&Literal::Global("Transcript".into()))
        );

        // Symbols and globals.
        for symbol in [
            "Point",
            "Registry",
            "x",
            "y",
            "z",
            "entries",
            "Default",
            "instanceCount",
            "x:y:",
            "alpha",
            "beta",
            "gamma",
            "setX:y:",
            "yourself",
            "Transcript",
        ] {
            assert!(plan.symbols.contains(symbol), "{symbol}");
        }
        for global in ["Object", "Point", "Transcript", "Smalltalk"] {
            assert!(plan.globals.contains(global), "{global}");
        }
        assert!(!plan.globals.contains("x"));
        assert_eq!(
            plan.global_instances,
            [("Transcript".to_string(), "TranscriptClass".to_string())]
        );
        assert_eq!(plan.summary.packages, 2);
        assert_eq!(plan.summary.classes, 10);
        assert_eq!(plan.summary.value_classes, 4);
        // `resetter`'s block; `ifNil:`'s literal blocks are inlined (ADR-004's amendment of slice
        // WS-K90).
        assert_eq!(plan.summary.blocks, 1);
        assert!(plan.summary.literals > 0 && plan.summary.bytecode_bytes > 0);
        assert_eq!(plan.summary.symbols, plan.symbols.len());
        assert_eq!(plan.summary.errors, 0);
        let text = plan.summary.to_string();
        assert!(
            text.starts_with(
                "2 packages, 10 classes (4 value classes), 18 methods (5 class-side, 2 extensions)"
            ),
            "{text}"
        );
    }

    /// §28.3, ADR-014: a class variable and a class-side instance variable of one name in two classes
    /// of one line, as far as the forms go together, in every pair of forms.
    #[test]
    fn a_class_variable_and_a_class_side_instance_variable_of_one_name() {
        let forms = [
            "X",
            "var X",
            "local X := [ 7 ]",
            "dynamic X := 7",
            "once X := [ 7 ]",
        ];
        let plain = |form: &str| form.ends_with('X');
        for (upper, lower) in [
            ("classVars", "classInstVars"),
            ("classInstVars", "classVars"),
        ] {
            for (above, below) in forms.iter().flat_map(|a| forms.iter().map(move |b| (a, b))) {
                let mut packages = kernel();
                for (name, superclass, key, form) in [
                    ("Upper", "Object", upper, above),
                    ("Middle", "Upper", "instVars", &"own"),
                    ("Lower", "Middle", lower, below),
                ] {
                    let source = format!(
                        "Class {{ #name : #{name}, #superclass : #{superclass}, #{key} : [ '{form}' ] }}"
                    );
                    let path = format!("corpus/Kernel-Values/{name}.class.st");
                    let class = parse_class(Path::new(&path), &source).unwrap();
                    packages[1].classes.push(class);
                }
                let plan = BootPlan::build(&packages, &BootOptions::default());
                let refused: Vec<_> = plan
                    .errors
                    .iter()
                    .filter(|error| error.message.contains("the two do not go together"))
                    .collect();
                let agree = if upper == "classVars" {
                    plain(above) == plain(below)
                } else {
                    plain(above) && plain(below)
                };
                assert_eq!(refused.is_empty(), agree, "{upper} {above}, {below}");
                if let [error] = refused[..] {
                    assert!(
                        error
                            .message
                            .contains("X of Lower: Upper above it has a class"),
                        "{}",
                        error.message
                    );
                }
            }
        }
    }

    #[test]
    fn class_variables_are_visible_only_down_the_chain() {
        // `Default` belongs to Registry; a Point method referring to it is undeclared, while
        // a Registry subclass sees it.
        let mut packages = kernel();
        let extra = parse_class(
            Path::new("corpus/Kernel-Values/Extra.class.st"),
            "Class { #name : #Extra, #superclass : #Point, #kind : #value }\nExtra >> registry [ ^ Default ]",
        )
        .unwrap();
        let sub = parse_class(
            Path::new("corpus/Kernel-Values/SubRegistry.class.st"),
            "Class { #name : #SubRegistry, #superclass : #Registry }\nSubRegistry >> default [ ^ Default ]\nSubRegistry class >> reset [ Default := nil ]",
        )
        .unwrap();
        packages[1].classes.push(extra);
        packages[1].classes.push(sub);
        let plan = BootPlan::build(&packages, &BootOptions::default());
        assert_eq!(plan.errors.len(), 1, "{:#?}", plan.errors);
        assert!(
            plan.errors[0]
                .message
                .contains("Extra >> registry: undeclared variable Default")
        );
        let default = plan.methods_of("SubRegistry", false).next().unwrap();
        assert!(default.method.literals.contains(&Literal::ClassVariable {
            class_name: "Registry".into(),
            name: "Default".into(),
        }));
        assert!(plan.methods_of("SubRegistry", true).next().is_some());
    }

    /// A method that two files define: the message says which one stays, by the packages that the categories name.
    #[test]
    fn of_two_definitions_of_a_method_the_one_in_its_categorys_package_stays() {
        let object = [
            "Class { #name : #Object, #superclass : nil }",
            "Class { #name : #IdentityObject, #superclass : #Object }",
        ];
        let message = |shop: &str, more: &str| {
            let extension = |text: &str| format!("Extension {{ #name : #Object }}\n{text}");
            let (shop, more) = (extension(shop), extension(more));
            let plan = BootPlan::build(
                &[
                    package("Kernel-Objects", &[], &[], &object, &[]),
                    package("Shop", &["Kernel-Objects"], &[], &[], &[&shop]),
                    package("More", &["Shop"], &[], &[], &[&more]),
                ],
                &BootOptions::default(),
            );
            let errors: Vec<_> = plan.errors.iter().map(|e| e.message.clone()).collect();
            assert_eq!(errors.len(), 1, "{errors:?}");
            let (_, advice) = errors[0].split_once(", with ").unwrap();
            advice.to_string()
        };
        // A path as the system writes it, as in every message of the build.
        let file = |package: &str| {
            let directory = PathBuf::from(format!("corpus/{package}"));
            directory.join("Object.extension.st").display().to_string()
        };
        let (shop, more) = (file("Shop"), file("More"));
        let in_more = "{ #category : #'*More-x' }\nObject >> early [ ^ 1 ]";
        let in_shop = "{ #category : #'*Shop-x' }\nObject >> early [ ^ 1 ]";
        assert_eq!(
            message(in_more, in_more),
            format!(
                "the same text: there in `*More-x`, here in `*More-x`. Keep it in {more}, for its category there is one of More, and delete it in {shop}"
            )
        );
        assert_eq!(
            message(in_shop, "{ #category : #x }\nObject >> early [ ^ 2 ]"),
            format!(
                "another text: there in `*Shop-x`, here in `x`. Keep it in {shop}, for its category there is one of Shop, and delete it in {more}"
            )
        );
        assert_eq!(
            message(in_shop, in_more),
            "the same text: there in `*Shop-x`, here in `*More-x`. Each is where its category puts it, so a save in another category was interrupted between the two files. Delete it in the one whose category you don't want"
        );
        assert_eq!(
            message(in_more, in_shop),
            "the same text: there in `*More-x`, here in `*Shop-x`. Delete it in one of the two, and give the other one a category that names its package"
        );
    }

    /// A class's own file and its package's extension file of it take the same categories: the one stays where the
    /// tools write it.
    #[test]
    fn of_two_definitions_in_one_package_the_one_where_the_tools_write_it_stays() {
        let object = [
            "Class { #name : #Object, #superclass : nil }",
            "Class { #name : #IdentityObject, #superclass : #Object }",
        ];
        let file = |kind: &str| {
            let directory = PathBuf::from("corpus/Shop");
            directory
                .join(format!("Order.{kind}.st"))
                .display()
                .to_string()
        };
        for (category, keep, delete, star) in [
            ("'*Shop-x'", "extension", "class", "a"),
            ("x", "class", "extension", "no"),
        ] {
            let method = format!("{{ #category : #{category} }}\nOrder >> early [ ^ 1 ]");
            let class =
                format!("Class {{ #name : #Order, #superclass : #IdentityObject }}\n{method}");
            let extension = format!("Extension {{ #name : #Order }}\n{method}");
            let plan = BootPlan::build(
                &[
                    package("Kernel-Objects", &[], &[], &object, &[]),
                    package("Shop", &["Kernel-Objects"], &[], &[&class], &[&extension]),
                ],
                &BootOptions::default(),
            );
            let errors: Vec<_> = plan.errors.iter().map(|e| e.message.clone()).collect();
            let expected = format!(
                "Keep it in {}, where the tools write a method with {star} star, and delete it in {}",
                file(keep),
                file(delete)
            );
            assert!(
                matches!(&errors[..], [one] if one.ends_with(&expected)),
                "{expected}: {errors:?}"
            );
        }
    }

    /// The category of a method names the package in whose directory it stands: the message says what
    /// it names and what to write, for every method at once. `PackageCategoryTest` in the corpus has the
    /// same sentences.
    #[test]
    fn a_category_that_names_another_package_is_refused_with_the_one_to_write() {
        let object = [
            "Class { #name : #Object, #superclass : nil }",
            "Class { #name : #IdentityObject, #superclass : #Object }",
        ];
        let order = ["Class { #name : #Order, #superclass : #IdentityObject }
{ #category : #'*Nowhere-adding' }
Order >> a [ ^ 1 ]
{ #category : #'*Shop-adding' }
Order >> own [ ^ 1 ]
{ #category : #'*Shop-Core' }
Order class >> b [ ^ 1 ]
{ #category : #adding }
Order >> right [ ^ 1 ]
Order >> bare [ ^ 1 ]"];
        let shop = ["Extension { #name : #Object }
{ #category : #'*Shop-Core---asking' }
Object >> c [ ^ 1 ]
{ #category : #'Core-asking' }
Object >> d [ ^ 1 ]
{ #category : #'*Shop-more' }
Object >> e [ ^ 1 ]"];
        let core = ["Extension { #name : #Object }
{ #category : #'*Kernel-Objects-shop' }
Object >> f [ ^ 1 ]
{ #category : #accessing }
Object class >> g [ ^ 1 ]
{ #category : #'*shop-core-asking' }
Object >> h [ ^ 1 ]
Object >> i [ ^ 1 ]
{ #category : #'*Nowhere' }
Object >> j [ ^ 1 ]
{ #category : #'*Shop-Core' }
Object >> k [ ^ 1 ]
{ #category : #'*Shop-Core-a-b' }
Object >> l [ ^ 1 ]"];
        let plan = BootPlan::build(
            &[
                package("Kernel-Objects", &[], &[], &object, &[]),
                package("Shop", &["Kernel-Objects"], &[], &order, &shop),
                package("Shop-Core", &["Shop"], &[], &[], &core),
            ],
            &BootOptions::default(),
        );
        assert!(
            (plan.errors.iter()).all(|e| e.kind == BootErrorKind::Category),
            "{:#?}",
            plan.errors
        );
        let messages: Vec<&str> = plan.errors.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(
            messages,
            [
                "Order >> a: Order is a class of Shop itself, and `*Nowhere-adding` names no package (capitals count). Write a protocol without a star",
                "Order class >> b: Order is a class of Shop itself, and `*Shop-Core` names Shop-Core, the longest name of a package that is there. Write a protocol without a star",
                "Object >> c: Shop adds this method to a class of Kernel-Objects, so its category has to name Shop, and `*Shop-Core---asking` names Shop-Core, the longest name of a package that is there. Write { #category : #'*Shop-asking' }, or move the method into the folder of Shop-Core if it is that one's",
                "Object >> d: Shop adds this method to a class of Kernel-Objects, so its category has to name Shop, and `Core-asking` names none. Write { #category : #'*Shop' }",
                "Object >> f: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and `*Kernel-Objects-shop` names Kernel-Objects. Write { #category : #'*Shop-Core-shop' }",
                "Object class >> g: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and `accessing` names none. Write { #category : #'*Shop-Core-accessing' }",
                "Object >> h: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and `*shop-core-asking` names no package (capitals count). Write { #category : #'*Shop-Core-asking' }",
                "Object >> i: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and it has none. Write { #category : #'*Shop-Core' }",
                "Object >> j: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and `*Nowhere` names no package (capitals count). Write { #category : #'*Shop-Core' }",
            ]
        );
        assert_eq!(plan.errors[0].line, 3);
    }

    #[test]
    fn options_add_globals_and_primitive_effects() {
        let mut packages = kernel();
        packages[1].classes[0].methods.clear();
        let source = parse_class(
            Path::new("corpus/Kernel-Values/Point.class.st"),
            "Class { #name : #Point, #superclass : #ValueObject, #kind : #value, #fields : [ #x, #y ] }\nPoint >> digest [ <primitive: #valueHash> ^ Processor fail ]",
        )
        .unwrap();
        packages[1].classes[0] = source;
        let plan = BootPlan::build(&packages, &BootOptions::default());
        assert_eq!(plan.errors.len(), 1, "{:#?}", plan.errors);
        assert_eq!(
            plan.errors[0].kind,
            BootErrorKind::Compile(CompileErrorKind::UndeclaredVariable)
        );
        assert!(
            plan.errors[0]
                .message
                .contains("Point >> digest: undeclared variable Processor"),
            "{}",
            plan.errors[0]
        );
        let column = packages[1].classes[0].methods[0]
            .source
            .find("Processor")
            .unwrap()
            + 1;
        assert_eq!(
            (plan.errors[0].line, plan.errors[0].column),
            (2, column),
            "{}",
            plan.errors[0]
        );
        assert!(plan.errors[0].to_string().starts_with(&format!(
            "corpus/Kernel-Values/Point.class.st:2:{column}: Point >> digest"
        )));

        let options = BootOptions {
            extra_globals: vec!["Processor".into()],
            primitive_effects: [("valueHash".to_string(), EffectCategory::Pure)]
                .into_iter()
                .collect(),
            ..BootOptions::default()
        };
        let plan = BootPlan::build(&packages, &options);
        assert!(plan.is_ok(), "{:#?}", plan.errors);
        let digest = plan
            .methods_of("Point", false)
            .find(|m| m.selector == "digest")
            .unwrap();
        assert_eq!(
            digest.method.primitive.as_ref().unwrap().effect,
            EffectCategory::Pure
        );
        assert!(plan.globals.contains("Processor"));
    }

    #[test]
    fn reports_hierarchy_and_duplicate_errors_and_keeps_going() {
        let packages = vec![
            package(
                "Broken",
                &[],
                &[],
                &[
                    "Class { #name : #Object, #superclass : nil, #instVars : [ 'a' ] }\nObject >> a [ ^ a ]",
                    "Class { #name : #IdentityObject, #superclass : #Object }",
                    "Class { #name : #Orphan, #superclass : #Missing }\nOrphan >> foo [ ^ 1 ]",
                    "Class { #name : #Loop1, #superclass : #Loop2 }",
                    "Class { #name : #Loop2, #superclass : #Loop1 }\nLoop2 >> foo [ ^ 1 ]",
                    "Class { #name : #Shadow, #superclass : #IdentityObject, #instVars : [ 'a', 'b' ], #classInstVars : [ 'c' ] }",
                    "Class { #name : #Shadow2, #superclass : #Shadow, #classInstVars : [ 'c' ], #classVars : [ 'V' ] }",
                    "Class { #name : #Shadow3, #superclass : #Shadow2, #classVars : [ 'V' ] }\nShadow3 >> foo [ ^ 1 ]\nShadow3 >> bar [ ^ zork ]\nShadow3 >> broken [ ^ 1. 2 ]",
                ],
                &[
                    "Extension { #name : #Object }\nObject >> a [ ^ 2 ]\nObject >> fresh [ ^ 3 ]",
                    "Extension { #name : #Nowhere }\nNowhere >> foo [ ^ 1 ]",
                    "Extension { #name : #Shadow3 }\nShadow3 >> foo [ ^ 2 ]",
                ],
            ),
            package(
                "Again",
                &["Broken"],
                &[],
                &["Class { #name : #Object, #superclass : nil }"],
                &[],
            ),
        ];
        let plan = BootPlan::build(&packages, &BootOptions::default());
        let messages: Vec<String> = plan.errors.iter().map(ToString::to_string).collect();
        let expect = |fragment: &str, kind: BootErrorKind| {
            let error = plan
                .errors
                .iter()
                .find(|e| e.message.contains(fragment))
                .unwrap_or_else(|| panic!("no error containing {fragment:?} in {messages:#?}"));
            assert_eq!(error.kind, kind, "{error}");
            error
        };
        expect(
            "superclass Missing of Orphan is not defined",
            BootErrorKind::Hierarchy,
        );
        let cycle = expect("is a cycle", BootErrorKind::Hierarchy);
        assert!(cycle.message.contains("Loop"), "{cycle}");
        expect(
            "instance variable a of Shadow is already defined",
            BootErrorKind::Hierarchy,
        );
        expect(
            "class-instance variable c of Shadow2 is already defined",
            BootErrorKind::Hierarchy,
        );
        expect(
            "class variable V of Shadow3 is already defined in Shadow2",
            BootErrorKind::Hierarchy,
        );
        let duplicate_class = expect(
            "class Object is already defined in package Broken",
            BootErrorKind::Duplicate,
        );
        assert!(
            duplicate_class.path.ends_with("Again/Object.class.st"),
            "{duplicate_class}"
        );
        let duplicate_method = expect("Object >> a is already defined", BootErrorKind::Duplicate);
        assert!(
            duplicate_method.path.ends_with("Object.extension.st"),
            "{duplicate_method}"
        );
        assert_eq!(duplicate_method.line, 2);
        expect(
            "Shadow3 >> foo is already defined",
            BootErrorKind::Duplicate,
        );
        expect("extension of Nowhere", BootErrorKind::Hierarchy);
        let undeclared = expect(
            "undeclared variable zork",
            BootErrorKind::Compile(CompileErrorKind::UndeclaredVariable),
        );
        assert_eq!(undeclared.line, 3, "{undeclared}");
        expect(
            "statement after ^",
            BootErrorKind::Compile(CompileErrorKind::Policy(
                mt_compiler::PolicyRule::StatementAfterReturn,
            )),
        );
        assert_eq!(plan.errors.len(), 11, "{messages:#?}");
        // Valid classes and methods are still planned.
        let names: Vec<&str> = plan.classes.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            ["Object", "IdentityObject", "Shadow", "Shadow2", "Shadow3"]
        );
        assert_eq!(
            plan.class("Shadow").unwrap().layout.instance,
            ["a", "a", "b"]
        );
        let selectors: Vec<&str> = plan.methods.iter().map(|m| m.selector.as_str()).collect();
        assert_eq!(selectors, ["a", "foo", "fresh"]);
        assert!(!plan.is_ok());
        assert_eq!(plan.summary.errors, 11);
        // Errors without a position print only the path.
        let orphan = expect("Orphan", BootErrorKind::Hierarchy);
        // The path as the platform joins and shows it: `corpus/Broken\Orphan.class.st` on
        // Windows (ADR-024 C.1).
        let path = PathBuf::from("corpus/Broken").join("Orphan.class.st");
        assert_eq!(
            orphan.to_string(),
            format!(
                "{}: superclass Missing of Orphan is not defined in the corpus",
                path.display()
            )
        );
        assert!(plan.class("Orphan").is_none());
    }

    #[test]
    fn class_like_layouts_start_with_the_runtime_slots() {
        assert_eq!(CLASS_OBJECT_SLOT_NAMES.len(), class_object::SLOT_COUNT);
        assert_eq!(
            CLASS_OBJECT_SLOT_NAMES[class_object::THIS_CLASS],
            "<thisClass>"
        );
        assert!(CLASS_OBJECT_SLOT_NAMES.iter().all(|n| n.starts_with('<')));
        // Without a `Class` in the corpus every class-side layout is the runtime slots plus
        // the class-instance variables; `Metaclass` gets the prefix on its own.
        let packages = vec![package(
            "Tiny",
            &[],
            &[],
            &[
                "Class { #name : #Object, #superclass : nil }",
                "Class { #name : #IdentityObject, #superclass : #Object }",
                "Class { #name : #Metaclass, #superclass : #IdentityObject, #instVars : [ 'extra' ] }",
                "Class { #name : #Counter, #superclass : #IdentityObject, #classInstVars : [ 'count' ] }\nCounter class >> bump [ count := (count ifNil: [ 0 ]) + 1 ]",
            ],
            &[],
        )];
        let plan = BootPlan::build(&packages, &BootOptions::default());
        assert!(plan.is_ok(), "{:#?}", plan.errors);
        let expected: Vec<String> = CLASS_OBJECT_SLOT_NAMES
            .iter()
            .map(|s| s.to_string())
            .chain(["count".to_string()])
            .collect();
        assert_eq!(plan.class("Counter").unwrap().layout.class_side, expected);
        assert_eq!(
            plan.class("Metaclass").unwrap().layout.instance.len(),
            class_object::SLOT_COUNT + 1
        );
        assert_eq!(plan.class("Metaclass").unwrap().own_slots, ["extra"]);
        let bump = plan.methods_of("Counter", true).next().unwrap();
        let text = mt_bytecode::disassemble_method(&bump.method);
        assert!(
            text.contains(&format!(
                "pushReceiverVariable {}",
                class_object::SLOT_COUNT
            )),
            "{text}"
        );
        // A class-like class that inherits instance variables is a hierarchy error.
        let packages = vec![package(
            "Bad",
            &[],
            &[],
            &[
                "Class { #name : #Object, #superclass : nil, #instVars : [ 'a' ] }",
                "Class { #name : #IdentityObject, #superclass : #Object }",
                "Class { #name : #Class, #superclass : #IdentityObject }",
            ],
            &[],
        )];
        let plan = BootPlan::build(&packages, &BootOptions::default());
        assert_eq!(plan.errors.len(), 1, "{:#?}", plan.errors);
        assert!(
            plan.errors[0]
                .message
                .contains("Class inherits instance variables")
        );
        assert_eq!(plan.errors[0].kind, BootErrorKind::Hierarchy);
        let options = BootOptions::default();
        assert!(options.include_sources);
        assert_eq!(options.hash_salt, mt_heap::HeapConfig::default().hash_salt);
        assert_eq!(options.id_key, mt_heap::HeapConfig::default().id_key);
    }

    #[test]
    fn corpus_hash_depends_on_sources_not_paths() {
        let packages = kernel();
        let plan = BootPlan::build(&packages, &BootOptions::default());
        assert_eq!(plan.corpus_hash, BootPlan::corpus_hash(&packages));
        assert_eq!(plan.corpus_hash_hex().len(), 64);
        let mut moved = kernel();
        moved[0].dir = PathBuf::from("elsewhere");
        for class in &mut moved[0].classes {
            class.path = PathBuf::from("elsewhere/x.class.st");
        }
        assert_eq!(BootPlan::corpus_hash(&moved), plan.corpus_hash);
        let mut edited = kernel();
        edited[1].classes[0].source.push(' ');
        assert_ne!(BootPlan::corpus_hash(&edited), plan.corpus_hash);
        let mut reordered = kernel();
        reordered.swap(0, 1);
        assert_ne!(BootPlan::corpus_hash(&reordered), plan.corpus_hash);
        assert_eq!(BootPlan::corpus_hash(&[]), crate::sha256::sha256(b""));
    }

    #[test]
    fn empty_corpus_is_an_empty_plan() {
        let plan = BootPlan::build(&[], &BootOptions::default());
        assert!(plan.is_ok());
        assert!(plan.classes.is_empty() && plan.methods.is_empty() && plan.symbols.is_empty());
        assert_eq!(plan.summary, BootSummary::default());
        assert_eq!(plan.corpus_hash, crate::sha256::sha256(b""));
        assert_eq!(
            plan.summary.to_string(),
            "0 packages, 0 classes (0 value classes), 0 methods (0 class-side, 0 extensions), 0 blocks, 0 literals, 0 bytecode bytes, 0 symbols, 0 globals, 0 errors, 0 warnings"
        );
    }

    #[test]
    fn plans_a_corpus_directory() {
        let dir = mt_scratch::path("mt-boot-plan");
        std::fs::create_dir_all(dir.join("Kernel-Objects")).unwrap();
        std::fs::write(
            dir.join("Kernel-Objects/package.st"),
            "Package { #name : #'Kernel-Objects' }",
        )
        .unwrap();
        std::fs::write(
            dir.join("Kernel-Objects/Object.class.st"),
            "Class { #name : #Object, #superclass : nil }\nObject >> yourself [ ^ self ]",
        )
        .unwrap();
        let plan = plan_corpus(&dir, &BootOptions::default()).unwrap();
        assert!(plan.is_ok());
        assert_eq!(plan.summary.methods, 1);
        assert!(
            plan.methods[0]
                .path
                .ends_with("Kernel-Objects/Object.class.st")
        );
        std::fs::write(dir.join("Kernel-Objects/package.st"), "Package { }").unwrap();
        let error = plan_corpus(&dir, &BootOptions::default()).unwrap_err();
        assert!(error.message.contains("missing header key #name"));
    }

    #[test]
    fn escape_schemas_account_for_stored_fields_and_exempt_runtime_handled_ones() {
        let packages = vec![package(
            "Kernel",
            &[],
            &[],
            &[
                "Class { #name : #Object, #superclass : nil }",
                "Class { #name : #IdentityObject, #superclass : #Object }",
                "Class { #name : #Exception, #superclass : #IdentityObject, #instVars : [ 'messageText', 'signalContext', 'cause' ], #escapeSchema : { #tag : #Exception, #delivery : #descriptive, #fields : { #messageText : #immutableText } } }",
                // Listing a runtime-handled field under #omitting is redundant but accepted.
                "Class { #name : #Error, #superclass : #Exception, #escapeSchema : { #tag : #Error, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } } }",
                "Class { #name : #Complete, #superclass : #Error, #instVars : [ 'code', 'working' ], #escapeSchema : { #tag : #Complete, #delivery : #typed, #fields : { #messageText : #immutableText, #code : #scalar }, #omitting : { #working : nil } } }",
                "Class { #name : #Unaccounted, #superclass : #Error, #instVars : [ 'payload' ], #escapeSchema : { #tag : #Unaccounted, #delivery : #typed, #fields : { #messageText : #immutableText } } }",
                "Class { #name : #Ghost, #superclass : #Error, #escapeSchema : { #tag : #Ghost, #delivery : #typed, #fields : { #messageText : #immutableText, #ghost : #scalar }, #omitting : { #phantom : nil } } }",
                "Class { #name : #CausePayload, #superclass : #Error, #escapeSchema : { #tag : #CausePayload, #delivery : #typed, #fields : { #messageText : #immutableText, #cause : #completedValue } } }",
                "Class { #name : #Both, #superclass : #Error, #escapeSchema : { #tag : #Both, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #messageText : nil } } }",
                // No schema: nothing to validate (delivered descriptively, §33.3).
                "Class { #name : #Plain, #superclass : #Error, #instVars : [ 'anything' ] }",
            ],
            &[],
        )];
        let plan = BootPlan::build(&packages, &BootOptions::default());
        let schema_errors: Vec<&BootError> = plan
            .errors
            .iter()
            .filter(|e| e.kind == BootErrorKind::Schema)
            .collect();
        let messages: Vec<String> = schema_errors.iter().map(ToString::to_string).collect();
        let expect = |fragment: &str| {
            assert!(
                schema_errors.iter().any(|e| e.message.contains(fragment)),
                "no schema error containing {fragment:?} in {messages:#?}"
            );
        };
        expect("escape schema of Unaccounted does not account for the instance variable payload");
        expect(
            "escape schema of Ghost declares the field ghost, which is not an instance variable",
        );
        expect("escape schema of Ghost omits phantom, which is not an instance variable");
        expect("escape schema of CausePayload declares the runtime-handled field cause as payload");
        expect("escape schema of Both both declares and omits messageText");
        for valid in ["Exception", "Error", "Complete", "Plain"] {
            assert!(
                !schema_errors
                    .iter()
                    .any(|e| e.message.contains(&format!("of {valid} "))),
                "{valid} is valid: {messages:#?}"
            );
        }
        assert_eq!(schema_errors.len(), 5, "{messages:#?}");
        assert!(plan.classes.iter().any(|c| c.name == "Complete"));
        assert_eq!(
            RUNTIME_HANDLED_EXCEPTION_FIELDS,
            ["signalContext", "cause", "lapsedOffer"]
        );
    }

    #[test]
    fn a_schema_says_for_offers_what_their_vocabulary_has() {
        // §19.11.2, §19.12.2, §19.12.3; ADR-041 H.2.
        let schema = |resumption: Option<&str>, summary: &[(&str, &str)]| EscapeSchema {
            tag: "Short".into(),
            delivery: Some("typed".into()),
            fields: vec![
                ("messageText".into(), "immutableText".into()),
                ("ledger".into(), "survivingReference".into()),
            ],
            omitting: Vec::new(),
            causal_limit: None,
            resumption: resumption.map(str::to_string),
            summary: (summary.iter())
                .map(|(field, alternative)| (field.to_string(), alternative.to_string()))
                .collect(),
            extra: Vec::new(),
        };
        let layout: Vec<String> = [
            "messageText",
            "signalContext",
            "cause",
            "lapsedOffer",
            "ledger",
        ]
        .map(String::from)
        .to_vec();
        let problems = |schema| escape_schema_problems("Short", &layout, &schema);
        for (resumption, summary) in [
            (None, &[][..]),
            (Some("scalar"), &[("ledger", "absent")]),
            (Some("admissibleReference"), &[("ledger", "typeTag")]),
        ] {
            assert_eq!(problems(schema(resumption, summary)), Vec::<String>::new());
        }
        // A reference that survives an abort is not what an answer carries (§19.12.2).
        let refused = problems(schema(Some("survivingReference"), &[]));
        assert!(refused[0].contains("the unsupported resumption kind #survivingReference"));
        let refused = problems(schema(None, &[("ledger", "printString")]));
        assert!(refused[0].contains("gives ledger the unsupported alternative #printString"));
        let refused = problems(schema(None, &[("cause", "absent")]));
        assert!(refused[0].contains("to cause, which is not among its #fields"));
    }

    #[test]
    fn a_fourth_direct_subclass_of_object_is_refused() {
        // Foundation §1, ADR-021 F.7: `Object`'s only direct subclasses are `ValueObject` and
        // `IdentityObject`, and since ADR-T01's decision T10 `RemoteObject` (B.1); a fourth one is
        // a Branch error, the class still planned (its other problems are reported too), the plan
        // not ok. The reader's default kind stays Identity.
        let roots = [
            "Class { #name : #Object, #superclass : nil }",
            "Class { #name : #IdentityObject, #superclass : #Object }",
            "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
            "Class { #name : #RemoteObject, #superclass : #Object }",
        ];
        let mut classes = roots.to_vec();
        classes.push("Class { #name : #Foo, #superclass : #Object }\nFoo >> bar [ ^ 1 ]");
        let plan = BootPlan::build(
            &[package("Roots", &[], &[], &classes, &[])],
            &BootOptions::default(),
        );
        assert_eq!(plan.errors.len(), 1, "{:#?}", plan.errors);
        let error = &plan.errors[0];
        assert_eq!(error.kind, BootErrorKind::Branch);
        assert!(
            error.message.contains(
                "`Foo` is a direct subclass of `Object`; allowed are only `ValueObject`, `IdentityObject` and `RemoteObject`"
            ),
            "{error}"
        );
        assert!(error.path.ends_with("Roots/Foo.class.st"), "{error}");
        assert_eq!(error.line, 0);
        assert!(!plan.is_ok());
        let foo = plan.class("Foo").expect("still planned");
        assert_eq!(foo.kind, ClassKind::Identity);
        assert_eq!(plan.methods_of("Foo", false).count(), 1);
        // A corpus whose every class is under one of the roots has no Branch error, and neither
        // has a corpus without a class named `Object`.
        let conforming = BootPlan::build(
            &[package("Roots", &[], &[], &roots, &[])],
            &BootOptions::default(),
        );
        assert!(conforming.is_ok(), "{:#?}", conforming.errors);
        let other_root = BootPlan::build(
            &[package(
                "Other",
                &[],
                &[],
                &[
                    "Class { #name : #Root, #superclass : nil }",
                    "Class { #name : #Leaf, #superclass : #Root }",
                ],
                &[],
            )],
            &BootOptions::default(),
        );
        assert!(other_root.is_ok(), "{:#?}", other_root.errors);
    }

    #[test]
    fn a_value_class_has_the_inherited_fields_in_its_key_and_constraints() {
        // §1.7.1: the default key is every representation field, an abstract superclass's too, and
        // an explicit one may name inherited fields and leave one out. A header shows its own
        // fields, so the reader leaves both to the plan. A field keeps its constraint (§1.9.2).
        let classes = [
            "Class { #name : #Object, #superclass : nil }",
            "Class { #name : #IdentityObject, #superclass : #Object }",
            "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
            "Class { #name : #Quantity, #superclass : #ValueObject, #kind : #abstract, #fields : [ #unit ], #constraints : { #unit : #text } }",
            "Class { #name : #Bare, #superclass : #Quantity, #kind : #value }",
            "Class { #name : #Count, #superclass : #Bare, #kind : #value, #fields : [ #count ], #constraints : { #count : #number } }",
            "Class { #name : #Noted, #superclass : #Count, #kind : #value, #fields : [ #note ], #equalityKey : [ #note, #count ] }",
        ];
        let plan = BootPlan::build(
            &[package("Values", &[], &[], &classes, &[])],
            &BootOptions::default(),
        );
        assert!(plan.is_ok(), "{:#?}", plan.errors);
        let unit = ("unit".to_string(), "text".to_string());
        let count = ("count".to_string(), "number".to_string());
        let bare = plan.class("Bare").unwrap();
        assert!(bare.fields.is_empty());
        assert_eq!(bare.equality_key, ["unit"]);
        assert_eq!(bare.constraints, std::slice::from_ref(&unit));
        let counted = plan.class("Count").unwrap();
        assert_eq!(counted.fields, ["count"]);
        assert_eq!(counted.equality_key, ["unit", "count"]);
        assert_eq!(counted.constraints, [unit.clone(), count.clone()]);
        let noted = plan.class("Noted").unwrap();
        assert_eq!(noted.layout.instance, ["unit", "count", "note"]);
        assert_eq!(noted.equality_key, ["note", "count"]);
        assert_eq!(noted.constraints, [unit, count]);
        assert!(plan.class("Object").unwrap().equality_key.is_empty());
    }

    #[test]
    fn a_key_entry_that_names_no_field_own_or_inherited_is_refused() {
        // §1.7.1: "Key entries must identify declared fields." The plan knows the inherited ones,
        // and reports the header's place as the reader does.
        let classes = [
            "Class { #name : #Object, #superclass : nil }",
            "Class { #name : #IdentityObject, #superclass : #Object }",
            "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
            "Class { #name : #Bare, #superclass : #ValueObject, #kind : #value, #fields : [ #unit ] }",
            "\"A count.\"\nClass { #name : #Count, #superclass : #Bare, #kind : #value, #fields : [ #count ], #equalityKey : [ #unit, #width ] }",
        ];
        let plan = BootPlan::build(
            &[package("Values", &[], &[], &classes, &[])],
            &BootOptions::default(),
        );
        assert_eq!(plan.errors.len(), 1, "{:#?}", plan.errors);
        let error = &plan.errors[0];
        assert_eq!(error.kind, BootErrorKind::Value);
        assert_eq!((error.line, error.column), (2, 7), "{error}");
        assert_eq!(
            error.message,
            "#equalityKey entry #width is not a declared field of Count, its own or inherited"
        );
        assert!(error.path.ends_with("Values/Count.class.st"), "{error}");
        assert!(!plan.is_ok());
    }

    #[test]
    fn a_constraint_outside_the_vocabulary_is_refused_at_the_header_that_gives_it() {
        // §1.9.2: "Unsupported constraints are rejected when the descriptor is established." An
        // abstract value class establishes none, but its subclasses have its fields' constraints:
        // the header that gives it is named, once, and not the subclass's.
        let classes = [
            "Class { #name : #Object, #superclass : nil }",
            "Class { #name : #IdentityObject, #superclass : #Object }",
            "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
            "\"A quantity.\"\nClass { #name : #Quantity, #superclass : #ValueObject, #kind : #abstract, #fields : [ #unit ], #constraints : { #unit : #string } }",
            "Class { #name : #Bare, #superclass : #Quantity, #kind : #value }",
            "Class { #name : #Count, #superclass : #ValueObject, #kind : #value, #fields : [ #count ], #constraints : { #count : #numeric } }",
        ];
        let plan = BootPlan::build(
            &[package("Values", &[], &[], &classes, &[])],
            &BootOptions::default(),
        );
        let errors: Vec<(BootErrorKind, usize, usize, &str)> = plan
            .errors
            .iter()
            .map(|e| (e.kind, e.line, e.column, e.message.as_str()))
            .collect();
        assert_eq!(
            errors,
            [
                (
                    BootErrorKind::Value,
                    1,
                    7,
                    "#constraints entry #count of Count has the unsupported constraint #numeric (#number, #integer, #text, #value or #identity)"
                ),
                (
                    BootErrorKind::Value,
                    2,
                    7,
                    "#constraints entry #unit of Quantity has the unsupported constraint #string (#number, #integer, #text, #value or #identity)"
                ),
            ]
        );
        assert!(plan.errors[1].path.ends_with("Values/Quantity.class.st"));
        assert!(!plan.is_ok());
    }

    #[test]
    fn no_class_of_the_value_branch_nor_object_defines_equality_or_its_hash() {
        // §1.7.4, §28.3 (F-34.3-350): `=` and `hash` of a value are operations of the runtime, so
        // a method of one of them in `Object`, `ValueObject` or a class below it is refused, from
        // an extension too; an identity class, and the class side of a value class — a class is an
        // identity object —, define both. No install primitive runs in a boot.
        let classes = [
            "Class { #name : #Object, #superclass : nil }\nObject >> hash [ ^ 1 ]",
            "Class { #name : #IdentityObject, #superclass : #Object }\nIdentityObject >> = other [ ^ self == other ]\nIdentityObject >> hash [ ^ 2 ]",
            "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }\nValueObject >> = other [ ^ self == other ]",
            "Class { #name : #Pair, #superclass : #ValueObject, #kind : #value, #fields : [ #x ] }\nPair class >> = other [ ^ self == other ]\nPair class >> hash [ ^ 3 ]\nPair >> x [ ^ x ]",
        ];
        let extension =
            "Extension { #name : #Pair }\n{ #category : #'*Extending' }\nPair >> hash [ ^ x hash ]";
        let plan = BootPlan::build(
            &[
                package("Roots", &[], &[], &classes, &[]),
                package("Extending", &["Roots"], &[], &[], &[extension]),
            ],
            &BootOptions::default(),
        );
        let refused: Vec<&str> = plan
            .errors
            .iter()
            .map(|error| {
                assert_eq!(error.kind, BootErrorKind::ProtectedSemantics, "{error}");
                assert!(
                    error.message.contains("are operations of the runtime"),
                    "{error}"
                );
                error.message.split(':').next().unwrap()
            })
            .collect();
        assert_eq!(
            refused,
            ["Object >> hash", "ValueObject >> =", "Pair >> hash"]
        );
        assert!(!plan.is_ok());
        assert_eq!(plan.methods_of("IdentityObject", false).count(), 2);
        assert_eq!(plan.methods_of("Pair", true).count(), 2);
        assert_eq!(plan.methods_of("Pair", false).count(), 1);
    }

    #[test]
    fn a_second_class_without_a_superclass_is_refused() {
        // Slice WS-K10 (Foundation §1, ADR-021 F.7; ADR-022's notes of slice C9.1, "A row for
        // WS-B (B8)"): every class but `Object` is under one of the roots, so a class
        // declared `#superclass : nil` beside `Object` — a root no walk from `Object` reaches —
        // is a Branch error with the fourth subclass's remedy. As for the fourth subclass, the
        // class stays planned (a root at depth 0, its subclass and its methods with it), its
        // other problems are reported too, and the plan is not ok.
        let roots = [
            "Class { #name : #Object, #superclass : nil }",
            "Class { #name : #IdentityObject, #superclass : #Object }",
            "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
        ];
        let mut classes = roots.to_vec();
        classes.push(
            "Class { #name : #Root, #superclass : nil, #instVars : [ 'a' ] }\nRoot >> a [ ^ a ]\nRoot >> broken [ ^ zork ]",
        );
        classes.push("Class { #name : #Leaf, #superclass : #Root }\nLeaf >> b [ ^ a ]");
        let plan = BootPlan::build(
            &[package("Roots", &[], &[], &classes, &[])],
            &BootOptions::default(),
        );
        let messages: Vec<String> = plan.errors.iter().map(ToString::to_string).collect();
        assert_eq!(plan.errors.len(), 2, "{messages:#?}");
        let branch: Vec<&BootError> = plan
            .errors
            .iter()
            .filter(|e| e.kind == BootErrorKind::Branch)
            .collect();
        assert_eq!(branch.len(), 1, "{messages:#?}");
        let error = branch[0];
        for fragment in [
            "`Root` has no superclass (`#superclass : nil`), a second root beside `Object`",
            "`Object` is the one root, every other class under `ValueObject`, `IdentityObject` or `RemoteObject`",
            "(declare `#superclass : #IdentityObject`, or `#superclass : #ValueObject` with `#kind : #value` or `#kind : #abstract`)",
        ] {
            assert!(error.message.contains(fragment), "{fragment}\n{error}");
        }
        assert!(error.path.ends_with("Roots/Root.class.st"), "{error}");
        assert_eq!(error.line, 0);
        assert!(
            plan.errors.iter().any(|e| e.kind
                == BootErrorKind::Compile(CompileErrorKind::UndeclaredVariable)
                && e.message.contains("undeclared variable zork")),
            "the root's other problems are reported: {messages:#?}"
        );
        assert!(!plan.is_ok());
        let root = plan.class("Root").expect("still planned");
        assert_eq!((root.superclass.as_deref(), root.depth), (None, 0));
        assert_eq!(root.kind, ClassKind::Identity);
        assert_eq!(root.layout.instance, ["a"]);
        let leaf = plan.class("Leaf").expect("its subclass planned");
        assert_eq!((leaf.superclass.as_deref(), leaf.depth), (Some("Root"), 1));
        assert_eq!(leaf.layout.instance, ["a"]);
        assert_eq!(plan.methods_of("Root", false).count(), 1);
        assert_eq!(plan.methods_of("Leaf", false).count(), 1);
        // Only `Object` goes without a superclass: a root of its own declared `#superclass :
        // nil` is a second root too.
        let detached = BootPlan::build(
            &[package(
                "Roots",
                &[],
                &[],
                &[
                    roots[0],
                    "Class { #name : #IdentityObject, #superclass : nil }",
                    roots[2],
                ],
                &[],
            )],
            &BootOptions::default(),
        );
        assert_eq!(detached.errors.len(), 1, "{:#?}", detached.errors);
        assert_eq!(detached.errors[0].kind, BootErrorKind::Branch);
        assert!(
            detached.errors[0]
                .message
                .contains("`IdentityObject` has no superclass"),
            "{}",
            detached.errors[0]
        );
        // A corpus without a class named `Object` has no roots to be under: its classes without
        // a superclass are not refused (as the fourth subclass's test's corpus without `Object`).
        let without_object = BootPlan::build(
            &[package(
                "Other",
                &[],
                &[],
                &[
                    "Class { #name : #Root, #superclass : nil }",
                    "Class { #name : #Another, #superclass : nil }",
                    "Class { #name : #Leaf, #superclass : #Root }",
                ],
                &[],
            )],
            &BootOptions::default(),
        );
        assert!(without_object.is_ok(), "{:#?}", without_object.errors);
    }

    #[test]
    fn nils_trues_and_falses_classes_take_no_subclass() {
        // D190 (4), slice WS-K93: `UndefinedObject`, `True` and `False` take no subclass, a
        // Shape error with the Tonel reader's text, which states why; the reader refuses such a
        // header, so the ClassDefs are edited after reading, as one that reaches the planner
        // otherwise would be. The three classes themselves and a subclass of `Boolean` plan.
        let classes = [
            "Class { #name : #Object, #superclass : nil }",
            "Class { #name : #IdentityObject, #superclass : #Object }",
            "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
            "Class { #name : #UndefinedObject, #superclass : #ValueObject, #kind : #value }",
            "Class { #name : #Boolean, #superclass : #ValueObject, #kind : #abstract }",
            "Class { #name : #True, #superclass : #Boolean, #kind : #value }",
            "Class { #name : #False, #superclass : #Boolean, #kind : #value }",
            "Class { #name : #Maybe, #superclass : #Boolean, #kind : #value }",
            "Class { #name : #Nothing, #superclass : #ValueObject, #kind : #value }",
            "Class { #name : #Yes, #superclass : #ValueObject, #kind : #value }",
            "Class { #name : #No, #superclass : #ValueObject, #kind : #value }",
        ];
        let conforming = BootPlan::build(
            &[package("Singletons", &[], &[], &classes, &[])],
            &BootOptions::default(),
        );
        assert!(conforming.is_ok(), "{:#?}", conforming.errors);
        let mut edited = package("Singletons", &[], &[], &classes, &[]);
        for class in &mut edited.classes {
            match class.name.as_str() {
                "Nothing" => class.superclass = Some("UndefinedObject".into()),
                "Yes" => class.superclass = Some("True".into()),
                "No" => class.superclass = Some("False".into()),
                _ => {}
            }
        }
        let plan = BootPlan::build(&[edited], &BootOptions::default());
        assert!(!plan.is_ok());
        let mut messages: Vec<String> = plan
            .errors
            .iter()
            .map(|e| {
                assert_eq!(e.kind, BootErrorKind::Shape, "{e}");
                e.message.clone()
            })
            .collect();
        messages.sort();
        let mut expected = [
            ("Nothing", "UndefinedObject"),
            ("Yes", "True"),
            ("No", "False"),
        ]
        .map(|(name, superclass)| {
            format!("{name}: {}", unsubclassable_message(superclass).unwrap())
        });
        expected.sort();
        assert_eq!(messages, expected);
        assert!(expected[0].contains("one instance of their class each"));
    }

    #[test]
    fn named_weak_slots_and_subclasses_of_the_weak_classes_are_refused() {
        // ADR-023 A.6: a subclass of `WeakArray` or `Ephemeron`, and since slice WS-W2.1 a `#weak`
        // class whose layout names a slot — its own or an inherited one — are Shape errors with
        // the Tonel reader's texts. The reader refuses them in a header (but an inherited slot,
        // which only the planner sees), so the ClassDefs are edited after reading, as a ClassDef
        // that reaches the planner otherwise would be; each class stays planned, the plan is not
        // ok. The two classes themselves, a subclass of a shell, a `#weak` class without named
        // slots (WS-W2.1) and since slice WS-W2.2 an `#ephemeron` class plan without an error.
        let classes = [
            "Class { #name : #Object, #superclass : nil }",
            "Class { #name : #IdentityObject, #superclass : #Object }",
            "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
            "Class { #name : #WeakArray, #superclass : #IdentityObject, #type : #variable }",
            "Class { #name : #Ephemeron, #superclass : #IdentityObject, #instVars : [ 'key', 'value' ] }",
            "Class { #name : #WeakIdentitySet, #superclass : #IdentityObject, #instVars : [ 'slots' ] }",
            "Class { #name : #MyWeakSet, #superclass : #WeakIdentitySet }",
            "Class { #name : #Strong, #superclass : #IdentityObject, #type : #variable }",
            "Class { #name : #Pair, #superclass : #IdentityObject }",
            "Class { #name : #Weakling, #superclass : #IdentityObject, #type : #weak }",
            "Class { #name : #Ephemeral, #superclass : #IdentityObject, #type : #ephemeron, #instVars : [ 'k', 'v' ] }",
            "Class { #name : #Laden, #superclass : #WeakIdentitySet, #type : #variable }",
            "Class { #name : #Named, #superclass : #IdentityObject, #type : #variable, #instVars : [ 'strong' ] }",
        ];
        let conforming = BootPlan::build(
            &[package("Weak", &[], &[], &classes, &[])],
            &BootOptions::default(),
        );
        assert!(conforming.is_ok(), "{:#?}", conforming.errors);
        let weakling = conforming.class("Weakling").expect("Weakling is planned");
        assert_eq!(
            weakling.shape,
            InstanceShape::Weak,
            "#weak plans the weak shape"
        );
        let ephemeral = conforming.class("Ephemeral").expect("Ephemeral is planned");
        assert_eq!(
            (ephemeral.shape, ephemeral.layout.instance.as_slice()),
            (
                InstanceShape::Ephemeron,
                ["k".to_string(), "v".to_string()].as_slice()
            ),
            "#ephemeron plans the ephemeron shape, the key first (WS-W2.2)"
        );
        let mut weak = package("Weak", &[], &[], &classes, &[]);
        for class in &mut weak.classes {
            match class.name.as_str() {
                "Strong" => class.superclass = Some("WeakArray".into()),
                "Pair" => class.superclass = Some("Ephemeron".into()),
                "Laden" | "Named" => class.shape = InstanceShape::Weak,
                _ => {}
            }
        }
        let plan = BootPlan::build(&[weak], &BootOptions::default());
        assert!(!plan.is_ok());
        let messages: Vec<(&str, String)> = plan
            .errors
            .iter()
            .map(|e| {
                assert_eq!(e.kind, BootErrorKind::Shape, "{e}");
                let file = e.path.file_name().unwrap().to_str().unwrap();
                (file, e.message.clone())
            })
            .collect();
        let expected = [
            (
                "Pair.class.st",
                format!("Pair: {}", unsubclassable_message("Ephemeron").unwrap()),
            ),
            (
                "Strong.class.st",
                format!("Strong: {}", unsubclassable_message("WeakArray").unwrap()),
            ),
            (
                "Laden.class.st",
                format!("Laden: {WEAK_INSTANCE_VARIABLES_REFUSED}"),
            ),
            (
                "Named.class.st",
                format!("Named: {WEAK_INSTANCE_VARIABLES_REFUSED}"),
            ),
        ];
        assert_eq!(
            messages,
            expected
                .iter()
                .map(|(file, message)| (*file, message.clone()))
                .collect::<Vec<_>>()
        );
        for name in [
            "Strong",
            "Pair",
            "Weakling",
            "Ephemeral",
            "MyWeakSet",
            "Laden",
            "Named",
        ] {
            assert!(plan.class(name).is_some(), "{name} is still planned");
        }
    }

    /// The classes a forms fixture needs: the two roots, the facilities' classes with the
    /// factories the generated method sends, and `Dictionary`.
    const FORMS_KERNEL: [&str; 7] = [
        "Class { #name : #Object, #superclass : nil }",
        "Class { #name : #IdentityObject, #superclass : #Object }",
        "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
        "Class { #name : #ProcessLocal, #superclass : #IdentityObject }\nProcessLocal class >> fresh: aBlock [ ^ self new ]\nProcessLocal class >> default: anObject [ ^ self new ]",
        "Class { #name : #DynamicBinding, #superclass : #IdentityObject }\nDynamicBinding class >> default: anObject [ ^ self new ]",
        "Class { #name : #WriteOnce, #superclass : #IdentityObject }\nWriteOnce class >> rule: aBlock [ ^ self new ]",
        "Class { #name : #Dictionary, #superclass : #IdentityObject }",
    ];

    const REGISTRY_WITH_FORMS: &str = "Class {\n\t#name : #Registry,\n\t#superclass : #IdentityObject,\n\t#classVars : [ 'local Cache := [ Dictionary new ]', 'dynamic Current := nil', 'once Default := [ self new ]', 'local Count', 'Limit', 'var Hits' ],\n\t#classInstVars : [ 'local tally := [ 0 ]', 'origin' ]\n}\nRegistry class >> cacheAt: k [ ^ Cache at: k ]\nRegistry class >> fill [ Cache := Dictionary new. tally := 1. Hits := 0 ]\nRegistry class >> during: aBlock [ ^ Current value: 1 during: aBlock ]\nRegistry >> current [ ^ Current ]";

    fn forms_plan(extra: &[&str]) -> BootPlan {
        let mut classes = FORMS_KERNEL.to_vec();
        classes.extend_from_slice(extra);
        BootPlan::build(
            &[package("Kernel", &[], &[], &classes, &[])],
            &BootOptions::default(),
        )
    }

    #[test]
    fn declarations_carry_their_forms_and_generate_initialize_declared_bindings() {
        // ADR-021 F.1: the record's pairs carry the real forms; the generated class-side
        // `initializeDeclaredBindings` binds the facilities — the class's own class variables,
        // then the class-side instance variables along the chain, root first — with its exact
        // text; a subclass binds its own slot of an inherited class-side instance variable.
        let plan = forms_plan(&[
            REGISTRY_WITH_FORMS,
            "Class { #name : #SubRegistry, #superclass : #Registry }",
        ]);
        assert!(plan.is_ok(), "{:#?}", plan.errors);
        let registry = plan.class("Registry").unwrap();
        let declared: Vec<(ClassSideList, &str, ClassSideForm, Option<&str>)> = registry
            .declarations
            .iter()
            .map(|d| {
                (
                    d.list,
                    d.name.as_str(),
                    d.form,
                    d.rule.as_ref().map(|r| r.source.as_str()),
                )
            })
            .collect();
        use ClassSideForm::*;
        use ClassSideList::*;
        assert_eq!(
            declared,
            [
                (ClassVars, "Cache", Local, Some("[ Dictionary new ]")),
                (ClassVars, "Current", Dynamic, Some("nil")),
                (ClassVars, "Default", Once, Some("[ self new ]")),
                (ClassVars, "Count", Local, None),
                (ClassVars, "Hits", Var, None),
                (ClassInstVars, "tally", Local, Some("[ 0 ]")),
            ]
        );
        assert_eq!(registry.var_declarations(), ["Hits"]);
        assert!(plan.class("SubRegistry").unwrap().declarations.is_empty());
        for form in ["var", "local", "dynamic", "once"] {
            assert!(plan.symbols.contains(form), "{form}");
        }

        let generated = plan
            .methods_of("Registry", true)
            .find(|m| m.selector == DECLARED_BINDINGS_SELECTOR)
            .expect("generated");
        assert_eq!(
            generated.source,
            format!(
                "initializeDeclaredBindings\n\t\"{DECLARED_BINDINGS_COMMENT}\"\n\tCache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable.\n\tCurrent := DynamicBinding default: nil.\n\tDefault := WriteOnce rule: [ self new ] asSafeCallable.\n\tCount := ProcessLocal default: nil.\n\ttally := ProcessLocal fresh: [ 0 ] asSafeCallable"
            )
        );
        assert_eq!(generated.category.as_deref(), Some("class initialization"));
        assert_eq!(generated.package, "Kernel");
        assert!(!generated.extension);
        assert!(generated.path.ends_with("Kernel/Registry.class.st"));
        let text = mt_bytecode::disassemble_method(&generated.method);
        assert!(text.contains("popStoreGlobal"), "{text}");
        assert!(text.contains("popStoreReceiverVariable"), "{text}");
        assert!(!text.contains("#value:"), "{text}");
        assert_eq!(generated.method.class_name, "Registry class");
        // The subclass binds its own `tally`; it has no class variables of its own to bind.
        let sub = plan
            .methods_of("SubRegistry", true)
            .find(|m| m.selector == DECLARED_BINDINGS_SELECTOR)
            .expect("generated for the subclass");
        assert_eq!(
            sub.source,
            format!(
                "initializeDeclaredBindings\n\t\"{DECLARED_BINDINGS_COMMENT}\"\n\ttally := ProcessLocal fresh: [ 0 ] asSafeCallable"
            )
        );
        // The generated methods come after the corpus's methods, in plan order.
        let selectors: Vec<&str> = plan.methods.iter().map(|m| m.selector.as_str()).collect();
        assert_eq!(
            selectors[selectors.len() - 2..],
            [DECLARED_BINDINGS_SELECTOR, DECLARED_BINDINGS_SELECTOR]
        );
        assert_eq!(plan.summary.methods, 4 + 4 + 2);
        assert_eq!(plan.summary.class_side_methods, 4 + 3 + 2);

        // Every other method desugars the forms (the shortcut): a read sends `value`, a store
        // `value:`; `value:during:` on the dynamic name reaches the facility.
        let disassembly = |selector: &str, class_side: bool| {
            let method = plan
                .methods_of("Registry", class_side)
                .find(|m| m.selector == selector)
                .unwrap_or_else(|| panic!("{selector}"));
            mt_bytecode::disassemble_method(&method.method)
        };
        let cache_at = disassembly("cacheAt:", true);
        assert!(cache_at.contains("#value\n"), "{cache_at}");
        let fill = disassembly("fill", true);
        assert_eq!(fill.matches("; #value:").count(), 2, "{fill}");
        assert!(fill.contains("popStoreGlobal"), "{fill}");
        let during = disassembly("during:", true);
        assert!(!during.contains("#value\n"), "{during}");
        assert!(during.contains("#value:during:"), "{during}");
        let current = disassembly("current", false);
        assert!(current.contains("#value\n"), "{current}");
    }

    #[test]
    fn a_hand_written_initialize_declared_bindings_and_a_rule_that_does_not_compile_are_reported() {
        let plan = forms_plan(&[
            "Class { #name : #Registry, #superclass : #IdentityObject, #classVars : [ 'local Cache := [ Dictionary new ]' ] }\nRegistry class >> initializeDeclaredBindings [ Cache := nil ]",
        ]);
        assert_eq!(plan.errors.len(), 1, "{:#?}", plan.errors);
        let error = &plan.errors[0];
        assert_eq!(error.kind, BootErrorKind::Duplicate);
        assert!(
            error.message.contains(
                "Registry class >> initializeDeclaredBindings is generated from the class header"
            ),
            "{error}"
        );
        assert!(
            plan.methods_of("Registry", true)
                .filter(|m| m.selector == DECLARED_BINDINGS_SELECTOR)
                .count()
                == 1
        );

        // A rule naming an undeclared global: the compile error is positioned at the rule's
        // text in the class's file.
        let source = "Class {\n\t#name : #Registry,\n\t#superclass : #IdentityObject,\n\t#classVars : [ 'Limit', 'local Bad := [ Nope new ] ' ]\n}";
        let plan = forms_plan(&[source]);
        assert_eq!(plan.errors.len(), 1, "{:#?}", plan.errors);
        let error = &plan.errors[0];
        assert_eq!(
            error.kind,
            BootErrorKind::Compile(CompileErrorKind::UndeclaredVariable)
        );
        assert!(
            error.message.contains(
                "Registry class >> initializeDeclaredBindings (generated from the class header): undeclared variable Nope"
            ),
            "{error}"
        );
        assert_eq!(error.line, 4, "{error}");
        assert_eq!(
            error.column,
            source.lines().nth(3).unwrap().find("Nope").unwrap() + 1,
            "{error}"
        );
        // A `once` declaration while the corpus has no `WriteOnce` is the same kind of error.
        let plan = forms_plan(&[
            "Class { #name : #Registry, #superclass : #IdentityObject, #classVars : [ 'once Default := [ self new ]' ] }",
        ]);
        assert!(plan.is_ok(), "{:#?}", plan.errors);
        let mut without_write_once = FORMS_KERNEL.to_vec();
        without_write_once.retain(|c| !c.contains("#WriteOnce"));
        without_write_once.push(
            "Class { #name : #Registry, #superclass : #IdentityObject, #classVars : [ 'once Default := [ self new ]' ] }",
        );
        let plan = BootPlan::build(
            &[package("Kernel", &[], &[], &without_write_once, &[])],
            &BootOptions::default(),
        );
        assert_eq!(plan.errors.len(), 1, "{:#?}", plan.errors);
        assert!(
            plan.errors[0]
                .message
                .contains("undeclared variable WriteOnce"),
            "{}",
            plan.errors[0]
        );
    }

    #[test]
    fn declared_binding_statements_follow_the_table() {
        let block = DeclaredRule {
            source: "[ Dictionary new ]".into(),
            is_block: true,
        };
        let value = DeclaredRule {
            source: "#strict".into(),
            is_block: false,
        };
        let statement =
            |form, rule: Option<&DeclaredRule>| declared_binding_statement("X", form, rule);
        assert_eq!(
            statement(ClassSideForm::Local, Some(&block)).unwrap(),
            "X := ProcessLocal fresh: [ Dictionary new ] asSafeCallable"
        );
        assert_eq!(
            statement(ClassSideForm::Local, Some(&value)).unwrap(),
            "X := ProcessLocal default: #strict"
        );
        assert_eq!(
            statement(ClassSideForm::Local, None).unwrap(),
            "X := ProcessLocal default: nil"
        );
        assert_eq!(
            statement(ClassSideForm::Dynamic, Some(&value)).unwrap(),
            "X := DynamicBinding default: #strict"
        );
        assert_eq!(
            statement(ClassSideForm::Dynamic, None).unwrap(),
            "X := DynamicBinding default: nil"
        );
        assert_eq!(
            statement(ClassSideForm::Once, Some(&block)).unwrap(),
            "X := WriteOnce rule: [ Dictionary new ] asSafeCallable"
        );
        assert_eq!(
            statement(ClassSideForm::Once, None).unwrap(),
            "X := WriteOnce rule: nil"
        );
        assert_eq!(statement(ClassSideForm::Var, None), None);
        assert_eq!(statement(ClassSideForm::Constant, Some(&block)), None);
        assert_eq!(declared_bindings_source(&[]), None);
        assert_eq!(
            declared_bindings_source(&[("X", ClassSideForm::Var, None, None)]),
            None
        );
        let generated = declared_bindings_source(&[
            (
                "A",
                ClassSideForm::Local,
                Some(&block),
                Some(Span::new(100, 118)),
            ),
            ("B", ClassSideForm::Dynamic, None, None),
        ])
        .unwrap();
        assert_eq!(
            generated.source,
            format!(
                "initializeDeclaredBindings\n\t\"{DECLARED_BINDINGS_COMMENT}\"\n\tA := ProcessLocal fresh: [ Dictionary new ] asSafeCallable.\n\tB := DynamicBinding default: nil"
            )
        );
        let (start, end, span) = generated.rules[0];
        assert_eq!(&generated.source[start..end], "[ Dictionary new ]");
        assert_eq!(span, Span::new(100, 118));
        assert_eq!(generated.rules.len(), 1);
    }

    #[test]
    fn package_records_carry_the_manifests() {
        // ADR-021 C.1: one record per manifest in load order, with the policies and the comment.
        let mut packages = kernel();
        packages[1].temporaries = mt_syntax::TemporariesPolicy::Classic;
        packages[1].comment = Some("Values of the kernel.".into());
        let plan = BootPlan::build(&packages, &BootOptions::default());
        assert!(plan.is_ok(), "{:#?}", plan.errors);
        assert_eq!(
            plan.package_records,
            [
                PlannedPackage {
                    name: "Kernel-Objects".into(),
                    requires: Vec::new(),
                    temporaries: mt_syntax::TemporariesPolicy::Immutable,
                    class_variables: ClassVariablesPolicy::Immutable,
                    comment: None,
                },
                PlannedPackage {
                    name: "Kernel-Values".into(),
                    requires: vec!["Kernel-Objects".into()],
                    temporaries: mt_syntax::TemporariesPolicy::Classic,
                    class_variables: ClassVariablesPolicy::Immutable,
                    comment: Some("Values of the kernel.".into()),
                },
            ]
        );
        assert_eq!(plan.package_records.len(), plan.packages.len());
    }
}
