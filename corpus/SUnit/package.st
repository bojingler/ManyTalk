"A minimal SUnit: TestCase (with runSchedule:during: for scripted interleavings and skip: for a
test that cannot run in this image), TestResult, TestRunner, TestEnding, CombinedFailureReader, TestFailure and TestSkipped (the
skip, which manytalk test reports as the status skipped). Conformance tests in the Conformance-* packages are TestCase
subclasses whose test methods carry <conforms: 'ID'> pragmas (docs/maintain/conformance.md). TestRunner
isolated runs each test as the single fork of a TaskScope of its own and records the fork's
outcome as data (ADR-018 F.7; ADR-011 H.4; ADR-009 P4, P6); a failed assertion or a skip inside a
scope, a collection's callback, a future or a transaction of the test is reported as such, with the child it
arose in (TestCase >> runCase, TestEnding, CombinedFailureReader; D245); manytalk test keeps its host-side
driver with the same isolation. Since slice WS-MC2 (ADR-035 E.3) TestRunner has what a tool's run in a live
image needs: the selection (testClassesIn:, casesOf:selector:, runCases:), a time limit per test
(limitMillis:clock:; a shared cell carries a failure's stack as text, Kernel-Shared's
SharedStorage) and since slice WS-LIM a grace for a cancelled test, after which one still in its
cleanup is left and named (graceMillis:, stillRunning), manytalk test's
hygiene between tests (beHygienic) and hooks before and after each test (whenStarting:,
whenEnded:); and in an image marked served (TestCase class >> beServed: WebTools' serving entries
for manytalk serve, McpStdio >> serve for manytalk mcp) runSchedule:during: skips, a script
steering every process of the image."
Package { #name : #SUnit, #requires : [ #System, #'Kernel-Structured', #'Kernel-Transactions', #'Kernel-Shared' ] }
