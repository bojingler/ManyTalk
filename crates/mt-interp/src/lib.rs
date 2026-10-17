//! The bytecode interpreter: a flat loop over the logical stack of a `Process`, method lookup
//! through class objects with a code-modification-epoch method cache, closures and contexts,
//! unwinding and exceptions, and the primitive table with effect classification.
//!
//! Specification: §5.1–5.4 (sequential semantics, logical processes, `CannotReturn`),
//! §6.8.1 and §6.8.8 (ordinary closures, home activation), §6.9.4–6.9.6 (safe-callable
//! invocation), §8.3 (unwinding runs `ensure:` cleanups), §28.1–28.3 (logical reflection,
//! protected runtime objects, code-modification epoch), §30.1 (effect categories). ADR-005
//! fixes the instruction set and the compiled-code layout, ADR-003 the frame model and the rule
//! that no native frame lives across a logical suspension point, ADR-002 the access barrier,
//! ADR-006 hooks 3, 4, 8, 9 and 10 (epoch-stamped frames, store hooks as no-ops, the epoch in
//! method caches, an effect category per primitive, no primitive exposes addresses).
//! `corpus/PRIMITIVES.md` is the contract of every primitive.
//!
//! # Invariants maintained
//!
//! - **Flat loop.** [`Interpreter::step`] executes one bytecode or one transition of the native
//!   continuation frame on top and returns. Primitives that re-enter Smalltalk (`blockValue`,
//!   `exceptionSignal`, the handler machinery, `behaviorMethodDictionary`) push frames and
//!   answer [`PrimResult::Pushed`]; their remaining work lives in a `NativeKind` frame, never
//!   in a Rust local. A process can therefore be parked after any step.
//! - **Allocation sites are GC points.** Every allocation goes through
//!   [`Interpreter::alloc`], whose roots are the process and the interpreter itself
//!   ([`Roots`]: cached special objects, known selectors, the scratch holder; the method cache
//!   is emptied on every collection because its keys are oops). No oop is held in a Rust local
//!   across an allocation or a send; code re-reads from frames, the stack or `scratch`.
//! - **One barrier.** Instance-variable, indexed and global accesses initiated by bytecodes or
//!   reflection primitives go through `mt_authority::read_slot` / `write_slot` with the
//!   process's `AuthorityContext`; a miss re-executes the bytecode (`Denied::Retry`), a fault
//!   signals `OwnershipError` / `ImmutableError` in Smalltalk. Runtime structures (classes,
//!   method dictionaries, compiled code, contexts, closures, bindings as literals' containers)
//!   are read through the trusted variants.
//! - **Contexts are lazy.** A frame becomes a heap `Context` when a block is created in it,
//!   when `thisContext` is pushed or when it is recorded as a `signalContext`; from then on its
//!   temporaries live in the context's indexed part (see [`blocks`]). Closures copy nothing.
//! - **Method cache.** Keyed by `(ClassIndex, selector oop)`, each entry records the
//!   code-modification epoch it was filled under; `behaviorInstallMethod` and
//!   `behaviorRemoveSelector` bump the epoch, which invalidates every entry (§28.3).
//! - **Primitive failure falls through** to the method body; a marker primitive
//!   (`unwindMarker`, `handlerMarker`) always fails and stamps the activation with its marker.
//!
//! # Hosts
//!
//! The objects a process allocates belong to its own region (§4.3): another process meets
//! `OwnershipError` reading them, and so does a host that evaluates a result's `printString`
//! in a second process. A host inspects a process's objects only from inside that process —
//! re-arming it with [`Interpreter::start_send`] (ordinary dispatch of a selector) or
//! [`Interpreter::continue_with`] (activation of a compiled doit) — or through a shared region.
//! The `#globals` instances of the image are initialised in a
//! [`Interpreter::new_shared_process`], whose allocations carry `IMAGE_SHARED_TAG`. Every
//! process that exists but is not being stepped must be parked ([`Interpreter::park`]) so its
//! roots survive collections; host handles live in [`Interpreter::pinned`].

pub mod blocks;
pub mod capture;
pub mod exec;
pub mod placeholders;
pub mod primitives;
pub mod runtime;
pub mod send;
pub mod traits;
pub mod unwind;

use mt_authority::AuthorityTables;
use mt_core::layout::special_objects;
use mt_core::{ClassIndex, Oop, WorkerId};
use mt_heap::{AllocError, Heap, Roots};
use mt_process::{Process, Termination};
use mt_values::{KnownClasses, Values};

pub use primitives::{PrimCall, PrimResult, PrimitiveEntry, primitive_table};
pub use runtime::KnownSelectors;
pub use send::MethodCache;
pub use traits::{
    AllocContext, BigIntegerOps, CompareOp, CompileRequest, CompletionFailure, Host, HostError,
    IntegerOp, NullHost, StubBigIntegers, StubValues, ValueSemantics,
};

/// The outcome of one interpreter step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// More to do.
    Continue,
    /// The process asked to yield (`processYield`); step it again later.
    Yield,
    /// The process's entry activation returned this value.
    Done(Oop),
    /// The process was unwound to the bottom by cancellation or an unhandled exception.
    Terminated(Termination),
    /// A fatal runtime error; the process cannot continue.
    Error(VmError),
}

/// Fatal interpreter errors: broken code or layouts, exhaustion, missing boot objects. Never
/// an application-level condition (those are Smalltalk exceptions).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VmError {
    /// A byte sequence that is not an instruction.
    Decode(mt_bytecode::DecodeError),
    /// The heap refused an allocation.
    Allocation(AllocError),
    /// A runtime structure did not have the expected layout (which slot or object).
    Layout(&'static str),
    /// A selector the runtime needs is not in the symbol table.
    MissingSelector(&'static str),
    /// A well-known class is not in the special-objects array.
    MissingClass(&'static str),
    /// `doesNotUnderstand:` itself is not understood.
    DoesNotUnderstandRecursion,
    /// A send or activation with the wrong number of arguments.
    WrongArity {
        /// Arguments the code expects.
        expected: u16,
        /// Arguments supplied.
        actual: u16,
    },
    /// `createBlock` with a non-zero `copied` operand (reserved).
    CopiedValuesUnsupported,
    /// The process has no frame to run and no result (never started).
    NotRunnable,
    /// A value was expected on the operand stack and was missing.
    StackUnderflow,
}

impl From<AllocError> for VmError {
    fn from(e: AllocError) -> VmError {
        VmError::Allocation(e)
    }
}

impl std::fmt::Display for VmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VmError::Decode(e) => write!(f, "bytecode decoding failed: {e}"),
            VmError::Allocation(e) => write!(f, "allocation failed: {e}"),
            VmError::Layout(what) => write!(f, "unexpected object layout: {what}"),
            VmError::MissingSelector(s) => write!(f, "selector #{s} is not in the symbol table"),
            VmError::MissingClass(c) => write!(f, "well-known class {c} is missing"),
            VmError::DoesNotUnderstandRecursion => {
                f.write_str("doesNotUnderstand: is not understood")
            }
            VmError::WrongArity { expected, actual } => {
                write!(f, "wrong arity: expected {expected}, got {actual}")
            }
            VmError::CopiedValuesUnsupported => {
                f.write_str("createBlock with copied values is reserved")
            }
            VmError::NotRunnable => f.write_str("the process has nothing to run"),
            VmError::StackUnderflow => f.write_str("operand stack underflow"),
        }
    }
}

impl std::error::Error for VmError {}

/// The single-worker interpreter of M1: the authority tables, the pluggable semantics
/// ([`ValueSemantics`], [`BigIntegerOps`], [`Host`]), the cached special objects and the method
/// cache. One interpreter steps any number of processes, one at a time.
pub struct Interpreter {
    /// The ownership tables (ADR-002), shared by every process this interpreter runs.
    pub authority: AuthorityTables,
    pub(crate) values: Box<dyn ValueSemantics>,
    pub(crate) bigints: Box<dyn BigIntegerOps>,
    pub(crate) host: Box<dyn Host>,
    pub(crate) worker: WorkerId,
    pub(crate) nil: Oop,
    pub(crate) true_object: Oop,
    pub(crate) false_object: Oop,
    pub(crate) special: Oop,
    pub(crate) selectors: KnownSelectors,
    pub(crate) well_known: Vec<Option<ClassIndex>>,
    /// Temporaries holder: oops a runtime operation must keep alive across an allocation.
    pub(crate) scratch: Vec<Oop>,
    /// Oops an embedder keeps alive across runs (its handles), traced with the interpreter.
    pinned: Vec<Oop>,
    /// Processes that are not running (the single worker's run queue until `mt-sched` takes
    /// over in M2); traced as roots so their stacks survive collections triggered by the
    /// running process.
    parked: Vec<Process>,
    /// The class indices of the privileged value classes (`mt_values::KnownClasses`), for the
    /// numeric primitives; `None` when the image lacks one of them.
    pub(crate) known: Option<KnownClasses>,
    /// Logical sizes of objects shrunk by `basicResize:`; the heap keeps the physical size
    /// (it cannot shrink an object in place), so the keys are traced and consulted by every
    /// primitive that reads an indexed size.
    pub(crate) resized: Vec<(Oop, u32)>,
    /// Exceptions reconstructed from a `FailureDescription` (ADR-011 F.3): fresh identities
    /// without resumption authority, so `exceptionResume` on one signals
    /// `ProtectedSemanticsError` (F-34.3-185). Traced like `resized`. **Stand-in for WS-A's
    /// `non_resumable` field**: the merge keeps [`Interpreter::mark_non_resumable`] and
    /// [`Interpreter::is_non_resumable`] and may replace the storage.
    pub(crate) non_resumable: Vec<Oop>,
    pub(crate) cache: MethodCache,
    /// The code-modification epoch (§28.3); bumped by method installation and removal.
    pub code_epoch: u64,
    pub(crate) next_pid: u32,
    pub(crate) yield_requested: bool,
}

impl Interpreter {
    /// An interpreter over the image rooted at `heap.image_root()` (the special-objects array,
    /// `mt_core::layout::special_objects`), with the stub semantics and a [`NullHost`].
    pub fn new(heap: &Heap) -> Interpreter {
        Interpreter::with_services(
            heap,
            Box::new(StubValues),
            Box::new(StubBigIntegers),
            Box::new(NullHost::default()),
        )
    }

    /// An interpreter with explicit value semantics, big-integer arithmetic and host.
    pub fn with_services(
        heap: &Heap,
        values: Box<dyn ValueSemantics>,
        bigints: Box<dyn BigIntegerOps>,
        host: Box<dyn Host>,
    ) -> Interpreter {
        let special = heap.image_root();
        let t = mt_authority::Trusted::primitive();
        let slot =
            |i: usize| mt_authority::read_slot_trusted(heap, special, i, t).unwrap_or(Oop::NULL);
        let mut interp = Interpreter {
            authority: AuthorityTables::new(),
            values,
            bigints,
            host,
            worker: WorkerId(0),
            nil: heap.nil(),
            true_object: slot(special_objects::TRUE),
            false_object: slot(special_objects::FALSE),
            special,
            selectors: KnownSelectors::default(),
            well_known: Vec::new(),
            scratch: Vec::new(),
            pinned: Vec::new(),
            parked: Vec::new(),
            known: None,
            resized: Vec::new(),
            non_resumable: Vec::new(),
            cache: MethodCache::new(),
            code_epoch: 0,
            next_pid: 1,
            yield_requested: false,
        };
        interp.selectors = KnownSelectors::resolve(heap, &interp);
        interp.well_known = runtime::resolve_well_known(heap, &interp);
        interp.known = runtime::known_classes(&interp);
        // The class table of the boundary engine (ADR-011 D.2, C.5): the well-known classes plus
        // the owner-bound `RegionControl`, which is not well known.
        let mut kinds = mt_authority::BoundaryKinds::from_well_known(&|position| {
            interp.well_known_class(position)
        });
        if let Some(control) = interp.global_class(heap, "RegionControl") {
            kinds.add_owner_bound(control);
        }
        interp.authority.set_boundary_kinds(kinds);
        interp
    }

    /// The host (transcript sink and services).
    pub fn host(&self) -> &dyn Host {
        self.host.as_ref()
    }

    /// The host, mutably (tests read what was written to the transcript).
    pub fn host_mut(&mut self) -> &mut dyn Host {
        self.host.as_mut()
    }

    /// Replaces the host.
    pub fn set_host(&mut self, host: Box<dyn Host>) {
        self.host = host;
    }

    /// Replaces the value semantics (integration with `mt-values`).
    pub fn set_value_semantics(&mut self, values: Box<dyn ValueSemantics>) {
        self.values = values;
    }

    /// Replaces the big-integer arithmetic (integration with `mt-values`).
    pub fn set_big_integers(&mut self, bigints: Box<dyn BigIntegerOps>) {
        self.bigints = bigints;
    }

    /// `nil`.
    pub fn nil(&self) -> Oop {
        self.nil
    }

    /// `true`.
    pub fn true_object(&self) -> Oop {
        self.true_object
    }

    /// `false`.
    pub fn false_object(&self) -> Oop {
        self.false_object
    }

    /// The Smalltalk boolean for `b`.
    pub fn boolean(&self, b: bool) -> Oop {
        if b {
            self.true_object
        } else {
            self.false_object
        }
    }

    /// Creates a process with a fresh process-owned region (§4.3) and its `Process` object,
    /// without any activation. [`Interpreter::spawn`] adds the entry activation.
    pub fn new_process(&mut self, heap: &mut Heap) -> Result<Process, VmError> {
        let pid = self.next_pid;
        let region = self
            .authority
            .create_region(mt_authority::Domain::Process(pid));
        self.new_process_in(heap, region)
    }

    /// **Privileged boot machinery for hosts.** A process whose home and default allocation
    /// domain is the image-shared region: everything it allocates carries
    /// `IMAGE_SHARED_TAG` and is reachable from every process (ADR-002 dispatch step 3). The
    /// host uses it once, at start-up, to send `initialize` to the `#globals` instances
    /// (`Transcript`, `Processor`, `Smalltalk`), whose state must not belong to the booting
    /// process. Application code never runs in such a process; the ownership primitives refuse
    /// it (the shared region has no owning process).
    pub fn new_shared_process(&mut self, heap: &mut Heap) -> Result<Process, VmError> {
        let region = self.authority.shared_region();
        self.new_process_in(heap, region)
    }

    fn new_process_in(
        &mut self,
        heap: &mut Heap,
        region: mt_authority::RegionId,
    ) -> Result<Process, VmError> {
        let pid = self.next_pid;
        self.next_pid += 1;
        let tag = self.authority.root_tag(region);
        let ctx =
            mt_authority::AuthorityContext::new(pid, region, mt_authority::SubdivisionId(tag.0));
        let mut process = Process::new(pid, Oop::NULL, ctx);
        if let Some(class) = self.well_known_class(mt_core::layout::well_known_classes::PROCESS) {
            let object = self.alloc(
                heap,
                &mut process,
                mt_heap::AllocRequest::pointers(class, mt_core::layout::process_object::SLOT_COUNT)
                    .with_tag(tag),
            )?;
            runtime::rt_set_slot(
                heap,
                object,
                mt_core::layout::process_object::PID,
                Oop::small_integer(i64::from(pid)).expect("pid fits"),
            )?;
            process.object = object;
        }
        Ok(process)
    }

    /// Re-arms an idle process (finished, terminated or never started) with the activation of
    /// `method` (a `CompiledMethod` taking `args.len()` arguments, typically a compiled doit)
    /// on `receiver`; the method's primitive, if any, is not run. The process keeps its
    /// identity, region, authority, dynamic bindings and process-local state, so a host can
    /// evaluate several expressions in one process and inspect their results there.
    pub fn continue_with(
        &mut self,
        heap: &Heap,
        process: &mut Process,
        receiver: Oop,
        method: Oop,
        args: &[Oop],
    ) -> Result<(), VmError> {
        process.drop_all_frames();
        process.state = mt_process::ProcessState::Runnable;
        process.stack.push(receiver);
        process.stack.extend_from_slice(args);
        send::activate_method(
            self,
            heap,
            process,
            method,
            args.len(),
            mt_process::Marker::None,
        )
    }

    /// Creates a process whose entry activation runs `method` (a `CompiledMethod` taking
    /// `args.len()` arguments) on `receiver`; the process result is the method's return value.
    pub fn spawn(
        &mut self,
        heap: &mut Heap,
        receiver: Oop,
        method: Oop,
        args: &[Oop],
    ) -> Result<Process, VmError> {
        self.scratch.clear();
        self.scratch.push(receiver);
        self.scratch.push(method);
        self.scratch.extend_from_slice(args);
        let mut process = self.new_process(heap)?;
        let receiver = self.scratch[0];
        let method = self.scratch[1];
        process.stack.push(receiver);
        process.stack.extend_from_slice(&self.scratch[2..]);
        self.scratch.clear();
        send::activate_method(
            self,
            heap,
            &mut process,
            method,
            args.len(),
            mt_process::Marker::None,
        )?;
        Ok(process)
    }

    /// Creates a process that sends `selector` (a Symbol) with `args` to `receiver` through
    /// ordinary dispatch (primitives, `doesNotUnderstand:` and all): the entry point of
    /// `manytalk run --eval` style drivers. A primitive that answers immediately finishes the
    /// process at once.
    pub fn spawn_send(
        &mut self,
        heap: &mut Heap,
        receiver: Oop,
        selector: Oop,
        args: &[Oop],
    ) -> Result<Process, VmError> {
        self.scratch.clear();
        self.scratch.push(receiver);
        self.scratch.push(selector);
        self.scratch.extend_from_slice(args);
        let mut process = self.new_process(heap)?;
        let receiver = self.scratch[0];
        let selector = self.scratch[1];
        let args: Vec<Oop> = self.scratch[2..].to_vec();
        self.scratch.clear();
        self.start_send(heap, &mut process, receiver, selector, &args)?;
        Ok(process)
    }

    /// Re-arms an idle process (finished, terminated or never started) with a new entry send:
    /// its stack is emptied, receiver and arguments are pushed and `selector` is sent through
    /// ordinary dispatch. The process keeps its identity, region, authority, dynamic bindings
    /// and process-local state, so a driver can evaluate several expressions in one process.
    pub fn start_send(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        receiver: Oop,
        selector: Oop,
        args: &[Oop],
    ) -> Result<(), VmError> {
        process.drop_all_frames();
        process.state = mt_process::ProcessState::Runnable;
        process.stack.push(receiver);
        process.stack.extend_from_slice(args);
        match self.send(heap, process, selector, args.len(), None) {
            Step::Continue | Step::Yield => {}
            Step::Done(v) => process.state = mt_process::ProcessState::Finished(v),
            Step::Terminated(t) => process.state = mt_process::ProcessState::Terminated(t),
            Step::Error(e) => return Err(e),
        }
        if process.frames.is_empty()
            && process.state == mt_process::ProcessState::Runnable
            && let Some(&value) = process.stack.last()
        {
            process.state = mt_process::ProcessState::Finished(value);
        }
        Ok(())
    }

    /// Runs `process` until it yields, finishes, terminates or fails.
    pub fn run(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        loop {
            match self.step(heap, process) {
                Step::Continue => {}
                other => return other,
            }
        }
    }

    /// One bytecode, or one transition of the native continuation frame on top.
    pub fn step(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        exec::step(self, heap, process)
    }

    /// Allocates with the process and the interpreter as roots (a GC point).
    pub fn alloc(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        request: mt_heap::AllocRequest,
    ) -> Result<Oop, VmError> {
        let worker = self.worker;
        let mut roots: [&mut dyn Roots; 2] = [process, self];
        Ok(heap.allocator(worker, &mut roots).alloc(request)?)
    }

    /// The class index of well-known class `position` (`mt_core::layout::well_known_classes`),
    /// if the image defines it.
    pub fn well_known_class(&self, position: usize) -> Option<ClassIndex> {
        self.well_known.get(position).copied().flatten()
    }

    /// Oops the embedder keeps alive across runs (the CLI's or a test's handles); they are
    /// traced with the interpreter and updated in place by every collection.
    pub fn pinned(&mut self) -> &mut Vec<Oop> {
        &mut self.pinned
    }

    /// The pinned oops, read-only.
    pub fn pinned_roots(&self) -> &[Oop] {
        &self.pinned
    }

    /// A `mt_values::Values` view over the image's privileged value classes, for conversions
    /// and allocation of Floats and LargeIntegers (none of which touches the domain generator,
    /// so a fresh view is equivalent to the embedder's instance). `None` when the image lacks a
    /// privileged class.
    pub fn numeric_values(&self, heap: &Heap) -> Option<Values> {
        self.known.map(|known| Values::new(heap, known))
    }

    /// The element count of `oop` as Smalltalk sees it: the heap's length, or the smaller size
    /// `basicResize:` gave it (the dropped slots stay physically present but unreachable).
    pub fn logical_len(&self, heap: &Heap, oop: Oop) -> usize {
        if let Some((_, len)) = self.resized.iter().find(|(o, _)| *o == oop) {
            return *len as usize;
        }
        heap.len(oop)
    }

    /// Records the logical element count of `oop` after a shrink.
    pub fn set_logical_len(&mut self, oop: Oop, len: usize) {
        match self.resized.iter_mut().find(|(o, _)| *o == oop) {
            Some(entry) => entry.1 = len as u32,
            None => self.resized.push((oop, len as u32)),
        }
    }

    /// `(hits, misses)` of the method cache since creation.
    pub fn cache_stats(&self) -> (u64, u64) {
        (self.cache.hits, self.cache.misses)
    }

    /// Records a reconstructed exception (ADR-011 F.3): a fresh identity with no resumption
    /// authority, so `exceptionResume` on it signals `ProtectedSemanticsError` (F-34.3-185).
    pub fn mark_non_resumable(&mut self, exception: Oop) {
        if exception.is_reference() && !self.non_resumable.contains(&exception) {
            self.non_resumable.push(exception);
        }
    }

    /// Whether `exception` was reconstructed from a failure description.
    pub fn is_non_resumable(&self, exception: Oop) -> bool {
        exception.is_reference() && self.non_resumable.contains(&exception)
    }

    /// Parks a process that is not running: its roots are traced until it is unparked. Every
    /// process that exists but is not being stepped must be parked (or otherwise rooted) while
    /// another one runs.
    pub fn park(&mut self, process: Process) {
        self.parked.push(process);
    }

    /// Removes and answers the parked process with `pid`.
    pub fn unpark(&mut self, pid: u32) -> Option<Process> {
        let i = self.parked.iter().position(|p| p.pid == pid)?;
        Some(self.parked.remove(i))
    }

    /// The parked processes.
    pub fn parked(&self) -> &[Process] {
        &self.parked
    }

    /// Bumps the code-modification epoch (§28.3), invalidating every method-cache entry.
    pub fn bump_code_epoch(&mut self) {
        self.code_epoch += 1;
        self.cache.clear();
    }
}

impl Roots for Interpreter {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.nil);
        visitor(&mut self.true_object);
        visitor(&mut self.false_object);
        visitor(&mut self.special);
        self.selectors.trace(visitor);
        self.scratch.iter_mut().for_each(&mut *visitor);
        self.pinned.iter_mut().for_each(&mut *visitor);
        self.parked.iter_mut().for_each(|p| p.trace(visitor));
        self.authority.trace(visitor);
        self.resized.iter_mut().for_each(|(o, _)| visitor(o));
        self.non_resumable.iter_mut().for_each(&mut *visitor);
        // Entries are keyed by selector oops and hold method oops: cheaper to drop than to
        // relocate; the next sends refill them.
        self.cache.clear();
    }
}
