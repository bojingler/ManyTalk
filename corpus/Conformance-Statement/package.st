"The staged-conformance statement of ManyTalk 0.11 as tests (ADR-021 A.2 as ADR-022 A.3 changes
it; spec §21.1, §21.4, §21.6, §34.1, §34.2; WS-D7.1, WS-D8.1). StagedConformanceTest proves,
for every facility the statement leaves out, the rejection before effect the statement names,
and reads the image's own copy of
the statement, the value StagedConformance current (System): Level 0 is off by default behind its
one entry point, the session flag manytalk --level0, with no class and no application primitive,
the record stating the session's mode (R-21.1-01; ADR-022 A.3, slice WS-D8.1), replay is absent
(R-21.1-02), Object >> become: refuses with shouldNotImplement
(R-21.1-03), the native surface is the primitive table alone and a method declaring an unknown
<primitive:> runs its body (R-21.1-04, with the fixture StatementPrimitiveFixture), a field
declared #described is exported through its class's projection and the would-be describer is
never sent (R-21.1-05, with StatementDescribedReport and StatementDescribedFailure), no run-time
image save protocol exists (R-21.1-06), parcels are absent (R-21.1-07) and the tools' inspect.*
and server.cancelConnection reach no other process's context (R-21.1-08, over a ToolSession on a
RecordingConnection: another principal's object, the retained alias of a unit a keeper actor of
ToolSessionInspectFixture took, answers notReadable with OwnershipError; server.cancelConnection
cancels only the listener's own connection tasks, a pid its table does not hold answering
#notFound), and Transaction atomicWaiting: refuses with CapabilityUnavailable, condition waits not
being provided (R-21.1-09), as Object >> whenUnreachableDo: does, finalizers not being provided (R-21.1-11). The record's three lists — the implementation paths of §34.3 that ManyTalk uses, what it
leaves out, and what it does not meet yet — are R-21.1-10's. The command line's part — --level0 and
its explicit form, and since slice WS-D9.1's legs --level0=broad (ADR-028 A.2, A.4), accepted by
run, test, serve and verify, any other value of it and build --level0 in either form refused, no
--replay or --record option, manytalk pack refused, a build that cannot save a non-quiescent image —
is cargo tests of crates/manytalk/tests (statement.rs, cli.rs), named in the rows' notes. Every test
runs under both executors, without the flag and with either of its forms, and in the stage-6 gate's
soak (Conformance- selects the package)."
Package { #name : #'Conformance-Statement', #requires : [ #SUnit, #System, #'Kernel-Exceptions', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Actors', #'Kernel-Transfer', #'Kernel-Transactions', #'Web-Tools', #'Web-Assets' ] }
