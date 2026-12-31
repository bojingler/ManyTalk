"I am one voter of a fenced lineage as reconciliation reads it (TESSERA §6.4.3, 'The old lineage's record is retained'; §6.4.4; TM9's slice 9e1): its log after its base, each entry with the term of the leader from which it was accepted, its record of eligibility, its commit position and its checkpoints, taken once from its store (node:store:). I am a value, read-only at every level, so that I may cross from the actor that owns the store. Whether a voter may be read at all is the deployment's record to say, not mine: it is read only where its state was retained once the voter could write no more, or a copy was taken after that point. One that was wiped, restored over, started again, copied too early, given up or never kept is node:unread: with the reason, and it is then a voter that could not be read, never one that holds nothing. So is one whose store fails a checksum: what is damaged is not read in part.

What I hold is evidence. That I lack something is evidence only while mayLack: a voter rebuilt from its peers that does not hold again yet what it once acknowledged (isRestoring) lacks entries that it may have acknowledged before, so for 'shown not committed' it counts with the voters that could not be read."
Class {
	#name : #TesseraRetainedVoter,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #node, #reason, #base, #baseTerm, #entries, #accepted, #eligibility, #commitPosition, #copies, #restoring ],
	#equalityKey : [ #node, #reason, #base, #baseTerm, #entries, #accepted, #eligibility, #commitPosition, #copies, #restoring ],
	#category : 'Tessera-Recovery'
}

{ #category : #'instance creation' }
TesseraRetainedVoter class >> node: aNode store: aStore [
	"What aStore holds (TesseraMemoryStore, or TesseraFileStore over a retained directory), every record verified as it is read; a voter that could not be read (#damaged) where one fails, its term and vote among them."
	^ [
		aStore termAndVote.
		self
			node: aNode
			base: aStore base
			term: (aStore termAt: aStore base)
			entries: (aStore entriesFrom: aStore base + 1)
			accepted: ((aStore base + 1 to: aStore lastIndex) collect: [ :i | aStore acceptedTermAt: i ]) asArray
			eligibility: aStore eligibility
			committed: aStore commitPosition
			copies: aStore snapshotCopies
			restoring: aStore isRestoring ]
		on: TesseraLogFault
		do: [ :e | e return: (self node: aNode unread: #damaged) ]
]

{ #category : #'instance creation' }
TesseraRetainedVoter class >> node: aNode unread: aReason [
	"A voter that could not be read: aReason, a Symbol, is the deployment's (#wiped, #notRetained, #copiedTooEarly, #startedAgain, #givenUp), or what reading it found: #damaged, #termsFall."
	^ self basicNew
		setNode: aNode reason: aReason base: 0 term: 0 entries: #() accepted: #() eligibility: nil committed: 0 copies: #() restoring: false;
		complete
]

{ #category : #'instance creation' }
TesseraRetainedVoter class >> node: aNode base: anIndex term: aTerm entries: someEntries accepted: someTerms eligibility: aRecordOrNil committed: aPosition copies: someCopies restoring: aBoolean [
	"The parts of node:store:, as they are: someEntries the log's after the base, someTerms the term each was accepted in, aRecordOrNil { logIndex. logTerm. term. vote }, someCopies { home. cut. C. content } each. No voter's log has a term that falls: where one does, its storage is damaged or the program has a fault, and the voter counts as one that could not be read (#termsFall), a reason of its own that the deployment is told."
	(self isRising: someEntries from: aTerm) ifFalse: [ ^ self node: aNode unread: #termsFall ].
	^ self basicNew
		setNode: aNode
			reason: nil
			base: anIndex
			term: aTerm
			entries: someEntries asArray asReadOnlyCopy
			accepted: someTerms asArray asReadOnlyCopy
			eligibility: aRecordOrNil
			committed: aPosition
			copies: (someCopies collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy
			restoring: aBoolean;
		complete
]

{ #category : #testing }
TesseraRetainedVoter class >> isRising: someEntries from: aTerm [
	"Whether the terms of someEntries, after a base of aTerm, never fall."
	| var last |
	last := aTerm.
	someEntries do: [ :each |
		each term < last ifTrue: [ ^ false ].
		last := each term ].
	^ true
]

{ #category : #accessing }
TesseraRetainedVoter >> acceptedTermAt: anIndex [
	"The term of the leader from which the voter accepted the entry at anIndex (§6.4.3 'Across a restart')."
	^ accepted at: anIndex - base
]

{ #category : #accessing }
TesseraRetainedVoter >> base [
	"The index my log begins after; what lies at or below it was committed, since a voter drops only what its checkpoints cover."
	^ base
]

{ #category : #accessing }
TesseraRetainedVoter >> copies [
	"My checkpoints that verify, { home. cut. C. content } each: state made from committed entries. One can have come from a leader, together with a log base before its cut (several homes in one group), so its cut tells that the index is committed, and not which entry of my own log that is."
	^ copies
]

{ #category : #accessing }
TesseraRetainedVoter >> coveredThrough [
	"The highest index whose committed entry is in my applied state: my base, or the latest cut of my checkpoints."
	^ copies inject: base into: [ :high :copy | high max: (copy at: 2) ]
]

{ #category : #accessing }
TesseraRetainedVoter >> entryAt: anIndex [
	^ entries at: anIndex - base
]

{ #category : #testing }
TesseraRetainedVoter >> hasCounted: anIndex mechanism: aMechanism [
	"Whether I count toward a majority for the entry at anIndex of my log (§6.4.4, 'Shown committed, by Raft's own rule'): I accepted it from the leader of its own term, and under mechanisms 1 and 3 my write of it is shown eligible, by a record that names an entry of my log at or after it. Under mechanism 2 every stored write is a valid write."
	(self acceptedTermAt: anIndex) = (self termAt: anIndex) ifFalse: [ ^ false ].
	aMechanism = 2 ifTrue: [ ^ true ].
	eligibility isNil ifTrue: [ ^ false ].
	^ (eligibility at: 1) >= anIndex and: [ (self hasTermAt: (eligibility at: 1)) and: [ (self termAt: (eligibility at: 1)) = (eligibility at: 2) ] ]
]

{ #category : #testing }
TesseraRetainedVoter >> hasEntryAt: anIndex [
	"Whether my log holds an entry at anIndex, after its base."
	^ anIndex > base and: [ anIndex <= self lastIndex ]
]

{ #category : #testing }
TesseraRetainedVoter >> hasTermAt: anIndex [
	"Whether I know the term of my entry at anIndex: my log holds it, or it is my base."
	^ anIndex >= base and: [ anIndex <= self lastIndex ]
]

{ #category : #testing }
TesseraRetainedVoter >> isRead [
	^ reason isNil
]

{ #category : #accessing }
TesseraRetainedVoter >> lastIndex [
	^ base + entries size
]

{ #category : #testing }
TesseraRetainedVoter >> copiedEarly [
	"What I am where my storage was copied while my voter could still write (§6.4.3; §7.6 L2736): all that I show happened, and what I lack shows nothing."
	self isRead ifFalse: [ ^ self ].
	^ self class node: node base: base term: baseTerm entries: entries accepted: accepted eligibility: eligibility committed: commitPosition copies: copies restoring: true
]

{ #category : #testing }
TesseraRetainedVoter >> mayLack [
	"Whether what I lack is evidence: I was read, and I hold all that I ever acknowledged and was not told to drop."
	^ self isRead and: [ restoring not ]
]

{ #category : #accessing }
TesseraRetainedVoter >> node [
	^ node
]

{ #category : #printing }
TesseraRetainedVoter >> printOn: aStream [
	aStream nextPutAll: 'voter '; print: node.
	self isRead
		ifTrue: [ aStream nextPutAll: ', its log '; print: base; nextPutAll: ' to '; print: self lastIndex; nextPutAll: ', own through '; print: self shownThrough ]
		ifFalse: [ aStream nextPutAll: ' unread: '; nextPutAll: reason ]
]

{ #category : #accessing }
TesseraRetainedVoter >> reason [
	"Why I could not be read, a Symbol, or nil."
	^ reason
]

{ #category : #initialization }
TesseraRetainedVoter >> setNode: aNode reason: aReasonOrNil base: anIndex term: aTerm entries: someEntries accepted: someTerms eligibility: aRecordOrNil committed: aPosition copies: someCopies restoring: aBoolean [
	node := aNode.
	reason := aReasonOrNil.
	base := anIndex.
	baseTerm := aTerm.
	entries := someEntries.
	accepted := someTerms.
	eligibility := aRecordOrNil.
	commitPosition := aPosition.
	copies := someCopies.
	restoring := aBoolean
]

{ #category : #accessing }
TesseraRetainedVoter >> shownThrough [
	"How far my own log is shown committed by what I alone hold (§6.4.4, 'Shown committed, by state made from it'): my base, or my durable commit position."
	^ base max: commitPosition
]

{ #category : #accessing }
TesseraRetainedVoter >> termAt: anIndex [
	"The term of my entry at anIndex (hasTermAt:)."
	^ anIndex = base ifTrue: [ baseTerm ] ifFalse: [ (self entryAt: anIndex) term ]
]
