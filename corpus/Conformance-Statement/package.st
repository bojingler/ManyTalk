"The staged-conformance statement of ManyTalk 0.1 as tests (ADR-021 A.2; spec §21.1, §21.4,
§21.6, §34.1, §34.2; WS-D7.1). StagedConformanceTest proves, for every facility the statement
leaves out, the rejection before effect the statement names, and reads the image's own copy of
the statement, the value StagedConformance current (System): Level 0 has no entry point
(R-21.1-01), replay is absent (R-21.1-02), Object >> become: refuses with shouldNotImplement
(R-21.1-03), the native surface is the primitive table alone and a method declaring an unknown
<primitive:> runs its body (R-21.1-04, with the fixture StatementPrimitiveFixture), a field
declared #described is exported through its class's projection and the would-be describer is
never sent (R-21.1-05, with StatementDescribedReport and StatementDescribedFailure), no run-time
image save protocol exists (R-21.1-06), parcels are absent (R-21.1-07) and the tools' inspect.*
and server.cancelConnection reach no other process's context (R-21.1-08, over a ToolSession on a
RecordingConnection: another principal's object, the retained alias of a unit a keeper actor of
ToolSessionInspectFixture took, answers notReadable with OwnershipError; server.cancelConnection
cancels only the listener's own connection tasks, a pid its table does not hold answering
#notFound). The refusals of the command line — no --level0, --replay or --record
option, manytalk pack refused, a build that cannot save a non-quiescent image — are cargo tests
of crates/manytalk/tests (statement.rs, cli.rs), named in the rows' notes. Every test runs under
both executors and in the stage-6 gate's soak (Conformance- selects the package)."
Package { #name : #'Conformance-Statement', #requires : [ #SUnit, #System, #'Kernel-Exceptions', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Actors', #'Kernel-Transfer', #'Web-Tools', #'Web-Assets' ] }
