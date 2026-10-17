"A minimal SUnit: TestCase (with runSchedule:during: for scripted interleavings and skip: for a
test that cannot run in this image), TestResult, TestRunner, TestFailure and TestSkipped (the
skip, which manytalk test reports as the status skipped). Conformance tests in the Conformance-* packages are TestCase
subclasses whose test methods carry <conforms: 'ID'> pragmas (docs/conformance.md). TestRunner
isolated runs each test in its own Task and records the outcome as data through awaitOutcome
(ADR-011 H.4; ADR-009 P4, P6); manytalk test keeps its host-side driver with the same isolation."
Package { #name : #SUnit, #requires : [ #System ] }
