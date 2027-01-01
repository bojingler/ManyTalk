"I am the class of array literals: #(1 2 #three) is an instance of me, a completed value (spec
§1.11; ADR-042). My elements are what a literal may hold: numbers, characters, Symbols, Strings,
ByteArrays, nil, true, false and further instances of me. So I never hold an identity reference, I
cross every boundary and belong to no process, actor or region.

Two literals are == when their elements are, and = when their elements are: #(1 2) == #(1 2) is
true wherever the two are written, #(1) = #(1.0) is true and #(1) == #(1.0) false. I equal no
mutable collection, whatever it holds, in either direction: #(1 2) = {1. 2} is false. A brace
expression {1. 2} is no literal but makes a new Array at each evaluation. To compare the two,
convert one: #(1 2) asArray = {1. 2}, or #(1 2) = {1. 2} asLiteralArray.

I have the reading protocol of an Array and no store: at:put: signals ImmutableError. What I derive
is a new, mutable Array: collect:, select:, copyFrom:to:, the comma, sorted and the rest, and
asArray. asLiteralArray, which every collection understands, answers the instance of me with the
same elements, == to the literal written with them, and refuses an element no literal may hold.

isArray is true of an Array and of me; isKindOf: Array is true of the mutable class alone."
Class {
	#name : #LiteralArray,
	#superclass : #ValueSequence,
	#kind : #value,
	#domain : #literalArray,
	#type : #variable,
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
LiteralArray class >> withAll: aCollection [
	"The value that is == to a literal with the elements of aCollection, in its order. The
	conversion is shallow: an Array among the elements is refused, as every object is that a
	literal cannot hold, with ValueConstructionError and nothing made (§1.11)."
	^ self fromFields: aCollection asArray
]

{ #category : #'instance creation' }
LiteralArray class >> fromFields: anArray [
	"As ValueObject class >> fromFields:, whose fields are my elements, as many as anArray has."
	<primitive: #valueFromFields>
	^ ValueConstructionError signal: 'an array literal holds numbers, characters, Symbols, Strings, ByteArrays, nil, true, false and further array literals only'
]

{ #category : #accessing }
LiteralArray >> size [
	^ self basicSize
]

{ #category : #accessing }
LiteralArray >> at: index [
	"See Array >> at:."
	<primitive: #elementAt>
	^ self basicAt: index
]

{ #category : #accessing }
LiteralArray >> at: index put: anObject [
	"Refused with ImmutableError, as every store into a value is (§1.2)."
	^ self basicAt: index put: anObject
]

{ #category : #testing }
LiteralArray >> isArray [
	"I am an array, though no Array."
	^ true
]

{ #category : #converting }
LiteralArray >> asLiteralArray [
	^ self
]

{ #category : #converting }
LiteralArray >> asReadOnlyCopy [
	"I cannot be written, so I am my own read-only copy (Array >> asReadOnlyCopy)."
	^ self
]

{ #category : #converting }
LiteralArray >> asIdentitySet [
	^ IdentitySet withAll: self
]

{ #category : #printing }
LiteralArray >> printOn: aStream [
	"As an Array prints: the text of the literal, but for the # of an array inside it."
	aStream nextPut: $#.
	self printElementsOn: aStream
]
