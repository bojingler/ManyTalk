"I am the reply of PackageManager apply: for a change that was applied (ADR-021 C.2's reply
{ selector. category. epoch. warnings }, D.1's answers of code.save, code.removeMethod,
code.definePackage, code.removePackage, code.defineClass and code.removeClass): kind is the
SystemChange kind the manager published for the change (#methodAdded, #methodChanged,
#methodRemoved, #packageDefined, #packageRemoved; since slice WS-C8.2 #classDefined,
#classChanged, #classVersioned and #classRemoved; C.7; since slice WS-K42 #packageChanged) — or
#noChange for a header change or a package's redefinition that changed nothing, which publishes
nothing —, className, side and selector address what changed as
SystemChange does — for a package kind className is the package's name, side and selector nil —,
category is the installed method's protocol (nil for anything but a save), epoch the
code-modification epoch read after the change (§28.3; the change record the subscribers receive
carries the same number), warnings a read-only Array of Strings, the compiler's warnings for the
saved method (empty so far; MethodCompiler warningsFor:in: can fill it, ADR-021's notes of slice
B6.3), and for a class change classKind (#identity, #value or #abstract), version (the class's
number among the versions of its name: 1 for a class the image was built with or the manager
defined, n + 1 for the new version of a class of version n; PackageManager versionOf:) — D.1's
{ name, kind, version, epoch } of code.defineClass — and package (the class's package after the
change; for a removal the package it was in, which the unbound name no longer finds, for the
sources writer's classRemoved:package: hook of WS-E8.4), nil otherwise. For a header change that added instance
variables (§28.3, D274) variables is their names and objects how many objects that existed have them
now, those of the classes below included; both are nil for every other change. The warnings of a
class change say what else a reader has to know (a method that means the new variable now). isRefusal answers false: a
CodeChangeRefusal is the other reply. Since slice WS-MC1a (ADR-035 J.9) sequence is the change's number in the change journal, which the manager's turn assigns, one per change it applies, and with which the requester keys the files entry it records (withSequence: answers the result with it). I am a value of Symbols, Integers and a read-only Array of
Strings, so I cross out of the manager's turn as the request's reply (the read-only Array keeps me
from the reference-free mark of ADR-016 §2; every element is validated when I cross)."
Class {
	#name : #CodeChangeResult,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #className, #side, #selector, #category, #epoch, #warnings, #classKind, #version, #package, #sequence, #variables, #objects ],
	#category : 'System'
}

{ #category : #'instance creation' }
CodeChangeResult class >> kind: aKind className: aName side: aSide selector: aSelector category: aCategory epoch: anEpoch warnings: anArray [
	"The result with every field given; anArray is read-only or copied into a read-only Array."
	^ self basicNew
		setKind: aKind className: aName side: aSide selector: aSelector category: aCategory epoch: anEpoch
			warnings: (anArray isReadOnly ifTrue: [ anArray ] ifFalse: [ anArray asArray asReadOnlyCopy ])
			classKind: nil
			version: nil
			package: nil;
		complete
]

{ #category : #'instance creation' }
CodeChangeResult class >> kind: aKind className: aName classKind: aClassKind version: anInteger package: aPackageName epoch: anEpoch [
	"The result of a change of a whole class (ADR-021 C.3-C.6; slice WS-C8.2): the published kind,
	the class's name, its kind (#identity, #value or #abstract), version and package, the epoch."
	^ self kind: aKind className: aName classKind: aClassKind version: anInteger package: aPackageName epoch: anEpoch warnings: #() variables: nil objects: nil
]

{ #category : #'instance creation' }
CodeChangeResult class >> kind: aKind className: aName classKind: aClassKind version: anInteger package: aPackageName epoch: anEpoch warnings: aCollection variables: someNamesOrNil objects: anIntegerOrNil [
	"The same with what the requester is warned of, and the new instance variables with the number of objects that have them now."
	^ self basicNew
		setKind: aKind className: aName side: nil selector: nil category: nil epoch: anEpoch
			warnings: aCollection asArray asReadOnlyCopy
			classKind: aClassKind
			version: anInteger
			package: aPackageName;
		setVariables: (someNamesOrNil isNil ifTrue: [ nil ] ifFalse: [ (someNamesOrNil asArray collect: [ :each | each asSymbol ]) asReadOnlyCopy ]) objects: anIntegerOrNil;
		complete
]

{ #category : #'instance creation' }
CodeChangeResult class >> kind: aKind named: aName epoch: anEpoch [
	"The result of a change of a whole class or package (no side, selector, category or warnings)."
	^ self kind: aKind className: aName side: nil selector: nil category: nil epoch: anEpoch warnings: #()
]

{ #category : #initialization }
CodeChangeResult >> setKind: aKind className: aName side: aSide selector: aSelector category: aCategory epoch: anEpoch warnings: anArray classKind: aClassKind version: anInteger package: aPackageName [
	kind := aKind.
	className := aName.
	side := aSide.
	selector := aSelector.
	category := aCategory.
	epoch := anEpoch.
	warnings := anArray.
	classKind := aClassKind.
	version := anInteger.
	package := aPackageName
]

{ #category : #copying }
CodeChangeResult >> withSequence: anInteger [
	"The same result with the journal's sequence number anInteger (slice WS-MC1a)."
	^ self class basicNew
		setKind: kind className: className side: side selector: selector category: category epoch: epoch
			warnings: warnings
			classKind: classKind
			version: version
			package: package;
		setVariables: variables objects: objects;
		setSequence: anInteger;
		complete
]

{ #category : #initialization }
CodeChangeResult >> setSequence: anInteger [
	sequence := anInteger
]

{ #category : #initialization }
CodeChangeResult >> setVariables: someNamesOrNil objects: anIntegerOrNil [
	variables := someNamesOrNil.
	objects := anIntegerOrNil
]

{ #category : #accessing }
CodeChangeResult >> variables [
	"The names of the instance variables a header change added, a read-only Array of Symbols, or nil."
	^ variables
]

{ #category : #accessing }
CodeChangeResult >> objects [
	"How many objects that existed have the class's other instance variables now, or nil where these
	have not changed. variables is empty then where none was added."
	^ objects
]

{ #category : #accessing }
CodeChangeResult >> sequence [
	"The change's sequence number in the change journal, the manager's, or nil (ADR-035 J.9)."
	^ sequence
]

{ #category : #accessing }
CodeChangeResult >> kind [
	"The SystemChange kind the manager published: #methodAdded, #methodChanged, #methodRemoved,
	#packageDefined, #packageChanged, #packageRemoved, #classDefined, #classChanged,
	#classVersioned or #classRemoved — or #noChange for a header change or a package's
	redefinition that changed nothing (nothing published)."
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
	"The warnings of a saved method or a class change, a read-only Array of Strings."
	^ warnings
]

{ #category : #accessing }
CodeChangeResult >> classKind [
	"For a class change, the class's kind — #identity, #value or #abstract —; nil otherwise."
	^ classKind
]

{ #category : #accessing }
CodeChangeResult >> version [
	"For a class change, the class's version among the versions of its name (1 for a class first
	defined, n + 1 for the new version of a class of version n); nil otherwise."
	^ version
]

{ #category : #accessing }
CodeChangeResult >> package [
	"For a class change, the class's package after the change — for a removal, the package it was
	in —; nil otherwise."
	^ package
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
	aStream nextPutAll: ' epoch '; print: epoch.
	objects isNil ifFalse: [
		aStream nextPutAll: ', '; print: objects; nextPutAll: ((variables isNil or: [ variables isEmpty ]) ifTrue: [ ' objects changed with the class' ] ifFalse: [ ' objects have the new variables' ]) ].
	aStream nextPut: $)
]
