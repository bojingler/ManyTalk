"I describe an ordinary header change of an existing class for PackageManager (ADR-021 C.4's
'ordinary' edits — the comment, the category, the package, an added class variable or class-side
instance variable — applied in place through WS-A11.1's primitive classUpdate, C.3): the class by
name, the new Tonel header text and the new comment. Declared by slice WS-C8.1 so the value
hierarchy of CodeChange is complete; slice WS-C8.2 applies me after the classifier has found the
edit ordinary — until then PackageManager answers me with the refusal unavailable and changes
nothing. I am a value of Symbols and Strings, reference-free (ADR-016 §2)."
Class {
	#name : #ClassUpdate,
	#superclass : #CodeChange,
	#kind : #value,
	#fields : [ #className, #definition, #comment ],
	#category : 'System'
}

{ #category : #'instance creation' }
ClassUpdate class >> className: aName definition: aHeaderString comment: aStringOrNil [
	"The header change of the class aName names to aHeaderString, with aStringOrNil as its comment."
	(aName isSymbol or: [ aName isString ]) ifFalse: [ ^ InvalidArgument signal: 'a class is named by a Symbol' ].
	aHeaderString isString ifFalse: [ ^ InvalidArgument signal: 'a class definition is its Tonel header text, a String' ].
	^ self basicNew setClassName: aName asSymbol definition: aHeaderString comment: aStringOrNil; complete
]

{ #category : #initialization }
ClassUpdate >> setClassName: aName definition: aHeaderString comment: aStringOrNil [
	className := aName.
	definition := aHeaderString.
	comment := aStringOrNil
]

{ #category : #accessing }
ClassUpdate >> kind [
	^ #classUpdate
]

{ #category : #accessing }
ClassUpdate >> className [
	"The name of the class whose header changes."
	^ className
]

{ #category : #accessing }
ClassUpdate >> definition [
	"The new Tonel header text."
	^ definition
]

{ #category : #accessing }
ClassUpdate >> comment [
	"The new class comment, or nil."
	^ comment
]

{ #category : #applying }
ClassUpdate >> applyIn: aPackageManager [
	^ aPackageManager applyClassUpdate: self
]
