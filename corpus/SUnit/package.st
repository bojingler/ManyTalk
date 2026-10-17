"A minimal SUnit: TestCase, TestResult, TestRunner and TestFailure. Conformance tests in the
Conformance-* packages are TestCase subclasses whose test methods carry <conforms: 'ID'>
pragmas (docs/conformance.md)."
Package { #name : #SUnit, #requires : [ #System ] }
