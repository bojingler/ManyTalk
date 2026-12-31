"Conformance tests for actors: the stage-3 rows of milestone M3 (spec §13–15, §15.9, §31.1,
§34.1; Companion §3 and §6; ADR-017 L; docs/maintain/conformance.md 'Stage 3 plan'). ActorExclusionTest
covers non-reentrant isolation — a turn waiting on a future (F-34.3-007) or parked on a request
to another actor (F-34.3-113) keeps its actor's exclusion until it ended, and neither helping nor
inlining starts a queued message or runs it on a waiting process, also in the request cycle of
§15.9.1 (F-34.3-114). ActorCompositionTest covers later-message continuations in fresh turns
(F-34.3-115) and the correlation-identifier composition whose completion turn revalidates the
identifier and the state an intervening turn changed (F-34.3-118). ActorIsolationTest covers
independent work created in a turn — no capture of actor-owned state, transferred storage moving
authority, the independent coordinator of §15.9.3 (F-34.3-116) — and the actor-exclusive leg of
F-34.3-146 (safe callables). ActorDiagnosticsTest covers the wait chains of §31.1 with cycles and
known and unknown edges (F-34.3-117). ActorMailboxTest covers rejecting and waiting admission
with transfer envelopes: mailbox-full rejection (C-6-007), cancellation racing a waiting send's
acceptance in both orders (C-6-008) and closing while senders await capacity (C-6-009), and a
queued request withdrawn after its transfer took effect (F-34.3-570). ActorCreationTest covers
creation by construction (§15.12): the initializer as the first turn (F-34.3-577), the refusal
inside a transaction (F-34.3-581) and an actor that outlives its creator (F-34.3-583). ActorCollectionTest
covers what an actor holds until it is terminated or collected as one that nothing can reach (§4.12.4;
F-34.3-327, F-34.3-845 to F-34.3-847, F-34.3-860, F-34.3-861), with ConformanceStateKeepingActor.

ConformanceActorCase is the shared harness (logs, spawning, diagnostics lookups); the behaviours
are ConformanceActorProbe, its subclass ConformanceCreationProbe and, for §15.9.2, ConformanceCorrelatingActor and
ConformanceCorrelationWorker. The interleavings use ScheduleScripts over the runtime-internal
checkpoints #actorSendBeforeAcceptance, #actorAccepted, #actorTurnStarted, #actorTurnEnded and
#actorClosing (ADR-017 G) — and, since M4, #actorClosed after the closing transition, C-6-009's
release point (ADR-018 I) —, one method per order, a turn relabelling its process so that a script
binds one turn's checkpoints. Every test runs under both executors and in the stage-3 soak; the
actors a test leaves idle are closed by manytalk test when the test ends, and a terminated actor's
record is reclaimed (ADR-017, M4 slice 0), so the soak runs at the actor table's default
capacity. The first versions of these rows in Kernel-Tests ActorTest stay there as runtime tests
without conformance pragmas."
Package { #name : #'Conformance-Actors', #requires : [ #SUnit, #'Kernel-Actors', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Transfer' ] }
