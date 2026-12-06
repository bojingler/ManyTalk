"I am the staging of one attempt's declared dependencies at its home's leader (TESSERA §1.2 rules 3 to 8; TM5's slice 5b3), leader memory, not home state: never logged, checkpointed or moved, and losing me loses no information (rule 8). work holds what is left to fetch, each { oid. kind }, #read for an object of another home that a read declaration covers — a declared root, or a member a bundle omitted —, #test for one declared for testing alone; wanted keeps the strongest kind asked of each OID, so that nothing is fetched twice. outstanding maps the token of each fetch on its way to { oid. kind }. What arrived and verified is staged: members, the canonical OBJ bytes of each staged object by its OID; facts, a mutable object's #mutable or an immutable root's { #immutable. size } (rule 5, 'Staged facts'); records, the verification record of the statement that covered each (rule 5, 'Verification records'); used, the bytes the bound counts — each member its encoded size plus the profile's fact charge, each fact one charge (rule 6) —, of bound in all. placed is nil until I hold a staging place (rule 8), and from the start of my staging the number of my pass, which the wake of my staging deadline names (rule 6; TesseraHome stagingDeadline:), until my attempt leaves the queue to be evaluated or ends, or I give my place up to await publication (below). outcome is nil while I stage, #staged once nothing is left to fetch, no fetch is outstanding and no OID is awaited, or the response that ended my attempt: NotAdmitted(UnstagedDependency) — also at my deadline, which abandons every fetch still outstanding, unless I may await publication past it (below) — or NotAdmitted(LimitExceeded(stagedBytes)) (rules 3 and 6). The home makes the fetches and verifies the answers (TesseraHome fetchNextFor:, fetched:token:), or stages an item from the leader's cache in place of a fetch, with the record it was kept under and counted as a fetch's would be (TesseraHome stagedFromCache:in:; rule 8, 'An optional cache'; TM5's slice 5f); a reply whose token I do not await, a reply to an abandoned fetch among them, is discarded unread (awaits:).

The fetch window (rule 6, 'Evidence awaiting verification': 'An attempt's staging has at most the fetch window of replies unanswered or unverified at one time'; 'The bound': 'The limits of an attempt's fetches together never exceed it'; TM5's slice 5e5c): up to the profile's fetch window of my fetches are on their way at once (hasRoomIn:), a reply being verified as it is received. limits keeps the byte limit each of them named, by its token (sent:token:limit:, limitOf:), so that what the bound has left less those limits (unreserved) is what further fetches for reading may name: a share of it, divided among the fetches I may make now — the room left in the window, or my work for reading where it is less, an OID that awaits a lookup for reading counted with it, so that it is fetched at once when the lookup names its home (readsInWorkUpTo:; §7.2 L2262; TESSERA v1.6, slice 5m) —, all of it where one fetch is all I may make (limitFor:window:). A root that a verified statement shows too large for its fetch's limit, but not for what the bound has left, is fetched again first, with a limit no smaller than its size and the fact charge (needs, need:bytes:kind:); it waits for the replies on their way to free as much (putBack:), and ends my attempt with NotAdmitted(LimitExceeded(stagedBytes)) once what the bound has left is smaller (exceedsBound:). With a window of one, a fetch for reading names all that the bound has left.

The parts of a hold (rule 8, 'What a hold lasts'; TM5's slice 5d1): queuedAt, takenAt and endedAt are the leader's monotonic timer, in microseconds, when my attempt came to wait for a place (queuedAt:), when I took one (takePlace:at:) and when my fetching ended (endWith:at:), each nil where the home's log port has no timer (TesseraLocalLogPort reading). holdReleasedAt: answers the record of my hold once my place is given up, { pass. queued. taken. ended. released. outcome. members. bytes }: fetching runs from taken to ended, waiting ready and the evaluation from ended to released, and the wait for a place from queued to taken; outcome is #staged or the reason of the response that ended me, members the number of objects staged, and bytes what the bound counted of what I staged, my count toward the bound (§7.2 L2297; TM5's slice 5f).

Awaiting publication (rule 5, 'An object under whose OID nothing is published'; §2.3, 'Observations of publication'; TM5's slice 5e2): began is the token of my first pass, the queue's (takePlace:), so that an answer serves me only where its request was sent after my staging began (beganBefore:). unpublished maps each OID that a supplier's reply found unpublished, and for which no answer has come, to its home. Once nothing is left that I know to fetch from that home — no work of it and no fetch of it outstanding —, I await every such OID of it at once (awaitedFrom:, awaitedHomes), and my staging is not complete while I await any (isAwaiting). A wait once begun goes on: waiting keeps the OIDs I came to await so, which I still await while I fetch again from that home what an answer showed published, so that the next request names them at once (§2.3, 'The first request, and the next at once': 'an OID of a named attempt that the request did not name'; §7.2 L2286; TM5's slice 5e5c); an OID found unpublished later, by a further fetch, or awaited again when the floor drops its answer, begins a further wait once nothing is left to fetch from its home. begun names the homes whose waits I kept and of which no OID was found unpublished since, and unpublishedHomes caches the homes of unpublished, so that the question the home asks after every reply costs as many steps as I have homes, not OIDs (beginWaitsFrom:, awaitsFrom:; §7.2 L2286 at 600 OIDs). An answer that shows an OID unpublished or spent is staged as the fact { #answered. code. home. revision } at one fact charge (answered:code:home:revision:record:, answerOf:), which covers the OID for reading and for testing and on which the decision at the serialization point rests; one that shows it published puts it back into work (published:home:revision:record:). revisions keeps, for each home, the highest revision at which an answer showed an object of it published, which every later fetch from that home names as its least revision (leastRevisionFor:), so that no supplier lagging the answer is asked.

Another supplier (rule 5, 'After an answer shows an OID published': a supplier answers a fetch that names a least revision only from an applied state at or above it, declines it otherwise, 'and the stager then fetches it from another supplier of the home'; TM5's slice 5e2b): declines counts, for each OID, the suppliers that declined it so; a decline puts the fetch back at the front of work (declined:kind:), and the next fetch of the OID asks the home's port for the supplier after the last that declined (supplierTurnOf:), never sending the attempt back to await the home.

Past the deadline (rule 5, 'Not a fetch, and not bounded by the deadline'; rule 8, 'The wait for a place'; TM5's slice 5e3a): at my deadline I am not refused where every fetch is answered and only observations are outstanding, or where every fetch still unanswered was made after an answer that arrived in this pass (mayAwaitPastDeadline; answeredMark is a token of the queue taken when the last answer that served this pass arrived, answeredIn:). Then I give up my place and what I staged, and keep my position, began, my answers — the facts { #answered. … }, revisions, the records of my answers and the OIDs still awaited — and declared, the work my binding declares (parkAt:, parked): a parked staging holds no place and needs none while it awaits an answer (isParked, isAwaiting), and needs one again at its position once every answer has come, at once where none is outstanding. The pass it takes then starts again from declared, its answers staged as facts at one fact charge each and covering their OIDs, every fetch from a home naming the revision an answer showed (takePlace:). The record of a hold given up so has the outcome #awaitingPublication, or #answerKept where every answer had come. Where the queue is full, the parked staging with the latest position that still awaits ends NotAdmitted(QueueFull), and its attempt with it (TesseraHome giveWay; §6.2, 'A full queue'; TM5's slice 5e3b); one that waits for a place again does not. When my attempt's session closes before it proposes, I end at once, outcome #closed, giving up my place and what I staged and awaiting nothing more (closedAt:; §6.2, 'When a session closes'; TM5's slice 5e3c).

Lookups at the identity authority (rule 5, 'An OID that no home holds'; TM5's slice 5e4a; TESSERA v1.6, slice 5m): an OID that no range the leader knows holds — its home's state, the deployment's records of each home's first reservation, and the ranges its lookups' answers named (TesseraHome rangeOf:; L440) — has no supplier until a lookup names its home, whatever its key says (ADR-T01 finding 10). The home moves each such item of work to lookups, oid to its kind, as soon as I know of it — when my staging begins, and when a bundle names such a member —, never behind a fetch (takeLookupsWhere:, its block given each OID), looking only at the items of work added since it last looked (unchecked, which want:kind: adds to), and I await it at once (awaitedLookups, isAwaiting). lookedUp keeps each answer, the home or #none, so that no OID is looked up twice in an attempt (lookedUp:home:ownHome:record:token:): a home puts the OID back into work, to be fetched from it; none, or an answer naming the staging home, stages the fact { #answered. #noRange. the staging home. nil } at one fact charge, on which a send or a flag test is Rejected(NotYetPublished) naming the turn's own home and the revision of the state its evaluation read (L443), unless the home's state then holds the OID's range (TesseraHome stagedRead:in:). A parked staging keeps both.

Records of answers and a rise of the floor (rule 5, 'Records of answers', 'Verification records', 'When the floor refuses one'; TM5's slice 5e4b): answerRecords maps each OID an answer served to { #observation or #lookup. what it showed. home. revision. record }, the record a TesseraVerificationRecord of what answered: the credential identity and epoch of the machine — the home's leader, or the identity authority — and, for an observation, the lineage, timeline and revision it gave; a lookup gives none in Phase 0. When the leader's floor rises, a staging that has not been evaluated and holds a staged member or fact whose record names a credential the floor now refuses ends NotAdmitted(UnstagedDependency), #staged or not (refusesSupplierUnder:, unstageAt:; rule 3); otherwise every answer whose record it refuses is dropped and its OID awaited again — an observation's from its home, a lookup's at the authority —, a revision an answer showed published no longer named unless another answer of the home shows it, and a staging that held a place gives it up and what it staged at once, its hold recorded #answerDropped, keeping its position and its other answers: it holds no place for the wait, does not end, and awaits the new answer as it awaited the first (dropAnswersRefusedBy:at:)."
Class {
	#name : #TesseraStaging,
	#superclass : #IdentityObject,
	#instVars : [ 'work', 'wanted', 'outstanding', 'members', 'facts', 'records', 'bound', 'used', 'placed', 'outcome', 'queuedAt', 'takenAt', 'endedAt', 'began', 'unpublished', 'revisions', 'declines', 'declared', 'parked', 'answeredMark', 'lookups', 'lookedUp', 'answerRecords', 'limits', 'needs', 'waiting', 'begun', 'unpublishedHomes', 'unchecked' ],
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
	limits := Dictionary new.
	work := OrderedCollection new.
	unchecked := OrderedCollection new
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
	"The { oid. kind } of the fetch named aToken, which no longer waits; the limit it named is free again (limitOf:)."
	limits removeKey: aToken ifAbsent: [ nil ].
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

{ #category : #initialization }
TesseraStaging >> setWork: someWork bound: aByteCount [
	work := OrderedCollection new.
	unchecked := OrderedCollection new.
	wanted := Dictionary new.
	outstanding := Dictionary new.
	limits := Dictionary new.
	needs := Dictionary new.
	members := Dictionary new.
	facts := Dictionary new.
	records := Dictionary new.
	bound := aByteCount.
	used := 0.
	placed := nil.
	outcome := nil.
	began := nil.
	unpublished := Dictionary new.
	unpublishedHomes := nil.
	waiting := Set new.
	begun := Set new.
	revisions := Dictionary new.
	declines := Dictionary new.
	declared := someWork asArray asReadOnlyCopy.
	parked := false.
	answeredMark := nil.
	lookups := Dictionary new.
	lookedUp := Dictionary new.
	answerRecords := Dictionary new.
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
	"Add anOid to what is left to fetch, unless it is asked for already with this kind or for reading, which covers testing; the home looks at it for a lookup before it fetches (unchecked, takeLookupsWhere:)."
	| known item |
	known := wanted at: anOid ifAbsent: [ nil ].
	(known = #read or: [ known = aKind ]) ifTrue: [ ^ self ].
	wanted at: anOid put: aKind.
	item := { anOid. aKind }.
	work add: item.
	unchecked add: item
]

{ #category : #places }
TesseraStaging >> takePlace: aPass [
	"Hold a staging place from now on, my staging's pass numbered aPass, which its deadline's wake names (§1.2 rules 6 and 8); the first pass's number is when my staging began (beganBefore:; rule 5). A parked staging's pass starts again from what my binding declares, my answers staged as facts at one fact charge each, which cover their OIDs (rule 5, 'Not a fetch, and not bounded by the deadline': 'staged again under a new deadline, with its answers staged as facts'; TM5's slice 5e3a)."
	began ifNil: [ began := aPass ].
	placed := aPass.
	parked ifTrue: [
		parked := false.
		answeredMark := nil.
		used := facts size * TesseraProfile factCharge.
		declared do: [ :each | self want: each first kind: each last ] ]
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
	"The record of my hold, my place given up at aReading of the leader's monotonic timer (rule 8, 'What a hold lasts'; TM5's slice 5d1), read-only: { pass. queued. taken. ended. released. outcome. members. bytes } — outcome #staged, the reason of the response that ended me, or nil while I still fetch; bytes what the bound counted of what I staged, my count toward the bound (rule 6; §7.2 L2297; TM5's slice 5f)."
	^ { placed. queuedAt. takenAt. endedAt. aReading.
		outcome == #staged
			ifTrue: [ #staged ]
			ifFalse: [ outcome ifNotNil: [ :response | response text ] ].
		members size.
		used } asReadOnlyCopy
]

{ #category : #fetching }
TesseraStaging >> fetchHomes [
	"The homes I still fetch from, each { home. oid }, of every object (fetchHomesWhere:)."
	^ self fetchHomesWhere: [ :oid | true ]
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
	"A supplier's reply found nothing published under anOid, of aHome: I await an answer for it once nothing is left that I know to fetch from aHome (§1.2 rule 5, 'When an attempt comes to wait'), a further wait where I awaited aHome already (begun). An answer I hold for it is no longer good: the object it showed published has gone."
	(facts includesKey: anOid) ifTrue: [
		facts removeKey: anOid.
		records removeKey: anOid ifAbsent: [ nil ].
		used := used - TesseraProfile factCharge ].
	unpublished at: anOid put: aHome.
	self noteUnpublishedHome: aHome
]

{ #category : #awaiting }
TesseraStaging >> knowsMoreToFetchFrom: aHome [
	"Whether something is left that I know to fetch from aHome: an OID of it in my work, or a fetch of it on its way (§1.2 rule 5: an attempt does not await a home while it does)."
	(work anySatisfy: [ :each | (TesseraOids homeOf: each first) = aHome ]) ifTrue: [ ^ true ].
	^ outstanding anySatisfy: [ :each | (TesseraOids homeOf: each first) = aHome ]
]

{ #category : #awaiting }
TesseraStaging >> awaitedFrom: aHome [
	"The OIDs of aHome I await answers for, in ascending order: every one a reply found unpublished and no answer has answered for, once nothing is left that I know to fetch from aHome; none while I stage no more (§1.2 rule 5, 'When an attempt comes to wait'). A wait once begun goes on: the OIDs I came to await so are kept (waiting, beginWaitsFrom:) and still awaited while I fetch again from aHome what an answer showed published, so that the next request names them at once (§2.3, 'The first request, and the next at once': 'an OID of a named attempt that the request did not name'; §7.2 L2286; TM5's slice 5e5c). The home asks after every reply and every answer (TesseraHome requestObservations, awaitsFrom:), so a wait is kept from the moment it begins."
	| found |
	outcome ifNotNil: [ ^ #() ].
	self beginWaitsFrom: aHome.
	found := OrderedCollection new.
	unpublished keysAndValuesDo: [ :oid :home | (home = aHome and: [ waiting includes: oid ]) ifTrue: [ found add: oid ] ].
	^ (found asArray sorted: [ :a :b | (TesseraRecords isBytes: b before: a) not ]) asReadOnlyCopy
]

{ #category : #awaiting }
TesseraStaging >> awaitedHomes [
	"The homes I await answers from now (awaitsFrom:), each asked once, among the homes of unpublished, which I keep (unpublishedHomes): with many OIDs of one home unpublished, finding the homes anew after every reply cost the home's turn as much as the OIDs (TM5's slice 5e5c, §7.2 L2286)."
	unpublishedHomes ifNil: [
		unpublishedHomes := OrderedCollection new.
		unpublished do: [ :home | (unpublishedHomes includes: home) ifFalse: [ unpublishedHomes add: home ] ] ].
	^ (unpublishedHomes select: [ :home | self awaitsFrom: home ]) asArray
]

{ #category : #awaiting }
TesseraStaging >> isAwaiting [
	"Whether an OID a reply found unpublished still waits for an answer, or an OID still waits for a lookup at the identity authority, so that my staging is not complete (§1.2 rule 5: evaluated 'once everything that it declares is staged or answered for'; TM5's slices 5e2 and 5e4a)."
	^ unpublished notEmpty or: [ lookups notEmpty ]
]

{ #category : #awaiting }
TesseraStaging >> isAwaitingOid: anOid [
	^ outcome isNil and: [ unpublished includesKey: anOid ]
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

{ #category : #awaiting }
TesseraStaging >> mayAwaitPastDeadline [
	"Whether my deadline, passing now, leaves me waiting for publication rather than refused (§1.2 rule 5, 'Not a fetch, and not bounded by the deadline'; TM5's slice 5e3a): every fetch is answered and only observations are outstanding, or every fetch still unanswered was made after an answer that arrived in this pass, so that the deadline left the fetches it led to too little time."
	outcome ifNotNil: [ ^ false ].
	(outstanding isEmpty and: [ work isEmpty ]) ifTrue: [ ^ self isAwaiting ].
	answeredMark ifNil: [ ^ false ].
	^ outstanding keys allSatisfy: [ :each | each > answeredMark ]
]

{ #category : #awaiting }
TesseraStaging >> answeredIn: aToken [
	"An answer of an observation that served my pass arrived now, aToken a token of the queue taken at its arrival: a fetch made after it has a later token (mayAwaitPastDeadline; TM5's slice 5e3a). Noted only while I hold a place."
	placed ifNotNil: [ answeredMark := aToken ]
]

{ #category : #awaiting }
TesseraStaging >> parkAt: aReading [
	"My deadline passed and I may await publication past it (mayAwaitPastDeadline): give up my place at aReading of the leader's monotonic timer and what I staged (parkAt:as:; §1.2 rule 5, 'Not a fetch, and not bounded by the deadline'; TM5's slice 5e3a). Answers the record of the hold given up (holdReleasedAt:), its outcome #awaitingPublication where an OID is still awaited, #answerKept where every answer has arrived and a fetch made after the last of them was still out (§7.2 L2253's repeat)."
	^ self parkAt: aReading as: (self isAwaiting ifTrue: [ #awaitingPublication ] ifFalse: [ #answerKept ])
]

{ #category : #awaiting }
TesseraStaging >> isParked [
	"Whether I gave up my place at a deadline to await publication and have not taken one since (parkAt:; TM5's slice 5e3a)."
	^ parked
]

{ #category : #ending }
TesseraStaging >> closedAt: aReading [
	"My attempt's session closed before it proposed (§6.2, 'When a session closes'; TM5's slice 5e3c): I end at aReading of the leader's monotonic timer, giving up my place and what I staged and awaiting nothing more, observations and lookups alike; answers the record of my hold (holdReleasedAt:), its outcome #ClosedSession, or nil where I held no place."
	| record |
	record := placed isNil
		ifTrue: [ nil ]
		ifFalse: [ { placed. queuedAt. takenAt. endedAt ifNil: [ aReading ]. aReading. #ClosedSession. members size. used } asReadOnlyCopy ].
	outcome := #closed.
	outstanding := Dictionary new.
	limits := Dictionary new.
	work := OrderedCollection new.
	unchecked := OrderedCollection new.
	unpublished := Dictionary new.
	unpublishedHomes := nil.
	waiting := Set new.
	begun := Set new.
	lookups := Dictionary new.
	members := Dictionary new.
	placed := nil.
	parked := false.
	^ record
]

{ #category : #lookups }
TesseraStaging >> takeLookupsWhere: aBlock [
	"Move each item of work added since the home last looked (unchecked) whose OID satisfies aBlock — an OID whose range neither the leader's records nor its home's state holds (TesseraHome noteLookupsFor:; TESSERA v1.6, slice 5m) —, and that no lookup has answered in this attempt, to lookups, to be awaited at once (§1.2 rule 5, 'The lookup': 'It waits for no fetch first, because nothing can be fetched for such an OID until a lookup names its home'; TM5's slice 5e4a). An item comes into work for the first time when my staging begins or a bundle names it (want:kind:); one put back is of a home already known, so the home looks only at new items, once each, as it does after every reply (TM5's slice 5e5c). Answers whether any was moved."
	| moving |
	outcome ifNotNil: [ ^ false ].
	unchecked isEmpty ifTrue: [ ^ false ].
	moving := unchecked select: [ :each | (lookedUp includesKey: each first) not and: [ aBlock value: each first ] ].
	unchecked := OrderedCollection new.
	moving isEmpty ifTrue: [ ^ false ].
	work := work reject: [ :each | moving includes: each ].
	moving do: [ :each | lookups at: each first put: (((lookups at: each first ifAbsent: [ nil ]) = #read) ifTrue: [ #read ] ifFalse: [ each last ]) ].
	^ true
]

{ #category : #lookups }
TesseraStaging >> awaitedLookups [
	"The OIDs I await a lookup of at the identity authority, in the order of their encodings (TM5's slice 5e4a)."
	outcome ifNotNil: [ ^ #() ].
	^ (lookups keys asArray sorted: [ :a :b | (TesseraRecords isBytes: b before: a) not ]) asReadOnlyCopy
]

{ #category : #lookups }
TesseraStaging >> isAwaitingLookup: anOid [
	^ outcome isNil and: [ lookups includesKey: anOid ]
]

{ #category : #lookups }
TesseraStaging >> lookupAnswerOf: anOid [
	"The home a lookup gave for anOid in this attempt, #none where it found no reserved range, nil where none answered (TM5's slice 5e4a)."
	^ lookedUp at: anOid ifAbsent: [ nil ]
]

{ #category : #awaiting }
TesseraStaging >> published: anOid home: aHome revision: aRevision record: aRecord [
	"An answer of an observation of publication at aHome, under the credential aRecord names, shows anOid published at aRevision: I fetch it again, and every fetch from aHome from now on names the highest such revision as its least (§1.2 rule 5, 'After an answer shows an OID published'), while the answer's record stands (answerRecords; 'Records of answers'; TM5's slice 5e4b). Its wait is over (waiting); should a later fetch find it unpublished, a further wait begins. A parked staging puts nothing into work: its next pass starts again from what my binding declares and reaches the OID from there (takePlace:), so that it is fetched once, not twice (TM5's slice 5e6, §7.2 L2285), as lookedUp:home:ownHome:record: does."
	unpublished removeKey: anOid ifAbsent: [ nil ].
	unpublishedHomes := nil.
	waiting remove: anOid ifAbsent: [ nil ].
	answerRecords at: anOid put: { #observation. #published. aHome. aRevision. aRecord } asReadOnlyCopy.
	revisions at: aHome put: ((revisions at: aHome ifAbsent: [ 0 ]) max: aRevision).
	parked ifFalse: [ work add: { anOid. wanted at: anOid ifAbsent: [ #read ] } asReadOnlyCopy ]
]

{ #category : #awaiting }
TesseraStaging >> parkAt: aReading as: aReason [
	"Give up my place at aReading of the leader's monotonic timer and what I staged, keeping my position, began, my answers — the facts { #answered. … }, revisions, their records and the OIDs still awaited — and declared (§1.2 rule 5, 'Not a fetch, and not bounded by the deadline'; TM5's slices 5e3a and 5e4b). The fetches still out are abandoned, their replies discarded unread, and what statements showed roots to need is forgotten with the bytes staged. Answers the record of the hold given up (holdReleasedAt:), its outcome aReason, with the bytes the bound counted before I gave them up."
	| record kept |
	endedAt := aReading.
	record := { placed. queuedAt. takenAt. endedAt. aReading. aReason. members size. used } asReadOnlyCopy.
	kept := Dictionary new.
	facts keysAndValuesDo: [ :oid :fact | (fact isArray and: [ fact first = #answered ]) ifTrue: [ kept at: oid put: fact ] ].
	facts := kept.
	members := Dictionary new.
	records := Dictionary new.
	outstanding := Dictionary new.
	limits := Dictionary new.
	needs := Dictionary new.
	work := OrderedCollection new.
	unchecked := OrderedCollection new.
	wanted := Dictionary new.
	declines := Dictionary new.
	used := 0.
	placed := nil.
	parked := true.
	answeredMark := nil.
	queuedAt := nil.
	takenAt := nil.
	endedAt := nil.
	^ record
]

{ #category : #floor }
TesseraStaging >> refusesSupplierUnder: aFloor [
	"Whether aFloor refuses the credential of a supplier's statement that covered something I staged, a member or a fact (records; §1.2 rule 5, 'Verification records': 'A staged entry whose record names a credential that the leader's floor now refuses is dropped, and what it described is unstaged'; TM5's slice 5e4b)."
	^ records anySatisfy: [ :each | each notNil and: [ aFloor refusesRecord: each ] ]
]

{ #category : #floor }
TesseraStaging >> unstageAt: aReading [
	"What I staged is dropped under a risen floor (refusesSupplierUnder:): my attempt, not yet evaluated, ends NotAdmitted(UnstagedDependency) at aReading, though I had completed (§1.2 rule 5, 'Verification records': 'An attempt that had staged it and has not yet been evaluated ends as rule 3 states'; §7.2 L2293; TM5's slice 5e4b). An attempt that ended otherwise is left as it is."
	(outcome isNil or: [ outcome == #staged ]) ifFalse: [ ^ self ].
	outcome := nil.
	self endWith: (TesseraResponse notAdmitted: #UnstagedDependency) at: aReading
]

{ #category : #floor }
TesseraStaging >> dropAnswersRefusedBy: aFloor at: aReading [
	"The leader's floor has risen to aFloor and its cache dropped no range (dropAnswersRefusedBy:ranges:at:): every answer whose record aFloor refuses is dropped and its OID awaited again. Answers the record of the hold I gave up for it, or nil."
	^ self dropAnswersRefusedBy: aFloor ranges: #() at: aReading
]

{ #category : #floor }
TesseraStaging >> dropAnswer: anOid [
	"Drop the answer kept for anOid and await anOid again as I awaited it first (dropAnswersRefusedBy:at:; TM5's slice 5e4b): the fact it staged, { #answered. … }, is unstaged; a lookup's answer is forgotten (lookedUp) and the OID looked up again, with the kind my binding declares it for, #read for a member a bundle named; an observation's has the OID await its home again, a further wait (noteUnpublishedHome:), and an answer that showed it published no longer raises the least revision of that home's fetches (reviseLeastRevisionOf:)."
	| entry fact |
	entry := answerRecords removeKey: anOid ifAbsent: [ ^ self ].
	fact := facts at: anOid ifAbsent: [ nil ].
	(fact isArray and: [ fact first = #answered ]) ifTrue: [
		facts removeKey: anOid.
		placed isNil ifFalse: [ used := used - TesseraProfile factCharge ] ].
	entry first = #lookup ifTrue: [
		lookedUp removeKey: anOid ifAbsent: [ nil ].
		^ lookups at: anOid put: (self declaredKindOf: anOid) ].
	(entry at: 2) = #published ifTrue: [ self reviseLeastRevisionOf: (entry at: 3) ].
	unpublished at: anOid put: (entry at: 3).
	self noteUnpublishedHome: (entry at: 3)
]

{ #category : #floor }
TesseraStaging >> reviseLeastRevisionOf: aHome [
	"The least revision of every later fetch from aHome once an answer that showed an object of it published is dropped: the highest revision of the answers of aHome still kept that show one published, or none (revisions; §1.2 rule 5, 'After an answer shows an OID published'; TM5's slice 5e4b)."
	| var highest |
	highest := nil.
	answerRecords do: [ :each |
		((each at: 2) = #published and: [ (each at: 3) = aHome ]) ifTrue: [ highest := (highest ifNil: [ 0 ]) max: (each at: 4) ] ].
	highest ifNil: [ ^ revisions removeKey: aHome ifAbsent: [ nil ] ].
	revisions at: aHome put: highest
]

{ #category : #floor }
TesseraStaging >> declaredKindOf: anOid [
	"The kind my binding declares anOid for, #read for one it does not declare — a member a bundle named (TM5's slice 5e4b)."
	declared do: [ :each | each first = anOid ifTrue: [ ^ each last ] ].
	^ #read
]

{ #category : #floor }
TesseraStaging >> answerRecordOf: anOid [
	"{ #observation or #lookup. what it showed. home. revision. record } of the answer kept for anOid, or nil (answerRecords; §1.2 rule 5, 'Records of answers'; TM5's slice 5e4b)."
	^ answerRecords at: anOid ifAbsent: [ nil ]
]

{ #category : #'awaiting publication' }
TesseraStaging >> began [
	"The token of my first pass, the queue's (takePlace:), or nil before my staging began: a request whose token is higher was sent after it began (beganBefore:), and its record names me with it (TesseraHome oidsAwaitedBy:; TM5's slice 5e5b)."
	^ began
]

{ #category : #fetching }
TesseraStaging >> sent: aWork token: aToken limit: aLimit [
	"A fetch of aWork { oid. kind } is on its way, named aToken, with the byte limit aLimit, which stays reserved until its reply is received (unreserved; rule 6, 'The bound'; TM5's slice 5e5c)."
	outstanding at: aToken put: aWork.
	limits at: aToken put: aLimit
]

{ #category : #fetching }
TesseraStaging >> limitOf: aToken [
	"The byte limit the fetch named aToken named, 0 where none is on its way under it (TM5's slice 5e5c)."
	^ limits at: aToken ifAbsent: [ 0 ]
]

{ #category : #fetching }
TesseraStaging >> unreserved [
	"What the bound has left less the limits of my fetches on their way: what further fetches may name, so that the limits of my fetches together never exceed the bound (rule 6, 'The bound'; TM5's slice 5e5c)."
	^ (self remaining - (limits inject: 0 into: [ :sum :each | sum + each ])) max: 0
]

{ #category : #fetching }
TesseraStaging >> hasRoomIn: aWindow [
	"Whether a further fetch keeps my replies unanswered or unverified within aWindow, the profile's fetch window (rule 6, 'Evidence awaiting verification'; TM5's slice 5e5c). A reply is verified as it is received, so the fetches on their way are what counts."
	^ outstanding size < aWindow
]

{ #category : #fetching }
TesseraStaging >> limitFor: anOid window: aWindow [
	"The byte limit of my next fetch for reading, of anOid, or nil where it must wait for the replies on their way (rule 6, 'The bound': 'The limits of an attempt's fetches together never exceed it'; TM5's slice 5e5c): what is unreserved, divided among the fetches I may make now — the room left in aWindow, or this fetch and the rest of my work for reading where that is less (readsInWorkUpTo:) —, and no less than what a statement showed anOid's root to need (needs). Where the share comes to nothing, all that is unreserved when no fetch is on its way, so that a root that does not fit what the bound has left is answered by its size, and nil otherwise."
	| free need room ways share |
	free := self unreserved.
	need := needs at: anOid ifAbsent: [ 0 ].
	need > free ifTrue: [ ^ nil ].
	room := aWindow - outstanding size.
	ways := room min: (self readsInWorkUpTo: room) + 1.
	share := free // (ways max: 1).
	share = 0 ifTrue: [ ^ outstanding isEmpty ifTrue: [ free ] ifFalse: [ nil ] ].
	^ share max: need
]

{ #category : #fetching }
TesseraStaging >> need: anOid bytes: aByteCount kind: aKind [
	"A verified statement showed anOid's root too large for the limit of the fetch it answered, not for what the bound has left: the root needs a limit of aByteCount, its size and the fact charge, and is fetched again first (limitFor:window:; rule 5, 'An object that does not fit a fetch'; TM5's slice 5e5c)."
	needs at: anOid put: aByteCount.
	work addFirst: { anOid. aKind } asReadOnlyCopy
]

{ #category : #fetching }
TesseraStaging >> exceedsBound: anOid [
	"Whether a verified statement showed anOid's root, not yet staged, to need more than what the bound has left (need:bytes:kind:): the statement that establishes NotAdmitted(LimitExceeded(stagedBytes)) (rule 6, 'The bound'; TM5's slice 5e5c)."
	^ (needs at: anOid ifAbsent: [ 0 ]) > self remaining and: [ (self isStagedOid: anOid) not ]
]

{ #category : #fetching }
TesseraStaging >> putBack: aWork [
	"aWork { oid. kind } waits, first of what is left to fetch, for the replies on their way to free the limit it needs (limitFor:window:; TM5's slice 5e5c)."
	work addFirst: aWork
]

{ #category : #awaiting }
TesseraStaging >> beginWaitsFrom: aHome [
	"Keep the waits for aHome that begin now: once nothing is left that I know to fetch from aHome, every OID of it a reply found unpublished is awaited, and stays awaited until an answer comes, whatever I fetch from aHome meanwhile (waiting; §1.2 rule 5, 'When an attempt comes to wait'; §2.3, 'The first request, and the next at once'; TM5's slice 5e5c). Done once for aHome until an OID of it is found unpublished again (begun, noteUnpublishedHome:)."
	(begun includes: aHome) ifTrue: [ ^ self ].
	(self knowsMoreToFetchFrom: aHome) ifTrue: [ ^ self ].
	unpublished keysAndValuesDo: [ :oid :home | home = aHome ifTrue: [ waiting add: oid ] ].
	begun add: aHome
]

{ #category : #awaiting }
TesseraStaging >> awaitsFrom: aHome [
	"Whether I await an answer for an OID of aHome now, as awaitedFrom: would answer one, the waits that begin now kept (beginWaitsFrom:): found without collecting or ordering the OIDs, since the home asks after every reply (TesseraHome requestObservations, awaitedHomes)."
	outcome ifNotNil: [ ^ false ].
	self beginWaitsFrom: aHome.
	waiting isEmpty ifTrue: [ ^ false ].
	unpublished keysAndValuesDo: [ :oid :home | (home = aHome and: [ waiting includes: oid ]) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #fetching }
TesseraStaging >> readsInWorkUpTo: aCount [
	"How many items of my work are for reading, counted no further than aCount: all limitFor:window: needs, which divides by no more than the room in the window, and asks after every reply (TM5's slice 5e5c). An OID that awaits a lookup for reading counts as one (lookups): it is fetched once a lookup names its home, and a fetch made before then leaves it a share, so that it is fetched at once, not behind the replies on their way (§7.2 L2262, 'Looked up at once': 'Once the lookup names B, the attempt must fetch the OID from B and await B, while C is still held back'; TESSERA v1.6, slice 5m)."
	| var reads |
	reads := 0.
	aCount <= 0 ifTrue: [ ^ 0 ].
	work do: [ :each |
		each last = #read ifTrue: [
			reads := reads + 1.
			reads >= aCount ifTrue: [ ^ reads ] ] ].
	lookups do: [ :kind |
		kind = #read ifTrue: [
			reads := reads + 1.
			reads >= aCount ifTrue: [ ^ reads ] ] ].
	^ reads
]

{ #category : #awaiting }
TesseraStaging >> noteUnpublishedHome: aHome [
	"An OID of aHome is unpublished again or anew, and not yet awaited: aHome is among the homes of unpublished (unpublishedHomes), and its waits begin again once nothing is left to fetch from it (begun; TM5's slice 5e5c)."
	begun remove: aHome ifAbsent: [ nil ].
	unpublishedHomes ifNotNil: [ :homes | (homes includes: aHome) ifFalse: [ homes add: aHome ] ]
]

{ #category : #awaiting }
TesseraStaging >> keptWhileParked [
	"What I keep while I await publication, my place given up (parkAt:as:): { the homes I keep a revision for. the OIDs I await. the answers I keep } — one revision for a home, r_obs, and nothing for each member an OID of it reaches (§1.2 rule 5, 'After an answer shows an OID published'; §7.2 L2285; TM5's slice 5e6)."
	^ { revisions size. unpublished size. facts size } asReadOnlyCopy
]

{ #category : #fetching }
TesseraStaging >> workOf: aHome [
	"What is left to fetch of the home aHome, each { oid. kind }, in its order: what early shedding asks the leader's cache about (TesseraHome mayStageFromCache:home:; §1.2 rule 8; TM5's slice 5f)."
	^ (work select: [ :each | (TesseraOids homeOf: each first) = aHome ]) asArray
]

{ #category : #awaiting }
TesseraStaging >> answered: anOid code: aCode home: aHome revision: aRevision token: aToken [
	"An answer of an observation of publication at aHome, at aRevision, shows nothing published under anOid, aCode #unpublished or #spent — or a lookup found it in no reserved range, #noRange —: staged as a fact at one fact charge, on which the decision rests (§1.2 rule 5; §7.2 L2254), with aToken, the token of the request it answers, so that an evaluation of a query serves only the members that arrived before it was requested (requestsReliedOnConsulting:; §6.2, 'What an evaluation of a query serves'; TM5's slice 5h2)."
	unpublished removeKey: anOid ifAbsent: [ nil ].
	unpublishedHomes := nil.
	waiting remove: anOid ifAbsent: [ nil ].
	(members includesKey: anOid) ifTrue: [ ^ self ].
	(facts includesKey: anOid) ifFalse: [ used := used + TesseraProfile factCharge ].
	facts at: anOid put: { #answered. aCode. aHome. aRevision. aToken } asReadOnlyCopy.
	records removeKey: anOid ifAbsent: [ nil ]
]

{ #category : #awaiting }
TesseraStaging >> answered: anOid code: aCode home: aHome revision: aRevision record: aRecord token: aToken [
	"An answer of an observation of publication at aHome, at aRevision, under the credential aRecord names, to the request sent under aToken, shows nothing published under anOid, aCode #unpublished or #spent: staged as a fact at one fact charge (answered:code:home:revision:token:), with the record of what answered (§1.2 rule 5, 'Records of answers': 'An observation gives the turn's lineage and timeline, and the revision of its entry at the object's home'; TM5's slice 5e4b), which a rise of the floor past its credential drops (dropAnswersRefusedBy:at:)."
	(members includesKey: anOid) ifFalse: [ answerRecords at: anOid put: { #observation. aCode. aHome. aRevision. aRecord } asReadOnlyCopy ].
	self answered: anOid code: aCode home: aHome revision: aRevision token: aToken
]

{ #category : #lookups }
TesseraStaging >> lookedUp: anOid home: aHome ownHome: anOwnHome record: aRecord token: aToken [
	"A lookup's answer for anOid, which I await (§1.2 rule 5, 'The fact'; TM5's slice 5e4a), to the lookup sent under aToken, under the credential aRecord names: aHome, whose reserved range holds it, puts it back at the front of work, to be fetched from that home — a parked staging reaches it again from what it declares when it takes a place (takePlace:) —; nil, no reserved range, stages the fact { #answered. #noRange. anOwnHome. nil. aToken } at one fact charge (answered:code:home:revision:token:). Either is kept (lookedUp), so that the OID is not looked up again in this attempt, with the record of the answer, which gives no lineage, timeline or position in Phase 0 ('Records of answers'; TM5's slice 5e4b) and which a rise of the floor past its credential drops (dropAnswersRefusedBy:at:). Where an observation's answer is kept for anOid — it is looked up again after the floor took the range it was routed by (lookUpAgain:) —, that answer serves where aHome gave it, and keeps its record, and is dropped otherwise (dropObservationAnswer:; L452; TESSERA v1.6, slice 5m)."
	| kind previous |
	kind := lookups removeKey: anOid ifAbsent: [ ^ self ].
	lookedUp at: anOid put: (aHome ifNil: [ #none ]).
	previous := answerRecords at: anOid ifAbsent: [ nil ].
	(previous notNil and: [ previous first = #observation ]) ifTrue: [
		(previous at: 3) = aHome ifTrue: [
			parked ifFalse: [ work addFirst: { anOid. kind } asReadOnlyCopy ].
			^ self ].
		self dropObservationAnswer: anOid ].
	answerRecords at: anOid put: { #lookup. (aHome ifNil: [ #noRange ] ifNotNil: [ #home ]). aHome. nil. aRecord } asReadOnlyCopy.
	aHome ifNil: [ ^ self answered: anOid code: #noRange home: anOwnHome revision: nil token: aToken ].
	parked ifFalse: [ work addFirst: { anOid. kind } asReadOnlyCopy ]
]

{ #category : #awaiting }
TesseraStaging >> requestsReliedOnConsulting: someOids [
	"The tokens of the requests that obtained the staged facts my attempt relied on that could have changed since (§6.2, 'What an evaluation of a query serves'; TM5's slice 5h2): an observation's answer that found an OID neither published nor spent (#unpublished), or a lookup's that found it in no reserved range (#noRange) — every other fact never changes: bytes, a flag, that an OID is spent —, where the evaluation used it (someOids, or #all) or where the OID is declared for reading, its fact giving the closure no members at one fact charge and so deciding whether the binding fits (rule 6). A fact about an object declared for testing alone counts one fact charge whether or not it is published, so admission does not rest on it."
	| tokens |
	tokens := OrderedCollection new.
	facts keysAndValuesDo: [ :oid :fact |
		((fact isArray and: [ fact first = #answered and: [ fact size = 5 and: [ #(#unpublished #noRange) includes: (fact at: 2) ] ] ])
			and: [ someOids = #all or: [ (someOids includes: oid) or: [ (self declaredKindOf: oid) = #read ] ] ])
			ifTrue: [ tokens add: (fact at: 5) ] ].
	^ tokens asArray
]

{ #category : #fetching }
TesseraStaging >> fetchHomesWhere: aBlock [
	"The homes I still fetch from, each { home. oid } with the first object of it I fetch or have on its way — the fetches on their way first, in the order of their tokens, then what is left to fetch —, in that order, each home once, of the objects whose OID satisfies aBlock: those whose probes early shedding consults, and an object each to name in a probe (§1.2 rule 8; TM5's slice 5d2). The leader passes a block that holds only for an OID whose range it knows (TesseraHome knownFetchHomesOf:; L480; TESSERA v1.6, slice 5m)."
	| found seen |
	found := OrderedCollection new.
	seen := Dictionary new.
	(((outstanding keys asArray sorted: [ :a :b | a <= b ]) collect: [ :each | outstanding at: each ]) , work asArray) do: [ :each |
		(aBlock value: each first) ifTrue: [ | home |
			home := TesseraOids homeOf: each first.
			(seen includesKey: home) ifFalse: [
				seen at: home put: true.
				found add: { home. each first } asReadOnlyCopy ] ] ].
	^ found asArray
]

{ #category : #floor }
TesseraStaging >> dropAnswersRefusedBy: aFloor ranges: someRanges at: aReading [
	"The leader's floor has risen to aFloor (§1.2 rule 5, 'When the floor refuses one': 'A record of an answer that names a credential which the leader's floor now refuses is dropped, whether the answer is staged in a place or kept by an attempt that awaits publication. The answer is then asked for again … The attempt keeps its position, holds no place for the wait, and does not end'; §7.2 L2263; TM5's slice 5e4b): every answer whose record aFloor refuses is dropped and its OID awaited again (dropAnswer:). someRanges, each { home. low. high }, are the ranges the leader's cache dropped with the answers they came from (TesseraRangeCache dropRefusedBy:): 'an attempt that knew an OID's home from that range holds the answer for this rule: it looks the OID up again, as it does an OID whose range it does not know' (L452; TESSERA v1.6, slice 5m), so every OID of them that I fetch, await, hold an observation's answer for or had a lookup place, but whose own lookup's answer the floor does not refuse, is looked up again (oidsRoutedBy:, lookUpAgain:). Where any is and I hold a place, completed or not, I give it up at aReading and what I staged first, my hold recorded #answerDropped (parkAt:as:), so that I hold no place while I await the new answer. Answers the record of that hold, or nil."
	| refused rerouted hold |
	refused := (answerRecords keys select: [ :oid | aFloor refusesRecord: (answerRecords at: oid) last ]) asArray.
	rerouted := (self oidsRoutedBy: someRanges) reject: [ :oid | | entry |
		entry := answerRecords at: oid ifAbsent: [ nil ].
		(refused includes: oid) or: [ entry notNil and: [ entry first = #lookup ] ] ].
	(refused isEmpty and: [ rerouted isEmpty ]) ifTrue: [ ^ nil ].
	hold := placed isNil
		ifTrue: [ nil ]
		ifFalse: [
			outcome := nil.
			self parkAt: aReading as: #answerDropped ].
	refused do: [ :oid | self dropAnswer: oid ].
	rerouted do: [ :oid | self lookUpAgain: oid ].
	^ hold
]

{ #category : #floor }
TesseraStaging >> oidsRoutedBy: someRanges [
	"The OIDs I fetch or have a fetch of on its way, await from a home, hold an observation's answer for, or that a lookup's answer placed in a home, that lie in one of someRanges, each { home. low. high } (dropAnswersRefusedBy:ranges:at:; L452; TESSERA v1.6, slice 5m). A range holds the OIDs of its home's key whose serials lie in it (ADR-T01 B.4)."
	| found |
	someRanges isEmpty ifTrue: [ ^ #() ].
	found := Set new.
	work do: [ :each | found add: each first ].
	outstanding do: [ :each | found add: each first ].
	unpublished keysDo: [ :oid | found add: oid ].
	waiting do: [ :oid | found add: oid ].
	lookedUp keysAndValuesDo: [ :oid :home | home = #none ifFalse: [ found add: oid ] ].
	answerRecords keysAndValuesDo: [ :oid :entry | entry first = #observation ifTrue: [ found add: oid ] ].
	^ (found select: [ :oid | someRanges anySatisfy: [ :range | (TesseraOids homeOf: oid) = range first and: [ (TesseraOids serialOf: oid) between: (range at: 2) and: (range at: 3) ] ] ]) asArray
]

{ #category : #floor }
TesseraStaging >> lookUpAgain: anOid [
	"Look anOid up again, as an OID whose range I do not know (§1.2 rule 5, 'When the floor refuses one', L452; TESSERA v1.6, slice 5m): what a lookup placed it in is forgotten (lookedUp), it leaves work, and it is awaited at the authority with the kind my binding declares it for, #read for a member a bundle named. An observation's answer kept for it stays, and serves only once the new lookup names the home that gave it (lookedUp:home:ownHome:record:token:)."
	lookedUp removeKey: anOid ifAbsent: [ nil ].
	work := work reject: [ :each | each first = anOid ].
	lookups at: anOid put: (self declaredKindOf: anOid)
]

{ #category : #floor }
TesseraStaging >> dropObservationAnswer: anOid [
	"An observation's answer kept for anOid, which a new lookup shows to be of another home than the one that gave it (lookedUp:home:ownHome:record:token:; §1.2 rule 5, L452: 'An answer of an observation of publication for the OID serves only once the new lookup names the home that gave it, and is dropped if it names another'; TESSERA v1.6, slice 5m): the answer and the fact it staged are dropped, the OID awaits that home no longer, and an answer that showed it published no longer raises the least revision of that home's fetches (reviseLeastRevisionOf:)."
	| entry fact |
	entry := answerRecords removeKey: anOid ifAbsent: [ ^ self ].
	fact := facts at: anOid ifAbsent: [ nil ].
	(fact isArray and: [ fact first = #answered ]) ifTrue: [
		facts removeKey: anOid.
		placed isNil ifFalse: [ used := used - TesseraProfile factCharge ] ].
	(entry at: 2) = #published ifTrue: [ self reviseLeastRevisionOf: (entry at: 3) ].
	unpublished removeKey: anOid ifAbsent: [ nil ].
	waiting remove: anOid ifAbsent: [ nil ].
	unpublishedHomes := nil
]

{ #category : #fetching }
TesseraStaging >> hasCountedPastBound [
	"Whether what I have counted, members and facts alike, has passed the bound (rule 6, 'The bound', L457: 'A binding's declared dependencies do not fit when a charge that they bear would take what the attempt has counted past the bound: … or the fact charge of a fact that is to be staged. A fact's charge establishes it as a size does'; TESSERA v1.6, slice 5n). A fact staged — a mutable or immutable root's, an observation's answer, a lookup's of no range, one from the leader's cache — counts one fact charge (stageFact:fact:record:, answered:code:home:revision:token:); a fetch's limit keeps the members it brings within what the bound had left when it was made, so that a fact staged since, or a member that arrives after one, takes me past it."
	^ used > bound
]
