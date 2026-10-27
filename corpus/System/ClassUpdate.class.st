"I describe an ordinary header change of an existing class for PackageManager (ADR-021 C.4's
'ordinary' edits — the comment, the category, the package, an added class variable or class-side
instance variable — applied in place through WS-A11.1's primitive classUpdate, C.3): the class by
name, the new Tonel header text and the new comment (nil: the header's leading comment, else
unchanged). Declared by slice WS-C8.1 so the value hierarchy of CodeChange is complete; applied
since slice WS-C8.2 after the classifier: a header that changes nothing answers #noChange and
publishes nothing, an ordinary one goes through Class >> primUpdate: and #classChanged, and a
descriptor-changing or refused one is refused with its Classification, nothing changed — a
class-side instance variable added is a new version, not an update (the class object's layout).
I am a value of Symbols and Strings, reference-free (ADR-016 §2)."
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
