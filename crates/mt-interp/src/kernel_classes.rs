//! The kernel's classes that the runtime knows by their global name (§28.2, §28.3; ADR-014's
//! amendment on the runtime's own names): it makes instances of them, reads their slots by place,
//! signals them or sends to them. Those of the image's table of well-known classes
//! (`mt_core::layout::well_known_classes`) aside, it finds them by name, once, when the session
//! begins ([`KernelClasses::resolve`]). [`Interpreter::global_class`] and what asks it
//! (`signal_named`, `is_kind_of_global`) answer from that table. A program may bind such a name to
//! something else or remove it, and what the runtime has made, tests and signals stays what it is. A
//! class of a program that has the name of one of these is never asked for.
//!
//! The table holds class indices. A class that is changed in place keeps its index, and the class
//! table of the heap keeps every class it has recorded, a removed one too, so an index stays right for
//! the session.
//!
//! What this does not do: the kernel's own Smalltalk code follows the binding, as all code does.
//! `Smalltalk at: #Interval put: Object` leaves the runtime whole and breaks `1 to: 3`.

use mt_core::layout::{class_object, well_known_classes};
use mt_core::{ClassIndex, Oop};
use mt_heap::Heap;

use crate::Interpreter;
use crate::placeholders::global_names;
use crate::runtime::{rt_bytes, rt_slot};

/// The names the runtime asks for, sorted.
const KERNEL_CLASSES: [&str; 61] = [
    "Actor",
    global_names::ALLOCATION_DOMAIN,
    "AlreadyClaimed",
    global_names::ASSOCIATION,
    "Behavior",
    "BindingReference",
    "BlockModel",
    global_names::BORROW_CONFLICT,
    "BoundaryViolation",
    "CapturePlan",
    "ChangeJournalBinding",
    "Class",
    global_names::CODE_CHANGE_CONFLICT,
    "CompilationError",
    global_names::ERROR,
    "Exception",
    "ExceptionEscapeSchema",
    global_names::FIELD_REMOVED,
    global_names::FOOTPRINT_DESCRIPTOR,
    global_names::IDENTITY_DICTIONARY,
    "IdentityObject",
    "Interval",
    global_names::INVALID_ANSWER,
    global_names::INVALID_ARGUMENT,
    "InvalidCapture",
    global_names::INVALID_CONTEXT_OPERATION,
    global_names::INVALID_DECLARATION,
    "InvalidFootprint",
    "InvalidPriority",
    global_names::INVALID_SCHEDULE,
    "KeyNotFound",
    "ManifestModel",
    "MessageNotUnderstood",
    "MethodModel",
    "Notification",
    "Object",
    "OwnershipError",
    "PackageManager",
    "PragmaModel",
    "PrimitiveModel",
    "ProcessorScheduler",
    "ProducerCancelled",
    global_names::PROTECTED_OBJECT_ERROR,
    global_names::PROTECTED_SEMANTICS_ERROR,
    global_names::REGION_CONTROL,
    global_names::REGION_DESCRIPTOR,
    global_names::REGION_SEALED,
    "ResourceExhausted",
    "SubscriptOutOfBounds",
    "SystemDictionary",
    "TempDecl",
    global_names::TRANSACTION_BOUNDARY_ERROR,
    global_names::TRANSACTION_EFFECT_ERROR,
    "TransferAbandoned",
    global_names::TRANSFER_ARGUMENT,
    "TransferStateError",
    "ValueClass",
    global_names::VALUE_CONSTRUCTION_ERROR,
    global_names::VALUE_OBJECT,
    "Warning",
    "ZeroDivide",
];

/// The place of `name` in the table.
fn position(name: &[u8]) -> Option<usize> {
    KERNEL_CLASSES
        .binary_search_by_key(&name, |name| name.as_bytes())
        .ok()
}

/// The classes of the table as the session found them; `None` for one that the image lacks, which
/// a hand-built image does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct KernelClasses([Option<ClassIndex>; KERNEL_CLASSES.len()]);

impl KernelClasses {
    /// None of them: what an interpreter has until its session's are found.
    pub(crate) const NONE: KernelClasses = KernelClasses([None; KERNEL_CLASSES.len()]);

    /// Finds them: in the image's table of well-known classes, and a name that it does not have as the
    /// first class of the name in the heap's class table, in one walk. What a global is bound to
    /// decides nothing. A build records the kernel's classes before a program can make one, and an
    /// image keeps the order and every class, so the first is the kernel's (the compiler's classes are
    /// found by the same rule: `mt_boot`'s `ImageView::kernel_class`).
    pub(crate) fn resolve(interp: &Interpreter, heap: &Heap) -> KernelClasses {
        let mut found = KERNEL_CLASSES.map(|name| {
            let well_known = well_known_classes::NAMES.iter().position(|&n| n == name);
            well_known.and_then(|position| interp.well_known_class(position))
        });
        for (index, record) in heap.classes().iter() {
            let class = record.class_object;
            if !class.is_reference() {
                continue;
            }
            // The NAME of a metaclass is nil.
            let name =
                rt_slot(heap, class, class_object::NAME).and_then(|name| rt_bytes(heap, name));
            if let Some(at) = name.ok().and_then(position) {
                found[at].get_or_insert(index);
            }
        }
        KernelClasses(found)
    }
}

impl Interpreter {
    /// The classes of the table.
    #[cfg(feature = "reshape-stress")]
    pub(crate) fn kernel_classes(&self) -> impl Iterator<Item = ClassIndex> {
        self.kernel_classes.0.into_iter().flatten()
    }

    /// The class index of the kernel's class `name`, as the session found it at its beginning
    /// (`KernelClasses`), whatever the global is bound to. `None` when the image has none.
    ///
    /// Every name the runtime asks for is in the table: another one ends a debug build here, and
    /// `every_class_the_runtime_names_is_in_the_table` finds it in the sources. A release looks it up
    /// among the globals.
    pub fn global_class(&self, heap: &Heap, name: &str) -> Option<ClassIndex> {
        match position(name.as_bytes()) {
            Some(at) => self.kernel_classes.0[at],
            None => {
                debug_assert!(false, "{name} is not in KERNEL_CLASSES");
                self.class_index_of_class(heap, self.global(heap, name)?)
                    .ok()
            }
        }
    }

    /// The class object of [`global_class`](Self::global_class).
    pub fn global_class_object(&self, heap: &Heap, name: &str) -> Option<Oop> {
        self.class_object(heap, self.global_class(heap, name)?).ok()
    }

    /// Whether the class object `class` is the kernel's class `name` or one below it: a walk of the
    /// superclasses that runs no method of the program. `false` when the image has no such class.
    pub(crate) fn inherits_from(&self, heap: &Heap, class: Oop, name: &str) -> bool {
        let Some(target) = self.global_class(heap, name) else {
            return false;
        };
        let mut class = class;
        while !class.is_null() && class != self.nil {
            if self.class_index_of_class(heap, class).ok() == Some(target) {
                return true;
            }
            match rt_slot(heap, class, class_object::SUPERCLASS) {
                Ok(superclass) => class = superclass,
                Err(_) => return false,
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use mt_core::ErrorCategory;

    use super::*;

    /// What asks the table for a class by name.
    const ASKERS: [&str; 8] = [
        "global_class(",
        "global_class_object(",
        "signal_named(",
        "signal_from_primitive(",
        "is_kind_of_global(",
        "inherits_from(",
        "Refusal::Named(",
        "ModelClass::resolve(",
    ];

    /// The Rust sources below `dir`.
    fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(path);
            }
        }
    }

    /// The Rust sources of every crate, each with the text before its unit tests.
    fn every_source() -> Vec<(String, String)> {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&crates).unwrap().flatten() {
            let src = entry.path().join("src");
            if src.is_dir() {
                sources(&src, &mut files);
            }
        }
        let read = |file: PathBuf| {
            let text = std::fs::read_to_string(&file).unwrap();
            let text = text.split("#[cfg(test)]\nmod tests").next().unwrap();
            let name = file.strip_prefix(&crates).unwrap().display().to_string();
            (name.replace('\\', "/"), text.to_string())
        };
        files.into_iter().map(read).collect()
    }

    /// The string literals of `text` that could name a class.
    fn names(text: &str) -> impl Iterator<Item = &str> {
        (text.split('"').skip(1).step_by(2)).filter(|name| {
            name.len() > 1
                && name.starts_with(|c: char| c.is_ascii_uppercase())
                && name.chars().all(|c| c.is_ascii_alphanumeric())
        })
    }

    /// The arguments of the call whose opening parenthesis ends `text[..at]`.
    fn arguments(text: &str, at: usize) -> &str {
        let mut depth = 1;
        for (i, c) in text[at..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return &text[at..at + i];
            }
        }
        &text[at..]
    }

    #[test]
    fn the_table_is_sorted() {
        assert!(KERNEL_CLASSES.is_sorted());
        assert!(
            KERNEL_CLASSES
                .iter()
                .all(|n| position(n.as_bytes()).is_some())
        );
    }

    #[test]
    fn every_class_the_runtime_names_is_in_the_table() {
        // A call with the name in it, and the names that `global_names` and the error categories have
        // for the others. A failed resource is signalled as `ResourceExhausted`.
        let categories = ErrorCategory::ALL.map(ErrorCategory::name);
        for name in categories.iter().filter(|&&n| n != "ResourceFailure") {
            assert!(position(name.as_bytes()).is_some(), "ErrorCategory: {name}");
        }
        let files = every_source();
        let mut asked = 0;
        for (file, text) in (files.iter()).filter(|(f, _)| !f.ends_with("/kernel_classes.rs")) {
            for asker in ASKERS {
                for (at, _) in text.match_indices(asker) {
                    for name in names(arguments(text, at + asker.len())) {
                        assert!(position(name.as_bytes()).is_some(), "{file}: {name}");
                        asked += 1;
                    }
                }
            }
            if let Some(at) = text.find("pub mod global_names {") {
                for name in names(&text[at..]) {
                    assert!(position(name.as_bytes()).is_some(), "global_names: {name}");
                    asked += 1;
                }
            }
        }
        assert!(asked > 30, "{asked}: the sources are read");
    }

    /// Who asks for the value of a global, and how often: a class of the kernel is found by none of
    /// them. A new place either asks the table, or `kernel_class` in the compiler, or is a name that
    /// a program gives, and is counted here.
    #[test]
    fn nobody_asks_the_globals_for_a_class_of_the_kernel() {
        let places = [
            // The application's classes and the owners of its methods, by the names it declares.
            ("manytalk/src/build.rs", 5),
            // The Transcript, no class.
            ("manytalk/src/session.rs", 1),
            // `class_named` itself, and the class whose variable a source text names.
            ("mt-boot/src/inspect.rs", 1),
            ("mt-boot/src/live.rs", 1),
            // What `global_class` does in a release for a name beside the table.
            ("mt-interp/src/kernel_classes.rs", 1),
            // `Smalltalk at:`.
            ("mt-interp/src/primitives/system.rs", 1),
            // Whether a name is bound to a class that the event has at hand (§28.3).
            ("mt-interp/src/reshaping.rs", 1),
        ];
        let mut found = Vec::new();
        for (file, text) in every_source() {
            let code = (text.lines()).filter(|line| !line.trim_start().starts_with("//"));
            let count = code
                .map(|line| {
                    line.matches(".global(").count() + line.matches(".class_named(").count()
                })
                .sum::<usize>();
            if count > 0 {
                found.push((file, count));
            }
        }
        found.sort();
        let expected = places.map(|(file, count)| (file.to_string(), count));
        assert_eq!(found, expected);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "Dictionary is not in KERNEL_CLASSES")]
    fn a_name_beside_the_table_ends_a_debug_build() {
        let heap = Heap::new(mt_heap::HeapConfig::default());
        Interpreter::new(&heap).global_class(&heap, "Dictionary");
    }
}
