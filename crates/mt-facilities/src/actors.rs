//! The actor primitives of ADR-017 G (`corpus/PRIMITIVES.md` "Actors"): spawning, sending and
//! requesting, closing, the lifecycle and identity observations, the running turn, and the
//! actor diagnostics of §31.1.
//!
//! The machinery lives in `mt_interp::actors` (turn start and end belong to the executor, which
//! is below this crate); the primitives here are thin: they read their receiver and arguments,
//! call into the interpreter and answer or signal.
//!
//! Slice A4.0 registers the vocabulary: every primitive fails into its method body until the
//! slice that implements it.

use mt_interp::primitives::not_implemented;

use crate::PrimFn;

/// `Actor class >> privateSpawn: aClass spec: anActorSpecOrNil` (ADR-017 E.1).
pub(crate) const SPAWN: PrimFn = not_implemented;
/// `ActorReference >> privateSend:arguments:kind:` and `privateRequest:arguments:transferTo:`
/// (ADR-017 B.2–B.5).
pub(crate) const SEND: PrimFn = not_implemented;
/// `ActorControl >> close` (ADR-017 E.2).
pub(crate) const CLOSE: PrimFn = not_implemented;
/// `ActorReference >> state`, `ActorControl >> state`.
pub(crate) const STATE: PrimFn = not_implemented;
/// `ActorReference >> name`.
pub(crate) const NAME: PrimFn = not_implemented;
/// `ActorControl >> reference` (principal only).
pub(crate) const CONTROL_REFERENCE: PrimFn = not_implemented;
/// `Actor class >> current`.
pub(crate) const CURRENT: PrimFn = not_implemented;
/// `Actor class >> currentControl`.
pub(crate) const CURRENT_CONTROL: PrimFn = not_implemented;
/// `ActorMessage >> privateRunOn:` (the entry send of a turn, ADR-017 C.5).
pub(crate) const MESSAGE_RUN: PrimFn = not_implemented;
/// `RuntimeDiagnostics class >> actors` (ADR-017 F.1).
pub(crate) const SNAPSHOT: PrimFn = not_implemented;
/// `RuntimeDiagnostics class >> waitChains` (ADR-017 F.2).
pub(crate) const WAIT_CHAINS: PrimFn = not_implemented;
