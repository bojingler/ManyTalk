"Fixture of WriteOnceTest (Foundation §4.9.1; ADR-021 F.1): the standard form of a once binding,
written by hand as the compiler of WS-B7.1 desugars 'once Default := [ self name , '' default'' ]'
— a constant class variable bound in the class-side initialize to a WriteOnce built from the rule,
sealed by the boot phase, so the facility is a region-0 object every process shares and the cell
inside it is what binds once. default answers Default value (the rule once, in the reading
process), default: stores through Default value: (ImmutableError once bound), isDefaultBound asks
the cell. The rule's result is a String, admissible for repeated sharing; a rule answering a fresh
identity object of the reading process would be refused (ADR-011 E.3), which WriteOnceTest shows
on a facility of its own."
Class {
	#name : #WriteOnceFixture,
	#superclass : #IdentityObject,
	#classVars : [ 'Default' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
WriteOnceFixture class >> initialize [
	"Boot phase (Smalltalk bootstrapClasses): the standard form of 'once Default := [ ... ]'."
	Default := WriteOnce rule: [ self name , ' default' ]
]

{ #category : #accessing }
WriteOnceFixture class >> default [
	"The once value: the rule's result, computed by the first reader and shared by every later one."
	^ Default value
]

{ #category : #accessing }
WriteOnceFixture class >> default: aString [
	"The once store: ImmutableError when the cell is bound."
	Default value: aString
]

{ #category : #testing }
WriteOnceFixture class >> isDefaultBound [
	^ Default isBound
]
