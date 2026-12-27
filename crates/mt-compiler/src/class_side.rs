//! The class-side half of `manytalk convert` (ADR-014 §6): `var` on every class variable and
//! class-side instance variable that a method assigns outside a class-side `initialize`, so that
//! a converted package seals the rest; `--to-classic` drops the markers.
//!
//! # To `#immutable`
//!
//! The input is read as classic code, where every class-side variable is a mutable cell. A
//! declaration of `#classVars` or `#classInstVars` without the marker is marked `var` (the text
//! `var ` is inserted inside its string, `'Armed'` → `'var Armed'`; an unquoted symbol `#Armed`
//! becomes the string `'var Armed'`) when a method assigns the variable outside a class-side
//! `initialize`. The scan is method-local and syntactic, like the temporaries converter of
//! ADR-012 §7: an assignment `X := e` counts for the class-side variable `X` declared by class
//! `C` when
//!
//! - the method belongs to `C` or to a subclass of `C` among the converted packages, in a class
//!   file or an extension file (extensions count);
//! - for a class-side instance variable, the method is a class-side method (the instance side
//!   cannot name one);
//! - the method is not a class-side `initialize`: the boot phase runs every class-side
//!   `initialize`, superclasses first, before it seals anything (ADR-009, ADR-014 §1);
//! - `X` is not declared by the method itself (an argument, a temporary, or a block argument
//!   or temporary around the assignment), and not shadowed by an instance variable of the
//!   method's side — an instance variable on the instance side; on the class side a class-side
//!   instance variable or an instance variable of `Class` and its superclasses, which every
//!   class object has — which the compiler would resolve first.
//!
//! Every other declaration stays a constant. The result compiles and runs as the classic code
//! did: a `var` binding is exactly the classic cell, and a constant is never assigned after the
//! boot phase. What a method-local scan cannot see is refused at run time with
//! `ImmutableError` — a store from a doit, by reflection (`classVarNamed:put:`), or from a
//! class-side `initialize` sent again at run time — and the fix is the marker.
//!
//! # To classic (`--to-classic`)
//!
//! Every marker is removed with the whitespace after it (`'var Armed'` → `'Armed'`). Without
//! symbol entries, converting and converting back restores the original text exactly; an
//! unquoted symbol entry that was marked comes back as a string.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mt_syntax::Span;
use mt_syntax::ast::{Expression, MethodNode, Statement, Temporary, Variable};
use mt_syntax::nesting::{NoStack, for_levels};
use mt_syntax::tonel::{ClassDef, ClassSideDeclaration, ClassSideList, MethodDef, TonelPackage};

use crate::convert::{ConvertMode, TextEdit};

/// A class-side variable the conversion marked `var`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassSideMark {
    /// The file of the declaring class.
    pub path: PathBuf,
    /// The declaring class.
    pub class_name: String,
    /// The declaration as it was read (name, list and spans in `path`).
    pub declaration: ClassSideDeclaration,
    /// The first method found assigning it: `TestRunnerFixture class >> arm`.
    pub writer: String,
    /// The file of that method.
    pub writer_path: PathBuf,
    /// The assignment target in `writer_path`, in file offsets.
    pub writer_span: Span,
}

/// The class-side conversion of a set of packages.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClassSideConversion {
    /// File edits, by file, in file order.
    pub edits: Vec<(PathBuf, TextEdit)>,
    /// The declarations marked `var` (to `#immutable`).
    pub marked: Vec<ClassSideMark>,
    /// Unmarked declarations left constants (to `#immutable`).
    pub constants: usize,
    /// Markers removed (to classic).
    pub unmarked: usize,
}

impl ClassSideConversion {
    /// The edits of one file.
    pub fn edits_for<'c>(&'c self, path: &'c Path) -> impl Iterator<Item = &'c TextEdit> + 'c {
        self.edits
            .iter()
            .filter(move |(file, _)| file == path)
            .map(|(_, edit)| edit)
    }
}

/// The assignments of `method` to names it does not declare itself — not an argument, not a
/// temporary, not a block argument or temporary of a block around the assignment — in source
/// order: the assignments to instance, class-side and global variables.
pub fn free_assignments(method: &MethodNode) -> Result<Vec<&Variable>, NoStack> {
    for_levels(method.levels, || assignments_of(method))
}

fn assignments_of(method: &MethodNode) -> Vec<&Variable> {
    let mut scopes: Vec<Vec<&str>> = vec![
        method
            .arguments
            .iter()
            .map(|a| a.name.as_str())
            .chain(method.temporaries.iter().map(Temporary::name))
            .collect(),
    ];
    let mut found = Vec::new();
    for temporary in &method.temporaries {
        if let Some(initialiser) = temporary.initialiser() {
            expression(initialiser, &mut scopes, &mut found);
        }
    }
    for statement in &method.statements {
        self::statement(statement, &mut scopes, &mut found);
    }
    found
}

fn statement<'a>(
    statement: &'a Statement,
    scopes: &mut Vec<Vec<&'a str>>,
    found: &mut Vec<&'a Variable>,
) {
    match statement {
        Statement::Expression(e) | Statement::Return { value: e, .. } => {
            expression(e, scopes, found)
        }
    }
}

fn expression<'a>(
    expression: &'a Expression,
    scopes: &mut Vec<Vec<&'a str>>,
    found: &mut Vec<&'a Variable>,
) {
    match expression {
        Expression::Literal { .. } | Expression::Variable(_) => {}
        Expression::Assignment { target, value, .. } => {
            if !scopes
                .iter()
                .any(|scope| scope.contains(&target.name.as_str()))
            {
                found.push(target);
            }
            self::expression(value, scopes, found);
        }
        Expression::Send {
            receiver,
            arguments,
            ..
        } => {
            self::expression(receiver, scopes, found);
            for argument in arguments {
                self::expression(argument, scopes, found);
            }
        }
        Expression::Cascade {
            receiver, messages, ..
        } => {
            self::expression(receiver, scopes, found);
            for message in messages {
                for argument in &message.arguments {
                    self::expression(argument, scopes, found);
                }
            }
        }
        Expression::Block(block) => {
            scopes.push(
                block
                    .arguments
                    .iter()
                    .map(|a| a.name.as_str())
                    .chain(block.temporaries.iter().map(Temporary::name))
                    .collect(),
            );
            for temporary in &block.temporaries {
                if let Some(initialiser) = temporary.initialiser() {
                    self::expression(initialiser, scopes, found);
                }
            }
            for statement in &block.statements {
                self::statement(statement, scopes, found);
            }
            scopes.pop();
        }
        Expression::BraceArray { elements, .. } => {
            for element in elements {
                self::statement(element, scopes, found);
            }
        }
    }
}

/// A method of a class with the file it was read from.
struct SourceMethod<'p> {
    def: &'p MethodDef,
    path: &'p Path,
}

/// The classes and methods of the converted packages, by class name.
struct Hierarchy<'p> {
    classes: BTreeMap<&'p str, &'p ClassDef>,
    methods: BTreeMap<&'p str, Vec<SourceMethod<'p>>>,
}

impl<'p> Hierarchy<'p> {
    fn new(packages: &'p [TonelPackage]) -> Self {
        let mut classes = BTreeMap::new();
        let mut methods: BTreeMap<&'p str, Vec<SourceMethod<'p>>> = BTreeMap::new();
        for package in packages {
            for class in &package.classes {
                // The first definition wins, as in the planner.
                classes.entry(class.name.as_str()).or_insert(class);
                methods
                    .entry(class.name.as_str())
                    .or_default()
                    .extend(class.methods.iter().map(|def| SourceMethod {
                        def,
                        path: &class.path,
                    }));
            }
            for extension in &package.extensions {
                methods
                    .entry(extension.class_name.as_str())
                    .or_default()
                    .extend(extension.methods.iter().map(|def| SourceMethod {
                        def,
                        path: &extension.path,
                    }));
            }
        }
        Self { classes, methods }
    }

    /// `name` and its superclasses among the converted classes, `name` first.
    fn chain(&self, name: &'p str) -> Vec<&'p ClassDef> {
        let mut chain: Vec<&'p ClassDef> = Vec::new();
        let mut current = self.classes.get(name).copied();
        while let Some(class) = current {
            if chain.iter().any(|c| std::ptr::eq(*c, class)) {
                break;
            }
            chain.push(class);
            current = class
                .superclass
                .as_deref()
                .and_then(|s| self.classes.get(s).copied());
        }
        chain
    }

    /// Whether `name` is `ancestor` or one of its subclasses.
    fn inherits_from(&self, name: &str, ancestor: &str) -> bool {
        self.chain(self.key(name))
            .iter()
            .any(|c| c.name == ancestor)
    }

    fn key(&self, name: &str) -> &'p str {
        self.classes.get_key_value(name).map_or("", |(key, _)| *key)
    }

    /// The first method that assigns the class-side variable `declaration` of `class` outside
    /// a class-side `initialize` (see the module documentation).
    fn first_writer(
        &self,
        class: &ClassDef,
        declaration: &ClassSideDeclaration,
    ) -> Result<Option<(&'p str, &SourceMethod<'p>, &'p Variable)>, NoStack> {
        // The instance variables of `Class` and its superclasses are slots of every class object.
        let class_like = self.chain(self.key("Class"));
        for (&class_name, methods) in &self.methods {
            if !self.inherits_from(class_name, &class.name) {
                continue;
            }
            let chain = self.chain(class_name);
            for method in methods {
                let class_side = method.def.class_side;
                if declaration.list == ClassSideList::ClassInstVars && !class_side {
                    continue;
                }
                if class_side && method.def.selector == "initialize" {
                    continue;
                }
                // An instance variable of the method's side would be resolved first.
                let shadowed = declaration.list == ClassSideList::ClassVars
                    && if class_side {
                        chain
                            .iter()
                            .any(|c| c.class_inst_vars.contains(&declaration.name))
                            || class_like
                                .iter()
                                .any(|c| c.slot_names().contains(&declaration.name))
                    } else {
                        chain
                            .iter()
                            .any(|c| c.slot_names().contains(&declaration.name))
                    };
                if shadowed {
                    continue;
                }
                if let Some(target) = free_assignments(&method.def.node)?
                    .into_iter()
                    .find(|target| target.name == declaration.name)
                {
                    return Ok(Some((class_name, method, target)));
                }
            }
        }
        Ok(None)
    }
}

/// Converts the class-side declarations of `packages` (see the module documentation). With
/// [`ConvertMode::ToImmutable`] the `initialised` flag does not apply.
pub fn convert_class_side(
    packages: &[TonelPackage],
    mode: ConvertMode,
) -> Result<ClassSideConversion, NoStack> {
    let mut conversion = ClassSideConversion::default();
    let hierarchy = Hierarchy::new(packages);
    for package in packages {
        for class in &package.classes {
            for declaration in &class.class_side {
                match mode {
                    ConvertMode::ToClassic => {
                        // Only `var` has a classic form (the plain cell); a `local`, `dynamic`
                        // or `once` declaration maps onto no classic form (ADR-021 F.1:
                        // `manytalk convert` gains nothing) and is left as written.
                        if declaration.is_var()
                            && let Some(marker) = declaration.marker_span()
                        {
                            conversion.edits.push((
                                class.path.clone(),
                                TextEdit {
                                    span: marker,
                                    text: String::new(),
                                },
                            ));
                            conversion.unmarked += 1;
                        }
                    }
                    ConvertMode::ToImmutable { .. } => {
                        // A declaration with a form is decided: `var` is a cell, the facility
                        // forms are constants holding their facility.
                        if declaration.form != mt_syntax::ClassSideForm::Constant {
                            continue;
                        }
                        let Some((writer_class, method, target)) =
                            hierarchy.first_writer(class, declaration)?
                        else {
                            conversion.constants += 1;
                            continue;
                        };
                        let edit = if declaration.is_plain_symbol() {
                            TextEdit {
                                span: declaration.span,
                                text: format!("'var {}'", declaration.name),
                            }
                        } else {
                            TextEdit {
                                span: Span::new(
                                    declaration.content.start,
                                    declaration.content.start,
                                ),
                                text: "var ".to_string(),
                            }
                        };
                        conversion.edits.push((class.path.clone(), edit));
                        let side = if method.def.class_side { " class" } else { "" };
                        conversion.marked.push(ClassSideMark {
                            path: class.path.clone(),
                            class_name: class.name.clone(),
                            declaration: declaration.clone(),
                            writer: format!("{writer_class}{side} >> {}", method.def.selector),
                            writer_path: method.path.to_path_buf(),
                            writer_span: Span::new(
                                method.def.source_offset + target.span.start,
                                method.def.source_offset + target.span.end,
                            ),
                        });
                    }
                }
            }
        }
    }
    Ok(conversion)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::apply_edits;
    use mt_syntax::tonel::{parse_class, parse_extension};

    fn package(classes: &[&str], extensions: &[&str]) -> TonelPackage {
        let dir = PathBuf::from("Things");
        let name_of = |text: &str| {
            text.split("#name : #")
                .nth(1)
                .and_then(|rest| rest.split([',', ' ', '}']).next())
                .unwrap()
                .to_string()
        };
        TonelPackage {
            name: "Things".into(),
            requires: Vec::new(),
            globals: Vec::new(),
            temporaries: mt_syntax::TemporariesPolicy::Classic,
            class_variables: mt_syntax::ClassVariablesPolicy::Classic,
            comment: None,
            classes: classes
                .iter()
                .map(|text| {
                    parse_class(&dir.join(format!("{}.class.st", name_of(text))), text)
                        .unwrap_or_else(|e| panic!("{e}"))
                })
                .collect(),
            extensions: extensions
                .iter()
                .map(|text| {
                    parse_extension(&dir.join(format!("{}.extension.st", name_of(text))), text)
                        .unwrap_or_else(|e| panic!("{e}"))
                })
                .collect(),
            manifest_source: String::new(),
            dir,
        }
    }

    fn converted(package: &TonelPackage, conversion: &ClassSideConversion, index: usize) -> String {
        let class = &package.classes[index];
        let mut edits: Vec<TextEdit> = conversion.edits_for(&class.path).cloned().collect();
        edits.sort_by_key(|edit| (edit.span.start, edit.span.end));
        apply_edits(&class.source, &edits)
    }

    const REGISTRY: &str = "Class { #name : #Registry, #superclass : nil, #instVars : [ 'Shadow' ], #classVars : [ 'Default', 'Count', #Lazy, 'Shadow', 'Unused' ], #classInstVars : [ 'cache', 'limit' ] }
Registry class >> initialize [ Default := 1. Count := 0. limit := 10 ]
Registry class >> bump [ Count := Count + 1 ]
Registry class >> lazy [ ^ Lazy ifNil: [ Lazy := self new ] ]
Registry >> shadow [ Shadow := 3 ]
Registry >> local: Default [ | limit | limit := Default ]
Registry class >> block [ ^ [ :cache | cache ] ]
";
    const CHILD: &str = "Class { #name : #Child, #superclass : #Registry }
Child class >> fill [ cache := Dictionary new ]
";
    const EXTENSION: &str = "Extension { #name : #Child }
Child class >> reset [ limit := 0 ]
";

    #[test]
    fn marks_the_class_side_variables_assigned_outside_initialize() {
        let package = package(&[REGISTRY, CHILD], &[EXTENSION]);
        let mode = ConvertMode::ToImmutable { initialised: false };
        let conversion = convert_class_side(std::slice::from_ref(&package), mode).unwrap();
        let marked: Vec<(&str, &str)> = conversion
            .marked
            .iter()
            .map(|m| (m.declaration.name.as_str(), m.writer.as_str()))
            .collect();
        // Count from a class-side method, Lazy by lazy initialisation, cache from a subclass,
        // limit from an extension of a subclass; Default only in initialize, Shadow only as the
        // instance variable that shadows it, Unused never.
        assert_eq!(
            marked,
            [
                ("Count", "Registry class >> bump"),
                ("Lazy", "Registry class >> lazy"),
                ("cache", "Child class >> fill"),
                ("limit", "Child class >> reset"),
            ]
        );
        assert_eq!(conversion.constants, 3);
        let text = converted(&package, &conversion, 0);
        assert!(
            text.contains("#classVars : [ 'Default', 'var Count', 'var Lazy', 'Shadow', 'Unused' ], #classInstVars : [ 'var cache', 'var limit' ]"),
            "{text}"
        );
        let mark = &conversion.marked[0];
        assert_eq!(mark.writer_span.slice(&package.classes[0].source), "Count");
        assert_eq!(mark.writer_path, package.classes[0].path);
        assert_eq!(conversion.marked[3].writer_path, package.extensions[0].path);

        // Converting the converted text marks nothing more.
        let again = {
            let mut copy = package.clone();
            copy.classes[0] =
                parse_class(&copy.classes[0].path, &text).unwrap_or_else(|e| panic!("{e}"));
            copy
        };
        let second = convert_class_side(std::slice::from_ref(&again), mode).unwrap();
        assert!(second.marked.is_empty() && second.edits.is_empty());
        assert_eq!(second.constants, 3);

        // Back to classic: the markers go, a marked string entry is restored exactly and the
        // marked symbol entry comes back as a string.
        let back =
            convert_class_side(std::slice::from_ref(&again), ConvertMode::ToClassic).unwrap();
        assert_eq!(back.unmarked, 4);
        let classic = converted(&again, &back, 0);
        assert_eq!(classic, REGISTRY.replace("#Lazy", "'Lazy'"));
    }

    #[test]
    fn an_instance_variable_of_class_shadows_a_class_variable_on_the_class_side() {
        // A class-side method resolves `Pool` to the instance variable every class object has
        // (an instance variable of `Class`), as the compiler does, so the class variable stays a
        // constant; the instance side has no such variable and marks it.
        let class = "Class { #name : #Class, #superclass : nil, #instVars : [ 'Pool' ] }";
        let registry = "Class { #name : #Holder, #superclass : nil, #classVars : [ 'Pool' ] }
Holder class >> fill [ Pool := 1 ]
";
        let mode = ConvertMode::ToImmutable { initialised: false };
        let shadowed = package(&[class, registry], &[]);
        let conversion = convert_class_side(std::slice::from_ref(&shadowed), mode).unwrap();
        assert!(conversion.marked.is_empty(), "{:?}", conversion.marked);
        assert_eq!(conversion.constants, 1);
        let instance_side = package(
            &[
                class,
                "Class { #name : #Holder, #superclass : nil, #classVars : [ 'Pool' ] }
Holder >> fill [ Pool := 1 ]
",
            ],
            &[],
        );
        let conversion = convert_class_side(std::slice::from_ref(&instance_side), mode).unwrap();
        assert_eq!(conversion.marked.len(), 1);
        assert_eq!(conversion.marked[0].writer, "Holder >> fill");
    }

    #[test]
    fn finds_only_free_assignments() {
        let method = mt_syntax::parse_method(
            "foo: a | t var u w := (X := 1) | t := a. Y := t. [ :b | | c | b. c := 2. Z := c. a ] value: 3. u := { W := 4 }. ^ V := 5",
        )
        .unwrap();
        let names: Vec<&str> = free_assignments(&method)
            .unwrap()
            .iter()
            .map(|v| v.name.as_str())
            .collect();
        assert_eq!(names, ["X", "Y", "Z", "W", "V"]);
    }
}
