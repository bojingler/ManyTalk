"I am what the retained voters of a fenced lineage hold of one home's request keys (TesseraVerdicts keysOf:; TESSERA §6.4.4, 'From entries to keys'; TM9's slice 9e1): from their logs, the entries that carry each key, committed or not (positionsOf:, carried) — a key is admitted by a transition entry alone, TRN, TesseraHomeEntries —; and from their checkpoints, state made from committed entries, the keys that completed, with those retired since (hasCompleted:), and the sessions compacted (hasRetired:), of which the lineage keeps no single key any more. What one voter's own checkpoint shows, or lacks, I say of each (showsAbsence:session:at:of:, lackingCopiesOf:session:before:), where it was made in the voters' own lineage. A checkpoint of another timeline of the home, a fork's, tells nothing here at all. I say what is there; whether an entry was committed TesseraVerdicts judges."
Class {
	#name : #TesseraRetainedKeys,
	#superclass : #IdentityObject,
	#instVars : [ 'home', 'timeline', 'lineage', 'positions', 'sessions', 'completed', 'retiredSessions', 'keys', 'copies', 'foreign' ],
	#category : 'Tessera-Recovery'
}

{ #category : #'instance creation' }
TesseraRetainedKeys class >> home: aHome timeline: aTimeline lineage: aLineageOrNil voters: someVoters [
	"aHome in aTimeline; the voters are of that recovery lineage, where it is known."
	^ self new setHome: aHome timeline: aTimeline lineage: aLineageOrNil voters: someVoters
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

{ #category : #accessing }
TesseraRetainedKeys >> knownSessionOf: aKeyDigest [
	"sessionOf:, or nil where nothing tells it."
	^ sessions at: aKeyDigest ifAbsent: [ nil ]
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

{ #category : #testing }
TesseraRetainedKeys >> showsAbsence: aKeyDigest session: aSession at: anIndex of: aNode [
	"Whether that voter's own checkpoint of the home goes through anIndex and shows neither the key's completion, nor its retirement, nor its session compacted: then no entry up to there that its state is made from carries the key, and the voter does not hold one in its applied state (§6.4.4, 'Shown not committed'; finding 52, T104)."
	^ copies anySatisfy: [ :copy | copy first = aNode and: [ (copy at: 2) >= anIndex and: [ (self does: copy tellOf: aKeyDigest session: aSession) not ] ] ]
]

{ #category : #testing }
TesseraRetainedKeys >> does: aCopy tellOf: aKeyDigest session: aSession [
	"Whether it shows the key completed or retired, or its session compacted; where nothing tells the key's session, aSession is nil, any session that it shows compacted may be that one."
	((aCopy at: 3) includes: aKeyDigest) ifTrue: [ ^ true ].
	^ aSession isNil ifTrue: [ (aCopy at: 4) isEmpty not ] ifFalse: [ (aCopy at: 4) includes: aSession ]
]

{ #category : #testing }
TesseraRetainedKeys >> lackingCopiesOf: aKeyDigest session: aSession before: anIndex [
	"The voters whose checkpoint of the home goes through anIndex and does not tell of the key, though it completed by an entry no later than that. Such a checkpoint and what shows the key completed do not fit together."
	^ ((copies select: [ :copy | (copy at: 2) >= anIndex and: [ (self does: copy tellOf: aKeyDigest session: aSession) not ] ]) collect: [ :copy | copy first ]) asArray
]

{ #category : #testing }
TesseraRetainedKeys >> isForeignAt: aNode [
	"Whether that voter holds a checkpoint of another timeline of the home. Its log may begin after entries that it has in that one alone."
	^ foreign includes: aNode
]

{ #category : #testing }
TesseraRetainedKeys >> doesCopyOf: aNode show: aKeyDigest [
	"Whether that voter's checkpoint shows the key completed."
	^ copies anySatisfy: [ :copy | copy first = aNode and: [ (copy at: 3) includes: aKeyDigest ] ]
]

{ #category : #accessing }
TesseraRetainedKeys >> copies [
	"{ voter's number. cut. the digests of the keys that it shows completed. the sessions that it shows compacted } of each retained checkpoint of the home that was made in the voters' lineage."
	^ copies asArray
]

{ #category : #initialization }
TesseraRetainedKeys >> readCopy: someBytes cut: anIndex of: aNode [
	"The keys and the sessions that a checkpoint's content tells of (CKC, TesseraHome checkpointContent): the completions at position 11, the retired keys at 17, each session's keys at 20, the sessions' markers at 21 and the retired ranges at 28, each where the content has it."
	| told |
	told := self tellingsOf: someBytes.
	told isNil ifTrue: [ ^ foreign add: aNode ].
	completed addAll: told first.
	retiredSessions := retiredSessions union: (told at: 2).
	(lineage isNil or: [ told last = lineage ]) ifTrue: [ copies add: { aNode. anIndex. told first. told at: 2 } ]
]

{ #category : #accessing }
TesseraRetainedKeys >> tellingsOf: someBytes [
	"{ the digests of the keys that a checkpoint of the home shows completed. the sessions that it shows compacted. the lineage in which it was made }, each key's session noted; nil for one of another timeline."
	| content shown var gone |
	content := TesseraTce decode: someBytes.
	(content first = 71 and: [ (content at: 2) = home ]) ifFalse: [ ^ TesseraEncodingError new signal: 'not a checkpoint of home ' , home printString ].
	(TesseraHome timelineOfCheckpoint: content) = timeline ifFalse: [ ^ nil ].
	shown := Set new.
	gone := TesseraIdRuns empty.
	(content at: 11) do: [ :each | shown add: each first ].
	content size >= 17 ifTrue: [ (content at: 17) do: [ :each | shown add: each first ] ].
	content size >= 20 ifTrue: [ (content at: 20) do: [ :each | each last do: [ :digest | sessions at: digest put: each first ] ] ].
	content size >= 21 ifTrue: [ gone := gone union: (TesseraIdRuns fromRuns: ((content at: 21) collect: [ :each | { each first. each first } ])) ].
	content size >= 28 ifTrue: [ gone := gone union: (TesseraIdRuns fromRuns: (content at: 28)) ].
	^ { shown. gone. TesseraHome lineageOfCheckpoint: content }
]

{ #category : #accessing }
TesseraRetainedKeys >> keyIn: anEntry [
	"The KEY, as a structure, that anEntry admits at the home, or nil; nil too for one of another timeline of it, a fork's, of which nothing is said here."
	| record |
	(anEntry home = home and: [ anEntry type = #mutationCompletion ]) ifFalse: [ ^ nil ].
	record := TesseraTce decode: anEntry payload.
	^ (record first = 64 and: [ ((record at: 2) at: 2) = timeline ]) ifTrue: [ record at: 2 ] ifFalse: [ nil ]
]

{ #category : #initialization }
TesseraRetainedKeys >> readEntry: anEntry [
	"Note the key of anEntry, where it is a transition of the home."
	| key digest |
	key := self keyIn: anEntry.
	key isNil ifTrue: [ ^ self ].
	digest := TesseraRecords digestOf: key.
	sessions at: digest put: (key at: 5).
	keys at: digest put: (TesseraTce encode: key).
	(positions at: digest ifAbsentPut: [ OrderedCollection new ]) add: { anEntry index. anEntry term } asReadOnlyCopy
]

{ #category : #initialization }
TesseraRetainedKeys >> setHome: aHome timeline: aTimeline lineage: aLineageOrNil voters: someVoters [
	home := aHome.
	timeline := aTimeline.
	lineage := aLineageOrNil.
	positions := Dictionary new.
	sessions := Dictionary new.
	keys := Dictionary new.
	completed := Set new.
	retiredSessions := TesseraIdRuns empty.
	copies := OrderedCollection new.
	foreign := Set new.
	someVoters withIndexDo: [ :voter :i |
		voter base + 1 to: voter lastIndex do: [ :index |
			((1 to: i - 1) anySatisfy: [ :j | ((someVoters at: j) hasEntryAt: index) and: [ ((someVoters at: j) termAt: index) = (voter termAt: index) ] ])
				ifFalse: [ self readEntry: (voter entryAt: index) ] ].
		voter copies do: [ :copy | copy first = aHome ifTrue: [ self readCopy: copy last cut: (copy at: 2) of: voter node ] ] ]
]
