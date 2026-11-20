"I am one code modification as SystemChangeNotifier publishes it (ADR-014 §5; ADR-017 J): an immutable value of Symbols, an Integer, a Boolean, a String and, for an installation, the installed method, so I cross into every subscriber — an actor or a SharedQueue — as data (ADR-016 §2).

- kind: #methodAdded, #methodChanged (a method replaced under its selector), #methodRemoved, #classDeclared (a value class declared at run time, ValueClass named:...) or #globalBound (Smalltalk at:put:, ADR-014 §3); and, since slice M7.0, the kinds of M7's code-modification path (ADR-021 C.7), each published by the slice that builds its change: #classDefined (a class defined at run time through PackageManager, C.3; WS-C8.2), #classChanged (an ordinary header change in place — comment, category, package, an added class-side variable —, C.4; WS-C8.2), #classVersioned (a new version of a class, C.5: className the name, epoch the epoch after the rebind; WS-C8.2), #classRemoved (Smalltalk removeKey:, C.6; WS-C8.2), #packageDefined and #packageRemoved (the manager's registry, C.6; WS-C8.1) — SystemChange kinds lists all eleven. PackageManager publishes the package kinds since slice WS-C8.1 and #classDefined, #classChanged and #classVersioned since slice WS-C8.2, and Smalltalk removeKey: #classRemoved (#globalBound when the removed global is no class); every subscriber keeps receiving the five existing kinds unchanged, and the browser subscribes to all of them through code.subscribe (WS-E8.1);
- className: the name of the class whose method dictionary or definition changed — for a class-side method the name of its instance side — or, for #globalBound, the global's name, for a package kind the package's name;
- side: #instance or #class for a method change, nil otherwise;
- selector: the method's selector, nil otherwise;
- epoch: the code-modification epoch of §28.3 (RuntimeDiagnostics codeModificationEpoch) read just after the change succeeded — the changes one process makes carry increasing epochs.

- method (since slice WS-MC1a; ADR-035 J.9, J.3): for #methodAdded and #methodChanged the CompiledMethod the installation installed, nil otherwise — so that a reader takes the installed method's source from the record itself, never from a lookup a later change could overtake (the change journal's entries of the methods evaluations installed, F.3);
- origin (since slice WS-MC1a; ADR-035 C.4, J.3): the handle of the MCP workspace on whose behalf the change was made — ChangeJournal origin, the dynamic binding a workspace's evaluation and PackageManager's turn for a workspace's request establish —, nil otherwise (a browser tab, a test, the boot);
- tools (since slice WS-MC1a; ADR-035 F.3): true when PackageManager's turn made the change for a tool's request (apply:origin:filesFollow:ifRefused:, which the browser's and the MCP endpoint's sessions send) — the changes the sources writer follows —, false for the direct path (an evaluation's addSelector:withMethod:, Smalltalk at:put:, ValueClass named:...) and for any other apply, an evaluation's own PackageManager apply: among them, whose changes no file receives.

{ className. side. selector } is the browser's addressing of a method (code.source), so a tool that subscribes can refresh exactly what changed. The code-modification methods (System's extensions of Behavior and ValueClass, SystemDictionary >> at:put:) build me after their primitive succeeded and hand me to SystemChangeNotifier notify:. Holding a CompiledMethod (a protocol object, admissible at every boundary) I am no longer reference-free when method is set, so a subscriber's queue validates that one slot as I cross."
Class {
	#name : #SystemChange,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #className, #side, #selector, #epoch, #method, #origin, #tools ],
	#category : 'System'
}

{ #category : #'instance creation' }
SystemChange class >> kind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch [
	"The change with the five fields of ADR-014 §5 given, no method, and the origin and the writer of the process that builds it (kind:className:side:selector:epoch:method:)."
	^ self kind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch method: nil
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch method: aCompiledMethodOrNil [
	"The change with the method an installation installed (ADR-035 J.9) — nil for any other change —, its origin the workspace handle ChangeJournal origin answers in the building process and tools whether that process applies a tool's change in PackageManager's turn (ChangeJournal isThroughTools; slice WS-MC1a)."
	^ self basicNew
		setKind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch;
		setMethod: aCompiledMethodOrNil origin: ChangeJournal origin tools: ChangeJournal isThroughTools;
		complete
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind behavior: aBehavior selector: aSelector method: aCompiledMethod [
	"An installation into aBehavior under aSelector (#methodAdded or #methodChanged) naming the installed method aCompiledMethod (ADR-035 J.9: the journal takes its source from the record); the epoch is read now."
	^ self
		kind: aKind
		className: aBehavior instanceSide name asSymbol
		side: (aBehavior isMeta ifTrue: [ #class ] ifFalse: [ #instance ])
		selector: aSelector
		epoch: RuntimeDiagnostics codeModificationEpoch
		method: aCompiledMethod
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
	^ self kind: #globalBound named: aSymbol
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind named: aSymbol [
	"A change of the whole class, global or package aSymbol names (no side, no selector): one of
	the kinds that are not method changes — #globalBound, #classDeclared, and M7's #classDefined,
	#classChanged, #classVersioned, #classRemoved, #packageDefined and #packageRemoved (ADR-021
	C.7). The epoch is read now, so build the change after the modification succeeded."
	^ self kind: aKind className: aSymbol side: nil selector: nil epoch: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #constants }
SystemChange class >> kinds [
	"Every kind a change may carry (the vocabulary of ADR-014 §5 and ADR-021 C.7): the three
	method kinds, #classDeclared and #globalBound, and the six kinds of M7's code-modification
	path, which their slices publish (see the class comment)."
	^ #(#methodAdded #methodChanged #methodRemoved #classDeclared #globalBound #classDefined #classChanged #classVersioned #classRemoved #packageDefined #packageRemoved)
]

{ #category : #initialization }
SystemChange >> setKind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch [
	kind := aKind.
	className := aName.
	side := aSide.
	selector := aSelector.
	epoch := anEpoch
]

{ #category : #initialization }
SystemChange >> setMethod: aCompiledMethodOrNil origin: anOriginOrNil tools: aBoolean [
	method := aCompiledMethodOrNil.
	origin := anOriginOrNil.
	tools := aBoolean == true
]

{ #category : #accessing }
SystemChange >> kind [
	"One of SystemChange kinds: #methodAdded, #methodChanged, #methodRemoved, #classDeclared or
	#globalBound, or one of M7's #classDefined, #classChanged, #classVersioned, #classRemoved,
	#packageDefined and #packageRemoved (ADR-021 C.7)."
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

{ #category : #accessing }
SystemChange >> method [
	"The CompiledMethod an installation (#methodAdded, #methodChanged) installed, or nil (slice WS-MC1a; ADR-035 J.9)."
	^ method
]

{ #category : #accessing }
SystemChange >> origin [
	"The handle of the MCP workspace the change was made for (ChangeJournal origin when it was built), or nil (slice WS-MC1a; ADR-035 C.4)."
	^ origin
]

{ #category : #testing }
SystemChange >> isThroughTools [
	"Whether PackageManager's turn made the change for a tool's request — whose changes the sources writer follows — rather than the direct path or another apply, whose changes no file receives (slice WS-MC1a; ADR-035 F.3)."
	^ tools == true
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
