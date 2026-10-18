//! The actor primitives of ADR-017 G (`corpus/PRIMITIVES.md` "Actors"): spawning, sending and
//! requesting, closing, the lifecycle and identity observations, the running turn, and the
//! actor diagnostics of §31.1.
//!
//! The implementations live in `mt_interp::actors` beside the machinery they share with the
//! executor — turn start, turn end, runtime-side sends — which is below this crate; this module
//! is the table's view of them. A primitive not implemented yet fails into its method body.

use mt_interp::actors;
use mt_interp::primitives::not_implemented;

use crate::PrimFn;

/// `Actor class >> privateSpawn: aClass spec: anActorSpecOrNil` (ADR-017 E.1).
pub(crate) const SPAWN: PrimFn = actors::prim_spawn;
/// `ActorReference >> privateSend:arguments:kind:` and `privateRequest:arguments:transferTo:`
/// (ADR-017 B.2–B.5).
pub(crate) const SEND: PrimFn = actors::prim_send;
/// `ActorControl >> close` (ADR-017 E.2; slice A4.3).
pub(crate) const CLOSE: PrimFn = not_implemented;
/// `ActorReference >> state`, `ActorControl >> state`.
pub(crate) const STATE: PrimFn = actors::prim_state;
/// `ActorReference >> name`.
pub(crate) const NAME: PrimFn = actors::prim_name;
/// `ActorControl >> reference` (principal only).
pub(crate) const CONTROL_REFERENCE: PrimFn = actors::prim_control_reference;
/// `Actor class >> current`.
pub(crate) const CURRENT: PrimFn = actors::prim_current;
/// `Actor class >> currentControl`.
pub(crate) const CURRENT_CONTROL: PrimFn = actors::prim_current_control;
/// `ActorMessage >> privateRunOn:` (the entry send of a turn, ADR-017 C.5).
pub(crate) const MESSAGE_RUN: PrimFn = actors::prim_message_run;
/// `RuntimeDiagnostics class >> actors` (ADR-017 F.1; slice A4.5).
pub(crate) const SNAPSHOT: PrimFn = not_implemented;
/// `RuntimeDiagnostics class >> waitChains` (ADR-017 F.2; slice A4.5).
pub(crate) const WAIT_CHAINS: PrimFn = not_implemented;
