"I describe one method removal for PackageManager (ADR-021 C.2, the browser's code.removeMethod):
the class by name (className, the instance side's name as a Symbol), the side (#instance or
#class) and the selector. In the manager's turn removeSelector: removes the method — the primitive
advances the code-modification epoch and #methodRemoved is published — and the reply is a
CodeChangeResult carrying the epoch after the change; a selector the side does not define answers
the refusal notFound and changes nothing. Build me with behavior:selector: (a class or a
metaclass) or className:side:selector:. I am a value of Symbols, reference-free (ADR-016 §2)."
Class {
	#name : #MethodRemoval,
	#superclass : #CodeChange,
	#kind : #value,
	#fields : [ #className, #side, #selector ],
	#category : 'System'
}

{ #category : #'instance creation' }
MethodRemoval class >> className: aName side: aSide selector: aSelector [
	"The removal of aSelector from the side aSide (#instance or #class) of the class aName names.
	InvalidArgument for a side that is neither symbol or a selector that is not a Symbol."
	(aSide == #instance or: [ aSide == #class ]) ifFalse: [ ^ InvalidArgument signal: 'the side of a method change is #instance or #class' ].
	aSelector isSymbol ifFalse: [ ^ InvalidArgument signal: 'a method removal names its selector as a Symbol' ].
	^ self basicNew setClassName: aName asSymbol side: aSide selector: aSelector; complete
]

{ #category : #'instance creation' }
MethodRemoval class >> behavior: aBehavior selector: aSelector [
	"The removal of aSelector from aBehavior, a class or a metaclass."
	^ self
		className: (Behavior nameOf: (Behavior instanceSideOf: aBehavior))
		side: ((Behavior isMeta: aBehavior) ifTrue: [ #class ] ifFalse: [ #instance ])
		selector: aSelector
]

{ #category : #initialization }
MethodRemoval >> setClassName: aName side: aSide selector: aSelector [
	className := aName.
	side := aSide.
	selector := aSelector
]

{ #category : #accessing }
MethodRemoval >> kind [
	^ #methodRemoval
]

{ #category : #accessing }
MethodRemoval >> className [
	"The name of the class whose instance or class side loses the method."
	^ className
]

{ #category : #accessing }
MethodRemoval >> side [
	"#instance or #class."
	^ side
]

{ #category : #accessing }
MethodRemoval >> selector [
	"The selector of the method to remove."
	^ selector
]

{ #category : #testing }
MethodRemoval >> isMethodChange [
	^ true
]

{ #category : #testing }
MethodRemoval >> isClassSide [
	^ side == #class
]

{ #category : #applying }
MethodRemoval >> applyIn: aPackageManager [
	^ aPackageManager applyMethodRemoval: self
]

{ #category : #printing }
MethodRemoval >> printOn: aStream [
	aStream nextPutAll: 'MethodRemoval('; nextPutAll: className asString.
	side == #class ifTrue: [ aStream nextPutAll: ' class' ].
	aStream nextPutAll: ' >> '; print: selector; nextPut: $)
]
