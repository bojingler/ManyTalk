"I am the account a voter keeps of what its store holds, by storage class and by home, and what it admits an entry by as leader (TESSERA §2.4, 'Admission is budgeted in bytes and work': per-home and per-group storage quotas, normal high-water marks, separate reserves, 'Accounting must include concurrent work across homes in the group'; §1.1.2 'Size'; Appendix A, Group storage quota, Normal admission, Reserves, Per-home quota; TM6's slice 6i2). A voter is its group's one writer as leader, so what I count is every home's of the group, an entry not yet committed with the rest.

A home takes two things of a store. Its log (logOf:) is the bytes of its normal entries after the store's base. What it holds (holdingsOf:) is what its next checkpoint copy can take: the copy the store has of it, what its entries after that copy's cut can add (TesseraProfile copyGrowthOf:size:), and its outbox, the backlog its replica reported and the charge it reserved (TesseraOutboxAccount bytesOf:). A copy can grow by more than the entries that make it grow — a small sale's entry of 199 bytes adds 508, and a result is in a copy twice —, so the entries' bytes alone would let a group fill until no next copy fits, and nothing would come free again. What I count is an upper bound but for a few bytes of each closed session a home still holds, which no entry's bytes show: the baseline an inclusion record gives its closure, and the runs a range's closure is split into by the sessions closed one by one. A home within its quota leaves a fortieth of Q for them (TesseraProfile homeShareOf:).

An entry is admitted (admits:home:size:) when the store's quota Q holds it and, by its class: a normal entry that can make its home larger — a completion, a recorded rejection, a home's creation, an installation — while the home's log and holdings, with it, stay within the per-home quota (TesseraProfile homeShareOf:); a normal entry that cannot — an observation, a NoOp — while the home's log alone does, so that a home its state has filled is still read; both while every home's logs and holdings, with it, stay within the normal high-water mark, 70% of Q; a reclamation or a readiness entry within its class's share of Q, for the group. So one home's entries never spend its neighbours' quota, normal admission never spends a reserve, and the 15% for recovery and checkpoint staging stays free for a new copy beside the one it replaces: the copies fit, and a log that was blocked can be compacted.

Where an entry was refused, room comes from checkpoints: a new copy shows what its home holds after retirement, and the store drops its log through the oldest copy among its homes', a quiet home's too, which would cut none by itself. So a home whose entry was refused asks for room, and I name the homes whose copy is older than the last entry that is work, of any home, neither a checkpoint's nor a tick (homesBehindAt:after:): each cuts a checkpoint once the delay has passed, and no other round begins before.

I count as entries are appended, and again from the store's entries where its base, or the term of the entry counted through, has changed — a compaction, a snapshot taken, a truncated suffix —, and one home's growth again where the store took a later copy of it (count)."
Class {
	#name : #TesseraStorageAccount,
	#superclass : #IdentityObject,
	#instVars : [ 'store', 'outbox', 'classBytes', 'logs', 'growth', 'copies', 'countedBase', 'countedThrough', 'countedTerm', 'lastWork', 'roomDueAt' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraStorageAccount class >> on: aStore outbox: anOutboxAccount [
	^ self new setStore: aStore outbox: anOutboxAccount
]

{ #category : #counting }
TesseraStorageAccount >> add: anEntry [
	| class size |
	class := TesseraProfile storageClassOf: anEntry type.
	size := anEntry payload size.
	classBytes at: class put: (classBytes at: class ifAbsent: [ 0 ]) + size.
	class = #normal ifTrue: [ logs at: anEntry home put: (logs at: anEntry home ifAbsent: [ 0 ]) + size ].
	(#(#checkpointControl #tick) includes: anEntry type) ifFalse: [ lastWork := anEntry index ].
	anEntry index > (copies at: anEntry home ifAbsent: [ #(0 0) ]) first ifTrue: [ self addGrowth: anEntry ]
]

{ #category : #counting }
TesseraStorageAccount >> addGrowth: anEntry [
	growth at: anEntry home put: (growth at: anEntry home ifAbsent: [ 0 ]) + (TesseraProfile copyGrowthOf: anEntry type size: anEntry payload size)
]

{ #category : #accounting }
TesseraStorageAccount >> admits: aType home: aHome size: aCount [
	"Whether the store has room for an entry of type aType and of aCount bytes of aHome's: within its quota; a normal one within its home's quota and the group's normal high-water mark, a reclamation or readiness one within its class's share (my class comment)."
	| class added log grown |
	store used + aCount <= store quota ifFalse: [ ^ false ].
	class := TesseraProfile storageClassOf: aType.
	class = #normal ifFalse: [ ^ (self bytesOfClass: class) + aCount <= (TesseraProfile storageShareOf: class quota: store quota) ].
	self count.
	added := TesseraProfile copyGrowthOf: aType size: aCount.
	log := (self logOf: aHome) + aCount.
	grown := added > 0 ifTrue: [ (self holdingsOf: aHome) + added ] ifFalse: [ 0 ].
	log + grown <= (TesseraProfile homeShareOf: store quota) ifFalse: [ ^ false ].
	^ self total + aCount + added <= (TesseraProfile storageShareOf: #normal quota: store quota)
]

{ #category : #accounting }
TesseraStorageAccount >> bytesOfClass: aClass [
	"The bytes of the entries of storage class aClass that the store holds after its base (§2.4)."
	self count.
	^ classBytes at: aClass ifAbsent: [ 0 ]
]

{ #category : #counting }
TesseraStorageAccount >> count [
	"Bring me up to the store's last entry: the entries appended since are added; where the store's base has moved (a compaction, a snapshot taken), its log has become shorter, the entry counted through has another term than counted (a truncated suffix written again), or a copy is gone, everything after the base is counted again; where the store holds another copy of a home than I counted from, that home's growth is counted again after the copy's cut. Raft's log matching makes the index and the term of the entry counted through name the whole prefix."
	| last held |
	last := store lastIndex.
	held := store copySizes.
	(countedBase ~= store base or: [ last < countedThrough or: [ held size < copies size or: [ countedThrough > countedBase and: [ (store termAt: countedThrough) ~= countedTerm ] ] ] ])
		ifTrue: [ self forget ].
	held do: [ :copy |
		(copies at: copy first ifAbsent: [ #(0 0) ]) first = (copy at: 2) ifFalse: [
			copies at: copy first put: { copy at: 2. copy last }.
			self countGrowthOf: copy first after: (copy at: 2) ] ].
	countedThrough < last ifFalse: [ ^ self ].
	(store entriesFrom: countedThrough + 1) do: [ :each | self add: each ].
	countedThrough := last.
	countedTerm := store termAt: last
]

{ #category : #counting }
TesseraStorageAccount >> countGrowthOf: aHome after: aCut [
	"The store took a copy of aHome as of cut aCut: what the home's entries can add to its next copy begins after it."
	growth at: aHome put: 0.
	(aCut max: countedBase) < countedThrough ifFalse: [ ^ self ].
	(store entriesFrom: (aCut max: countedBase) + 1) do: [ :each |
		(each home = aHome and: [ each index <= countedThrough ]) ifTrue: [ self addGrowth: each ] ]
]

{ #category : #counting }
TesseraStorageAccount >> forget [
	"Nothing after the store's base is counted yet; each home's growth begins after the cut of the copy the store holds of it now."
	classBytes := Dictionary new.
	logs := Dictionary new.
	growth := Dictionary new.
	copies := Dictionary new.
	store copySizes do: [ :copy | copies at: copy first put: { copy at: 2. copy last } ].
	lastWork := 0.
	countedBase := store base.
	countedThrough := countedBase.
	countedTerm := nil
]

{ #category : #accounting }
TesseraStorageAccount >> holdingsOf: aHome [
	"What aHome's next checkpoint copy can take, as counted (count): the copy the store has of it, what its entries after the copy's cut can add, and its outbox. The backlog a copy holds already counts twice until it is compacted, which refuses more and never less."
	^ (copies at: aHome ifAbsent: [ #(0 0) ]) last + (growth at: aHome ifAbsent: [ 0 ]) + (outbox bytesOf: aHome)
]

{ #category : #accounting }
TesseraStorageAccount >> homes [
	"The homes that take something of the store, as counted (count), in ascending order."
	| found |
	found := Set new.
	copies keysDo: [ :each | found add: each ].
	logs keysDo: [ :each | found add: each ].
	growth keysDo: [ :each | found add: each ].
	^ found asArray sorted: [ :a :b | a <= b ]
]

{ #category : #accounting }
TesseraStorageAccount >> logOf: aHome [
	"The bytes of aHome's normal entries after the store's base, as counted (count)."
	^ logs at: aHome ifAbsent: [ 0 ]
]

{ #category : #accounting }
TesseraStorageAccount >> report [
	"{ home. log. copy. holdings } of each home that takes something of the store, in ascending order, read-only: the bytes of its log, of the copy the store has of it (0 where it has none) and of what its next copy can take, of which its log and its holdings are its use of its quota, for a run's report."
	self count.
	^ (self homes collect: [ :each | { each. self logOf: each. (copies at: each ifAbsent: [ #(0 0) ]) last. self holdingsOf: each } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #initialization }
TesseraStorageAccount >> setStore: aStore outbox: anOutboxAccount [
	store := aStore.
	outbox := anOutboxAccount.
	roomDueAt := 0.
	self forget
]

{ #category : #accounting }
TesseraStorageAccount >> total [
	"Every home's log and holdings, in bytes, as counted (count): what the normal high-water mark bounds."
	^ self homes inject: 0 into: [ :sum :each | sum + (self logOf: each) + (self holdingsOf: each) ]
]

{ #category : #room }
TesseraStorageAccount >> homesBehindAt: aTime after: aDelay [
	"A home asks for room at aTime: the homes whose copy a checkpoint would replace with gain, in ascending order, to be woken for one after aDelay — those whose copy was cut before the last entry after the store's base that is work, of whichever home, neither a checkpoint's (a CPT or an INC) nor a tick: the store drops its log only through every home's copy, and a home's own later entries, a retirement's too, show in its next copy alone. None while the round an earlier request began is not yet due, so that a full store has its homes checkpoint once in aDelay at most."
	| behind |
	roomDueAt > aTime ifTrue: [ ^ #() ].
	self count.
	behind := self homes select: [ :each | (copies at: each ifAbsent: [ #(0 0) ]) first < lastWork ].
	behind isEmpty ifFalse: [ roomDueAt := aTime + aDelay ].
	^ behind
]
