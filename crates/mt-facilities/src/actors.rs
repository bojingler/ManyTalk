//! The actor primitives of ADR-017 G (`corpus/PRIMITIVES.md` "Actors"): spawning, sending and
//! requesting, closing, the lifecycle and identity observations, the running turn, and the
//! actor diagnostics of §31.1.
//!
//! The implementations live in `mt_interp::actors` beside the machinery they share with the
//! executor — turn start, turn end, runtime-side sends — and the diagnostics in
//! `mt_interp::actor_diagnostics` beside the executor's deadlock report, both below this crate;
//! this module is the table's view of them.

use mt_interp::{actor_diagnostics, actors};

use crate::PrimFn;

/// `Actor class >> privateSpawn: aClass spec: anActorSpecOrNil` (ADR-017 E.1).
pub(crate) const SPAWN: PrimFn = actors::prim_spawn;
/// `Actor class >> privateCreate:spec:reporterIsDefault:` (§15.12.1, by construction).
pub(crate) const CREATE_WITH: PrimFn = actors::prim_create_with;
/// `Actor class >> privateCreateFrom:spec:environment:` (§15.12.1, by transfer).
pub(crate) const CREATE_FROM: PrimFn = actors::prim_create_from;
/// `ActorReference >> privateSend:arguments:kind:` and `privateRequest:arguments:transferTo:`
/// (ADR-017 B.2–B.5).
pub(crate) const SEND: PrimFn = actors::prim_send;
/// `ActorControl >> close` (ADR-017 E.2).
pub(crate) const CLOSE: PrimFn = actors::prim_close;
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
/// `Actor class >> privateDeclareEnvironment:` (§13.3; slice WS-MV3b): the declared
/// initialization environment, from the init turn.
pub(crate) const DECLARE_ENVIRONMENT: PrimFn = actors::prim_declare_environment;
/// `ActorMessage >> privateRunOn:` (the entry send of a turn, ADR-017 C.5).
pub(crate) const MESSAGE_RUN: PrimFn = actors::prim_message_run;
/// `ActorMessage >> selector` (slice WS-MV6: the turn's selector, which the behaviour's protocol
/// is asked about before it runs).
pub(crate) const MESSAGE_SELECTOR: PrimFn = actors::prim_message_selector;
pub(crate) const SENDER_BINDING: PrimFn = actors::prim_sender_binding;
/// `RuntimeDiagnostics class >> actors` (ADR-017 F.1).
pub(crate) const SNAPSHOT: PrimFn = actor_diagnostics::prim_actors_snapshot;
/// `RuntimeDiagnostics class >> actorCounts` (ADR-017 F.1 as amended in M4 slice 0: the reclaimed
/// actors are counted, not listed).
pub(crate) const COUNTS: PrimFn = actor_diagnostics::prim_actor_counts;
/// `Actor class >> defaultMailboxCapacity` (Foundation §15.10; slice A14).
pub(crate) const DEFAULT_MAILBOX_CAPACITY: PrimFn =
    actor_diagnostics::prim_default_mailbox_capacity;
/// `RuntimeDiagnostics class >> waitChains` (ADR-017 F.2).
pub(crate) const WAIT_CHAINS: PrimFn = actor_diagnostics::prim_wait_chains;
