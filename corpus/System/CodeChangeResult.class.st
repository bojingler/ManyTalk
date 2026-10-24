"I am the reply of PackageManager apply: for a change that was applied (ADR-021 C.2's reply
{ selector. category. epoch. warnings }, D.1's answers of code.save, code.removeMethod,
code.definePackage and code.removePackage): kind is the SystemChange kind the manager published
for the change (#methodAdded, #methodChanged, #methodRemoved, #packageDefined, #packageRemoved;
C.7), className, side and selector address what changed as SystemChange does — for a package
kind className is the package's name, side and selector nil —, category is the installed method's
protocol (nil for anything but a save), epoch the code-modification epoch read after the change
(§28.3; the change record the subscribers receive carries the same number) and warnings a
read-only Array of Strings, the compiler's warnings for the saved method (empty until the
in-image compiler answers them, ADR-021 B.5, WS-B6.3). isRefusal answers false: a
CodeChangeRefusal is the other reply. I am a value of Symbols, an Integer and a read-only Array of
Strings, so I cross out of the manager's turn as the request's reply (the read-only Array keeps me
from the reference-free mark of ADR-016 §2; every element is validated when I cross)."
Class {
	#name : #CodeChangeResult,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #className, #side, #selector, #category, #epoch, #warnings ],
	#category : 'System'
}

{ #category : #'instance creation' }
CodeChangeResult class >> kind: aKind className: aName side: aSide selector: aSelector category: aCategory epoch: anEpoch warnings: anArray [
	"The result with every field given; anArray is read-only or copied into a read-only Array."
	^ self basicNew
		setKind: aKind className: aName side: aSide selector: aSelector category: aCategory epoch: anEpoch
			warnings: (anArray isReadOnly ifTrue: [ anArray ] ifFalse: [ anArray asArray asReadOnlyCopy ]);
		complete
]

{ #category : #'instance creation' }
CodeChangeResult class >> kind: aKind named: aName epoch: anEpoch [
	"The result of a change of a whole class or package (no side, selector, category or warnings)."
	^ self kind: aKind className: aName side: nil selector: nil category: nil epoch: anEpoch warnings: #()
]

{ #category : #initialization }
CodeChangeResult >> setKind: aKind className: aName side: aSide selector: aSelector category: aCategory epoch: anEpoch warnings: anArray [
	kind := aKind.
	className := aName.
	side := aSide.
	selector := aSelector.
	category := aCategory.
	epoch := anEpoch.
	warnings := anArray
]

{ #category : #accessing }
CodeChangeResult >> kind [
	"The SystemChange kind the manager published: #methodAdded, #methodChanged, #methodRemoved,
	#packageDefined or #packageRemoved."
	^ kind
]

{ #category : #accessing }
CodeChangeResult >> className [
	"The changed class's name (its instance side), or the package's name."
	^ className
]

{ #category : #accessing }
CodeChangeResult >> side [
	"#instance or #class for a method change, nil otherwise."
	^ side
]

{ #category : #accessing }
CodeChangeResult >> selector [
	"The saved or removed method's selector, or nil."
	^ selector
]

{ #category : #accessing }
CodeChangeResult >> category [
	"The installed method's protocol as a Symbol, or nil."
	^ category
]

{ #category : #accessing }
CodeChangeResult >> epoch [
	"The code-modification epoch read after the change (§28.3)."
	^ epoch
]

{ #category : #accessing }
CodeChangeResult >> warnings [
	"The compiler's warnings for a saved method, a read-only Array of Strings (empty so far)."
	^ warnings
]

{ #category : #testing }
CodeChangeResult >> isRefusal [
	^ false
]

{ #category : #testing }
CodeChangeResult >> isMethodChange [
	^ selector notNil
]

{ #category : #printing }
CodeChangeResult >> printOn: aStream [
	aStream nextPutAll: 'CodeChangeResult('; print: kind; space; nextPutAll: className asString.
	side == #class ifTrue: [ aStream nextPutAll: ' class' ].
	selector isNil ifFalse: [ aStream nextPutAll: ' >> '; print: selector ].
	aStream nextPutAll: ' epoch '; print: epoch; nextPut: $)
]
