//! The boot plan: class hierarchy, layouts and compiled methods of a dependency-ordered set
//! of Tonel packages, without any heap.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use mt_bytecode::{CompiledMethod, EffectCategory, Literal};
use mt_compiler::boundaries::{BoundaryContext, BoundaryTable, ReceiverKind, method_warnings};
use mt_compiler::{
    ClassContext, ClassVariable, CompileErrorKind, CompileOptions, GlobalNames, compile_method_with,
};
use mt_syntax::Span;
use mt_syntax::tonel::{
    ClassDef, ClassKind, ClassVariablesPolicy, EscapeSchema, ExportProjectionDecl, InstanceShape,
    MethodDef, TonelError, TonelPackage, read_corpus,
};

use mt_core::layout::class_object;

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
    /// The class-side variables this class declares `var` (ADR-014 §2), class variables first:
    /// mutable bindings that sealing leaves alone. Under the package policy
    /// `#classVariables : #classic` every class-side variable of the class (ADR-014 §6). The
    /// image keeps them as the class side's declarations record
    /// (`mt_core::layout::class_object::CLASS_SIDE_DECLARATIONS` of the metaclass), one
    /// `{ name. #var }` pair each since runtime layout version 8 (ADR-021 F.1).
    pub var_declarations: Vec<String>,
    /// Value descriptor data (§1.7.1): fields, equality key and constraints.
    pub fields: Vec<String>,
    /// The equality key.
    pub equality_key: Vec<String>,
    /// Field constraints.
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
    /// A warning, not an error: a block literal sent to a boundary operation captures a `var`
    /// cell without a snapshot or a process-owned `self` (slice A13,
    /// [`mt_compiler::boundaries`]).
    BoundaryCapture,
}

/// The runtime exception-control fields of `Exception` (§19.11.1; `mt_core::layout::
/// exception_object`): handled by the runtime alone, never declared as schema payload, and not
/// required among a schema's omissions (ADR-011 F.2). Listing one under `#omitting` is accepted
/// and redundant.
pub const RUNTIME_HANDLED_EXCEPTION_FIELDS: [&str; 2] = ["signalContext", "cause"];

/// The problems of the escape schema `schema` of the class `class_name`, whose instances store
/// the named slots `layout` (inherited first); empty when the schema may be established
/// (`BootErrorKind::Schema`'s rules, §19.11.1, §19.11.4; ADR-011 F.2): every declared field and
/// omission names a stored instance variable, no runtime-handled field
/// ([`RUNTIME_HANDLED_EXCEPTION_FIELDS`]) is payload, nothing is both a field and an omission,
/// every other stored variable is a field or an explicit omission, and every field's kind is one
/// of the representation kinds. The boot planner applies them to every header; `classDefine`
/// applies them to a class defined at run time (ADR-021 C.3, `crate::live::define_class`).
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
                "escape schema of {name} declares the runtime-handled field {field} as payload (§19.11.1)"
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
                "escape schema of {name} does not account for the instance variable {slot}: declare it as a field or omit it explicitly (§19.11.1)"
            ));
        }
    }
    problems.extend(crate::projection::validate_schema_kinds(
        name,
        &schema.fields,
    ));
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
        }
        for name in &names {
            if self.is_valid(name) {
                self.instance_layout(name);
                self.class_side_layout(name);
                self.class_variables(name);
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

    /// Validates the superclass chain of `name`, recording its depth or marking it invalid.
    fn resolve(&mut self, name: &'a str) -> Visit {
        if let Some(visit) = self.visits.get(name) {
            return *visit;
        }
        self.visits.insert(name, Visit::Visiting);
        let def = self.def(name);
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
            });
        }
        self.class_variables.insert(name, variables.clone());
        variables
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
        // ADR-014 §2, §6: the `var` declarations, or every class-side variable of a package
        // that keeps the classic semantics.
        let classic = self
            .packages
            .iter()
            .find(|p| p.name == package)
            .is_some_and(|p| p.class_variables == ClassVariablesPolicy::Classic);
        let var_declarations = def
            .class_side
            .iter()
            .filter(|d| d.var || classic)
            .map(|d| d.name.clone())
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
                instance: self.instance_layout(name),
                class_side: self.class_side_layout(name),
            },
            own_slots: def.slot_names().to_vec(),
            class_vars: def.class_vars.clone(),
            class_inst_vars: def.class_inst_vars.clone(),
            var_declarations,
            fields: def.fields.clone(),
            equality_key: def.equality_key.clone(),
            constraints: def.constraints.clone(),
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
        methods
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
            let message = format!(
                "{class_name}{side} >> {} is already defined in {}",
                def.selector,
                first.display()
            );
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
        let context = ClassContext {
            class_name: class_name.to_string(),
            instance_variables: if def.class_side {
                self.class_side_layout(class_name)
            } else {
                self.instance_layout(class_name)
            },
            class_variables: self.class_variables(class_name),
            is_meta: def.class_side,
        };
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
        for warning in found {
            let (line, column) = method_position(def, warning.span);
            self.warnings.push(BootError {
                kind: BootErrorKind::BoundaryCapture,
                path: path.to_path_buf(),
                line,
                column,
                message: format!(
                    "{class_name}{side} >> {}: {}",
                    def.selector, warning.message
                ),
            });
        }
    }
}

/// The file position of a span of a method's source: the method's first line is
/// `def.line`; on that line the column counts from the start of the pattern.
fn method_position(def: &MethodDef, span: Span) -> (usize, usize) {
    let (line, column) = span.line_column(&def.source);
    (def.line + line - 1, column)
}

fn collect_symbols(literals: &[Literal], symbols: &mut BTreeSet<String>) {
    for literal in literals {
        match literal {
            Literal::Symbol(name) => {
                symbols.insert(name.clone());
            }
            Literal::Array(items) => collect_symbols(items, symbols),
            Literal::Block(block) => collect_symbols(&block.literals, symbols),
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
                    "Class { #name : #Behavior, #superclass : #Object, #instVars : [ 'superclass', 'methodDict', 'format' ] }\nBehavior >> superclass [ ^ superclass ]",
                    "Class { #name : #ClassDescription, #superclass : #Behavior, #instVars : [ 'organization' ] }",
                    "Class { #name : #Class, #superclass : #ClassDescription, #instVars : [ 'name', 'classPool' ] }\nClass >> name [ ^ name ]",
                    "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
                    "Class { #name : #Registry, #superclass : #Object, #instVars : [ 'entries' ], #classVars : [ 'Default' ], #classInstVars : [ 'instanceCount' ] }\nRegistry class >> default [ ^ Default ifNil: [ Default := self new ] ]\nRegistry class >> noteInstance [ instanceCount := (instanceCount ifNil: [ 0 ]) + 1. ^ instanceCount ]\nRegistry >> entries [ ^ entries ]",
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
                    "Extension { #name : #Object }\n{ #category : #'*Kernel-Values' }\nObject >> asPoint [ ^ Point x: 0 y: 0 ]\nObject class >> pointClass [ ^ Point ]",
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
        assert_eq!(class.var_declarations, ["Hits", "visits"]);
        assert!(plan.symbols.contains("Hits") && plan.symbols.contains("visits"));

        let mut classic = package("Legacy-Thing", &[], &[], &[fixture], &[]);
        classic.class_variables = ClassVariablesPolicy::Classic;
        let plan = BootPlan::build(std::slice::from_ref(&classic), &BootOptions::default());
        assert!(plan.is_ok(), "{:#?}", plan.errors);
        assert_eq!(
            plan.class("Fixture").unwrap().var_declarations,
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
                "Behavior",
                "ClassDescription",
                "Class",
                "ValueObject",
                "Point",
                "Point3",
                "Text",
                "Registry"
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
        assert_eq!(class.depth, 3);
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
        assert!(registry.var_declarations.is_empty());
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
        assert_eq!(plan.summary.methods, 17);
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
        assert_eq!(plan.summary.classes, 9);
        assert_eq!(plan.summary.value_classes, 4);
        assert_eq!(plan.summary.blocks, 2);
        assert!(plan.summary.literals > 0 && plan.summary.bytecode_bytes > 0);
        assert_eq!(plan.summary.symbols, plan.symbols.len());
        assert_eq!(plan.summary.errors, 0);
        let text = plan.summary.to_string();
        assert!(
            text.starts_with(
                "2 packages, 9 classes (4 value classes), 17 methods (5 class-side, 2 extensions)"
            ),
            "{text}"
        );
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

    #[test]
    fn options_add_globals_and_primitive_effects() {
        let mut packages = kernel();
        packages[1].classes[0].methods.clear();
        let source = parse_class(
            Path::new("corpus/Kernel-Values/Point.class.st"),
            "Class { #name : #Point, #superclass : #ValueObject, #kind : #value, #fields : [ #x, #y ] }\nPoint >> hash [ <primitive: #valueHash> ^ Processor fail ]",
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
                .contains("Point >> hash: undeclared variable Processor"),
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
            "corpus/Kernel-Values/Point.class.st:2:{column}: Point >> hash"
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
        let hash = plan
            .methods_of("Point", false)
            .find(|m| m.selector == "hash")
            .unwrap();
        assert_eq!(
            hash.method.primitive.as_ref().unwrap().effect,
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
                    "Class { #name : #Orphan, #superclass : #Missing }\nOrphan >> foo [ ^ 1 ]",
                    "Class { #name : #Loop1, #superclass : #Loop2 }",
                    "Class { #name : #Loop2, #superclass : #Loop1 }\nLoop2 >> foo [ ^ 1 ]",
                    "Class { #name : #Shadow, #superclass : #Object, #instVars : [ 'a', 'b' ], #classInstVars : [ 'c' ] }",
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
        assert_eq!(names, ["Object", "Shadow", "Shadow2", "Shadow3"]);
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
        assert_eq!(
            orphan.to_string(),
            "corpus/Broken/Orphan.class.st: superclass Missing of Orphan is not defined in the corpus"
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
                "Class { #name : #Metaclass, #superclass : #Object, #instVars : [ 'extra' ] }",
                "Class { #name : #Counter, #superclass : #Object, #classInstVars : [ 'count' ] }\nCounter class >> bump [ count := (count ifNil: [ 0 ]) + 1 ]",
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
                "Class { #name : #Class, #superclass : #Object }",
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
        let dir = std::env::temp_dir().join(format!("mt-boot-plan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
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
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn escape_schemas_account_for_stored_fields_and_exempt_runtime_handled_ones() {
        let packages = vec![package(
            "Kernel",
            &[],
            &[],
            &[
                "Class { #name : #Object, #superclass : nil }",
                "Class { #name : #Exception, #superclass : #Object, #instVars : [ 'messageText', 'signalContext', 'cause' ], #escapeSchema : { #tag : #Exception, #delivery : #descriptive, #fields : { #messageText : #immutableText } } }",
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
        assert_eq!(RUNTIME_HANDLED_EXCEPTION_FIELDS, ["signalContext", "cause"]);
    }
}
