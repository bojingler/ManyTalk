"I describe one method save for PackageManager (ADR-021 C.2, the browser's code.save, D.1): the
class to change by name (className, the instance side's name as a Symbol) and side (#instance or
#class), the method's source text, its protocol (category, a Symbol or nil) and, optionally, the
code-modification epoch the requester saw when it read the method it is replacing (epoch, an
Integer or nil). In the manager's turn the source is compiled in the class's or metaclass's scope
(Compiler compile:in:classified:), the save is refused as stale when the manager itself changed
that selector after epoch, the verified method is installed through addSelector:withMethod: —
whose primitive refuses a protected selector of a value class before effect — and the change
record is published; the reply is a CodeChangeResult with the selector, the category, the epoch
after the change and the warnings. A compile failure answers the refusal compileFailed and
changes nothing.

Build me with behavior:source:category:epoch: (a class or a metaclass) or
className:side:source:category:epoch:; behavior:source:category: asks for no staleness check. I
am a value of Symbols, Strings and an Integer, reference-free (ADR-016 §2)."
Class {
	#name : #MethodSave,
	#superclass : #CodeChange,
	#kind : #value,
	#fields : [ #className, #side, #source, #category, #epoch ],
	#category : 'System'
}

{ #category : #'instance creation' }
MethodSave class >> className: aName side: aSide source: aString category: aCategoryOrNil epoch: anEpochOrNil [
	"A save of the method aString defines on the side aSide (#instance or #class) of the class
	aName names, filed under aCategoryOrNil, checked against anEpochOrNil (nil: no staleness
	check). InvalidArgument for a side that is neither symbol."
	(aSide == #instance or: [ aSide == #class ]) ifFalse: [ ^ InvalidArgument signal: 'the side of a method change is #instance or #class' ].
	^ self basicNew
		setClassName: aName asSymbol side: aSide source: aString category: aCategoryOrNil epoch: anEpochOrNil;
		complete
]

{ #category : #'instance creation' }
MethodSave class >> behavior: aBehavior source: aString category: aCategoryOrNil epoch: anEpochOrNil [
	"A save into aBehavior, a class or a metaclass: its instance side's name and its side."
	^ self
		className: (Behavior nameOf: (Behavior instanceSideOf: aBehavior))
		side: ((Behavior isMeta: aBehavior) ifTrue: [ #class ] ifFalse: [ #instance ])
		source: aString
		category: aCategoryOrNil
		epoch: anEpochOrNil
]

{ #category : #'instance creation' }
MethodSave class >> behavior: aBehavior source: aString category: aCategoryOrNil [
	"A save into aBehavior with no staleness check."
	^ self behavior: aBehavior source: aString category: aCategoryOrNil epoch: nil
]

{ #category : #initialization }
MethodSave >> setClassName: aName side: aSide source: aString category: aCategoryOrNil epoch: anEpochOrNil [
	className := aName.
	side := aSide.
	source := aString.
	category := aCategoryOrNil.
	epoch := anEpochOrNil
]

{ #category : #accessing }
MethodSave >> kind [
	^ #methodSave
]

{ #category : #accessing }
MethodSave >> className [
	"The name of the class whose instance or class side receives the method."
	^ className
]

{ #category : #accessing }
MethodSave >> side [
	"#instance or #class."
	^ side
]

{ #category : #accessing }
MethodSave >> source [
	"The method's source text: pattern and body."
	^ source
]

{ #category : #accessing }
MethodSave >> category [
	"The protocol the method is filed under, or nil."
	^ category
]

{ #category : #accessing }
MethodSave >> epoch [
	"The code-modification epoch the requester read the method at, or nil for no staleness check."
	^ epoch
]

{ #category : #testing }
MethodSave >> isMethodChange [
	^ true
]

{ #category : #testing }
MethodSave >> isClassSide [
	^ side == #class
]

{ #category : #applying }
MethodSave >> applyIn: aPackageManager [
	^ aPackageManager applyMethodSave: self
]

{ #category : #printing }
MethodSave >> printOn: aStream [
	aStream nextPutAll: 'MethodSave('; nextPutAll: className asString.
	side == #class ifTrue: [ aStream nextPutAll: ' class' ].
	aStream nextPutAll: ' <- '; print: source.
	epoch isNil ifFalse: [ aStream nextPutAll: ' at epoch '; print: epoch ].
	aStream nextPut: $)
]
