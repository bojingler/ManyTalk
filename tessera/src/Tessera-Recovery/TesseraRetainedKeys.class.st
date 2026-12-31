"I am what the retained voters of a fenced lineage hold of one home's request keys (TesseraVerdicts keysOf:; TESSERA §6.4.4, 'From entries to keys'; TM9's slice 9e1): from their logs, the entries that carry each key, committed or not (positionsOf:, carried) — a key is admitted by a transition entry alone, TRN, TesseraHomeEntries —; and from their checkpoints, state made from committed entries, the keys that completed, with those retired since (hasCompleted:), and the sessions compacted (hasRetired:), of which the lineage keeps no single key any more. I say what is there; whether an entry was committed TesseraVerdicts judges."
Class {
	#name : #TesseraRetainedKeys,
	#superclass : #IdentityObject,
	#instVars : [ 'home', 'positions', 'sessions', 'completed', 'retiredSessions', 'keys' ],
	#category : 'Tessera-Recovery'
}

{ #category : #'instance creation' }
TesseraRetainedKeys class >> home: aHome voters: someVoters [
	^ self new setHome: aHome voters: someVoters
]

{ #category : #accessing }
TesseraRetainedKeys >> carried [
	"{ keyDigest. session } of every key that an entry of some voter's log carries."
	^ (positions keys asArray collect: [ :digest | { digest. sessions at: digest } ]) asArray
]

{ #category : #accessing }
TesseraRetainedKeys >> completed [
	"The digests of the keys that a retained checkpoint of the home shows completed."
	^ completed asArray
]

{ #category : #accessing }
TesseraRetainedKeys >> sessionOf: aKeyDigest [
	"The session of a key that some log's entry carries, or that a checkpoint shows completed: beside the completions, which it names by the key's digest alone, it lists the keys of every session that is not compacted, those among them whose results are discarded."
	^ sessions at: aKeyDigest
]

{ #category : #testing }
TesseraRetainedKeys >> carries: aKeyDigest [
	"Whether an entry of some voter's log carries that key."
	^ positions includesKey: aKeyDigest
]

{ #category : #accessing }
TesseraRetainedKeys >> keyBytesOf: aKeyDigest [
	"The KEY that some log's entry carries, as bytes."
	^ keys at: aKeyDigest
]

{ #category : #accessing }
TesseraRetainedKeys >> retiredSessions [
	"The sessions that a retained checkpoint of the home shows compacted, as runs (TesseraIdRuns)."
	^ retiredSessions
]

{ #category : #testing }
TesseraRetainedKeys >> hasCompleted: aKeyDigest [
	"Whether a retained checkpoint of the home shows that the key completed: its completion, or its retirement's evidence."
	^ completed includes: aKeyDigest
]

{ #category : #testing }
TesseraRetainedKeys >> hasRetired: aSession [
	"Whether a retained checkpoint of the home shows aSession compacted, alone or in a range."
	^ retiredSessions includes: aSession
]

{ #category : #accessing }
TesseraRetainedKeys >> home [
	^ home
]

{ #category : #accessing }
TesseraRetainedKeys >> positionsOf: aKeyDigest [
	"{ index. term } of every entry that carries the key, each once."
	^ (positions at: aKeyDigest ifAbsent: [ ^ #() ]) asArray
]

{ #category : #initialization }
TesseraRetainedKeys >> readCopy: someBytes [
	"The keys and the sessions that a checkpoint's content tells of (CKC, TesseraHome checkpointContent): the completions at position 11, the retired keys at 17, each session's keys at 20, the sessions' markers at 21 and the retired ranges at 28, each where the content has it."
	| content |
	content := TesseraTce decode: someBytes.
	(content first = 71 and: [ (content at: 2) = home ]) ifFalse: [ ^ TesseraEncodingError new signal: 'not a checkpoint of home ' , home printString ].
	(content at: 11) do: [ :each | completed add: each first ].
	content size >= 17 ifTrue: [ (content at: 17) do: [ :each | completed add: each first ] ].
	content size >= 20 ifTrue: [ (content at: 20) do: [ :each | each last do: [ :digest | sessions at: digest put: each first ] ] ].
	content size >= 21 ifTrue: [ retiredSessions := retiredSessions union: (TesseraIdRuns fromRuns: ((content at: 21) collect: [ :each | { each first. each first } ])) ].
	content size >= 28 ifTrue: [ retiredSessions := retiredSessions union: (TesseraIdRuns fromRuns: (content at: 28)) ]
]

{ #category : #initialization }
TesseraRetainedKeys >> readEntry: anEntry [
	"Note the key of anEntry, where it is a transition of the home."
	| record digest |
	(anEntry home = home and: [ anEntry type = #mutationCompletion ]) ifFalse: [ ^ self ].
	record := TesseraTce decode: anEntry payload.
	record first = 64 ifFalse: [ ^ self ].
	digest := TesseraRecords digestOf: (record at: 2).
	sessions at: digest put: ((record at: 2) at: 5).
	keys at: digest put: (TesseraTce encode: (record at: 2)).
	(positions at: digest ifAbsentPut: [ OrderedCollection new ]) add: { anEntry index. anEntry term } asReadOnlyCopy
]

{ #category : #initialization }
TesseraRetainedKeys >> setHome: aHome voters: someVoters [
	home := aHome.
	positions := Dictionary new.
	sessions := Dictionary new.
	keys := Dictionary new.
	completed := Set new.
	retiredSessions := TesseraIdRuns empty.
	someVoters withIndexDo: [ :voter :i |
		voter base + 1 to: voter lastIndex do: [ :index |
			((1 to: i - 1) anySatisfy: [ :j | ((someVoters at: j) hasEntryAt: index) and: [ ((someVoters at: j) termAt: index) = (voter termAt: index) ] ])
				ifFalse: [ self readEntry: (voter entryAt: index) ] ].
		voter copies do: [ :copy | copy first = aHome ifTrue: [ self readCopy: copy last ] ] ]
]
