//! What the compiler knows about the class a method is compiled for and about the global
//! namespace.

use std::collections::{BTreeMap, BTreeSet};

use mt_bytecode::EffectCategory;

/// A class variable visible to a method, with the class that declares it (so that the
/// image builder can find the binding).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassVariable {
    /// The variable name.
    pub name: String,
    /// The declaring class.
    pub declaring_class: String,
}

/// The class a method is compiled for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassContext {
    /// The class name (without `class` for metaclass methods; see `is_meta`).
    pub class_name: String,
    /// Instance variables of the receiver in layout order, whole superclass chain included;
    /// for a class-side method these are the metaclass's instance variables.
    pub instance_variables: Vec<String>,
    /// Class variables visible in the method (own and inherited).
    pub class_variables: Vec<ClassVariable>,
    /// Whether the method is a class-side method.
    pub is_meta: bool,
}

impl ClassContext {
    /// A context with the given variables; `class_variables` are declared by `class_name`.
    pub fn new(
        class_name: impl Into<String>,
        instance_variables: &[&str],
        class_variables: &[&str],
        is_meta: bool,
    ) -> Self {
        let class_name = class_name.into();
        Self {
            instance_variables: instance_variables.iter().map(|s| s.to_string()).collect(),
            class_variables: class_variables
                .iter()
                .map(|name| ClassVariable {
                    name: name.to_string(),
                    declaring_class: class_name.clone(),
                })
                .collect(),
            class_name,
            is_meta,
        }
    }

    /// A context without any variables.
    pub fn empty(class_name: impl Into<String>, is_meta: bool) -> Self {
        Self::new(class_name, &[], &[], is_meta)
    }

    /// `Foo` or `Foo class`: the name recorded in compiled methods.
    pub fn method_class_name(&self) -> String {
        if self.is_meta {
            format!("{} class", self.class_name)
        } else {
            self.class_name.clone()
        }
    }
}

/// Resolution of global names and knowledge about declared primitives.
pub trait GlobalScope {
    /// Whether `name` is a global binding (a class or another global).
    fn is_global(&self, name: &str) -> bool;

    /// The effect category of a named primitive, when the scope knows the primitive
    /// table; `None` lets the pragma's own `effect:` or [`EffectCategory::Unclassified`]
    /// apply.
    fn primitive_effect(&self, _name: &str) -> Option<EffectCategory> {
        None
    }
}

/// A global scope made of explicit names and primitive declarations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlobalNames {
    names: BTreeSet<String>,
    primitives: BTreeMap<String, EffectCategory>,
}

impl GlobalNames {
    /// A scope with the given global names.
    pub fn new<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            names: names.into_iter().map(Into::into).collect(),
            primitives: BTreeMap::new(),
        }
    }

    /// Adds a global name.
    pub fn add(&mut self, name: impl Into<String>) {
        self.names.insert(name.into());
    }

    /// Declares a primitive's effect category.
    pub fn declare_primitive(&mut self, name: impl Into<String>, effect: EffectCategory) {
        self.primitives.insert(name.into(), effect);
    }

    /// The names, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }
}

impl GlobalScope for GlobalNames {
    fn is_global(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    fn primitive_effect(&self, name: &str) -> Option<EffectCategory> {
        self.primitives.get(name).copied()
    }
}

/// A scope that treats every capitalised name as a global; used to compile foreign sources
/// whose globals are not known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PermissiveGlobals;

impl GlobalScope for PermissiveGlobals {
    fn is_global(&self, name: &str) -> bool {
        name.chars().next().is_some_and(char::is_uppercase)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_context_names() {
        let class = ClassContext::new("Point", &["x", "y"], &["Registry"], false);
        assert_eq!(class.method_class_name(), "Point");
        assert_eq!(class.class_variables[0].declaring_class, "Point");
        let meta = ClassContext::empty("Point", true);
        assert_eq!(meta.method_class_name(), "Point class");
        assert!(meta.instance_variables.is_empty());
    }

    #[test]
    fn global_scopes() {
        let mut globals = GlobalNames::new(["Array", "Smalltalk"]);
        globals.add("Transcript");
        globals.declare_primitive("basicAt", EffectCategory::ManagedReadWrite);
        assert!(globals.is_global("Array") && globals.is_global("Transcript"));
        assert!(!globals.is_global("Foo"));
        assert_eq!(
            globals.primitive_effect("basicAt"),
            Some(EffectCategory::ManagedReadWrite)
        );
        assert_eq!(globals.primitive_effect("other"), None);
        assert_eq!(
            globals.names().collect::<Vec<_>>(),
            ["Array", "Smalltalk", "Transcript"]
        );
        assert!(PermissiveGlobals.is_global("Anything"));
        assert!(!PermissiveGlobals.is_global("anything"));
        assert!(!PermissiveGlobals.is_global(""));
        assert_eq!(PermissiveGlobals.primitive_effect("x"), None);
    }
}
