"Conformance tests for the §34.3 value block, rows F-34.3-047 to F-34.3-054 with F-34.3-189,
F-34.3-190, F-34.3-200 and F-34.3-201 (the specification's revisions of 2026-10-19):
ValueEqualityTest and the fixture value classes it declares; with the Foundation 0.10.0, equality
across the branches, the protected selectors, a class and an exception as identity objects
(F-34.3-347 to F-34.3-357, F-34.3-377, F-34.3-378): IdentityEqualityTest with its fixtures
ConformanceWrapper, ConformanceTaggedWrapper, ConformanceTargetWrapper, ConformanceMeasure,
ConformanceForwarder and ConformanceEcho; and array literals (§1.11; ADR-042; F-34.3-371 to F-34.3-376): ArrayLiteralTest
with its value class ConformanceAmount and its actor ConformanceLiteralActor. ValueEqualityTest
covers values whose components are shared, too (F-34.3-358, F-34.3-359, F-34.3-367), and value
classes that inherit representation fields (§1.7.1): ConformanceQuantity, ConformanceBareQuantity,
ConformanceCount and ConformanceNotedCount;
ConformanceCoreValuesTest covers the core values under max: and min:, with an exponent, at the boundaries and
copied (F-34.3-368 to F-34.3-370, F-34.3-379, F-34.3-605, F-34.3-888), with the exception ConformanceCoreFailure. A test
method that shows a whole row carries its <conforms: 'ID'> pragma (docs/maintain/conformance.md)."
Package { #name : #'Conformance-Values', #requires : [ #SUnit, #System, #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Transactions', #'Kernel-Actors', #'Kernel-Ownership', #'Kernel-Transfer', #'Kernel-Structured' ] }
