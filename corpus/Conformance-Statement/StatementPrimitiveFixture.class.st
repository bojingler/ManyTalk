"Fixture of StagedConformanceTest (row R-21.1-04; ADR-021 A.2): an identity class with no
methods of its own, into which the test installs — and removes again — a method compiled at
run time that declares a primitive no table knows, so that the send runs the method's body: the
native surface is the primitive table alone, and an unknown <primitive:> is no way past it."
Class {
	#name : #StatementPrimitiveFixture,
	#superclass : #IdentityObject,
	#category : 'Conformance-Statement'
}
