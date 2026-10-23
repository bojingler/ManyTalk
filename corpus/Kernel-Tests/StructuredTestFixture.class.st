"Fixture of the structured-execution tests (ADR-018 E.9; TaskScopeTest, ParallelCollectionTest,
ReductionTest): a DynamicBinding created at boot, a class-side constant (ADR-014) every child
reaches by name, so a test observes which bindings a structured child inherits — a binding whose
value may cross to the child is inherited from the snapshot its scope or collection took, another
is left out and its default shows (§6.2, §10.4, §11.3)."
Class {
	#name : #StructuredTestFixture,
	#superclass : #IdentityObject,
	#classVars : [ 'Binding' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
StructuredTestFixture class >> initialize [
	"Boot phase: the binding, shared and sealed."
	Binding := DynamicBinding default: #unbound
]

{ #category : #accessing }
StructuredTestFixture class >> binding [
	"The DynamicBinding the tests bind around a structured operation."
	^ Binding
]
