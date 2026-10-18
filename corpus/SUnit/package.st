"A minimal SUnit: TestCase (with runSchedule:during: for scripted interleavings and skip: for a
test that cannot run in this image), TestResult, TestRunner, TestFailure and TestSkipped (the
skip, which manytalk test reports as the status skipped). Conformance tests in the Conformance-* packages are TestCase
subclasses whose test methods carry <conforms: 'ID'> pragmas (docs/conformance.md). TestRunner
isolated runs each test as the single fork of a TaskScope of its own and records the fork's
outcome as data (ADR-018 F.7; ADR-011 H.4; ADR-009 P4, P6); a failed assertion or a skip inside a
scope the test opens is reported as such (TestCase >> runCase); manytalk test keeps its host-side
driver with the same isolation."
Package { #name : #SUnit, #requires : [ #System, #'Kernel-Structured' ] }
