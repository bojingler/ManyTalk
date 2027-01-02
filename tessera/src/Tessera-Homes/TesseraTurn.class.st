"I am what one evaluation of a home keeps beside the objects it changes, home-private and made afresh for each request or query, inside the transaction the turn abandons: the outbox instructions it enqueued (TesseraEnqueue), in order; the temporaries it froze (TESSERA §1.1.3: publishDeeplyImmutable, deeplyImmutableCopy), in order, each with a snapshot of its children as they were when it was frozen, which the commit compares; and the first violation it met — of §1.1.3's rules, or of its declarations (§1.2 rule 7: UndeclaredRead, CrossHomeTransaction) —, the REJ that the home records as it ends the turn there (endingWith:, TesseraHome deciding:in:), and the reason of a refusal (refusal). made holds the remote objects that the turn's code made, each with the OID that it took (TesseraNewObject; ADR-T01 B.4). My workKey is the key of the turn's work bound (a fresh IdentityObject, made before the transaction, which the home never hands out; Transaction stepLimit:key:during:, hood item H3, T47): with it the home pauses the bound while it does a primitive's work for the turn and charges the primitive's extra work by edition 18's R5.5 column (TesseraHome answerTo:in:). staging is what was staged for the turn's attempt (a TesseraStaging, or nil; TM5's slice 5b4); copies, the copies the turn reads of its staged members, by OID, made the first time it reaches one (TesseraStagedCodec; TesseraHome stagedRead:in:); foreign maps each copy to the OID of the object it copies, which the home's codec reads while the turn runs (TesseraObjectCodec foreign:); originals keeps what each copy held when it was made, which the commit compares, since a staged object is deeply immutable and a store into its copy breaks §1.1.3 (TesseraHome violationAtCommit:changed:). reads are the objects of the home's actor whose contents the evaluation read, as the evaluation ended, empty until then; tested are the published objects of the home whose flag the evaluation tested (§1.1.3's isDeeplyImmutable, and the tests publishDeeplyImmutable and deeplyImmutableCopy make), which the home answers from its table without reading them (TesseraHome isDeeplyImmutable:in:, noteTested:): the reads and tests of the dependency set, which the home completes with what the evaluation stored into (TESSERA v1.6 §1.3 L582: each published object of the turn's own home that it read, tested or stored into; TesseraHome dependenciesOf:written:; slice 5q)."
Class {
	#name : #TesseraTurn,
	#superclass : #IdentityObject,
	#classVars : [ 'dynamic Current := nil' ],
	#instVars : [ 'instructions', 'frozen', 'snapshots', 'violation', 'workKey', 'staging', 'copies', 'foreign', 'originals', 'reads', 'tested', 'made', 'firstSerial', 'ending', 'refusal', 'copiedBytes' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraTurn class >> new [
	^ self basicNew setUp
]

{ #category : #asking }
TesseraTurn class >> answering: aServiceBlock during: aBlock [
	"aBlock's value, the application's code of one evaluation; what it asks of its turn meanwhile (ask:) aServiceBlock answers. The way to the turn is a dynamic binding, bound in the evaluation's process while aBlock runs."
	^ Current value: aServiceBlock during: aBlock
]

{ #category : #asking }
TesseraTurn class >> ask: aQuestion [
	"What the turn whose code runs answers aQuestion — a TesseraStagedRead, a TesseraEnqueue, a TesseraImmutability, a TesseraNamedObject or a TesseraNewObject —, or what aQuestion answers where no turn runs (outsideTurn). The turn is asked by messages, and nothing is signalled, so that no handler of the application's code and no cleanup block of it comes between, and a rejection ends the turn before that code can react to its error (TESSERA §1.1.2, 'no handler in a turn catches the rejection'; §1.1.4)."
	^ Current
		ifNil: [ aQuestion outsideTurn ]
		ifNotNil: [ :service | service value: aQuestion ]
]

{ #category : #instructions }
TesseraTurn >> addInstruction: anInstruction [
	"Answer the instruction's ordinal, from 1."
	instructions add: anInstruction.
	^ instructions size
]

{ #category : #freezing }
TesseraTurn >> freeze: anObject snapshot: anArray [
	(snapshots includesKey: anObject) ifTrue: [ ^ anObject ].
	frozen add: anObject.
	snapshots at: anObject put: anArray.
	^ anObject
]

{ #category : #freezing }
TesseraTurn >> frozen [
	"The frozen temporaries, in the order frozen."
	^ frozen asArray
]

{ #category : #instructions }
TesseraTurn >> instructions [
	^ instructions asArray
]

{ #category : #freezing }
TesseraTurn >> isFrozen: anObject [
	^ snapshots includesKey: anObject
]

{ #category : #initialization }
TesseraTurn >> setUp [
	instructions := OrderedCollection new.
	frozen := OrderedCollection new.
	snapshots := IdentityDictionary new.
	violation := nil.
	workKey := nil.
	staging := nil.
	copies := nil.
	foreign := IdentityDictionary new.
	originals := IdentityDictionary new.
	reads := #().
	tested := OrderedCollection new.
	made := IdentityDictionary new.
	firstSerial := 1.
	ending := nil.
	refusal := nil
]

{ #category : #initialization }
TesseraTurn >> workKey: aKey firstSerial: anInteger [
	"The key of the work bound (workKey), and the next serial of the home's block as the turn begins, from which the OIDs that it takes are counted (serialsTakenAt:)."
	workKey := aKey.
	firstSerial := anInteger
]

{ #category : #making }
TesseraTurn >> serialsTakenAt: aSerial [
	"How many serials the turn's code has taken when aSerial is the block's next, those of a child transaction that was discarded among them."
	^ aSerial - firstSerial
]

{ #category : #violations }
TesseraTurn >> refusedFor: aReason [
	"The turn ends NotAdmitted for aReason, unless it already ends for another: a cleanup block that runs meanwhile changes nothing about it."
	refusal ifNil: [ refusal := aReason ]
]

{ #category : #violations }
TesseraTurn >> refusal [
	"The reason for which the turn ends NotAdmitted, or nil."
	^ refusal
]

{ #category : #violations }
TesseraTurn >> endingWith: aBlock [
	"aBlock leaves the turn's transaction with the record of a rejection, its argument, as TesseraTurnLeft (TesseraHome >> deciding:in:)."
	ending := aBlock
]

{ #category : #violations }
TesseraTurn >> leaveRejected [
	"Leave the turn's transaction with the record of my violation (endingWith:)."
	^ ending value: violation
]

{ #category : #making }
TesseraTurn >> made: anObject oid: anOid [
	"anObject, made in this turn, has anOid, an OID of the home (TesseraHome newObjectOf:in:)."
	made at: anObject put: anOid.
	^ anObject
]

{ #category : #making }
TesseraTurn >> oidOfMade: anObject [
	"The OID with which anObject was made in this turn, or nil."
	^ made at: anObject ifAbsent: [ nil ]
]

{ #category : #freezing }
TesseraTurn >> snapshotOf: anObject [
	^ snapshots at: anObject
]

{ #category : #violations }
TesseraTurn >> violation [
	"The REJ of the first immutability violation, or nil."
	^ violation
]

{ #category : #violations }
TesseraTurn >> violation: aRejection [
	violation ifNil: [ violation := aRejection ].
	^ violation
]

{ #category : #'work bound' }
TesseraTurn >> workKey [
	"The key of the turn's bounds on its work and on its heap (TesseraHome bounded:in:; Transaction stepLimit:key:during:, allocationLimit:key:during:): a fresh object only the home holds, made before the turn's transaction, so that what the turn keeps under it outlives that (Transaction privateKeep:key:)."
	^ workKey
]

{ #category : #freezing }
TesseraTurn >> copied: aByteCount [
	"Another deeply immutable copy, which takes aByteCount bytes as encoded at the least; answers how many all of mine take."
	^ copiedBytes := (copiedBytes ifNil: [ 0 ]) + aByteCount
]

{ #category : #immutability }
TesseraTurn >> frozenCount [
	"How many temporaries I froze so far."
	^ frozen size
]

{ #category : #staging }
TesseraTurn >> copies [
	"The copies of my staged members by OID, or nil before I reached one."
	^ copies
]

{ #category : #staging }
TesseraTurn >> foreign [
	"The map from my staged copies, and their collections' arrays, to the OIDs of the objects copied."
	^ foreign
]

{ #category : #staging }
TesseraTurn >> oidOfCopy: anObject [
	"The OID of the object anObject copies, where it is one of my staged copies, or nil."
	^ foreign at: anObject ifAbsent: [ nil ]
]

{ #category : #staging }
TesseraTurn >> staging [
	^ staging
]

{ #category : #staging }
TesseraTurn >> staging: aStagingOrNil [
	"What was staged for my attempt, or nil where it declared nothing to stage."
	staging := aStagingOrNil
]

{ #category : #staging }
TesseraTurn >> copies: aDictionary foreign: aMap originals: someSnapshots [
	"Keep aDictionary, the copies of my staged members by OID; add aMap — each copy to the OID of the object it copies (TesseraStagedCodec foreignMap) — to foreign, the map the home's codec holds while I run; and keep someSnapshots, what each copy held when it was made, by the copy."
	copies := aDictionary.
	aMap keysAndValuesDo: [ :each :oid | foreign at: each put: oid ].
	someSnapshots keysAndValuesDo: [ :each :held | originals at: each put: held ]
]

{ #category : #staging }
TesseraTurn >> originals [
	"What each staged copy, and what holds a copied collection's elements, held when it was made, by the object."
	^ originals
]

{ #category : #dependencies }
TesseraTurn >> reads [
	"The objects of the home's actor whose contents the evaluation read, as it ended (TESSERA v1.6 §1.3 L582; slice 5q); empty until then."
	^ reads
]

{ #category : #dependencies }
TesseraTurn >> reads: someObjects [
	"Keep what the evaluation read, as it ended (Transaction readObjects; hood item H14)."
	reads := someObjects
]

{ #category : #dependencies }
TesseraTurn >> tested [
	"The published objects of the home whose flag the evaluation tested, in the order of the tests, an object as often as it was tested (TESSERA v1.6 §1.3 L582; slice 5q)."
	^ tested asArray
]

{ #category : #dependencies }
TesseraTurn >> noteTested: anObject [
	"anObject, a published object of the home, had its flag tested (TesseraHome isDeeplyImmutable:in:): a dependency, though nothing of it was read (TESSERA v1.6 §1.3 L582; slice 5q)."
	tested add: anObject.
	^ anObject
]
