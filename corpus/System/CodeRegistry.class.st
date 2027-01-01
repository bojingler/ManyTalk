"I am the dependency registry of ADR-035 K.2 (the administrator's decision D140, K1 (b), K3 (a), K5 (a); slice WS-MV1): the table of classic Smalltalk's dependents, held by SystemChangeNotifier's service as part of its behaviour — only its turns, one at a time in acceptance order (§13.1, §15.3), read or change me, so that the notifications follow the one order of the changes, and the table is no mutable global (ADR-014). A registration is a CodeAspect (the model), a CodeDependent's owner (the dependent), its base — the stream's seq the dependent read the aspect at — and whether it is implicit (a read's) or explicit (a watch's).

- register:for:base:implicit:ring:latest: registers, one dependent per owner and view (CodeDependent >> key; another target retargets it; since the review of slice WS-MV1, m4, a tab's views are dependents of their own, one view's removeDependent: never dropping another's). An aspect a registered whole class already covers is not registered again. A registration whose base is older than a change of its aspect still in the ring — a change that fell between the read and the registration — has the change delivered at once (the latest such); a base older than the ring itself has a gap mark delivered at once, since what it missed cannot be told.
- deliver: matches a published change against the registrations (CodeAspect aspectsTouchedBy:packageOf:, and for a class's removal or new version every registered aspect naming the class, for a package's removal every one naming the package) and delivers it once to each dependent so found, from the most specific aspect it registered (update:with:from:, or the triple on its queue; CodeDependent says what a target receives). The owner's own change (SystemChange >> isMadeBy:) is not delivered to it and re-bases the registrations it touched to its seq. A removed target's registrations end once its removal was delivered: a method's with #methodRemoved, every one naming a class with #classRemoved, naming a package with #packageRemoved.
- The bounds (K.2): an owner holds at most its dependent's limit (2 000 for a workspace, 500 for a tab); beyond, the class with the most registrations of its parts (methods, definition, comment, protocols) is coarsened to the whole class — less precise: more notices, never fewer —, repeatedly, and then the oldest implicit registrations go first (the oldest of any kind when none is implicit), which a { #dropped. n. nil } notice tells the owner. A queue target holds at most its capacity of undelivered notices — a workspace's noticeLimit, 100 —, beyond which it is told by one gap mark.
- unregister:for: drops one registration, release: every registration of an owner (a workspace's close, a tab's retirement: the registrations end with their workspace or tab), addGap: tells every dependent that changes went unannounced (the notifier's backstop), flushGaps puts every pending gap mark that now has room, registrationsOf: counts an owner's registrations by kind, and since slice WS-MV2 aspectsWithOwnersBeginning: answers the aspects the owners of a prefix hold, with those owners (the browser's marks).

I also know the packages' names — those the image was built from (Smalltalk packages) and those PackageManager defined or removed since, which its records announce (notePackagesOf:) —, so that packageOfMethod: names an extension method's package (*Package or *Package-protocol: the longest name that fits) without asking PackageManager, whose turns ask the notifier (lastChangeEpochOf:side:selector:) and would wait on it. Since slice WS-K46 (WS-SL1c's finding: a test that forged a #packageDefined under a fresh name each seed piled names up, and every lookup walked them all) a package's record reaches me only from PackageManager's own turn — SystemChangeNotifier class >> notify: refuses one any other process notifies —, so that I keep the names of the packages the registry holds and no other; and packageOfCategory: looks a category's candidates up — the text after the star, then each prefix of it that ends before a hyphen, longest first —, never walking every name I know."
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
	"The dependents' keys holding registrations — their owners, a view's with the view —, sorted."
	^ entries keys asArray sorted
]

{ #category : #registering }
CodeRegistry >> register: anAspect for: aDependent base: aSeqOrNil implicit: aBoolean ring: someChanges latest: aLatestSeq [
	"Register aDependent (a CodeDependent, or a target standing for itself) with anAspect from the base aSeqOrNil — aLatestSeq, the seq published last, when nil —, someChanges being the notifier's ring in seq order (the class comment)."
	| dependent var entry base |
	(anAspect isKindOf: CodeAspect) ifFalse: [ ^ self ].
	dependent := CodeDependent on: aDependent.
	entry := entries at: dependent key ifAbsent: [ nil ].
	entry isNil
		ifTrue: [
			entry := CodeRegistryEntry on: dependent.
			entries at: dependent key put: entry ]
		ifFalse: [ entry retarget: dependent ].
	base := (aSeqOrNil isInteger and: [ aSeqOrNil >= 0 ]) ifTrue: [ aSeqOrNil min: aLatestSeq ] ifFalse: [ aLatestSeq ].
	(entry covers: anAspect) ifTrue: [ ^ self ].
	stamp := stamp + 1.
	entry register: anAspect base: base implicit: aBoolean == true stamp: stamp.
	self index: anAspect owner: entry key.
	self deliverAtOnce: entry aspect: anAspect base: base ring: someChanges.
	self bound: entry
]

{ #category : #registering }
CodeRegistry >> unregister: anAspect for: aDependentOrOwner [
	"Drop the registration of anAspect that aDependentOrOwner holds — that dependent's, a view's alone (the review of slice WS-MV1, m4: one view's removeDependent: never drops another's) —, if any."
	| key entry |
	key := CodeDependent keyOf: aDependentOrOwner.
	entry := entries at: key ifAbsent: [ ^ self ].
	(entry includes: anAspect) ifFalse: [ ^ self ].
	entry remove: anAspect.
	self unindex: anAspect owner: key.
	entry size = 0 ifTrue: [ entries removeKey: key ]
]

{ #category : #registering }
CodeRegistry >> release: aDependentOrOwner [
	"Drop the registrations of aDependentOrOwner: a dependent with a view, that view's; an owner word or a dependent without one, every view's of the owner — its workspace closed, its tab retired (K.2)."
	((aDependentOrOwner isKindOf: CodeDependent) and: [ aDependentOrOwner view notNil ])
		ifTrue: [ ^ self releaseKey: aDependentOrOwner key ].
	(self entriesOf: (CodeDependent ownerWordOf: aDependentOrOwner)) do: [ :each | self releaseKey: each key ]
]

{ #category : #registering }
CodeRegistry >> releaseKey: aKey [
	"Drop every registration of the dependent aKey names."
	| entry |
	entry := entries removeKey: aKey ifAbsent: [ ^ self ].
	entry aspects do: [ :each | self unindex: each owner: aKey ]
]

{ #category : #registering }
CodeRegistry >> entriesOf: anOwnerWord [
	"The entries of every view of anOwnerWord's."
	^ entries values select: [ :each | each owner = anOwnerWord ]
]

{ #category : #registering }
CodeRegistry >> entriesNamedBy: aDependentOrOwner [
	"A dependent with a view: its entry; an owner word or a dependent without one: every view's of the owner."
	((aDependentOrOwner isKindOf: CodeDependent) and: [ aDependentOrOwner view notNil ])
		ifTrue: [ ^ (entries at: aDependentOrOwner key ifAbsent: [ nil ]) ifNil: [ #() ] ifNotNil: [ :entry | { entry } ] ].
	^ self entriesOf: (CodeDependent ownerWordOf: aDependentOrOwner)
]

{ #category : #registering }
CodeRegistry >> registrationsOf: aDependentOrOwner [
	"An owner's registrations counted by kind: a read-only Array of read-only { kind. count } pairs in CodeAspect kinds' order, the kinds it holds alone."
	| named counts |
	named := self entriesNamedBy: aDependentOrOwner.
	named isEmpty ifTrue: [ ^ (Array new: 0) asReadOnlyCopy ].
	counts := OrderedCollection new.
	CodeAspect kinds do: [ :kind | | count |
		count := named inject: 0 into: [ :sum :entry | sum + (entry aspects select: [ :each | each kind == kind ]) size ].
		count > 0 ifTrue: [ counts add: { kind. count } asReadOnlyCopy ] ].
	^ counts asArray asReadOnlyCopy
]

{ #category : #registering }
CodeRegistry >> registrationOf: anAspect for: aDependentOrOwner [
	"{ base. implicit } of the registration, as a read-only Array, or nil (the tests read it)."
	| entry info |
	entry := entries at: (CodeDependent keyOf: aDependentOrOwner) ifAbsent: [ ^ nil ].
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
	"deliver:light: with the record itself."
	^ self deliver: aSystemChange light: aSystemChange
]

{ #category : #delivering }
CodeRegistry >> deliver: aSystemChange light: aLightChange [
	"A published change: delivered — its light copy, aLightChange, which holds no code object (SystemChange >> lightened:) — once to every dependent of an aspect it touches, but its maker, whose registrations it re-bases; then the registrations of a removed target end (the class comment). Of a class's change in place, whoever listens to one of the methods that came along is told of each of these by itself, beside the class: they show it or have read it."
	| touched found order |
	entries isEmpty ifTrue: [ ^ self ].
	touched := self aspectsTouchedBy: aSystemChange.
	found := Dictionary new.
	order := OrderedCollection new.
	touched do: [ :aspect |
		(self isAlong: aspect with: aSystemChange) ifFalse: [
			(index at: aspect ifAbsent: [ #() ]) do: [ :key |
				(found includesKey: key) ifFalse: [
					found at: key put: aspect.
					order add: key ] ] ] ].
	order do: [ :key | | entry |
		entry := entries at: key ifAbsent: [ nil ].
		entry isNil ifFalse: [
			(aSystemChange isMadeBy: entry owner)
				ifTrue: [ entry rebase: touched to: aSystemChange seq ]
				ifFalse: [ (entry deliver: aLightChange aspect: (found at: key)) ifFalse: [ self releaseKey: key ] ] ] ].
	touched do: [ :aspect |
		(self isAlong: aspect with: aSystemChange) ifTrue: [
			(index at: aspect ifAbsent: [ #() ]) copy do: [ :key |
				(entries at: key ifAbsent: [ nil ]) ifNotNil: [ :entry |
					(aSystemChange isMadeBy: entry owner)
						ifTrue: [ entry rebase: { aspect } to: aSystemChange seq ]
						ifFalse: [ (entry deliver: (aLightChange asChangeOf: aspect) aspect: aspect) ifFalse: [ self releaseKey: key ] ] ] ] ] ].
	self endRegistrationsRemovedBy: aSystemChange
]

{ #category : #delivering }
CodeRegistry >> isAlong: anAspect with: aSystemChange [
	"Whether anAspect is a method that came along with aSystemChange, a class's change in place."
	^ aSystemChange kind == #classChanged and: [ anAspect kind == #method ]
]

{ #category : #delivering }
CodeRegistry >> aspectsTouchedBy: aSystemChange [
	"The aspects aSystemChange touches (CodeAspect aspectsTouchedBy:packageOf:) and, for a class's removal or new version, every registered aspect naming the class, for a package's removal every one naming the package."
	| touched name |
	touched := (CodeAspect aspectsTouchedBy: aSystemChange packageOf: [ :category | self packageOfCategory: category ]) asOrderedCollection.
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
	aSystemChange touched isNil ifFalse: [ ^ aSystemChange touched includes: anAspect ].
	^ (CodeAspect aspectsTouchedBy: aSystemChange packageOf: [ :category | self packageOfCategory: category ]) includes: anAspect
]

{ #category : #delivering }
CodeRegistry >> deliverAtOnce: anEntry aspect: anAspect base: aBase ring: someChanges [
	"A registration from aBase: the latest change of anAspect in the ring after aBase that its owner did not make is delivered at once; a base older than the ring gets a gap mark at once."
	someChanges isEmpty ifTrue: [ ^ self ].
	aBase < (someChanges first seq - 1) ifTrue: [ ^ anEntry gap: 1 ].
	someChanges reverseDo: [ :each |
		each seq <= aBase ifTrue: [ ^ self ].
		((each isMadeBy: anEntry owner) not and: [ self change: each touches: anAspect ]) ifTrue: [
			(anEntry deliver: (each asChangeOf: anAspect) aspect: anAspect) ifFalse: [ self releaseKey: anEntry key ].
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
		(index at: aspect ifAbsent: [ #() ]) copy do: [ :key | self unregisterKey: key aspect: aspect ] ]
]

{ #category : #delivering }
CodeRegistry >> unregisterKey: aKey aspect: anAspect [
	"Drop the registration of anAspect the dependent aKey names holds."
	| entry |
	entry := entries at: aKey ifAbsent: [ ^ self ].
	entry remove: anAspect.
	self unindex: anAspect owner: aKey.
	entry size = 0 ifTrue: [ entries removeKey: aKey ]
]

{ #category : #delivering }
CodeRegistry >> addGap: anInteger [
	"Tell every dependent that anInteger changes went unannounced, by a gap mark (the notifier's backstop)."
	anInteger > 0 ifFalse: [ ^ self ].
	entries keys do: [ :key | | entry |
		entry := entries at: key ifAbsent: [ nil ].
		(entry notNil and: [ (entry gap: anInteger) not ]) ifTrue: [ self releaseKey: key ] ]
]

{ #category : #delivering }
CodeRegistry >> flushGaps [
	"Put every queue target's pending gap mark that now has room (SystemChangeNotifier flush)."
	entries do: [ :each | each putGap ]
]

{ #category : #bounds }
CodeRegistry >> bound: anEntry [
	"Keep anEntry's owner — all its views' registrations together — within its dependent's limit (K.2's bounds): coarsen the class with the most registrations of its parts in anEntry, then in the owner's other views, while that frees any; then drop the oldest implicit registrations of the owner's — the oldest of any kind when none is — and tell each view how many of its own went."
	| views dropped |
	views := self entriesOf: anEntry owner.
	(self sizeOf: views) <= anEntry limit ifTrue: [ ^ self ].
	[ (self sizeOf: views) > anEntry limit and: [ (self coarsenIn: anEntry) or: [ views anySatisfy: [ :each | each ~~ anEntry and: [ self coarsenIn: each ] ] ] ] ] whileTrue.
	dropped := Dictionary new.
	[ (self sizeOf: views) > anEntry limit ] whileTrue: [ | victim oldest |
		victim := self oldestIn: views.
		oldest := victim oldest.
		victim remove: oldest.
		self unindex: oldest owner: victim key.
		dropped at: victim key put: (dropped at: victim key ifAbsent: [ 0 ]) + 1 ].
	dropped keysAndValuesDo: [ :key :count | | victim |
		victim := entries at: key ifAbsent: [ nil ].
		victim isNil ifFalse: [
			victim size = 0 ifTrue: [ entries removeKey: key ].
			(victim tellDropped: count) ifFalse: [ self releaseKey: key ] ] ]
]

{ #category : #bounds }
CodeRegistry >> sizeOf: someEntries [
	^ someEntries inject: 0 into: [ :sum :each | sum + each size ]
]

{ #category : #bounds }
CodeRegistry >> oldestIn: someEntries [
	"The entry among someEntries whose registration goes first: the one holding the oldest implicit registration, else the oldest of all."
	| var best var bestImplicit |
	best := nil.
	bestImplicit := nil.
	someEntries do: [ :each | | var info |
		each size > 0 ifTrue: [
			info := each registrationOf: each oldest.
			(info at: 2)
				ifTrue: [ (bestImplicit isNil or: [ (info at: 3) < ((bestImplicit registrationOf: bestImplicit oldest) at: 3) ]) ifTrue: [ bestImplicit := each ] ]
				ifFalse: [ (best isNil or: [ (info at: 3) < ((best registrationOf: best oldest) at: 3) ]) ifTrue: [ best := each ] ] ] ].
	^ bestImplicit ifNil: [ best ]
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
	parts do: [ :each | self unindex: each owner: anEntry key ].
	self index: whole owner: anEntry key.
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
	"The packages' names I know (the class comment), a Set of Strings, read from Smalltalk packages at first use; Strings, so that a category's candidates are looked up without making a Symbol of each (packageOfCategory:)."
	packageNames == nil ifTrue: [
		packageNames := Set new.
		Smalltalk packages do: [ :each | packageNames add: each name asString ] ].
	^ packageNames
]

{ #category : #packages }
CodeRegistry >> notePackagesOf: aSystemChange [
	"Keep the packages' names current: a #packageDefined adds its package, a #packageRemoved drops it. Since slice WS-K46 such a record reaches the notifier's turn only from PackageManager's (SystemChangeNotifier class >> notify:), so that a name is kept for a package the registry holds alone and a forged record adds none; a record sent to the service past its class side names whatever its sender writes into it — the stated limit of the administrator's decision D149 (ADR-035's notes of slice WS-MV6, what stays)."
	| kind name |
	kind := aSystemChange kind.
	(kind == #packageDefined or: [ kind == #packageRemoved ]) ifFalse: [ ^ self ].
	name := aSystemChange className.
	(name ~~ nil and: [ SystemChange isPlainText: name ]) ifFalse: [ ^ self ].
	kind == #packageDefined
		ifTrue: [ self packageNames add: name asString ]
		ifFalse: [ self packageNames remove: name asString ifAbsent: [ nil ] ]
]

{ #category : #packages }
CodeRegistry >> packageOfCategory: aCategoryOrNil [
	"The package an extension category names — *Package or *Package-protocol, the longest name I know that fits —, or nil. Since slice WS-K46 found by a lookup of its candidates alone, longest first — the text after the star, then each prefix of it that ends before a hyphen (knowsPackageNamed:) —, as many as the category has hyphens and one more, never a walk over every name I know."
	| text |
	aCategoryOrNil == nil ifTrue: [ ^ nil ].
	text := aCategoryOrNil asString.
	(text notEmpty and: [ text first = $* ]) ifFalse: [ ^ nil ].
	text size to: 2 by: -1 do: [ :end |
		(end = text size or: [ (text at: end + 1) = $- ]) ifTrue: [
			| candidate |
			candidate := text copyFrom: 2 to: end.
			(self knowsPackageNamed: candidate) ifTrue: [ ^ candidate asSymbol ] ] ].
	^ nil
]

{ #category : #packages }
CodeRegistry >> knowsPackageNamed: aString [
	"Whether aString names a package I know (packageNames): one candidate's lookup (packageOfCategory:)."
	^ self packageNames includes: aString
]

{ #category : #packages }
CodeRegistry >> packageOfMethod: aCompiledMethodOrNil [
	"The package of a method, the one whose file holds it: its extension category's, else its class's (ADR-035 B.5's rule); nil for nil."
	| class |
	aCompiledMethodOrNil isNil ifTrue: [ ^ nil ].
	(self packageOfCategory: aCompiledMethodOrNil category) ifNotNil: [ :package | ^ package ].
	class := aCompiledMethodOrNil methodClass.
	class isNil ifTrue: [ ^ nil ].
	^ (Behavior packageOf: class) ifNotNil: [ :each | each asSymbol ]
]

{ #category : #packages }
CodeRegistry >> packageOfChange: aSystemChange [
	"The package aSystemChange concerns, as the published record names it (SystemChange >> package): an installed method's extension package, a removed one's, else what its maker named."
	aSystemChange isMethodChange ifFalse: [ ^ aSystemChange package ].
	(self packageOfCategory: (aSystemChange method isNil
			ifTrue: [ aSystemChange previousCategory ]
			ifFalse: [ CodeAspect categoryOf: aSystemChange method ]))
		ifNotNil: [ :package | ^ package ].
	^ aSystemChange package
]

{ #category : #printing }
CodeRegistry >> printOn: aStream [
	aStream nextPutAll: 'a CodeRegistry('; print: self size; nextPutAll: ' registrations of '; print: entries size; nextPutAll: ' owners)'
]
