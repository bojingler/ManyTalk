//! Protected runtime objects and the raw operations (§28.2): which classes have instances whose state or
//! authority the runtime establishes, and the one question that every raw operation asks before all
//! else. A raw operation makes an object without a creation operation of its class, copies one field for
//! field, or stores into one by reflection; `corpus/PRIMITIVES.md` lists them ([`RAW_DOORS`]).
//!
//! The rule lies in the heap's class table ([`mt_heap::RawRule`]), where a class has it from its
//! superclass. So a class that a program defines below a protected one is protected from its definition
//! on, and the question costs one load. The runtime itself makes its objects through the allocator,
//! which asks nothing: that is the defining event of §28.2.
//!
//! The question comes before the destination of a copy or a new object is looked at, where the process
//! could wait for a loan (§4.14.5), and before the object's tag, which would answer `OwnershipError`. So a
//! refusal has looked at nothing and says the same whoever asks.

use mt_authority::AccessFault;
use mt_core::layout::{context, well_known_classes as wk};
use mt_core::{ClassIndex, Oop};
use mt_heap::{Heap, RawRule};
use mt_process::Process;

use crate::placeholders::global_names;
use crate::primitives::objects::behavior_text;
use crate::primitives::{PrimCall, PrimResult, fault};
use crate::runtime::rt_slot;
use crate::{Interpreter, VmError};

/// The classes of protected runtime objects, by their places among the well-known classes. A class
/// below one of them is protected with it. Nor does the layout of any of them change (§28.3): the runtime
/// reads and writes their instances by slot number.
const PROTECTED: [usize; 31] = [
    wk::BLOCK_CLOSURE,
    wk::CONTEXT,
    wk::VARIABLE_ENVIRONMENT,
    wk::COMPILED_METHOD,
    wk::COMPILED_BLOCK,
    wk::SAFE_CALLABLE,
    wk::CAPTURE_MANIFEST,
    wk::METACLASS,
    wk::CLASS,
    wk::VALUE_DESCRIPTOR,
    wk::PROCESS,
    wk::FUTURE,
    wk::TASK,
    wk::CANCELLATION_CAPABILITY,
    wk::TASK_SCOPE,
    wk::SCOPED_RESULT,
    wk::CHILD_AUTHORITY,
    wk::OWNED_REGION,
    wk::SHARED_REGION,
    wk::SHARED_STORAGE,
    wk::SHARED_STORAGE_CONTROL,
    wk::SHARED_REFERENCE,
    wk::BORROW_LEASE,
    wk::ALLOCATION_LEASE,
    wk::TRANSFER_UNIT,
    wk::TRANSFER_RESULT,
    wk::TRANSFER_RECEIVER,
    wk::ACTOR_REFERENCE,
    wk::ACTOR_CONTROL,
    wk::ACTOR_MESSAGE,
    wk::LIVE_OFFER,
];

/// The same, of the classes that the runtime knows by their names.
const PROTECTED_BY_NAME: [&str; 7] = [
    "Behavior",
    global_names::ALLOCATION_DOMAIN,
    global_names::FOOTPRINT_DESCRIPTOR,
    "ProcessorScheduler",
    global_names::REGION_CONTROL,
    global_names::REGION_DESCRIPTOR,
    global_names::TRANSFER_ARGUMENT,
];

/// The value classes of which no program can complete an instance (§1.3, §1.9): every one of theirs is an
/// immediate, a number that the runtime has computed, or `nil`, `true` or `false`. The other value
/// classes, `String` and `Symbol` among them, have `basicNew` as the first step of their construction.
const COMPLETED_BY_THE_RUNTIME: [usize; 6] = [
    wk::SMALL_INTEGER,
    wk::FLOAT,
    wk::CHARACTER,
    wk::UNDEFINED_OBJECT,
    wk::TRUE_CLASS,
    wk::FALSE_CLASS,
];

/// The raw operations and the number of each one's arguments; each asks `Interpreter::refuse_raw` first. A
/// primitive added later that makes an instance of any class that it is given, or stores into any object by
/// number or name, belongs here. `no_raw_door_is_open` (`crates/manytalk/tests/forged_receivers.rs`)
/// tries each, and `crates/manytalk/tests/every_primitive.rs` every primitive that there is.
pub const RAW_DOORS: [(&str, usize); 8] = [
    ("basicNew", 0),
    ("basicNewSize", 1),
    ("shallowCopy", 0),
    ("instVarAtPut", 2),
    ("instVarNamedPut", 3),
    ("basicAtPut", 2),
    ("namedSlotsReplace", 5),
    ("valueFromFields", 1),
];

/// The variable of the environment with which a debug build lets a test make look-alikes of protected
/// objects ([`Interpreter::protect_kernel_classes`]).
#[cfg(debug_assertions)]
const FORGERIES: &str = "MANYTALK_TEST_FORGERIES";

/// What a raw operation would do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RawOperation {
    Instance,
    Copy,
    Store,
}

impl Interpreter {
    /// Gives the kernel's classes their raw rules, when the session has found them.
    ///
    /// A debug build gives none where the environment has [`FORGERIES`]. So the tests of the trusted
    /// primitives can still hand them an object that no program can make any more, and see that each
    /// refuses it by itself. A release build doesn't know the name.
    pub(crate) fn protect_kernel_classes(&self, heap: &Heap) {
        #[cfg(debug_assertions)]
        if std::env::var_os(FORGERIES).is_some() {
            return;
        }
        let known = |positions: &[usize], rule| {
            let classes = positions.iter().filter_map(|&at| self.well_known_class(at));
            classes.map(|class| (class, rule)).collect::<Vec<_>>()
        };
        let named = (PROTECTED_BY_NAME.iter()).filter_map(|name| self.global_class(heap, name));
        let named = named.map(|class| (class, RawRule::Protected));
        let mut rules = known(&PROTECTED, RawRule::Protected);
        rules.extend(named);
        rules.extend(known(&COMPLETED_BY_THE_RUNTIME, RawRule::NoRawInstance));
        heap.classes().set_raw_rules(rules);
    }

    /// Whether `oop` is a protected runtime object (§28.2).
    pub(crate) fn is_protected(&self, heap: &Heap, oop: Oop) -> bool {
        oop.is_reference() && heap.classes().raw_rule(heap.class_index(oop)) == RawRule::Protected
    }

    /// The refusal of `operation` on an instance of `class`, or of a new one: `ProtectedObjectError`,
    /// signalled before anything is looked at. `None` where it goes on.
    #[inline]
    pub(crate) fn refuse_raw(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        class: ClassIndex,
        operation: RawOperation,
    ) -> Option<Result<PrimResult, VmError>> {
        let rule = heap.classes().raw_rule(class);
        let refused = match operation {
            RawOperation::Instance => rule >= RawRule::NoRawInstance,
            RawOperation::Copy | RawOperation::Store => rule == RawRule::Protected,
        };
        refused.then(|| self.signal_protected(heap, process, call, class, operation))
    }

    #[cold]
    fn signal_protected(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        class: ClassIndex,
        operation: RawOperation,
    ) -> Result<PrimResult, VmError> {
        // A copy of a context is a copy of its activation, which §28.1 rejects with its own error, and for
        // another process as everything of it.
        if operation == RawOperation::Copy && self.well_known_class(wk::CONTEXT) == Some(class) {
            let owner = rt_slot(heap, call.receiver(process), context::PROCESS)?;
            if owner != process.object {
                return Ok(fault(self, heap, process, call, AccessFault::Ownership));
            }
            let text = "an activation is not copied, and nothing enters it again";
            let error = global_names::INVALID_CONTEXT_OPERATION;
            return self.signal_from_primitive(heap, process, call, error, text);
        }
        let name = (self.class_object(heap, class)).map_or_else(
            |_| "this class".to_owned(),
            |class| behavior_text(self, heap, class),
        );
        let text = match operation {
            RawOperation::Instance => {
                format!(
                    "no instance of {name} is made but by the runtime or a creation operation of the class"
                )
            }
            RawOperation::Copy => {
                format!(
                    "an instance of {name} is a protected runtime object, of which no copy is made"
                )
            }
            RawOperation::Store => {
                format!(
                    "an instance of {name} is a protected runtime object, into which no reflection stores"
                )
            }
        };
        let error = global_names::PROTECTED_OBJECT_ERROR;
        self.signal_from_primitive(heap, process, call, error, &text)
    }
}
