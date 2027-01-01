//! The traits through which the interpreter reaches value semantics (`mt-values`, WS-A1),
//! arbitrary-precision arithmetic and the hosting tool, with the stubs used until those arrive.

use mt_core::{Branch, Oop, ServiceId, Tag, WorkerId};
use mt_heap::{Heap, Roots};
use mt_values::ComparisonExhausted;

/// Why a completion was refused (§1.9.1); the primitive then fails and the Smalltalk body
/// signals `ValueConstructionError`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompletionFailure {
    /// The object is not in the value branch or is already completed.
    NotConstructionStorage,
    /// A required field is missing, a component is not completed, or a constraint fails.
    Invalid,
}

/// Value semantics (§1.1, §1.7–1.10): equality, hashing and completion of values. `mt-values`
/// implements this; [`StubValues`] stands in until it is wired at integration.
pub trait ValueSemantics {
    /// `=` / `==` for a value receiver `a`: descriptor-driven equality or the privileged domain
    /// relation (§1.7.3, §1.8); never dispatches to methods. `b` may be anything. An error when the
    /// native working storage of a large comparison cannot be reserved, which the send makes the
    /// existing out-of-memory of ([`VmError::Allocation`](crate::VmError::Allocation)).
    fn semantic_equal(&self, heap: &Heap, a: Oop, b: Oop) -> Result<bool, ComparisonExhausted>;
    /// The definitive semantic hash of a value (§1.7.5); for a completed heap value this is the
    /// hash cached in its header.
    fn semantic_hash(&self, heap: &Heap, value: Oop) -> u32;
    /// Completes construction storage of a pointer value (§1.9.1): validates, computes and
    /// caches the hash, sets COMPLETED and `Tag::VALUE`.
    fn complete(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure>;
    /// Completes a fresh byte or word value the runtime created (strings, symbols, byte arrays,
    /// large integers, floats).
    fn complete_bytes(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure>;
}

/// FNV-1a over bytes, mixed with the class index so equal bytes of different classes differ.
fn fnv(class: u32, bytes: impl Iterator<Item = u8>) -> u32 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ u64::from(class);
    for b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    ((h >> 32) as u32) ^ (h as u32)
}

/// The stand-in value semantics for tests: identity for pointer values, byte-wise equality for
/// byte and word objects of the same class, completion without validation. A byte value's hash is
/// the Symbol of its bytes' ([`SharedHeap::symbol_hash`](mt_heap::SharedHeap::symbol_hash)),
/// whatever its class — the stand-in knows no classes, and a completed Symbol holds that hash in every heap,
/// since the image's symbol table finds it by it (ADR-038 A) —, a word value's FNV.
#[derive(Clone, Copy, Debug, Default)]
pub struct StubValues;

impl StubValues {
    fn raw_hash(heap: &Heap, oop: Oop) -> Option<u32> {
        let class = heap.class_index(oop).get();
        match heap.format(oop) {
            mt_core::Format::Bytes => Some(heap.symbol_hash(heap.bytes(oop))),
            mt_core::Format::Words => Some(fnv(
                class,
                (0..heap.len(oop)).flat_map(|i| heap.word(oop, i).to_le_bytes()),
            )),
            _ => None,
        }
    }
}

impl ValueSemantics for StubValues {
    fn semantic_equal(&self, heap: &Heap, a: Oop, b: Oop) -> Result<bool, ComparisonExhausted> {
        if a == b {
            return Ok(true);
        }
        if !(a.is_reference() && b.is_reference()) {
            return Ok(false);
        }
        if heap.class_index(a) != heap.class_index(b) || heap.format(a) != heap.format(b) {
            return Ok(false);
        }
        Ok(match heap.format(a) {
            mt_core::Format::Bytes => heap.bytes(a) == heap.bytes(b),
            mt_core::Format::Words => {
                heap.len(a) == heap.len(b)
                    && (0..heap.len(a)).all(|i| heap.word(a, i) == heap.word(b, i))
            }
            _ => false,
        })
    }

    fn semantic_hash(&self, heap: &Heap, value: Oop) -> u32 {
        if !value.is_reference() {
            return (value.raw() ^ (value.raw() >> 32)) as u32;
        }
        if heap.is_completed(value) {
            return heap.ident_hash(value);
        }
        Self::raw_hash(heap, value).unwrap_or_else(|| heap.ident_hash(value))
    }

    fn complete(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        if !value.is_reference() || heap.branch(value) != Branch::Value || heap.is_completed(value)
        {
            return Err(CompletionFailure::NotConstructionStorage);
        }
        let hash = heap.ident_hash(value);
        heap.complete_value(value, hash)
            .map_err(|_| CompletionFailure::NotConstructionStorage)
    }

    fn complete_bytes(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        if !value.is_reference() || heap.branch(value) != Branch::Value || heap.is_completed(value)
        {
            return Err(CompletionFailure::NotConstructionStorage);
        }
        let hash = Self::raw_hash(heap, value).ok_or(CompletionFailure::Invalid)?;
        heap.complete_value(value, hash)
            .map_err(|_| CompletionFailure::NotConstructionStorage)
    }
}

/// The arithmetic selectors of `integerArithmetic` (`corpus/PRIMITIVES.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegerOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `//` (floor)
    FloorDiv,
    /// `\\` (floor)
    FloorMod,
    /// `quo:` (truncate)
    Quo,
    /// `rem:` (truncate)
    Rem,
    /// `bitAnd:`
    BitAnd,
    /// `bitOr:`
    BitOr,
    /// `bitXor:`
    BitXor,
    /// `bitShift:` (arithmetic)
    BitShift,
}

/// The comparison selectors of `integerCompare`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareOp {
    /// `<`
    Less,
    /// `>`
    Greater,
    /// `<=`
    LessOrEqual,
    /// `>=`
    GreaterOrEqual,
}

/// Where a `BigIntegerOps` implementation allocates its results.
#[derive(Clone, Copy, Debug)]
pub struct AllocContext {
    /// The worker allocating.
    pub worker: WorkerId,
    /// The ownership tag of fresh objects (values are completed afterwards).
    pub tag: Tag,
}

/// Arbitrary-precision integer arithmetic over `LargeInteger` byte objects (and the Fraction
/// results of `/`), implemented by `mt-values` (WS-A1). The interpreter calls it when a
/// SmallInteger fast path overflows or an operand is a LargeInteger.
pub trait BigIntegerOps {
    /// `a op b` for Integers `a` and `b`; `None` when the implementation declines (the primitive
    /// fails and the Smalltalk body coerces or signals).
    fn arithmetic(
        &self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        alloc: AllocContext,
        op: IntegerOp,
        a: Oop,
        b: Oop,
    ) -> Option<Oop>;
    /// Exact ordering of two Integers; `None` when the implementation declines.
    fn compare(&self, heap: &Heap, op: CompareOp, a: Oop, b: Oop) -> Option<bool>;
}

/// The stand-in that declines everything beyond SmallIntegers.
#[derive(Clone, Copy, Debug, Default)]
pub struct StubBigIntegers;

impl BigIntegerOps for StubBigIntegers {
    fn arithmetic(
        &self,
        _heap: &mut Heap,
        _roots: &mut dyn Roots,
        _alloc: AllocContext,
        _op: IntegerOp,
        _a: Oop,
        _b: Oop,
    ) -> Option<Oop> {
        None
    }

    fn compare(&self, _heap: &Heap, _op: CompareOp, _a: Oop, _b: Oop) -> Option<bool> {
        None
    }
}

/// Who runs a host primitive, as the host is told before the primitive reaches it
/// ([`Host::caller`]; slice WS-MV3b, its review's M1): an actor's turn by its actor — every turn
/// of one actor is one caller, whatever its process —, any other process by its pid. A host that
/// binds a resource to its holder (`manytalk`'s socket handles) refuses every other caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostCaller {
    /// A turn of the actor: its slot and generation (`ActorId`), as one number.
    Actor(u64),
    /// A process that is no actor's turn: its pid.
    Process(u64),
}

/// Why the host declined a request; the primitive fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostError {
    /// The host does not implement the operation.
    Unsupported,
    /// Compilation failed with this message.
    Compilation(String),
    /// An I/O or network failure with this message.
    Io(String),
}

/// A `compilerEvaluate` request: compile `source` as a doit whose `self` is `receiver`.
#[derive(Clone, Copy, Debug)]
pub struct CompileRequest {
    /// The receiver the doit runs on (`nil` for `Compiler evaluate:`).
    pub receiver: Oop,
    /// The class object whose scope the doit is compiled in, or `Oop::NULL` for the global
    /// scope.
    pub class: Oop,
}

/// The kind of a class defined at run time (ADR-021 C.3, slice A11.1; `#kind` of the Tonel
/// header): identity objects, a concrete value class, or an abstract value superclass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefinedKind {
    /// Ordinary identity objects with instance variables.
    Identity,
    /// A declarative value class with fields and an equality key (§1.7.1).
    Value,
    /// An abstract value superclass, without fields or instances (§1.7.2).
    Abstract,
}

/// The instance shape (`#type`) of a class defined at run time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefinedShape {
    /// Named slots only (`#pointers`, `#normal`).
    Pointers,
    /// Named slots followed by indexed slots (`#variable`).
    Variable,
    /// Indexed bytes (`#variableByte`, `#bytes`).
    Bytes,
    /// Indexed words (`#variableWord`, `#words`).
    Words,
    /// Indexed slots that hold their referents weakly (`#weak`; ADR-023 A.6, B.2; slice
    /// WS-W2.1): an identity class without named instance variables, its own or inherited, whose
    /// instances the collector's weak policy treats by their region.
    Weak,
    /// Named slots whose first is a key and the others a value part held only while the key is
    /// reached from elsewhere (`#ephemeron`; ADR-023 A.6, D.1; slice WS-W2.2): an identity
    /// class's, whose instances the collector's fixpoint clears, key and value part together, once
    /// nothing but ephemerons' value parts reaches the key.
    Ephemeron,
}

/// The form of a class-side binding (§4.9.1; ADR-014 §2; ADR-021 F.1): a sealed constant, a
/// `var` cell, or a constant holding a `ProcessLocal`, a `DynamicBinding` or a `WriteOnce`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingForm {
    /// Bound by the class-side `initialize`, sealed afterwards (no entry in the declarations
    /// record).
    Constant,
    /// A mutable shared cell, never sealed (`var`).
    Var,
    /// A constant holding a `ProcessLocal` (`local`).
    Local,
    /// A constant holding a `DynamicBinding` (`dynamic`).
    Dynamic,
    /// A constant holding a `WriteOnce` (`once`; slice WS-C8.1's facility).
    Once,
}

impl BindingForm {
    /// The marker word of the form in a declaration string (`'var Armed'`, `'local Cache'`), the
    /// form Symbol of the declarations record; `None` for a constant.
    pub const fn marker(self) -> Option<&'static str> {
        match self {
            BindingForm::Constant => None,
            BindingForm::Var => Some("var"),
            BindingForm::Local => Some("local"),
            BindingForm::Dynamic => Some("dynamic"),
            BindingForm::Once => Some("once"),
        }
    }

    /// The form a marker word names, `None` for a word that is no marker.
    pub fn from_marker(word: &str) -> Option<BindingForm> {
        match word {
            "var" => Some(BindingForm::Var),
            "local" => Some(BindingForm::Local),
            "dynamic" => Some(BindingForm::Dynamic),
            "once" => Some(BindingForm::Once),
            _ => None,
        }
    }
}

/// A class-side declaration of a class defined or updated at run time: `{ name. form. rule }`
/// (ADR-021 F.1; B6.1's `VariableDeclaration`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassSideBinding {
    /// The variable's name.
    pub name: String,
    /// Its form.
    pub form: BindingForm,
    /// The rule of a `local`, `dynamic` or `once` declaration as the header writes it after
    /// `:=` — source text (`[ Dictionary new ]`, `nil`, `#none`) —, or `None`. The host reads the
    /// declaration with the Tonel reader's grammar (`mt_boot::runtime_declaration`).
    pub rule: Option<String>,
}

/// What the host prepares for `classUpdate`'s added `local`, `dynamic` and `once` class
/// variables (ADR-021 C.3, C.8; [`Host::update_declared_bindings`]): the class's regenerated
/// `initializeDeclaredBindings`, a `CompiledMethod` installed nowhere, and one fresh sealed
/// class-variable binding per such addition, in order, each holding its facility in region 0.
/// The oops are rooted nowhere: the primitive roots them before it allocates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredBindingsUpdate {
    /// The regenerated method.
    pub method: Oop,
    /// The additions' bindings.
    pub bindings: Vec<Oop>,
}

/// A literal reconstruction default of an escape schema's omission (`#omitting : { #field :
/// default }`, §19.11.1): the literals a header may write there.
#[derive(Clone, Debug, PartialEq)]
pub enum SchemaDefault {
    /// `nil`.
    Nil,
    /// `true` or `false`.
    Boolean(bool),
    /// A SmallInteger.
    Integer(i64),
    /// A String.
    Text(String),
    /// A Symbol.
    Symbol(String),
}

/// An escape schema declared with a class defined at run time (§19.11; an `Exception` subclass
/// only).
#[derive(Clone, Debug, PartialEq)]
pub struct EscapeSchemaSpec {
    /// `#tag`: the schema's tag identity.
    pub tag: String,
    /// `#delivery`: `typed` or `descriptive`, or `None`.
    pub delivery: Option<String>,
    /// `#fields`: payload field → representation kind, in declaration order.
    pub fields: Vec<(String, String)>,
    /// `#omitting`: omitted field → reconstruction default.
    pub omitting: Vec<(String, SchemaDefault)>,
    /// `#causalLimit`.
    pub causal_limit: Option<i64>,
    /// `#resumption`: the kind of the resumption value (§19.12.2), or `None`.
    pub resumption: Option<String>,
    /// `#summary`: payload field → alternative in the summary of an offer (§19.12.3).
    pub summary: Vec<(String, String)>,
}

/// An export projection declared with a class defined at run time (ADR-016 §3): what
/// `valueClassDeclare`'s `exportProjection:` argument carries, as text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportProjectionSpec {
    /// `#fields`: described field → representation kind, in declaration order.
    pub fields: Vec<(String, String)>,
    /// `#limits`: limit name → value.
    pub limits: Vec<(String, i64)>,
    /// Keys other than `#fields` and `#limits` (the validation refuses them).
    pub unknown: Vec<String>,
}

/// A whole class definition for `classDefine` (ADR-021 C.3; slice A11.1): what the primitive
/// has validated of the argument's shape — every name as text, the superclass as its class
/// object, which the host has been authorized to read — and what the image builder lowers into
/// the class and metaclass objects ([`Host::define_class`]), the forms' generated
/// `initializeDeclaredBindings` and their facilities in region 0 included (F.1, C.8 (a′)).
#[derive(Clone, Debug, PartialEq)]
pub struct ClassDefinitionSpec {
    /// The class name (a Symbol not bound in `Smalltalk`, checked by the primitive).
    pub name: String,
    /// The superclass object.
    pub superclass: Oop,
    /// Identity, value or abstract value.
    pub kind: DefinedKind,
    /// The instance shape (`#type`).
    pub shape: DefinedShape,
    /// The instance variables the class adds (`#instVars`), or a value class's own fields
    /// (`#fields`), in layout order.
    pub instance_variables: Vec<String>,
    /// A value class's `#equalityKey`; `None` means every field.
    pub equality_key: Option<Vec<String>>,
    /// A value class's `#constraints`: field → constraint.
    pub constraints: Vec<(String, String)>,
    /// `#classVars`, each with its form and rule.
    pub class_variables: Vec<ClassSideBinding>,
    /// `#classInstVars`, each with its form and rule.
    pub class_instance_variables: Vec<ClassSideBinding>,
    /// `#category`.
    pub category: Option<String>,
    /// `#package`.
    pub package: Option<String>,
    /// `#comment`.
    pub comment: Option<String>,
    /// `#escapeSchema`.
    pub escape_schema: Option<EscapeSchemaSpec>,
    /// `#exportProjection`.
    pub export_projection: Option<ExportProjectionSpec>,
}

/// The hosting tool: transcript sink, compiler access and the blocking-service operations of
/// the `Web-*` packages (`mt-net`). The interpreter never performs I/O itself.
///
/// A host has no authority context, so it reads application storage only where the calling
/// primitive has authorized the read under the process's authority (§4.1, ADR-002, WS-K1
/// note). For [`net_operation`](Self::net_operation) and [`submit`](Self::submit) that is
/// every byte-object argument, and every object with slots and what lies directly in them. For
/// [`define_value_class`](Self::define_value_class) it is the
/// argument graph to six steps: the Arrays and Dictionaries, the Associations or pairs in them,
/// and their Symbols. A host that reads anything else of an argument needs the primitive to
/// authorize it first.
///
/// **A host keeps no oop past a call** (ADR-037 B.2; slice WS-Y1): nothing traces a host, so it
/// has no root of its own, and an oop it kept would name a moved or a recycled object after the
/// next collection — a global stop, or a domain's local collection under `--low-latency`. It
/// reads its arguments during the call, copies what it needs to keep (the operation
/// [`submit`](Self::submit) records copies the bytes) and answers fresh objects. The young
/// space's audit gives three host rows the class `Safe` on this contract: `clockSleepMillis`
/// (outside the scheduler), `clockMonotonicMillis` and `stdioReadLine`.
pub trait Host {
    /// `transcriptWrite`: hands UTF-8 bytes to the transcript sink.
    fn transcript_write(&mut self, bytes: &[u8]);
    /// `transcriptFlush`: makes everything written so far visible.
    fn transcript_flush(&mut self) {}
    /// `unhandledException`: reports an exception the process is about to be terminated for.
    fn report_unhandled(&mut self, report: &str) {
        self.transcript_write(report.as_bytes());
        self.transcript_write(b"\n");
    }
    /// `compilerEvaluate`: compiles `source` into a `CompiledMethod` heap object (a doit taking
    /// no arguments) and answers it; the interpreter then activates it on the receiver. The
    /// implementation allocates through `heap` with `roots` kept alive.
    fn compile_and_install(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        source: &str,
        request: CompileRequest,
    ) -> Result<Oop, HostError>;
    /// `compilerCompile` (ADR-021 B.1, slice M7.0): compiles `source` as a method of the class
    /// or metaclass object `class` — in its scope, with `category` as the method's protocol
    /// Symbol and the source kept — into a `CompiledMethod` heap object and answers it,
    /// installing nothing: the method twin of
    /// [`compile_and_install`](Self::compile_and_install). The implementation allocates through
    /// `heap` with `roots` kept alive; a syntax, scope or policy error is
    /// [`HostError::Compilation`] with the compiler's message. A host without a compiler
    /// declines, and the primitive fails into its body.
    fn compile_method(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        source: &str,
        class: Oop,
        category: Option<&str>,
    ) -> Result<Oop, HostError> {
        let _ = (heap, roots, source, class, category);
        Err(HostError::Unsupported)
    }
    /// `compiledMethodAssemble` (ADR-021 B.2, slice WS-B6.2): lowers `method` — a model the
    /// in-image compiler produced, read back into `mt_bytecode`'s form — into a `CompiledMethod`
    /// heap object of the class or metaclass object `class`, with `source` as its SOURCE and
    /// `category` as its CATEGORY, after re-verifying it with `mt_bytecode::verify_method`
    /// against the class's instance size (the verifier of record): the same lowering as
    /// [`compile_method`](Self::compile_method), Symbols interned under the symbol lock, the
    /// image's binding objects for the model's binding references (a name bound nowhere is a
    /// compilation error, "undeclared variable"), nested blocks with their manifests; installing
    /// nothing. A verifier rejection, an undeclared name or a model compiled for another class
    /// is [`HostError::Compilation`] with the message. A host without a compiler declines, and
    /// the primitive fails into its body. `after` is what the class is about to get where the method
    /// comes with a change of it (§28.3).
    #[allow(clippy::too_many_arguments)]
    fn assemble_method(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        method: &mt_bytecode::CompiledMethod,
        class: Oop,
        source: Option<&str>,
        category: Option<&str>,
        after: mt_core::reshape::ClassAfter<'_>,
    ) -> Result<Oop, HostError> {
        let _ = (heap, roots, method, class, source, category, after);
        Err(HostError::Unsupported)
    }
    /// `compilerWarnings`: the boundary-capture warnings of compiling `source` as the doit of
    /// `request` (slice A13; `mt_compiler::boundaries`), each as `line L:C: message`; a source
    /// that does not compile has none. Reads the heap only. A host without a compiler answers
    /// none.
    fn compile_warnings(
        &mut self,
        _heap: &Heap,
        _source: &str,
        _request: CompileRequest,
    ) -> Result<Vec<String>, HostError> {
        Ok(Vec::new())
    }
    /// `valueClassDeclare`: creates a concrete value class `name` (a Symbol) under `superclass`
    /// (`nil` for `ValueObject`) with `fields` (Array of Symbols), `equality_key` (Array of
    /// Symbols, or `nil` for all fields) and `constraints` (a Dictionary or `nil`), establishes
    /// its descriptor — and its export projection when `export_projection` is not `nil`
    /// (ADR-016 §3: a sequence or Dictionary of `#fields` and `#limits` Associations, each a
    /// sequence or Dictionary of Associations) — and answers the class object without binding
    /// its name (§1.7, §1.10). Creating a class needs the image builder, so the host provides
    /// it; the default declines and the primitive fails into `InvalidDeclaration`. The primitive
    /// has authorized the read of the argument graph to six steps before the call.
    #[allow(clippy::too_many_arguments)]
    fn define_value_class(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        name: Oop,
        superclass: Oop,
        fields: Oop,
        equality_key: Oop,
        constraints: Oop,
        export_projection: Oop,
    ) -> Result<Oop, HostError> {
        let _ = (
            heap,
            roots,
            name,
            superclass,
            fields,
            equality_key,
            constraints,
            export_projection,
        );
        Err(HostError::Unsupported)
    }
    /// `classUpdate`'s added `local`, `dynamic` and `once` class variables (ADR-021 C.3, C.8;
    /// slice A11.1): regenerates the class's `initializeDeclaredBindings` with `additions` after
    /// its own class variables — the text the boot would generate from the updated header — and
    /// builds the additions' bindings with their facilities in region 0, publishing nothing
    /// (`mt_boot::update_declared_bindings`); the primitive installs them under the world stop.
    /// A problem is [`HostError::Compilation`] with its text. The default declines.
    fn update_declared_bindings(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        class: Oop,
        additions: &[ClassSideBinding],
    ) -> Result<DeclaredBindingsUpdate, HostError> {
        let _ = (heap, roots, class, additions);
        Err(HostError::Unsupported)
    }
    /// `classDefine` (ADR-021 C.3, slice A11.1): creates the class and metaclass objects of
    /// `spec` — a class of any kind with its sixteen slots, its class-variable bindings fresh
    /// and unsealed, its metaclass's declarations record with the forms, the generated
    /// class-side `initializeDeclaredBindings` installed and the facilities it binds built into
    /// region 0 (ADR-021 F.1, C.8 (a′)), for a value class the `ValueDescriptor` established with
    /// a fresh nominal domain, the escape schema or export projection declared —
    /// **unpublished** (no `SUBCLASSES` link, no class-table entry, no
    /// global: the primitive publishes the table entry, `classBind` the rest) and **unsealed**,
    /// validating everything before anything is created; a problem is
    /// [`HostError::Compilation`] with its text, and nothing reachable changed. Creating a class
    /// needs the image builder, so the host provides it (`mt_boot::define_class`); the default
    /// declines, and the primitive fails into `InvalidDeclaration`. The primitive has authorized
    /// the read of the superclass (a class object, readable by every execution) before the call.
    fn define_class(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        spec: &ClassDefinitionSpec,
    ) -> Result<Oop, HostError> {
        let _ = (heap, roots, spec);
        Err(HostError::Unsupported)
    }
    /// Whether the process `pid` may run the host primitive `op` (ADR-035 C.3; slice WS-MC1b): a
    /// host that grants a facility to one process alone — `manytalk mcp`'s line channel to the
    /// process that serves the endpoint — refuses it to every other, and the primitive then fails
    /// into its method body before any effect. The default admits every process.
    fn admits(&self, op: &str, pid: u64) -> bool {
        let _ = (op, pid);
        true
    }
    /// Who runs the host primitive about to reach the host (slice WS-MV3b, its review's M1): the
    /// synchronous and the suspending host primitives tell the host before every call, so that a
    /// host that binds a resource to its holder can refuse every other caller. The default
    /// ignores it.
    fn caller(&mut self, caller: HostCaller) {
        let _ = caller;
    }
    /// The synchronous `Web-*` host primitives (`netListen`, `clockWallMillis`, ...; ADR-011
    /// B.3 "stay synchronous external effects"): `op` is the primitive name, `args` the receiver
    /// and arguments; the answer is pushed as the primitive's result. Also the fallback of the
    /// suspending primitives when [`submit`](Self::submit) is not supported, so a host without
    /// a service pool still works for a process stepped outside the scheduler. The primitive
    /// has authorized the read of every byte-object argument, and of an Array and the objects in it;
    /// the host reads no other argument contents, and keeps no oop of `args` past the call (the trait's
    /// contract above).
    fn net_operation(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        op: &str,
        args: &[Oop],
    ) -> Result<Oop, HostError>;
    /// `trustVerify` (ADR-T01 F row H8, slice tessera-hood-trust): whether
    /// `signature` is one of `message` with `context` under `public_key`, by the scheme `kind`
    /// names (1 the suite's composite, 2 its root scheme); anything malformed is no signature. A
    /// pure function of its arguments, the one of the host's an attempt may call: it reads and
    /// keeps nothing else, and two hosts that have it answer alike. The algorithms are third-party
    /// code, which the runtime's crates do not link (ADR-007), so a host lends them; `None`, the
    /// default, for one that has none and for a kind it does not know, and the primitive fails.
    fn trust_verify(
        &self,
        kind: u8,
        public_key: &[u8],
        context: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> Option<bool> {
        let _ = (kind, public_key, context, message, signature);
        None
    }
    /// Submits a blocking-service operation (`netAccept`, `netConnect`, `netRead`, `netWrite`,
    /// `fileRead`, `fileWrite`, the data directory's `dataAppend` to `dataTruncate`, the trust
    /// suite's `trustKeyGenerate` to `trustSecretDerive`, and `netSecure`, `netCarrier`,
    /// `netExporter`, `netRekey`, `netReady`, `netPending` and `netOpened`; ADR-011 B.3)
    /// and answers its id at once; the primitive parks on `WaitReason::Service(id)` and the host's
    /// completion waker wakes it. The default declines, which makes the primitive fall back to
    /// [`net_operation`](Self::net_operation).
    fn submit(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        op: &str,
        args: &[Oop],
    ) -> Result<ServiceId, HostError> {
        let _ = (heap, roots, op, args);
        Err(HostError::Unsupported)
    }
    /// Takes the completion of a submitted operation, converted to the primitive's answer, or
    /// `None` while it has not arrived (the re-executed primitive then parks again).
    fn completion(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        id: ServiceId,
    ) -> Option<Result<Oop, HostError>> {
        let _ = (heap, roots, id);
        None
    }
}

/// A host that records transcript output and declines compilation and networking.
#[derive(Debug, Default)]
pub struct NullHost {
    /// Everything written to the transcript.
    pub transcript: Vec<u8>,
    /// Number of flushes.
    pub flushes: u32,
}

impl Host for NullHost {
    fn transcript_write(&mut self, bytes: &[u8]) {
        self.transcript.extend_from_slice(bytes);
    }

    fn transcript_flush(&mut self) {
        self.flushes += 1;
    }

    fn compile_and_install(
        &mut self,
        _heap: &mut Heap,
        _roots: &mut dyn Roots,
        _source: &str,
        _request: CompileRequest,
    ) -> Result<Oop, HostError> {
        Err(HostError::Unsupported)
    }

    fn net_operation(
        &mut self,
        _heap: &mut Heap,
        _roots: &mut dyn Roots,
        _op: &str,
        _args: &[Oop],
    ) -> Result<Oop, HostError> {
        Err(HostError::Unsupported)
    }
}
