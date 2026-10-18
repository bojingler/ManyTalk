"A dynamic binding for example 28 of spec §33.6 (§6.2, §11.3, §4.22.12.6): created at boot by
the class-side initialize, a class-side constant every process reaches by name (ADR-014), so the
example shows which bindings a local and a parallel branch see — a callback starts from the
inheritable bindings of its collection's snapshot (DynamicBinding's class comment), while a local
loop runs in its builder's own dynamic context."
Class {
	#name : #ExampleContext,
	#superclass : #Object,
	#classVars : [ 'Binding' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'class initialization' }
ExampleContext class >> initialize [
	"Boot phase: the binding, shared and sealed."
	Binding := DynamicBinding default: #unbound
]

{ #category : #accessing }
ExampleContext class >> binding [
	^ Binding
]
