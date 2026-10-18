"The executable programming-model examples required by spec §33.6, one class per example: each
is a TestCase whose class comment is the documentation and whose test method is the executable
example, carrying the <conforms: 'E-33.6-nn'> pragma of its matrix row. The examples use the same
capture, ownership, cancellation and reflection rules as application code. Narrative versions
live in docs/programming-model/. Stage 1 delivered examples 7 (Example07ValueVersions) and 10
(Example10InvocationPrivateCells) with the fixtures ExampleMoney and ExampleAccount; stage 2
(ADR-011 H.9) adds 9 (Example09CapturedBlockRejected), 11 (Example11SharedCallableState) and 21
(Example21ObservationHandle), which run on the slice-1 facilities, and 5 (Example05AwaitOutcome)
and 22 (Example22CancellationDelegation), written against awaitOutcome, Outcome and the
cancellation capability of WS-F2; stage 3 (ADR-017 L) adds 6 (Example06ActorWaitCycle: an actor
wait cycle shown by RuntimeDiagnostics waitChains and broken by cancellation, and the
correlation-identifier composition of §15.9.2 that avoids it) with the actor behaviours
ExampleWarehouse, ExamplePricer and ExampleQuoteClient; the others arrive with the milestones
that bring their facilities (docs/roadmap.md)."
Package { #name : #'Examples-ProgrammingModel', #requires : [ #SUnit ] }
