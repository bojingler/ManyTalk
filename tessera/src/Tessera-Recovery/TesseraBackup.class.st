"I am a backup of one group (TESSERA §6.4.3, step 3; §6.5.5, 'Artifacts that outlive their group'; TM9's slice 9b): my description (TesseraBackupRecord), a copy of each home, its checkpoint's content, { home. cut. content }, in the description's order, and the entries of the group's log from the least cut on through my position, each the canonical bytes of its fields. A replica makes me from what its voter's store holds verified, through an index that it knows to be committed (of:through:...), and signs one word about me, my description's digest (TesseraBackupRecord wordBy:key:epoch:suite:), on which the identity authority registers me.

Whoever is handed my parts takes none of them on trust: with:copies:entries: compares each with the description, and checkRegistration:fences:... the description with the authority's registration, the only word about me that counts by then. copiesAtMyEndFor: replays my entries on my copies, so that every machine which installs me begins with the same bytes, the state of each home at my position; install:in:by: puts those into the empty store of a new voter, whose log begins after my position.

I am a value, read-only at every level."
Class {
	#name : #TesseraBackup,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #description, #copies, #entries ],
	#equalityKey : [ #description, #copies, #entries ],
	#category : 'Tessera-Recovery'
}

{ #category : #'instance creation' }
TesseraBackup class >> of: aStore through: anIndex deployment: aDeployment lineage: aLineage group: aGroup timeline: aTimeline suite: aSuiteNumber [
	"A backup of what aStore, a voter's (TesseraFileStore, TesseraMemoryStore), holds through anIndex, which its replica knows to be committed: every checkpoint and entry verified as it is read. TesseraStoreRefused where a home of the group has no checkpoint yet, or one cut after anIndex, and where the log does not reach anIndex."
	^ self of: aStore through: anIndex making: #() deployment: aDeployment lineage: aLineage group: aGroup timeline: aTimeline suite: aSuiteNumber
]

{ #category : #'instance creation' }
TesseraBackup class >> of: aStore through: anIndex making: someConfigurations deployment: aDeployment lineage: aLineage group: aGroup timeline: aTimeline suite: aSuiteNumber [
	"of:through:deployment:lineage:group:timeline:suite:, with a copy made here of each home among someConfigurations of which the store has no checkpoint and all entries (copyOf:in:through:): a home that was opened and never used gets no checkpoint, and must not keep its group from having a backup."
	| homes var held base start rows bytes follow var end |
	homes := aStore homes asArray.
	homes isEmpty ifTrue: [ ^ TesseraStoreRefused new signal: 'the store was not told its group''s homes' ].
	held := aStore snapshotCopies.
	someConfigurations do: [ :each |
		(self copyOf: each in: aStore through: anIndex) ifNotNil: [ :made | held := held asArray copyWith: made ] ].
	held := held asArray sorted: [ :a :b | a first <= b first ].
	homes do: [ :home |
		(held anySatisfy: [ :copy | copy first = home and: [ (copy at: 2) <= anIndex ] ]) ifFalse: [
			^ TesseraStoreRefused new signal: 'home ' , home printString , ' has no checkpoint yet that goes no further than the backup' ] ].
	anIndex <= aStore lastIndex ifFalse: [ ^ TesseraStoreRefused new signal: 'the log does not reach entry ' , anIndex printString ].
	base := aStore snapshotCut.
	rows := (held collect: [ :copy | { copy first. aTimeline. copy at: 2. (TesseraTce decode: copy last) at: 5. TesseraSha384 digestOf: copy last } ]) asArray.
	start := { base. aStore termAt: base }.
	follow := self followingFrom: start.
	end := start.
	bytes := ((base + 1 to: anIndex) collect: [ :i | | entry |
		entry := aStore entryAt: i.
		end := follow value: entry.
		TesseraTce encode: entry fields ]) asArray.
	^ self
		of: (TesseraBackupRecord
			suite: aSuiteNumber
			profile: TesseraProfile channelProfile
			deployment: aDeployment
			lineage: aLineage
			group: aGroup
			base: start
			position: end
			homes: rows
			entriesDigest: (self digestOfEntries: bytes))
		copies: (held collect: [ :copy | { copy first. copy at: 2. copy last } ]) asArray
		entries: bytes
]

{ #category : #'instance creation' }
TesseraBackup class >> copyOf: aConfiguration in: aStore through: anIndex [
	"{ home. cut. C. content } of a home of which aStore holds no checkpoint, made by applying its entries through anIndex as a replica does, from the first on: the bytes that a checkpoint cut at the last of them would have. nil where the store has a checkpoint of the home or does not hold all its entries (TesseraFileStore startOf:), since such a home has lost its state, and where there is none."
	| home start entries replica content |
	home := aConfiguration home.
	start := aStore startOf: home.
	start isNil ifTrue: [ ^ nil ].
	entries := OrderedCollection new.
	start + 1 to: (anIndex min: aStore lastIndex) do: [ :i | | entry |
		entry := aStore entryAt: i.
		entry home = home ifTrue: [ entries add: entry ] ].
	entries isEmpty ifTrue: [ ^ nil ].
	replica := TesseraHome newActorBehaviour: { aConfiguration. TesseraBackupLog copies: #() entries: entries asArray position: anIndex }.
	replica applyThrough: anIndex.
	content := replica checkpointBytes.
	((TesseraTce decode: content) at: 3) = entries last index ifFalse: [
		^ TesseraTrustRefused new signal: 'an entry of home ' , home printString , ' does not apply' ].
	^ { home. entries last index. (TesseraSha384 digestOf: content) copyFrom: 1 to: 16. content } asReadOnlyCopy
]

{ #category : #'instance creation' }
TesseraBackup class >> with: aDescription copies: someCopies entries: someEntries [
	"The backup of these parts, each of which is what aDescription says: the copies in its order, each with its digest, its cut and its revision, and the entries without a gap from its base to its position, of one log, intact, in terms that never fall; TesseraTrustRefused otherwise."
	self checkEntries: someEntries of: aDescription.
	^ self of: aDescription copies: someCopies entries: someEntries
]

{ #category : #private }
TesseraBackup class >> of: aDescription copies: someCopies entries: someEntries [
	"someEntries were looked at already."
	self checkCopies: someCopies of: aDescription.
	^ self basicNew
		setDescription: aDescription
			copies: (someCopies collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy
			entries: someEntries asArray asReadOnlyCopy;
		complete
]

{ #category : #checking }
TesseraBackup class >> checkCopies: someCopies of: aDescription [
	| rows |
	rows := aDescription homes.
	someCopies size = rows size ifFalse: [ ^ self refuse: 'it has another number of copies' ].
	rows with: someCopies do: [ :row :copy | | content |
		(copy first = row first and: [ (copy at: 2) = (row at: 3) and: [ (TesseraSha384 digestOf: copy last) = (row at: 5) ] ]) ifFalse: [
			^ self refuse: 'its copy of home ' , row first printString , ' is another' ].
		content := TesseraTce decode: copy last.
		(content first = 71 and: [ (content at: 2) = row first and: [ (content at: 3) = (row at: 3) and: [ (content at: 5) = (row at: 4) ] ] ]) ifFalse: [
			^ self refuse: 'its copy of home ' , row first printString , ' is of another cut or revision' ] ]
]

{ #category : #checking }
TesseraBackup class >> checkEntries: someEntries of: aDescription [
	| follow var end |
	(self digestOfEntries: someEntries) = aDescription entriesDigest ifFalse: [ ^ self refuse: 'its entries are others' ].
	end := aDescription base.
	follow := self followingFrom: end.
	someEntries do: [ :each | end := follow value: (self entryFrom: each) ].
	end = aDescription position ifFalse: [ ^ self refuse: 'its entries do not end at its position' ]
]

{ #category : #checking }
TesseraBackup class >> followingFrom: aPosition [
	"A block to be given the entries after aPosition in turn: it answers the position [index, term] of each, and refuses one that is none (nil: damaged, TesseraLogEntry fromFields:), out of order, of a term below the one before, or of another log than the first."
	| var index var term var log |
	index := aPosition first.
	term := aPosition last.
	log := nil.
	^ [ :entry |
		index := index + 1.
		(entry notNil and: [ entry index = index and: [ entry term >= term and: [ log isNil or: [ entry group = log ] ] ] ]) ifFalse: [
			self refuse: 'its entry ' , index printString , ' is damaged, of another log or out of order' ].
		log := entry group.
		term := entry term.
		{ index. term } ]
]

{ #category : #checking }
TesseraBackup class >> digestOfEntries: someEntries [
	"H(TCE(entries)), someEntries an array of byte strings. A group's log is large, so that its canonical bytes are joined in one copy: an encoder's buffer, which doubles as it fills, takes several times as much."
	| parts head |
	parts := OrderedCollection new.
	head := [ :major :count | | writer |
		writer := TesseraByteWriter new.
		TesseraTce putHead: major count: count on: writer.
		parts add: writer contents ].
	head value: 4 value: someEntries size.
	someEntries do: [ :each |
		head value: 2 value: each size.
		parts add: each ].
	^ TesseraSha384 digestOf: (TesseraByteWriter join: parts)
]

{ #category : #checking }
TesseraBackup class >> entryFrom: someBytes [
	"The entry whose fields someBytes encode, or nil."
	^ [ TesseraLogEntry fromFields: (TesseraTce decode: someBytes) ] on: Error do: [ :e | e return: nil ]
]

{ #category : #checking }
TesseraBackup class >> refuse: aString [
	^ TesseraTrustRefused new signal: 'the backup is not the one described: ' , aString
]

{ #category : #accessing }
TesseraBackup >> description [
	^ description
]

{ #category : #accessing }
TesseraBackup >> copies [
	^ copies
]

{ #category : #accessing }
TesseraBackup >> entries [
	"The canonical bytes of each entry's fields."
	^ entries
]

{ #category : #registering }
TesseraBackup >> checkRegistration: signedRegistration fences: signedFences group: aGroup lineage: aLineage signer: aCredential floor: aFloor suite: aSuite [
	"Whether the identity authority gave me to group aGroup of recovery lineage aLineage to begin from, before I am installed; TesseraTrustRefused where it did not. Two statements, both asked for now and neither one that was kept: its registration of me (type 15), which names my lineage, group, position and digest, and its statement of the fences (type 4), by which my lineage is fenced and aLineage is not in service yet. A machine whose disk is empty holds no later one of the second kind, and would roll back a running group on an old one."
	| registration fences |
	registration := self statement: signedRegistration type: 15 lineage: aLineage signer: aCredential floor: aFloor suite: aSuite.
	(registration subject = { nil. nil. aGroup }
		and: [ registration body = { description lineage. description group. description position. description digest } ])
			ifFalse: [ ^ TesseraTrustRefused new signal: 'the authority registered another backup, or this one for another group' ].
	fences := self statement: signedFences type: 4 lineage: aLineage signer: aCredential floor: aFloor suite: aSuite.
	(fences body first anySatisfy: [ :each | each first = description lineage ]) ifFalse: [
		^ TesseraTrustRefused new signal: 'the lineage of this backup is not fenced' ].
	(fences body at: 2) = 0 ifFalse: [ ^ TesseraTrustRefused new signal: 'lineage ' , aLineage printString , ' is in service: no backup is installed any more' ]
]

{ #category : #registering }
TesseraBackup >> statement: someBytes type: aType lineage: aLineage signer: aCredential floor: aFloor suite: aSuite [
	| statement |
	statement := TesseraStatement fromSigned: someBytes.
	statement verifiedWith: aSuite signer: aCredential floor: aFloor roleKind: 2.
	(statement statementType = aType and: [ statement lineage = aLineage ]) ifFalse: [
		^ TesseraTrustRefused new signal: 'no statement of type ' , aType printString , ' in lineage ' , aLineage printString ].
	^ statement
]

{ #category : #restoring }
TesseraBackup >> copiesAtMyEndFor: someConfigurations [
	"{ home. cut. C. content } of each of my homes as of my position: its copy, with every entry after it applied as a replica applies it (§2.2). someConfigurations are the homes' (TesseraHomeConfiguration), which name their classes; the entries are applied under the name of the log they come from, which stands in the identifiers of their transitions. The same bytes come out wherever this is done, so that the new voters begin alike. TesseraTrustRefused where an entry does not apply: what a group committed always does."
	^ (copies collect: [ :copy | | configuration home content |
		configuration := someConfigurations detect: [ :each | each home = copy first ] ifNone: [ ^ TesseraTrustRefused new signal: 'home ' , copy first printString , ' of the backup has no configuration here' ].
		home := TesseraHome newActorBehaviour: { (entries isEmpty ifTrue: [ configuration ] ifFalse: [ configuration inGroup: (self class entryFrom: entries first) group ]). TesseraBackupLog of: self }.
		home applyThrough: description position first.
		content := home checkpointBytes.
		((TesseraTce decode: content) at: 3) = description position first ifFalse: [
			^ TesseraTrustRefused new signal: 'an entry of the backup does not apply to home ' , copy first printString ].
		{ copy first. description position first. (TesseraSha384 digestOf: content) copyFrom: 1 to: 16. content } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #restoring }
TesseraBackup >> install: someCopies in: aStore by: aWriter [
	"Begin the log of a new voter after my position with someCopies (copiesAtMyEndFor:), in aStore, whose attached writer is aWriter: its term my position's, so that the terms of its log go on rising, and no vote. Refused (TesseraStoreRefused) for a store that holds anything of a voter: an old one's state is never written over (§6.4.3, step 3), and a voter that lost its data is no new one. A process that ended within this goes on where it is called again; where it had come to its end, nothing is changed."
	| index term |
	index := description position first.
	term := description position last.
	(self isInstalled: someCopies in: aStore) ifTrue: [ ^ index ].
	(aStore base = 0
		and: [ aStore lastIndex = 0
		and: [ aStore isRestoring not
		and: [ aStore eligibility isNil
		and: [ aStore termAndVote last isNil
		and: [ #(0) , { term } includes: aStore termAndVote first ] ] ] ] ])
			ifFalse: [ ^ TesseraStoreRefused new signal: 'the store holds a voter''s state: no backup is installed over it' ].
	aStore termAndVote first = term ifFalse: [ aStore setTerm: term vote: nil by: aWriter ].
	aStore installSnapshot: someCopies cut: index term: term by: aWriter.
	^ index
]

{ #category : #restoring }
TesseraBackup >> isInstalled: someCopies in: aStore [
	"Whether aStore is as install:in:by: leaves it: a log that begins after my position and holds nothing, my position's term and no vote, no record of eligibility, which a voter writes once it has a lease, and exactly someCopies. An old voter's store may begin at the same position, and is none."
	| held |
	(aStore base = description position first and: [ aStore lastIndex = aStore base and: [ (aStore termAt: aStore base) = description position last ] ]) ifFalse: [ ^ false ].
	(aStore termAndVote asArray = { description position last. nil } and: [ aStore eligibility isNil and: [ aStore isRestoring not ] ]) ifFalse: [ ^ false ].
	held := aStore snapshotCopies.
	^ (held collect: [ :each | (each copyFrom: 1 to: 3) asArray ]) asArray = (someCopies collect: [ :each | (each copyFrom: 1 to: 3) asArray ]) asArray
]

{ #category : #initialization }
TesseraBackup >> setDescription: aDescription copies: someCopies entries: someEntries [
	description := aDescription.
	copies := someCopies.
	entries := someEntries
]
