"I am the staging of one attempt's declared dependencies at its home's leader (TESSERA §1.2 rules 3 to 8; TM5's slice 5b3), leader memory, not home state: never logged, checkpointed or moved, and losing me loses no information (rule 8). work holds what is left to fetch, each { oid. kind }, #read for an object of another home that a read declaration covers — a declared root, or a member a bundle omitted —, #test for one declared for testing alone; wanted keeps the strongest kind asked of each OID, so that nothing is fetched twice. outstanding maps the token of each fetch on its way to { oid. kind }. What arrived and verified is staged: members, the canonical OBJ bytes of each staged object by its OID; facts, a mutable object's #mutable or an immutable root's { #immutable. size } (rule 5, 'Staged facts'); records, the verification record of the statement that covered each (rule 5, 'Verification records'); used, the bytes the bound counts — each member its encoded size plus the profile's fact charge, each fact one charge (rule 6) —, of bound in all. placed is nil until I hold a staging place (rule 8), and from the start of my staging the number of my pass, which the wake of my staging deadline names (rule 6; TesseraHome stagingDeadline:), until my attempt leaves the queue to be evaluated or ends. outcome is nil while I stage, #staged once nothing is left to fetch, no fetch is outstanding and no OID is awaited, or the response that ended my attempt: NotAdmitted(UnstagedDependency) — also at my deadline, which abandons every fetch still outstanding — or NotAdmitted(LimitExceeded(stagedBytes)) (rules 3 and 6). The home makes the fetches and verifies the answers (TesseraHome fetchNextFor:, fetched:token:); a reply whose token I do not await, a reply to an abandoned fetch among them, is discarded unread (awaits:).

The parts of a hold (rule 8, 'What a hold lasts'; TM5's slice 5d1): queuedAt, takenAt and endedAt are the leader's monotonic timer, in microseconds, when my attempt came to wait for a place (queuedAt:), when I took one (takePlace:at:) and when my fetching ended (endWith:at:), each nil where the home's log port has no timer (TesseraLocalLogPort reading). holdReleasedAt: answers the record of my hold once my place is given up, { pass. queued. taken. ended. released. outcome. members }: fetching runs from taken to ended, waiting ready and the evaluation from ended to released, and the wait for a place from queued to taken; outcome is #staged or the reason of the response that ended me, members the number of objects staged.

Awaiting publication (rule 5, 'An object under whose OID nothing is published'; §2.3, 'Observations of publication'; TM5's slice 5e2): began is the token of my first pass, the queue's (takePlace:), so that an answer serves me only where its request was sent after my staging began (beganBefore:). unpublished maps each OID that a supplier's reply found unpublished, and for which no answer has come, to its home. Once nothing is left that I know to fetch from that home — no work of it and no fetch of it outstanding —, I await every such OID of it at once (awaitedFrom:, awaitedHomes), and my staging is not complete while I await any (isAwaiting). An answer that shows an OID unpublished or spent is staged as the fact { #answered. code. home. revision } at one fact charge (answered:code:home:revision:, answerOf:), which covers the OID for reading and for testing and on which the decision at the serialization point rests; one that shows it published puts it back into work (published:home:revision:). revisions keeps, for each home, the highest revision at which an answer showed an object of it published, which every later fetch from that home names as its least revision (leastRevisionFor:), so that no supplier lagging the answer is asked.

Another supplier (rule 5, 'After an answer shows an OID published': a supplier answers a fetch that names a least revision only from an applied state at or above it, declines it otherwise, 'and the stager then fetches it from another supplier of the home'; TM5's slice 5e2b): declines counts, for each OID, the suppliers that declined it so; a decline puts the fetch back at the front of work (declined:kind:), and the next fetch of the OID asks the home's port for the supplier after the last that declined (supplierTurnOf:), never sending the attempt back to await the home."
Class {
	#name : #TesseraStaging,
	#superclass : #IdentityObject,
	#instVars : [ 'work', 'wanted', 'outstanding', 'members', 'facts', 'records', 'bound', 'used', 'placed', 'outcome', 'queuedAt', 'takenAt', 'endedAt', 'began', 'unpublished', 'revisions', 'declines' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraStaging class >> work: someWork bound: aByteCount [
	"A staging of someWork, each { oid. kind }, under a staged-byte bound of aByteCount."
	^ self new setWork: someWork bound: aByteCount
]

{ #category : #fetching }
TesseraStaging >> awaits: aToken [
	^ outcome isNil and: [ outstanding includesKey: aToken ]
]

{ #category : #staging }
TesseraStaging >> covers: anOid kind: aKind [
	"Whether what is staged answers for anOid declared with aKind: a staged object always; a fact for testing, and for reading only the fact that the object is mutable, of which nothing is staged, or an answer that nothing is published under the OID (rule 5)."
	(members includesKey: anOid) ifTrue: [ ^ true ].
	(facts includesKey: anOid) ifFalse: [ ^ false ].
	^ aKind = #test or: [ (facts at: anOid) = #mutable or: [ (self answerOf: anOid) notNil ] ]
]

{ #category : #ending }
TesseraStaging >> endWith: anOutcome [
	"End the staging, the first ending counting; the fetches still out are abandoned, their replies discarded unread (rule 6)."
	outcome ifNotNil: [ ^ self ].
	outcome := anOutcome.
	outstanding := Dictionary new.
	work := OrderedCollection new
]

{ #category : #accessing }
TesseraStaging >> factOf: anOid [
	^ facts at: anOid ifAbsent: [ nil ]
]

{ #category : #fetching }
TesseraStaging >> hasOutstanding [
	^ outstanding notEmpty
]

{ #category : #places }
TesseraStaging >> hasPlace [
	^ placed notNil
]

{ #category : #ending }
TesseraStaging >> isComplete [
	^ outcome notNil
]

{ #category : #ending }
TesseraStaging >> isStaged [
	^ outcome == #staged
]

{ #category : #staging }
TesseraStaging >> isStagedOid: anOid [
	^ (members includesKey: anOid) or: [ facts includesKey: anOid ]
]

{ #category : #accessing }
TesseraStaging >> memberBytesOf: anOid [
	"The OBJ bytes of a staged object, or nil."
	^ members at: anOid ifAbsent: [ nil ]
]

{ #category : #accessing }
TesseraStaging >> memberCount [
	^ members size
]

{ #category : #fetching }
TesseraStaging >> nextWork [
	"The next { oid. kind } to fetch, or nil."
	^ work isEmpty ifTrue: [ nil ] ifFalse: [ work removeFirst ]
]

{ #category : #ending }
TesseraStaging >> outcome [
	"nil while staging, #staged, or the response that ended the attempt."
	^ outcome
]

{ #category : #fetching }
TesseraStaging >> received: aToken [
	"The { oid. kind } of the fetch named aToken, which no longer waits."
	^ outstanding removeKey: aToken
]

{ #category : #accessing }
TesseraStaging >> recordOf: anOid [
	"The verification record of what is staged of anOid, or nil."
	^ records at: anOid ifAbsent: [ nil ]
]

{ #category : #fetching }
TesseraStaging >> remaining [
	"What the bound has left, the limit of a fetch for reading (rule 6: the limits of an attempt's fetches together never exceed the bound)."
	^ (bound - used) max: 0
]

{ #category : #fetching }
TesseraStaging >> sent: aWork token: aToken [
	outstanding at: aToken put: aWork
]

{ #category : #initialization }
TesseraStaging >> setWork: someWork bound: aByteCount [
	work := OrderedCollection new.
	wanted := Dictionary new.
	outstanding := Dictionary new.
	members := Dictionary new.
	facts := Dictionary new.
	records := Dictionary new.
	bound := aByteCount.
	used := 0.
	placed := nil.
	outcome := nil.
	began := nil.
	unpublished := Dictionary new.
	revisions := Dictionary new.
	declines := Dictionary new.
	someWork do: [ :each | self want: each first kind: each last ]
]

{ #category : #staging }
TesseraStaging >> stageFact: anOid fact: aFact record: aRecord [
	"Stage a fact alone, at one fact charge (rule 6), unless the object is staged already."
	((members includesKey: anOid) or: [ facts includesKey: anOid ]) ifTrue: [ ^ self ].
	facts at: anOid put: aFact.
	records at: anOid put: aRecord.
	used := used + TesseraProfile factCharge
]

{ #category : #staging }
TesseraStaging >> stageMember: anOid bytes: someBytes record: aRecord [
	"Stage an object that arrived and verified, counted once at its encoded size plus the fact charge (rule 6: an object reached twice counts once; one that is also declared for testing counts as a member)."
	(members includesKey: anOid) ifTrue: [ ^ self ].
	(facts includesKey: anOid) ifTrue: [
		facts removeKey: anOid.
		used := used - TesseraProfile factCharge ].
	members at: anOid put: someBytes.
	records at: anOid put: aRecord.
	used := used + someBytes size + TesseraProfile factCharge
]

{ #category : #accessing }
TesseraStaging >> used [
	^ used
]

{ #category : #fetching }
TesseraStaging >> want: anOid kind: aKind [
	"Add anOid to what is left to fetch, unless it is asked for already with this kind or for reading, which covers testing."
	| known |
	known := wanted at: anOid ifAbsent: [ nil ].
	(known = #read or: [ known = aKind ]) ifTrue: [ ^ self ].
	wanted at: anOid put: aKind.
	work add: { anOid. aKind }
]

{ #category : #places }
TesseraStaging >> takePlace: aPass [
	"Hold a staging place from now on, my staging's pass numbered aPass, which its deadline's wake names (§1.2 rules 6 and 8); the first pass's number is when my staging began (beganBefore:; rule 5)."
	began ifNil: [ began := aPass ].
	placed := aPass
]

{ #category : #places }
TesseraStaging >> isPass: aPass [
	"Whether my staging's pass is the one numbered aPass."
	^ placed notNil and: [ placed = aPass ]
]

{ #category : #accessing }
TesseraStaging >> memberVersions [
	"The decoded version of every staged object, the object versions a turn's copies are made from (TesseraStagedCodec copiesOf:)."
	^ members values asArray collect: [ :each | TesseraTce decode: each ]
]

{ #category : #staging }
TesseraStaging >> hasMember: anOid [
	"Whether the bytes of the object of OID anOid are staged, a member of the declared closure that a turn may read (§1.2 rule 7) — not only its fact (isStagedOid:)."
	^ members includesKey: anOid
]

{ #category : #places }
TesseraStaging >> queuedAt: aReading [
	"My attempt comes to wait for a staging place now, at aReading of the leader's monotonic timer, or nil where it has none (rule 8, 'The wait for a place'; TM5's slice 5d1)."
	queuedAt := aReading
]

{ #category : #places }
TesseraStaging >> takePlace: aPass at: aReading [
	"Hold a staging place from aReading of the leader's monotonic timer on (takePlace:; rule 8, 'What a hold lasts'; TM5's slice 5d1)."
	takenAt := aReading.
	self takePlace: aPass
]

{ #category : #ending }
TesseraStaging >> endWith: anOutcome at: aReading [
	"End the staging (endWith:), its fetching ending at aReading of the leader's monotonic timer where it had not ended before (rule 8, 'What a hold lasts': fetching; TM5's slice 5d1)."
	outcome ifNotNil: [ ^ self ].
	endedAt := aReading.
	self endWith: anOutcome
]

{ #category : #places }
TesseraStaging >> holdReleasedAt: aReading [
	"The record of my hold, my place given up at aReading of the leader's monotonic timer (rule 8, 'What a hold lasts'; TM5's slice 5d1), read-only: { pass. queued. taken. ended. released. outcome. members } — outcome #staged, the reason of the response that ended me, or nil while I still fetch."
	^ { placed. queuedAt. takenAt. endedAt. aReading.
		outcome == #staged
			ifTrue: [ #staged ]
			ifFalse: [ outcome ifNotNil: [ :response | response text ] ].
		members size } asReadOnlyCopy
]

{ #category : #fetching }
TesseraStaging >> fetchHomes [
	"The homes I still fetch from, each { home. oid } with the first object of it I fetch or have on its way — the fetches on their way first, in the order of their tokens, then what is left to fetch —, in that order, each home once: those whose probes early shedding consults, and an object each to name in a probe (§1.2 rule 8; TM5's slice 5d2)."
	| found seen |
	found := OrderedCollection new.
	seen := Dictionary new.
	(((outstanding keys asArray sorted: [ :a :b | a <= b ]) collect: [ :each | outstanding at: each ]) , work asArray) do: [ :each | | home |
		home := TesseraOids homeOf: each first.
		(seen includesKey: home) ifFalse: [
			seen at: home put: true.
			found add: { home. each first } asReadOnlyCopy ] ].
	^ found asArray
]

{ #category : #awaiting }
TesseraStaging >> answerOf: anOid [
	"The staged answer that nothing is published under anOid, { #answered. code. home. revision } with code #unpublished or #spent, or nil (§1.2 rule 5)."
	| fact |
	fact := facts at: anOid ifAbsent: [ ^ nil ].
	^ (fact isArray and: [ fact first = #answered ]) ifTrue: [ fact ] ifFalse: [ nil ]
]

{ #category : #awaiting }
TesseraStaging >> beganBefore: aToken [
	"Whether my staging began before the request sent under aToken, a token of the same queue, so that its answer may serve me (§1.2 rule 5: 'whose request the staging home's leader sent after the attempt's staging began')."
	^ began notNil and: [ began < aToken ]
]

{ #category : #awaiting }
TesseraStaging >> noteUnpublished: anOid home: aHome [
	"A supplier's reply found nothing published under anOid, of aHome: I await an answer for it once nothing is left that I know to fetch from aHome (§1.2 rule 5, 'When an attempt comes to wait'). An answer I hold for it is no longer good: the object it showed published has gone."
	(facts includesKey: anOid) ifTrue: [
		facts removeKey: anOid.
		records removeKey: anOid ifAbsent: [ nil ].
		used := used - TesseraProfile factCharge ].
	unpublished at: anOid put: aHome
]

{ #category : #awaiting }
TesseraStaging >> knowsMoreToFetchFrom: aHome [
	"Whether something is left that I know to fetch from aHome: an OID of it in my work, or a fetch of it on its way (§1.2 rule 5: an attempt does not await a home while it does)."
	(work anySatisfy: [ :each | (TesseraOids homeOf: each first) = aHome ]) ifTrue: [ ^ true ].
	^ outstanding anySatisfy: [ :each | (TesseraOids homeOf: each first) = aHome ]
]

{ #category : #awaiting }
TesseraStaging >> awaitedFrom: aHome [
	"The OIDs of aHome I await answers for, in ascending order: every one a reply found unpublished and no answer has answered for, once nothing is left that I know to fetch from aHome; none while I stage no more (§1.2 rule 5, 'When an attempt comes to wait')."
	| found |
	outcome ifNotNil: [ ^ #() ].
	(self knowsMoreToFetchFrom: aHome) ifTrue: [ ^ #() ].
	found := OrderedCollection new.
	unpublished keysAndValuesDo: [ :oid :home | home = aHome ifTrue: [ found add: oid ] ].
	^ (found asArray sorted: [ :a :b | (TesseraRecords isBytes: b before: a) not ]) asReadOnlyCopy
]

{ #category : #awaiting }
TesseraStaging >> awaitedHomes [
	"The homes I await answers from now (awaitedFrom:)."
	| homes |
	homes := OrderedCollection new.
	unpublished do: [ :home | ((homes includes: home) not and: [ (self awaitedFrom: home) notEmpty ]) ifTrue: [ homes add: home ] ].
	^ homes asArray
]

{ #category : #awaiting }
TesseraStaging >> isAwaiting [
	"Whether an OID a reply found unpublished still waits for an answer, so that my staging is not complete (§1.2 rule 5: evaluated 'once everything that it declares is staged or answered for')."
	^ unpublished notEmpty
]

{ #category : #awaiting }
TesseraStaging >> isAwaitingOid: anOid [
	^ outcome isNil and: [ unpublished includesKey: anOid ]
]

{ #category : #awaiting }
TesseraStaging >> answered: anOid code: aCode home: aHome revision: aRevision [
	"An answer of an observation of publication at aHome, at aRevision, shows nothing published under anOid, aCode #unpublished or #spent: staged as a fact at one fact charge, on which the decision rests (§1.2 rule 5; §7.2 L2270)."
	unpublished removeKey: anOid ifAbsent: [ nil ].
	(members includesKey: anOid) ifTrue: [ ^ self ].
	(facts includesKey: anOid) ifFalse: [ used := used + TesseraProfile factCharge ].
	facts at: anOid put: { #answered. aCode. aHome. aRevision } asReadOnlyCopy.
	records removeKey: anOid ifAbsent: [ nil ]
]

{ #category : #awaiting }
TesseraStaging >> published: anOid home: aHome revision: aRevision [
	"An answer of an observation of publication at aHome shows anOid published at aRevision: I fetch it again, and every fetch from aHome from now on names the highest such revision as its least (§1.2 rule 5, 'After an answer shows an OID published')."
	unpublished removeKey: anOid ifAbsent: [ nil ].
	revisions at: aHome put: ((revisions at: aHome ifAbsent: [ 0 ]) max: aRevision).
	work add: { anOid. wanted at: anOid ifAbsent: [ #read ] } asReadOnlyCopy
]

{ #category : #awaiting }
TesseraStaging >> leastRevisionFor: aHome [
	"The least revision a fetch from aHome names: the highest at which an answer showed an object of aHome published, 0 where none did (§1.2 rule 5)."
	^ revisions at: aHome ifAbsent: [ 0 ]
]

{ #category : #fetching }
TesseraStaging >> declined: anOid kind: aKind [
	"A supplier of anOid's home declined my fetch of it, its applied state lagging the least revision the fetch named (§1.2 rule 5, 'After an answer shows an OID published'; TM5's slice 5e2b): the fetch goes back to the front of what is left to fetch, and the next is made of the supplier after it (supplierTurnOf:)."
	declines at: anOid put: (declines at: anOid ifAbsent: [ 0 ]) + 1.
	work addFirst: { anOid. aKind } asReadOnlyCopy
]

{ #category : #fetching }
TesseraStaging >> supplierTurnOf: anOid [
	"How many suppliers of anOid's home declined my fetches of it, 0 where none did: the home's port asks the supplier this many places after the first it would ask (TesseraWorldLogPort fetch:home:token:supplier:; TM5's slice 5e2b)."
	^ declines at: anOid ifAbsent: [ 0 ]
]
