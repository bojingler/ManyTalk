"I am a home's answer (TESSERA §1.4, ""One meaning per response""; §2.3). The authoritative kinds: #committed and #rejected (outcome the canonical bytes of the RES or REJ record, receipt those of the RCPT, revision the home revision of the completion), #requestIdConflict, #unrecorded (to a status lookup, at the revision of its observation), #retiredRequest (the key's completion was retired, §1.5; text, and disposition, #WasCommitted or #WasRejected; revision that of its observation; TM4's slice 4c), #closedSession (§1.4 rule 4: the key's session is closed at the home and the key has no completion there, so it never ran and never will; text, and session, the session's ID; TM4's slice 4d), #closed (a request to close a session committed SessionClose, or found it committed; revision the first closure's, or for a retired session its compaction's; session its ID), #sessionRetired (§1.4 rule 1: the key's session was compacted at the home; text, and disposition, #NoAdmissions, #HadAdmissions or nil once the home dropped the record of it). The non-authoritative #notAdmitted (text the reason: SessionUnverified, AllocationExhausted, LimitExceeded(transitionBytes), …), which says that this delivery proposed nothing. Refusals before acceptance: #malformed, #unauthorized. To a strict query: #read (outcome a RES, revision that of its observation), #mutationRequiresRequest, #unavailable, #queryFailed (outcome the REJ it would have recorded). To a stale read: #stale (outcome a RES, revision the one read, text { timeline. recovery lineage }; timelineRead, lineageRead) and #noCachedValue, the others as a strict query's. A #redirect names in text the voter last heard of as leader. references names the class of every live reference of the outcome, { oid. className } (edition 18's RES carries [7, timeline, oid] alone), which the home adds from its table. result, reason and detail decode the outcome; value decodes the result as a caller uses it, each live reference as a stand-in of its object's class (ADR-T01 D.4)."
Class {
	#name : #TesseraResponse,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #outcome, #receipt, #revision, #text, #references, #lineages, #late ],
	#equalityKey : [ #kind, #outcome, #receipt, #revision, #text, #references, #lineages, #late ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraResponse class >> committed: outcomeBytes receipt: receiptBytes revision: aRevision [
	^ self kind: #committed outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> conflict [
	^ self kind: #requestIdConflict outcome: nil receipt: nil revision: nil text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> kind: aSymbol outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: aString [
	^ self kind: aSymbol outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: aString references: #()
]

{ #category : #'instance creation' }
TesseraResponse class >> malformed: aString [
	^ self kind: #malformed outcome: nil receipt: nil revision: nil text: aString
]

{ #category : #'instance creation' }
TesseraResponse class >> mutationRequiresRequest [
	^ self kind: #mutationRequiresRequest outcome: nil receipt: nil revision: nil text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> notAdmitted: aReason [
	^ self kind: #notAdmitted outcome: nil receipt: nil revision: nil text: aReason
]

{ #category : #'instance creation' }
TesseraResponse class >> queryFailed: outcomeBytes [
	^ self kind: #queryFailed outcome: outcomeBytes receipt: nil revision: nil text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> read: outcomeBytes revision: aRevision [
	^ self kind: #read outcome: outcomeBytes receipt: nil revision: aRevision text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> rejected: outcomeBytes receipt: receiptBytes revision: aRevision [
	^ self kind: #rejected outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> unauthorized: aString [
	^ self kind: #unauthorized outcome: nil receipt: nil revision: nil text: aString
]

{ #category : #'instance creation' }
TesseraResponse class >> unavailable: aReason [
	^ self kind: #unavailable outcome: nil receipt: nil revision: nil text: aReason
]

{ #category : #'instance creation' }
TesseraResponse class >> unrecorded: aRevision [
	^ self kind: #unrecorded outcome: nil receipt: nil revision: aRevision text: nil
]

{ #category : #decoding }
TesseraResponse >> detail [
	^ TesseraValues valueOf: (self outcomeRecord at: 3)
]

{ #category : #testing }
TesseraResponse >> isCommitted [
	^ kind == #committed
]

{ #category : #testing }
TesseraResponse >> isRejected [
	^ kind == #rejected
]

{ #category : #accessing }
TesseraResponse >> kind [
	^ kind
]

{ #category : #accessing }
TesseraResponse >> outcome [
	^ outcome
]

{ #category : #decoding }
TesseraResponse >> outcomeRecord [
	^ outcome ifNotNil: [ :bytes | TesseraTce decode: bytes ]
]

{ #category : #printing }
TesseraResponse >> printOn: aStream [
	aStream nextPutAll: 'a TesseraResponse '; print: kind.
	revision ifNotNil: [ aStream nextPutAll: ' at revision '; print: revision ].
	text ifNotNil: [ aStream nextPutAll: ' '; print: text ]
]

{ #category : #decoding }
TesseraResponse >> reason [
	"The reason of a REJ (R7), 1 to 11."
	^ self outcomeRecord at: 2
]

{ #category : #accessing }
TesseraResponse >> receipt [
	^ receipt
]

{ #category : #decoding }
TesseraResponse >> receiptRecord [
	^ receipt ifNotNil: [ :bytes | TesseraTce decode: bytes ]
]

{ #category : #decoding }
TesseraResponse >> result [
	"The value of a RES (edition 18 R7): a live reference is a TesseraQualifiedReference."
	^ TesseraValues valueOf: (self outcomeRecord at: 4)
]

{ #category : #accessing }
TesseraResponse >> revision [
	^ revision
]

{ #category : #accessing }
TesseraResponse >> text [
	^ text
]

{ #category : #'instance creation' }
TesseraResponse class >> kind: aSymbol outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: aString references: somePairs [
	"somePairs: { oid. className } for each live reference of the outcome."
	^ self basicNew
		setKind: aSymbol outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: aString
		references: (somePairs collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy;
		complete
]

{ #category : #initialization }
TesseraResponse >> setKind: aSymbol outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: aString references: somePairs [
	kind := aSymbol.
	outcome := outcomeBytes.
	receipt := receiptBytes.
	revision := aRevision.
	text := aString.
	references := somePairs
]

{ #category : #accessing }
TesseraResponse >> references [
	^ references
]

{ #category : #copying }
TesseraResponse >> withReferences: somePairs [
	"The same response naming the classes of its live references."
	^ self class kind: kind outcome: outcome receipt: receipt revision: revision text: text references: somePairs
]

{ #category : #decoding }
TesseraResponse >> value [
	"The result as a caller uses it: a value as itself, a tuple as an Array, each live reference as a stand-in of its object's class (ADR-T01 D.4), or a TesseraQualifiedReference where the class is not named."
	^ self objectOf: (self outcomeRecord at: 4)
]

{ #category : #decoding }
TesseraResponse >> objectOf: aStructure [
	(aStructure isArray and: [ aStructure notEmpty and: [ aStructure first = 7 ] ]) ifTrue: [ ^ self standInOf: aStructure ].
	(aStructure isArray and: [ aStructure notEmpty and: [ aStructure first = 5 ] ]) ifTrue: [ ^ ((aStructure at: 2) collect: [ :each | self objectOf: each ]) asArray ].
	^ TesseraValues valueOf: aStructure
]

{ #category : #decoding }
TesseraResponse >> standInOf: aStructure [
	| entry |
	entry := references detect: [ :each | each first = (aStructure at: 3) ] ifNone: [ nil ].
	entry ifNil: [ ^ TesseraValues valueOf: aStructure ].
	^ RemoteStandIn for: (Smalltalk at: entry last) oid: (aStructure at: 3) timeline: (aStructure at: 2)
]

{ #category : #'instance creation' }
TesseraResponse class >> outcomeUnknown [
	"Non-authoritative (§1.4): the replica cannot say whether the attempt's entry commits — its leadership ended after it proposed (§2.5, L1069–1074: the entry commits with a later leader's own-term entry, or is excluded) or no leader is established. Never Unavailable for a mutating request (L773)."
	^ self kind: #outcomeUnknown outcome: nil receipt: nil revision: nil text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> redirect: aLeaderOrNil [
	"Non-authoritative (§2.3, L988): this replica does not lead its group; text names the leader it last heard of, nil when it knows none. The delivery proposed nothing and its caller tries the leader."
	^ self kind: #redirect outcome: nil receipt: nil revision: nil text: aLeaderOrNil
]

{ #category : #'instance creation' }
TesseraResponse class >> stale: outcomeBytes revision: aRevision timeline: aTimeline lineage: aLineage [
	"A stale read's result (§2.3, 'Stale reads'): the RES, and the state it was read at — the revision, the timeline and the recovery lineage, kept as text."
	^ self kind: #stale outcome: outcomeBytes receipt: nil revision: aRevision text: { aTimeline. aLineage } asReadOnlyCopy
]

{ #category : #'instance creation' }
TesseraResponse class >> noCachedValue [
	"A stale read that the replica cannot answer at the minimum position asked for, or without its code (§2.3): answered at once, without waiting."
	^ self kind: #noCachedValue outcome: nil receipt: nil revision: nil text: nil
]

{ #category : #accessing }
TesseraResponse >> timelineRead [
	"The timeline a stale read read (#stale)."
	^ text first
]

{ #category : #accessing }
TesseraResponse >> lineageRead [
	"The recovery lineage a stale read read (#stale)."
	^ text last
]

{ #category : #'instance creation' }
TesseraResponse class >> retired: aDisposition revision: aRevision [
	"Authoritative (§1.4 rule 2, ahead of rule 3): RetiredRequest(id, disposition) — the key completed and its record was retired (§1.5), whatever binding the delivery carries; aDisposition #WasCommitted or #WasRejected, in text; the result is discarded. revision is that of the observation that found it."
	^ self kind: #retiredRequest outcome: nil receipt: nil revision: aRevision text: aDisposition
]

{ #category : #accessing }
TesseraResponse >> disposition [
	"A retired request's disposition, #WasCommitted or #WasRejected; a retired session's, #NoAdmissions, #HadAdmissions or nil when the home no longer holds it; nil for every other kind."
	(kind = #retiredRequest or: [ kind = #sessionRetired ]) ifFalse: [ ^ nil ].
	^ text ifNotNil: [ :found | found asSymbol ]
]

{ #category : #'instance creation' }
TesseraResponse class >> closedSession: aSession revision: aRevision [
	"Authoritative (§1.4 rule 4): ClosedSession(sessionId) — the session is closed at the home against new admission, and the key has no completion there and never will: it never ran, and the work may be issued again under a new session (§1.5 'Session lifetime'). aSession in text; revision is that of the observation that found it."
	^ self kind: #closedSession outcome: nil receipt: nil revision: aRevision text: aSession
]

{ #category : #'instance creation' }
TesseraResponse class >> closed: aSession revision: aRevision [
	"The answer to a request to close a session that the home accepted (§1.5 'Closing a session'): SessionClose(sessionId) is committed, at aRevision — by this request, or by an earlier closure, which a later one leaves as it is. aSession in text."
	^ self kind: #closed outcome: nil receipt: nil revision: aRevision text: aSession
]

{ #category : #accessing }
TesseraResponse >> session [
	"The session that a ClosedSession or a closure names; nil for every other kind."
	(kind = #closedSession or: [ kind = #closed ]) ifFalse: [ ^ nil ].
	^ text
]

{ #category : #'instance creation' }
TesseraResponse class >> sessionRetired: aDispositionOrNil revision: aRevision [
	"Authoritative (§1.4 rule 1, ahead of every other rule): SessionRetired(sessionId, disposition) — the key's session was compacted at the home (§1.5), whether or not the key ever ran; aDispositionOrNil #NoAdmissions (no key of the session ran there: the proof that this one never did), #HadAdmissions (some key of it ran there), or nil once the record of the session's disposition is dropped, when the status proves nothing about the key. In text; revision is that of the observation that found it."
	^ self kind: #sessionRetired outcome: nil receipt: nil revision: aRevision text: aDispositionOrNil
]

{ #category : #testing }
TesseraResponse >> mayComeLater [
	"Whether the same delivery may be answered at a later time, where I answer nothing: the outcome is unknown, no leader is known or another one leads, or the home refused it for a reason that ends without the request (reasonsThatStay names the others). Not where I am an answer, nor where the request is malformed or another caller's, which no home admits at any time."
	(#(#outcomeUnknown #redirect #noCachedValue) includes: kind) ifTrue: [ ^ true ].
	(#(#notAdmitted #unavailable) includes: kind) ifFalse: [ ^ false ].
	^ (self class reasonsThatStay includes: text asString asSymbol) not
]

{ #category : #testing }
TesseraResponse >> isSentAgainAtOnce [
	"Whether the next attempt after me waits for nothing: NotAdmitted(BindingNotRetained) says that the home did not keep the delivery's binding, and nothing of the home's load (TESSERA §2.5; Appendix A, Client retry)."
	^ kind = #notAdmitted and: [ text asString = 'BindingNotRetained' ]
]

{ #category : #testing }
TesseraResponse class >> reasonsThatStay [
	"The reasons of a refusal, NotAdmitted(reason) or Unavailable(reason), that stay for as long as the request and what it works on are as they are: work that does not fit the profile is owed no execution (TESSERA §2.5: LimitExceeded conforms for as long as the evaluation passes the bound that it names; §1.3; stagedBytes, §1.2 rule 6; instructionSet, edition 18 R5.7), and a query that would change the home is none (§1.1.4). LimitExceeded(openSessions) is none of them, for all its name: the same request is admitted once a session closes at the home (§1.4). TesseraRefusalReasonsTest has every reason that the port gives, with its section, and fails where one is not decided there."
	^ #(#'LimitExceeded(turnWork)' #'LimitExceeded(instructionSet)' #'LimitExceeded(privateAllocation)' #'LimitExceeded(dependencySet)' #'LimitExceeded(effectsPerRequest)' #'LimitExceeded(effectBytes)' #'LimitExceeded(resultBytes)' #'LimitExceeded(transitionBytes)' #'LimitExceeded(entryBytes)' #'LimitExceeded(nesting)' #'LimitExceeded(stagedBytes)' #MutationRequiresRequest)
]

{ #category : #lineages }
TesseraResponse >> from: aLineageOrNil serving: aServingLineage late: lateBytesOrNil [
	"I, from a home that was restored from a backup: aLineageOrNil completed the request, and my receipt's revision counts in it; aServingLineage answers; lateBytesOrNil are those of LATE, where the home's state lacks the change."
	^ (self class kind: kind outcome: outcome receipt: receipt revision: revision text: text references: references)
		withLineages: { aLineageOrNil. aServingLineage } asReadOnlyCopy late: lateBytesOrNil
]

{ #category : #lineages }
TesseraResponse >> withLineages: aPairOrNil late: lateBytesOrNil [
	^ self class basicNew
		setKind: kind outcome: outcome receipt: receipt revision: revision text: text references: references;
		setLineages: aPairOrNil late: lateBytesOrNil;
		complete
]

{ #category : #initialization }
TesseraResponse >> setLineages: aPairOrNil late: lateBytesOrNil [
	lineages := aPairOrNil.
	late := lateBytesOrNil
]

{ #category : #lineages }
TesseraResponse >> lineages [
	"{ the recovery lineage that completed the request, or nil for a read. the one that answers }, or nil from a home that was never restored, whose lineage is the first (§2.3, 'Across a restoration')."
	^ lineages
]

{ #category : #lineages }
TesseraResponse >> late [
	"The bytes of LATE (TesseraRecords lateKey:lineage:record:serving:revision:), or nil."
	^ late
]

{ #category : #lineages }
TesseraResponse >> isLate [
	"Whether the request completed in an earlier recovery lineage, and the home's state does not contain its change: it was restored from a backup that was made before (T93). It does not run again; whoever wants the work done has to decide so, as a new request."
	^ late notNil
]

{ #category : #lineages }
TesseraResponse >> lacksChange [
	"Whether I am late and the request had changed something: not where it was rejected, though its result may be discarded by now."
	^ self isLate and: [ kind = #committed or: [ self disposition = #WasCommitted ] ]
]
