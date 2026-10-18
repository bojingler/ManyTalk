"I am one code modification as SystemChangeNotifier publishes it (ADR-014 §5; ADR-017 J): an immutable value of Symbols and an Integer, so I cross into every subscriber — an actor or a SharedQueue — and stay reference-free (ADR-016 §2).

- kind: #methodAdded, #methodChanged (a method replaced under its selector), #methodRemoved, #classDeclared (a value class declared at run time, ValueClass named:...) or #globalBound (Smalltalk at:put:, ADR-014 §3);
- className: the name of the class whose method dictionary or definition changed — for a class-side method the name of its instance side — or, for #globalBound, the global's name;
- side: #instance or #class for a method change, nil otherwise;
- selector: the method's selector, nil otherwise;
- epoch: the code-modification epoch of §28.3 (RuntimeDiagnostics codeModificationEpoch) read just after the change succeeded — the changes one process makes carry increasing epochs.

{ className. side. selector } is the browser's addressing of a method (code.source), so a tool that subscribes can refresh exactly what changed. The code-modification methods (System's extensions of Behavior and ValueClass, SystemDictionary >> at:put:) build me after their primitive succeeded and hand me to SystemChangeNotifier notify:."
Class {
	#name : #SystemChange,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #className, #side, #selector, #epoch ],
	#category : 'System'
}

{ #category : #'instance creation' }
SystemChange class >> kind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch [
	"The change with every field given."
	^ self basicNew
		setKind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch;
		complete
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind behavior: aBehavior selector: aSelectorOrNil [
	"A change of aBehavior (a class or a metaclass): a method change when aSelectorOrNil names the method, a class change otherwise; the epoch is read now."
	^ self
		kind: aKind
		className: aBehavior instanceSide name asSymbol
		side: (aSelectorOrNil isNil ifTrue: [ nil ] ifFalse: [ aBehavior isMeta ifTrue: [ #class ] ifFalse: [ #instance ] ])
		selector: aSelectorOrNil
		epoch: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #'instance creation' }
SystemChange class >> globalBound: aSymbol [
	"Smalltalk at: aSymbol put: ... rebound or created the global aSymbol; the epoch is read now."
	^ self kind: #globalBound className: aSymbol side: nil selector: nil epoch: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #initialization }
SystemChange >> setKind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch [
	kind := aKind.
	className := aName.
	side := aSide.
	selector := aSelector.
	epoch := anEpoch
]

{ #category : #accessing }
SystemChange >> kind [
	"#methodAdded, #methodChanged, #methodRemoved, #classDeclared or #globalBound."
	^ kind
]

{ #category : #accessing }
SystemChange >> className [
	"The Symbol naming the changed class (its instance side), or the global's name."
	^ className
]

{ #category : #accessing }
SystemChange >> side [
	"#instance or #class for a method change, nil otherwise."
	^ side
]

{ #category : #accessing }
SystemChange >> selector [
	"The changed method's selector, or nil."
	^ selector
]

{ #category : #accessing }
SystemChange >> epoch [
	"The code-modification epoch read just after the change (§28.3)."
	^ epoch
]

{ #category : #testing }
SystemChange >> isMethodChange [
	^ selector notNil
]

{ #category : #printing }
SystemChange >> printOn: aStream [
	aStream nextPutAll: 'SystemChange('; print: kind; space; nextPutAll: className asString.
	side == #class ifTrue: [ aStream nextPutAll: ' class' ].
	selector isNil ifFalse: [ aStream nextPutAll: ' >> '; print: selector ].
	aStream nextPutAll: ' epoch '; print: epoch; nextPut: $)
]
