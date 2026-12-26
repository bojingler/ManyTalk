"I am the root of the value branch (spec §1.2). A completed instance has no observable
allocation identity: == and = coincide, identityHash = hash, both are protected operations
answered from my concrete class's value descriptor (§1.7), never from a replaceable method. An
override of =, ==, hash or identityHash in a value class is rejected before effect (§1.7.4,
§28.3).

Construction (§1.3, §1.9): a factory obtains construction storage with basicNew, initialises the
declared fields with ordinary assignments in the class's own methods (reflective writes into
construction storage are rejected), and sends complete. Completion is performed by the runtime
alone: it validates the representation, the equality key, the absence of direct value-to-value
cycles, embedded references and the declared constraints, and then the value is immutable. No
partially completed value becomes visible on failure (ValueConstructionError).

Concrete subclasses declare #kind : #value with #fields and an optional #equalityKey and
#constraints in their class header; abstract value classes declare #kind : #abstract. A subclass
has its superclass's fields before its own, in its equality key too unless it names one (§1.7.1),
and their constraints; its equality domain is its own (§1.7.2). Classes of
a privileged exceptional domain (§1.8: the numeric, text, symbol, bytes and character domains)
declare #domain and get their descriptor from the runtime."
Class {
	#name : #ValueObject,
	#superclass : #Object,
	#kind : #abstract,
	#category : 'Kernel-Objects'
}

{ #category : #'instance creation' }
ValueObject class >> new [
	"Values are constructed by factories that initialise construction storage (basicNew) and
	complete it; an uncompleted instance must never escape, so new is not available."
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
ValueObject class >> fromFields: anArray [
	"Construct and complete a value whose declared fields, in declaration order, are the
	elements of anArray. One acceptance: either a completed value or ValueConstructionError."
	<primitive: #valueFromFields>
	^ ValueConstructionError signal: 'field count or kind does not match the descriptor of ', self name
]

{ #category : #reflection }
ValueObject class >> valueDescriptor [
	"The runtime-protected descriptor of this concrete value class (§1.7.1), as a read-only
	ValueDescriptor; nil for an abstract value class."
	<primitive: #valueDescriptor>
	^ nil
]

{ #category : #completing }
ValueObject >> complete [
	"Complete the receiver's construction storage (§1.9); answer the completed value. Fails
	with ValueConstructionError when a field is unfinished, a direct value cycle exists, an
	embedded reference is inadmissible or a declared constraint does not hold."
	<primitive: #valueComplete>
	^ ValueConstructionError signal: 'completion rejected for ', self class name
]

{ #category : #testing }
ValueObject >> isCompleted [
	"Whether the receiver is a completed value rather than construction storage."
	<primitive: #valueIsCompleted>
	self primitiveFailed
]

{ #category : #testing }
ValueObject >> isValue [
	^ true
]

{ #category : #copying }
ValueObject >> copy [
	"A value is immutable; it is its own copy."
	^ self
]

{ #category : #copying }
ValueObject >> shallowCopy [
	^ self
]
