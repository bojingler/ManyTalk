"I hold a voter's lease of fencing mechanism 3 (§6.4.3; Appendix A, Leases; TM4's slice 4f2): a plain object, one per voter incarnation, which a simulated world or a node's loop owns and hands to the voter as its fence (TesseraRaftNode). I know my machine ID (TS-STMT-04's form, node-<n>), my group's number (1), my lineage's serving epoch, the trust suite, the floor and the authority's credentials that stand, by which I verify a grant, whichever of them signed it (floor:credentials:; TM7's slice 7g); and my timer's reading in microseconds: the world's per-node timer, which my owner gives me (now:), or in a node's process a timer I read afresh whenever I am asked about my lease or told of a validation (timer:, a block answering the clock that counts through sleep, hood item H13, T43; TM4's slice 4f4), so that a validation is measured when it happens (L2723) and a suspension counts as elapsed time (L1706, L3366). A restart of my process keeps no lease (L1707's 'need not'): my owner makes a new holder.

requestDue answers the request to send now, { machine. group. request }, or nil: a new one when I hold no live lease or when no more than the margin M remains of it (L3366), and the same request again, its ID unchanged, on Appendix A's client backoff (50 ms doubling to 5 s, L3343) while it is unanswered — until it has been outstanding for a whole lease since its first sending, when a grant of it could never be live and a new request takes its place (TM4's slice 4f3). nextDueReading answers the reading at which requestDue will next answer one, so that my owner can wake me then. A request's ID is the first 16 bytes of C over [machine, group, bootNonce, counter], unique for my life (the TESSERA session's decision on 4f's Q1: the boot nonce is the world's incarnation number, or a process's wall clock at its start); its first sending's reading is taken once, and a repeat never moves it (L1704, L1717). take: verifies a statement the authority answered (type 13, signed under a credential I know as role 2 and not refused by the floor, subject group mine, body holder mine, its request one I sent, fence [7, servingEpoch]), and keeps the grant whose end — the first sending plus its duration — is the latest; an answer to a request I do not know, or one that fails verification, is ignored. isLive is true while I hold a lease and my timer shows less than its duration since the request's first sending (L1720: on a timer that has counted without a break since then); remaining answers how much is left. A suite or a floor I am given anew re-verifies the lease I hold and drops it when refused (L2410's rule, through TS-0's refusal; T38); requestDue then answers a new request at once (§6.4.3 L1722). measureFromLastSending: is a broken variant for the tests (§7.6 L2730): it measures from the last sending instead, which the run's oracle must catch.

My voter tells me of every validation (validated:, with what it made eligible), which I keep with my timer's reading and my lease's request until my owner takes them (takeValidations), for a world's oracle (TM4's slice 4f3): every validation must fall before its grant's guard ends on the authority's clock (L2723, L2730)."
Class {
	#name : #TesseraLeaseHolder,
	#superclass : #IdentityObject,
	#instVars : [ 'machine', 'group', 'servingEpoch', 'suite', 'credentials', 'floor', 'bootNonce', 'counter', 'reading', 'requests', 'lease', 'fromLastSending', 'validations', 'timer' ],
	#category : 'Tessera-Simulation'
}

{ #category : #timing }
TesseraLeaseHolder class >> backoffMicrosAfter: aCount [
	"Appendix A's client backoff (L3343) after aCount sendings: 50 ms, doubling, at most 5 s."
	^ (50000 * (2 raisedTo: (aCount - 1 max: 0))) min: 5000000
]

{ #category : #'instance creation' }
TesseraLeaseHolder class >> machine: aMachineId group: aGroupNumber servingEpoch: anEpoch suite: aSuite credential: someCredentialBytes floor: someFloorBytes bootNonce: aNonce [
	"A holder for the voter aMachineId of group aGroupNumber, verifying grants by the authority's credential and floor, its request IDs drawn from aNonce, unique for this incarnation."
	^ self new setMachine: aMachineId group: aGroupNumber servingEpoch: anEpoch suite: aSuite credential: someCredentialBytes floor: someFloorBytes bootNonce: aNonce
]

{ #category : #trust }
TesseraLeaseHolder >> floor: someFloorBytes [
	"A floor given anew: the lease I hold is verified again and dropped when refused."
	floor := TesseraFloor fromSigned: someFloorBytes.
	self reverify
]

{ #category : #grants }
TesseraLeaseHolder >> isLive [
	"Whether I hold a lease my timer shows to have time left: less than its duration since its request's first sending (L1720), my timer read afresh (readTimer)."
	self readTimer.
	lease isNil ifTrue: [ ^ false ].
	^ reading - (lease at: 2) < (lease at: 3)
]

{ #category : #grants }
TesseraLeaseHolder >> lease [
	"{ request. firstSending. durationMicros. statement } of the lease I hold, or nil."
	^ lease
]

{ #category : #accessing }
TesseraLeaseHolder >> machine [
	^ machine
]

{ #category : #accessing }
TesseraLeaseHolder >> servingEpoch [
	^ servingEpoch
]

{ #category : #grants }
TesseraLeaseHolder >> margin [
	"M: when no more than this remains I ask again (Appendix A: 30 minutes of 60; half a scaled lease)."
	^ TesseraProfile leaseMarginMicrosFor: (lease isNil ifTrue: [ TesseraProfile leaseDurationMicros ] ifFalse: [ lease at: 3 ])
]

{ #category : #testing }
TesseraLeaseHolder >> measureFromLastSending: aBoolean [
	"The broken variant of §7.6 L2730 (tests only): a lease measured from its request's last sending instead of its first."
	fromLastSending := aBoolean
]

{ #category : #timer }
TesseraLeaseHolder >> now: aReading [
	"My timer reads aReading microseconds; an earlier reading is ignored (a monotonic timer)."
	reading := reading max: aReading.
	^ reading
]

{ #category : #timer }
TesseraLeaseHolder >> reading [
	^ reading
]

{ #category : #grants }
TesseraLeaseHolder >> remaining [
	"The microseconds my lease has left on my timer; 0 without a live one."
	self isLive ifFalse: [ ^ 0 ].
	^ (lease at: 3) - (reading - (lease at: 2))
]

{ #category : #requests }
TesseraLeaseHolder >> requestDue [
	"The lease request to send now, { machine. group. request }, or nil: none while my lease is live with more than the margin left; a repeat of the outstanding request once its backoff has passed, or a new request in place of one that was refused (refused:); otherwise a new request, its first sending now. A request outstanding for a whole lease since its first sending, whose grant could never be live, is replaced by a new one (TM4's slice 4f3), so that an authority back after a long outage grants a lease that is live when it arrives."
	| outstanding |
	self readTimer.
	(self isLive and: [ self remaining > self margin ]) ifTrue: [ ^ nil ].
	(requests notEmpty and: [ reading - (requests last at: 2) >= self duration ]) ifTrue: [ requests removeLast ].
	requests isEmpty ifTrue: [
		counter := counter + 1.
		requests add: { self requestIdOf: counter. reading. reading. 1 } asReadOnlyCopy.
		^ { machine. group. requests last first } asReadOnlyCopy ].
	outstanding := requests last.
	reading - (outstanding at: 3) < (self class backoffMicrosAfter: (outstanding at: 4)) ifTrue: [ ^ nil ].
	requests removeLast.
	(outstanding at: 1) isNil
		ifTrue: [
			counter := counter + 1.
			requests add: { self requestIdOf: counter. reading. reading. (outstanding at: 4) + 1 } asReadOnlyCopy ]
		ifFalse: [ requests add: { outstanding at: 1. outstanding at: 2. reading. (outstanding at: 4) + 1 } asReadOnlyCopy ].
	^ { machine. group. requests last first } asReadOnlyCopy
]

{ #category : #requests }
TesseraLeaseHolder >> refused: aRequest [
	"The authority refused the request aRequest, a request's ID or nil: when that is my outstanding one, a new request takes its place once its backoff has passed, since a repeat would be refused again. So it is where the grant was lost and is older than Δ_guard on the authority's clock, as after a time out of its reach (TM7's slice 7r); the request may be younger than a lease then as I count it, who take the profile's before I have held one. Answers whether it was mine."
	| outstanding |
	(aRequest isNil or: [ requests isEmpty or: [ (requests last at: 1) ~= aRequest ] ]) ifTrue: [ ^ false ].
	outstanding := requests removeLast.
	requests add: { nil. outstanding at: 2. outstanding at: 3. outstanding at: 4 } asReadOnlyCopy.
	^ true
]

{ #category : #requests }
TesseraLeaseHolder >> requestIdOf: aCounter [
	"The 16-byte ID of my request aCounter: the first 16 bytes of C over [machine, group, bootNonce, counter], unique for my life (4f's Q1)."
	^ TesseraLogEntry checksumOf: { machine. group. bootNonce. aCounter }
]

{ #category : #trust }
TesseraLeaseHolder >> reverify [
	lease isNil ifTrue: [ ^ self ].
	(self verifies: (TesseraStatement fromSigned: (lease at: 4))) ifFalse: [ lease := nil ]
]

{ #category : #initialization }
TesseraLeaseHolder >> setMachine: aMachineId group: aGroupNumber servingEpoch: anEpoch suite: aSuite credential: someCredentialBytes floor: someFloorBytes bootNonce: aNonce [
	machine := aMachineId.
	group := aGroupNumber.
	servingEpoch := anEpoch.
	suite := aSuite.
	credentials := { TesseraCredential fromSigned: someCredentialBytes }.
	floor := TesseraFloor fromSigned: someFloorBytes.
	bootNonce := aNonce.
	counter := 0.
	reading := 0.
	requests := OrderedCollection new.
	lease := nil.
	fromLastSending := false.
	validations := OrderedCollection new
]

{ #category : #trust }
TesseraLeaseHolder >> suite: aSuite [
	"A trust suite given anew: the lease I hold is verified again and dropped when refused (T38; L2410's rule through TS-0)."
	suite := aSuite.
	self reverify
]

{ #category : #grants }
TesseraLeaseHolder >> take: someStatementBytes [
	"A statement the authority answered to one of my requests: kept when it verifies as my lease and ends later than the one I hold; answers whether it was. An answer to a request I do not know, or one that fails, is ignored."
	| statement body request sent duration start |
	statement := [ TesseraStatement fromSigned: someStatementBytes ] on: Error do: [ :e | ^ false ].
	(self verifies: statement) ifFalse: [ ^ false ].
	body := statement body.
	request := body at: 2.
	sent := requests detect: [ :each | (each at: 1) = request ] ifNone: [ nil ].
	sent isNil ifTrue: [ ^ false ].
	duration := (body at: 3) * 1000.
	start := fromLastSending ifTrue: [ sent at: 3 ] ifFalse: [ sent at: 2 ].
	requests := (requests reject: [ :each | (each at: 1) = request ]) asOrderedCollection.
	(lease notNil and: [ (lease at: 2) + (lease at: 3) >= (start + duration) ]) ifTrue: [ ^ false ].
	lease := { request. start. duration. someStatementBytes } asReadOnlyCopy.
	^ true
]

{ #category : #grants }
TesseraLeaseHolder >> verifies: aStatement [
	"Whether aStatement is a lease of mine: type 13, signed as role 2 under the credential it names, one of the authority's that I know, and not refused by my floor under my suite (R9.3; TesseraStatement verifiedWith:signer:floor:roleKind:), subject group mine, body holder mine, fence [7, servingEpoch]."
	| signer |
	aStatement statementType = 13 ifFalse: [ ^ false ].
	signer := credentials detect: [ :each | each identity = aStatement signerIdentity ] ifNone: [ ^ false ].
	[ aStatement verifiedWith: suite signer: signer floor: floor roleKind: 2 ] on: TesseraTrustRefused do: [ :e | ^ false ].
	((aStatement subject at: 3) = group and: [ (aStatement body at: 1) = machine ]) ifFalse: [ ^ false ].
	^ aStatement fence = { 7. servingEpoch }
]

{ #category : #grants }
TesseraLeaseHolder >> duration [
	"How long a lease lasts, in microseconds: the one I hold, or Appendix A's 60 minutes before any (as margin)."
	^ lease isNil ifTrue: [ TesseraProfile leaseDurationMicros ] ifFalse: [ lease at: 3 ]
]

{ #category : #requests }
TesseraLeaseHolder >> nextDueReading [
	"The reading at which requestDue next answers a request if nothing changes meanwhile, for my owner's wake (TM4's slice 4f3): the margin before my live lease ends; the end of the outstanding request's backoff, or of its lease-long life if that comes first; now when a new one is due."
	| outstanding |
	(self isLive and: [ self remaining > self margin ]) ifTrue: [ ^ (lease at: 2) + (lease at: 3) - self margin ].
	requests isEmpty ifTrue: [ ^ reading ].
	outstanding := requests last.
	^ ((outstanding at: 3) + (self class backoffMicrosAfter: (outstanding at: 4))) min: (outstanding at: 2) + self duration
]

{ #category : #validations }
TesseraLeaseHolder >> validated: aRecord [
	"My voter validated, making aRecord { logIndex. logTerm. term. vote } eligible (TesseraRaftNode validate): kept with my timer's reading, read afresh (readTimer), and my lease's request for a world's oracle (takeValidations; TM4's slice 4f3)."
	self readTimer.
	validations add: { reading. lease isNil ifTrue: [ nil ] ifFalse: [ lease first ]. aRecord } asReadOnlyCopy
]

{ #category : #validations }
TesseraLeaseHolder >> takeValidations [
	"The validations my voter told me of since the last time, { reading. request. record } each, in order; I keep none of them."
	| taken |
	taken := validations asArray.
	validations := OrderedCollection new.
	^ taken
]

{ #category : #validations }
TesseraLeaseHolder >> hasValidations [
	"Whether my voter told me of a validation since my owner last took them."
	^ validations notEmpty
]

{ #category : #testing }
TesseraLeaseHolder >> adoptLease: aLease [
	"A broken variant for the tests (§7.6 L2401, against L1707): take over aLease, { request. firstSending. durationMicros. statement }, which another incarnation's holder held, as if mine; its first sending read on a timer I do not share, the run's oracle must catch every validation under it."
	lease := aLease
]

{ #category : #timer }
TesseraLeaseHolder >> timer: aBlock [
	"In a node's process (TM4's slice 4f4): aBlock answers my timer's reading in microseconds, the clock that counts through sleep (H13), and I read it afresh whenever I am asked about my lease or told of a validation (readTimer), never a reading taken earlier in a pass (L2723). Answers the reading."
	timer := aBlock.
	^ self readTimer
]

{ #category : #timer }
TesseraLeaseHolder >> readTimer [
	"My timer's reading now: my timer: block's when I have one, else what my owner last gave me (now:)."
	timer isNil ifFalse: [ self now: timer value ].
	^ reading
]

{ #category : #trust }
TesseraLeaseHolder >> floor: someFloorBytes credentials: someCredentials [
	"What the machine trusts now (TM7's slice 7g): the signed floor and the signed credentials of the identity authority that stand. A lease that one of them signed goes on; one whose signer the floor refuses has run out, and requestDue asks for another at once (§6.4.3, 'A lease whose signer is refused'). Where the machine knows no such credential, since a floor reached it before the authority's next one, those that I have are judged under that floor. Whether I still hold the lease I held."
	| had |
	had := lease notNil.
	someCredentials isEmpty ifFalse: [ credentials := (someCredentials collect: [ :each | TesseraCredential fromSigned: each ]) asArray ].
	self floor: someFloorBytes.
	^ had = lease notNil
]
