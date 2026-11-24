"I am the dependency registry of ADR-035 K.2 (the administrator's decision D140, K1 (b), K3 (a), K5 (a); slice WS-MV1): the table of classic Smalltalk's dependents, held by SystemChangeNotifier's service as part of its behaviour — only its turns, one at a time in acceptance order (§13.1, §15.3), read or change me, so that the notifications follow the one order of the changes, and the table is no mutable global (ADR-014). A registration is a CodeAspect (the model), a CodeDependent's owner (the dependent), its base — the stream's seq the dependent read the aspect at — and whether it is implicit (a read's) or explicit (a watch's).

- register:for:base:implicit:ring:latest: registers, one dependent per owner (another target retargets it). An aspect a registered whole class already covers is not registered again. A registration whose base is older than a change of its aspect still in the ring — a change that fell between the read and the registration — has the change delivered at once (the latest such); a base older than the ring itself has a gap mark delivered at once, since what it missed cannot be told.
- deliver: matches a published change against the registrations (CodeAspect aspectsTouchedBy:packageOf:, and for a class's removal or new version every registered aspect naming the class, for a package's removal every one naming the package) and delivers it once to each dependent so found, from the most specific aspect it registered (update:with:from:, or the triple on its queue; CodeDependent says what a target receives). The owner's own change (SystemChange >> isMadeBy:) is not delivered to it and re-bases the registrations it touched to its seq. A removed target's registrations end once its removal was delivered: a method's with #methodRemoved, every one naming a class with #classRemoved, naming a package with #packageRemoved.
- The bounds (K.2): an owner holds at most its dependent's limit (2 000 for a workspace, 500 for a tab); beyond, the class with the most registrations of its parts (methods, definition, comment, protocols) is coarsened to the whole class — less precise: more notices, never fewer —, repeatedly, and then the oldest implicit registrations go first (the oldest of any kind when none is implicit), which a { #dropped. n. nil } notice tells the owner. A queue target holds at most its capacity of undelivered notices — a workspace's noticeLimit, 100 —, beyond which it is told by one gap mark.
- unregister:for: drops one registration, release: every registration of an owner (a workspace's close, a tab's retirement: the registrations end with their workspace or tab), addGap: tells every dependent that changes went unannounced (the notifier's backstop), flushGaps puts every pending gap mark that now has room, registrationsOf: counts an owner's registrations by kind.

I also know the packages' names — those the image was built from (Smalltalk packages) and those PackageManager defined or removed since, which its records announce (notePackagesOf:) —, so that packageOfMethod: names an extension method's package (*Package or *Package-protocol: the longest name that fits) without asking PackageManager, whose turns ask the notifier (lastChangeEpochOf:side:selector:) and would wait on it."
Class {
	#name : #CodeRegistry,
	#superclass : #IdentityObject,
	#instVars : [ 'entries', 'index', 'stamp', 'packageNames' ],
	#category : 'System'
}

{ #category : #initialization }
CodeRegistry >> initialize [
	entries := Dictionary new.
	index := Dictionary new.
	stamp := 0.
	packageNames := nil
]

{ #category : #accessing }
CodeRegistry >> isEmpty [
	"Whether no owner holds a registration."
	^ entries isEmpty
]

{ #category : #accessing }
CodeRegistry >> size [
	"How many registrations the owners hold in all."
	^ entries inject: 0 into: [ :sum :each | sum + each size ]
]

{ #category : #accessing }
CodeRegistry >> owners [
	"The owners holding registrations, sorted."
	^ entries keys asArray sorted
]

{ #category : #registering }
CodeRegistry >> register: anAspect for: aDependent base: aSeqOrNil implicit: aBoolean ring: someChanges latest: aLatestSeq [
	"Register aDependent (a CodeDependent, or a target standing for itself) with anAspect from the base aSeqOrNil — aLatestSeq, the seq published last, when nil —, someChanges being the notifier's ring in seq order (the class comment)."
	| dependent var entry base |
	(anAspect isKindOf: CodeAspect) ifFalse: [ ^ self ].
	dependent := CodeDependent on: aDependent.
	entry := entries at: dependent owner ifAbsent: [ nil ].
	entry isNil
		ifTrue: [
			entry := CodeRegistryEntry on: dependent.
			entries at: dependent owner put: entry ]
		ifFalse: [ entry retarget: dependent ].
	base := (aSeqOrNil isInteger and: [ aSeqOrNil >= 0 ]) ifTrue: [ aSeqOrNil min: aLatestSeq ] ifFalse: [ aLatestSeq ].
	(entry covers: anAspect) ifTrue: [ ^ self ].
	stamp := stamp + 1.
	entry register: anAspect base: base implicit: aBoolean == true stamp: stamp.
	self index: anAspect owner: entry owner.
	self deliverAtOnce: entry aspect: anAspect base: base ring: someChanges.
	self bound: entry
]

{ #category : #registering }
CodeRegistry >> unregister: anAspect for: aDependentOrOwner [
	"Drop the registration of anAspect that aDependentOrOwner's owner holds, if any."
	| owner entry |
	owner := CodeDependent ownerWordOf: aDependentOrOwner.
	entry := entries at: owner ifAbsent: [ ^ self ].
	(entry includes: anAspect) ifFalse: [ ^ self ].
	entry remove: anAspect.
	self unindex: anAspect owner: owner.
	entry size = 0 ifTrue: [ entries removeKey: owner ]
]

{ #category : #registering }
CodeRegistry >> release: aDependentOrOwner [
	"Drop every registration of aDependentOrOwner's owner: its workspace closed, its tab retired (K.2)."
	| owner entry |
	owner := CodeDependent ownerWordOf: aDependentOrOwner.
	entry := entries removeKey: owner ifAbsent: [ ^ self ].
	entry aspects do: [ :each | self unindex: each owner: owner ]
]

{ #category : #registering }
CodeRegistry >> registrationsOf: aDependentOrOwner [
	"An owner's registrations counted by kind: a read-only Array of read-only { kind. count } pairs in CodeAspect kinds' order, the kinds it holds alone."
	| entry counts |
	entry := entries at: (CodeDependent ownerWordOf: aDependentOrOwner) ifAbsent: [ ^ #() ].
	counts := OrderedCollection new.
	CodeAspect kinds do: [ :kind | | count |
		count := (entry aspects select: [ :each | each kind == kind ]) size.
		count > 0 ifTrue: [ counts add: { kind. count } asReadOnlyCopy ] ].
	^ counts asArray asReadOnlyCopy
]

{ #category : #registering }
CodeRegistry >> registrationOf: anAspect for: aDependentOrOwner [
	"{ base. implicit } of the registration, as a read-only Array, or nil (the tests read it)."
	| entry info |
	entry := entries at: (CodeDependent ownerWordOf: aDependentOrOwner) ifAbsent: [ ^ nil ].
	info := entry registrationOf: anAspect.
	info isNil ifTrue: [ ^ nil ].
	^ { info at: 1. info at: 2 } asReadOnlyCopy
]

{ #category : #registering }
CodeRegistry >> aspectsWithOwnersBeginning: aPrefix [
	"The registered aspects an owner whose word begins with aPrefix holds, each with those owners: a read-only Array of read-only { aspect. owners } pairs, the owners as Symbols (slice WS-MV2: the browser's marks, ADR-035 K.3)."
	| found |
	found := OrderedCollection new.
	index keysAndValuesDo: [ :aspect :owners | | matching |
		matching := owners select: [ :each | each beginsWith: aPrefix ].
		matching isEmpty ifFalse: [
			found add: { aspect. (matching collect: [ :each | each asSymbol ]) asArray asReadOnlyCopy } asReadOnlyCopy ] ].
	^ found asArray asReadOnlyCopy
]

{ #category : #delivering }
CodeRegistry >> deliver: aSystemChange [
	"A published change: delivered once to every dependent of an aspect it touches, but its maker, whose registrations it re-bases; then the registrations of a removed target end (the class comment)."
	| touched found order |
	entries isEmpty ifTrue: [ ^ self ].
	touched := self aspectsTouchedBy: aSystemChange.
	found := Dictionary new.
	order := OrderedCollection new.
	touched do: [ :aspect |
		(index at: aspect ifAbsent: [ #() ]) do: [ :owner |
			(found includesKey: owner) ifFalse: [
				found at: owner put: aspect.
				order add: owner ] ] ].
	order do: [ :owner | | entry |
		entry := entries at: owner ifAbsent: [ nil ].
		entry isNil ifFalse: [
			(aSystemChange isMadeBy: owner)
				ifTrue: [ entry rebase: touched to: aSystemChange seq ]
				ifFalse: [ (entry deliver: aSystemChange aspect: (found at: owner)) ifFalse: [ self release: owner ] ] ] ].
	self endRegistrationsRemovedBy: aSystemChange
]

{ #category : #delivering }
CodeRegistry >> aspectsTouchedBy: aSystemChange [
	"The aspects aSystemChange touches (CodeAspect aspectsTouchedBy:packageOf:) and, for a class's removal or new version, every registered aspect naming the class, for a package's removal every one naming the package."
	| touched name |
	touched := (CodeAspect aspectsTouchedBy: aSystemChange packageOf: [ :method | self packageOfMethod: method ]) asOrderedCollection.
	(#(#classRemoved #classVersioned #packageRemoved) includes: aSystemChange kind) ifFalse: [ ^ touched ].
	name := aSystemChange className.
	index keysDo: [ :aspect |
		((aSystemChange kind == #packageRemoved ifTrue: [ aspect package == name ] ifFalse: [ aspect className == name ])
			and: [ (touched includes: aspect) not ])
				ifTrue: [ touched add: aspect ] ].
	^ touched
]

{ #category : #delivering }
CodeRegistry >> change: aSystemChange touches: anAspect [
	"Whether aSystemChange touches anAspect (aspectsTouchedBy:), the removals' wider reach included."
	(aSystemChange kind == #packageRemoved and: [ anAspect package == aSystemChange className ]) ifTrue: [ ^ true ].
	((aSystemChange kind == #classRemoved or: [ aSystemChange kind == #classVersioned ]) and: [ anAspect className == aSystemChange className ]) ifTrue: [ ^ true ].
	^ (CodeAspect aspectsTouchedBy: aSystemChange packageOf: [ :method | self packageOfMethod: method ]) includes: anAspect
]

{ #category : #delivering }
CodeRegistry >> deliverAtOnce: anEntry aspect: anAspect base: aBase ring: someChanges [
	"A registration from aBase: the latest change of anAspect in the ring after aBase that its owner did not make is delivered at once; a base older than the ring gets a gap mark at once."
	someChanges isEmpty ifTrue: [ ^ self ].
	aBase < (someChanges first seq - 1) ifTrue: [ ^ anEntry gap: 1 ].
	someChanges reverseDo: [ :each |
		each seq <= aBase ifTrue: [ ^ self ].
		((each isMadeBy: anEntry owner) not and: [ self change: each touches: anAspect ]) ifTrue: [
			(anEntry deliver: each aspect: anAspect) ifFalse: [ self release: anEntry owner ].
			^ self ] ]
]

{ #category : #delivering }
CodeRegistry >> endRegistrationsRemovedBy: aSystemChange [
	"The registrations of a removed target end once its removal was delivered (K.2): a method's with #methodRemoved, those naming a class with #classRemoved, a package with #packageRemoved."
	| ended |
	ended := OrderedCollection new.
	aSystemChange kind == #methodRemoved ifTrue: [
		ended add: (CodeAspect method: aSystemChange selector class: aSystemChange className side: aSystemChange side) ].
	aSystemChange kind == #classRemoved ifTrue: [
		index keysDo: [ :aspect | aspect className == aSystemChange className ifTrue: [ ended add: aspect ] ] ].
	aSystemChange kind == #packageRemoved ifTrue: [
		index keysDo: [ :aspect | aspect package == aSystemChange className ifTrue: [ ended add: aspect ] ] ].
	ended do: [ :aspect |
		(index at: aspect ifAbsent: [ #() ]) copy do: [ :owner | self unregister: aspect for: owner ] ]
]

{ #category : #delivering }
CodeRegistry >> addGap: anInteger [
	"Tell every dependent that anInteger changes went unannounced, by a gap mark (the notifier's backstop)."
	anInteger > 0 ifFalse: [ ^ self ].
	entries keys do: [ :owner | | entry |
		entry := entries at: owner ifAbsent: [ nil ].
		(entry notNil and: [ (entry gap: anInteger) not ]) ifTrue: [ self release: owner ] ]
]

{ #category : #delivering }
CodeRegistry >> flushGaps [
	"Put every queue target's pending gap mark that now has room (SystemChangeNotifier flush)."
	entries do: [ :each | each putGap ]
]

{ #category : #bounds }
CodeRegistry >> bound: anEntry [
	"Keep anEntry within its dependent's limit (K.2's bounds): coarsen the class with the most registrations of its parts while that frees any, then drop the oldest implicit ones — the oldest of any kind when none is — and tell the owner how many."
	| var dropped |
	anEntry size <= anEntry limit ifTrue: [ ^ self ].
	[ anEntry size > anEntry limit and: [ self coarsenIn: anEntry ] ] whileTrue.
	dropped := 0.
	[ anEntry size > anEntry limit ] whileTrue: [ | oldest |
		oldest := anEntry oldest.
		anEntry remove: oldest.
		self unindex: oldest owner: anEntry owner.
		dropped := dropped + 1 ].
	dropped > 0 ifTrue: [ (anEntry tellDropped: dropped) ifFalse: [ self release: anEntry owner ] ]
]

{ #category : #bounds }
CodeRegistry >> coarsenIn: anEntry [
	"Replace anEntry's registrations of the parts of the class it holds most of — two at least — by the whole class's; answers whether any was replaced."
	| counts var best whole parts |
	counts := Dictionary new.
	anEntry aspects do: [ :each | each isOfClass ifTrue: [ counts at: each className put: (counts at: each className ifAbsent: [ 0 ]) + 1 ] ].
	best := nil.
	counts keysAndValuesDo: [ :name :count | (count >= 2 and: [ best isNil or: [ count > (counts at: best) ] ]) ifTrue: [ best := name ] ].
	best isNil ifTrue: [ ^ false ].
	whole := CodeAspect wholeClass: best.
	parts := anEntry aspects select: [ :each | each isOfClass and: [ each className == best ] ].
	stamp := stamp + 1.
	anEntry coarsen: parts into: whole stamp: stamp.
	parts do: [ :each | self unindex: each owner: anEntry owner ].
	self index: whole owner: anEntry owner.
	^ true
]

{ #category : #indexing }
CodeRegistry >> index: anAspect owner: anOwner [
	| owners |
	owners := index at: anAspect ifAbsent: [ index at: anAspect put: OrderedCollection new ].
	(owners includes: anOwner) ifFalse: [ owners add: anOwner ]
]

{ #category : #indexing }
CodeRegistry >> unindex: anAspect owner: anOwner [
	| owners |
	owners := index at: anAspect ifAbsent: [ ^ self ].
	owners remove: anOwner ifAbsent: [ nil ].
	owners isEmpty ifTrue: [ index removeKey: anAspect ]
]

{ #category : #packages }
CodeRegistry >> packageNames [
	"The packages' names I know (the class comment), read from Smalltalk packages at first use."
	packageNames isNil ifTrue: [
		packageNames := Set new.
		Smalltalk packages do: [ :each | packageNames add: each name asSymbol ] ].
	^ packageNames
]

{ #category : #packages }
CodeRegistry >> notePackagesOf: aSystemChange [
	"Keep the packages' names current: a #packageDefined adds its package, a #packageRemoved drops it."
	aSystemChange kind == #packageDefined ifTrue: [ self packageNames add: aSystemChange className asSymbol ].
	aSystemChange kind == #packageRemoved ifTrue: [ self packageNames remove: aSystemChange className asSymbol ifAbsent: [ nil ] ]
]

{ #category : #packages }
CodeRegistry >> packageOfCategory: aCategoryOrNil [
	"The package an extension category names — *Package or *Package-protocol, the longest name I know that fits —, or nil."
	| text var best |
	aCategoryOrNil isNil ifTrue: [ ^ nil ].
	text := aCategoryOrNil asString.
	(text notEmpty and: [ text first = $* ]) ifFalse: [ ^ nil ].
	best := nil.
	self packageNames do: [ :each | | name |
		name := each asString.
		((text = ('*', name) or: [ text beginsWith: '*', name, '-' ]) and: [ best isNil or: [ name size > best size ] ])
			ifTrue: [ best := name ] ].
	^ best ifNotNil: [ :each | each asSymbol ]
]

{ #category : #packages }
CodeRegistry >> packageOfMethod: aCompiledMethodOrNil [
	"The package of a method, the one whose file holds it: its extension category's, else its class's (ADR-035 B.5's rule); nil for nil."
	| class |
	aCompiledMethodOrNil isNil ifTrue: [ ^ nil ].
	(self packageOfCategory: aCompiledMethodOrNil category) ifNotNil: [ :package | ^ package ].
	class := aCompiledMethodOrNil methodClass.
	class isNil ifTrue: [ ^ nil ].
	^ class instanceSide package ifNotNil: [ :each | each asSymbol ]
]

{ #category : #packages }
CodeRegistry >> packageOfChange: aSystemChange [
	"The package aSystemChange concerns, as the published record names it (SystemChange >> package): an installed method's extension package, a removed one's, else what its maker named."
	aSystemChange isMethodChange ifFalse: [ ^ aSystemChange package ].
	(self packageOfCategory: (CodeAspect categoryOf: (aSystemChange method ifNil: [ aSystemChange previous ])))
		ifNotNil: [ :package | ^ package ].
	^ aSystemChange package
]

{ #category : #printing }
CodeRegistry >> printOn: aStream [
	aStream nextPutAll: 'a CodeRegistry('; print: self size; nextPutAll: ' registrations of '; print: entries size; nextPutAll: ' owners)'
]
