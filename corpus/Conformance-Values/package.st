"Conformance tests for the §34.3 value block, rows F-34.3-047 to F-34.3-054 with F-34.3-189,
F-34.3-190, F-34.3-200 and F-34.3-201 (the specification's revisions of 2026-10-19):
ValueEqualityTest and the fixture value classes it declares; and, with the Foundation 0.10.0,
equality across the branches, the protected selectors, a class and an exception as identity
objects (F-34.3-347 to F-34.3-357, F-34.3-377, F-34.3-378): IdentityEqualityTest with its fixtures
ConformanceWrapper, ConformanceTaggedWrapper, ConformanceMeasure, ConformanceForwarder and
ConformanceEcho. Every test method carries its <conforms: 'ID'> pragma (docs/conformance.md)."
Package { #name : #'Conformance-Values', #requires : [ #SUnit, #System, #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Transactions', #'Kernel-Actors' ] }
