"I am a home's leader's record of its probes (TESSERA §1.2 rule 8, 'Probes' and 'Early shedding'; TM5's slice 5d2), leader memory as the attempt queue that keeps me is: never logged, checkpointed or moved, and losing me loses no information. A probe of a home B is a fetch of limit zero for an object of B that an attempt declares; it asks only whether B answers. outstanding maps the token of each probe on its way to { home. oid. sentAt. term } — at most one for a home (pending: home to token) —, and outcomes keeps for each home the last probe's end, { #answered or #failed. at. term }, on the leader's monotonic timer in microseconds, in the leader's term in which it was sent. A probe is answered (answer:at:) by a reply that verifies under rule 4 within one staging deadline of its sending, and fails (fail:at:) at the end of that deadline otherwise. wantsProbe:at:within: says whether a staging that begins and fetches from B sends one: unless one is outstanding, or the last was answered less than a deadline ago. sheds:at:within:term: is the evidence early shedding needs: the last probe of B failed, sent in the leader's current term, no longer than a deadline ago, and none answered since — nothing else is evidence: not a staging that ended at its deadline, not what another machine reports, not a probe of an earlier term. sent, answered, failed and shed count what happened; sheds keeps the last 256 attempts shed, { at. home. failedAt. oid } (noteShed:oid:at:), from which a run reports the number of attempts shed and of probes, and that none was shed on a failure older than a deadline (report, shedRecords), and from which the leader knows that an attempt for B came while a probe of B was on its way, which asks for the probe after it (shedOidOf:since:; TesseraHome probeDeadline:)."
Class {
	#name : #TesseraProbes,
	#superclass : #IdentityObject,
	#instVars : [ 'outstanding', 'pending', 'outcomes', 'sent', 'answered', 'failed', 'shed', 'sheds' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraProbes class >> empty [
	^ self new setEmpty
]

{ #category : #probing }
TesseraProbes >> answer: aToken at: aReading [
	"The probe named aToken is answered at aReading (§1.2 rule 8, 'Answered or failed'): its home's last outcome, which ends shedding for it; answers the home, or nil where no probe of that token is on its way — one that failed already among them."
	^ self end: aToken as: #answered at: aReading
]

{ #category : #probing }
TesseraProbes >> end: aToken as: anOutcome at: aReading [
	| probe |
	probe := outstanding removeKey: aToken ifAbsent: [ ^ nil ].
	pending removeKey: probe first ifAbsent: [ nil ].
	outcomes at: probe first put: { anOutcome. aReading. probe at: 4 } asReadOnlyCopy.
	anOutcome = #answered
		ifTrue: [ answered := answered + 1 ]
		ifFalse: [ failed := failed + 1 ].
	^ probe first
]

{ #category : #probing }
TesseraProbes >> fail: aToken at: aReading [
	"The probe named aToken has not been answered within one staging deadline of its sending, which is now (§1.2 rule 8, 'Answered or failed'): it fails; answers its home, or nil where it is no longer on its way."
	^ self end: aToken as: #failed at: aReading
]

{ #category : #probing }
TesseraProbes >> isOutstanding: aHome [
	"Whether a probe of aHome is on its way (at most one is, §1.2 rule 8, 'When')."
	^ pending includesKey: aHome
]

{ #category : #probing }
TesseraProbes >> probeOfToken: aToken [
	"{ home. oid. sentAt. term } of the probe on its way named aToken, or nil where none is."
	^ outstanding at: aToken ifAbsent: [ nil ]
]

{ #category : #reporting }
TesseraProbes >> report [
	"What the probes did, read-only: { probes sent. answered. failed. attempts shed }."
	^ { sent. answered. failed. shed } asReadOnlyCopy
]

{ #category : #probing }
TesseraProbes >> send: aHome oid: anOid token: aToken at: aReading term: aTerm [
	"A probe of aHome, naming anOid, sent at aReading of the leader's timer in its term aTerm."
	outstanding at: aToken put: { aHome. anOid. aReading. aTerm } asReadOnlyCopy.
	pending at: aHome put: aToken.
	sent := sent + 1
]

{ #category : #initialization }
TesseraProbes >> setEmpty [
	outstanding := Dictionary new.
	pending := Dictionary new.
	outcomes := Dictionary new.
	sent := 0.
	answered := 0.
	failed := 0.
	shed := 0.
	sheds := OrderedCollection new
]

{ #category : #reporting }
TesseraProbes >> shedRecords [
	"The last 256 attempts shed early, oldest first, read-only: each { at. home. failedAt } — when it was shed, for which home, and when the probe that was its evidence failed."
	^ sheds asArray asReadOnlyCopy
]

{ #category : #shedding }
TesseraProbes >> sheds: aHome at: aReading within: someMicros term: aTerm [
	"Whether the evidence of §1.2 rule 8's early shedding holds for aHome at aReading: the last probe of aHome failed, it was sent in the leader's current term aTerm, no probe of aHome has been answered since, and it failed no longer than someMicros — one staging deadline — ago."
	| last |
	last := outcomes at: aHome ifAbsent: [ ^ false ].
	^ last first = #failed
		and: [ (last at: 3) = aTerm
		and: [ aReading notNil
		and: [ aReading - (last at: 2) <= someMicros ] ] ]
]

{ #category : #probing }
TesseraProbes >> wantsProbe: aHome at: aReading within: someMicros [
	"Whether a staging that begins now, at aReading, and fetches from aHome sends a probe of it (§1.2 rule 8, 'When'): unless one is on its way, or the last was answered less than someMicros — one staging deadline — ago."
	| last |
	(pending includesKey: aHome) ifTrue: [ ^ false ].
	last := outcomes at: aHome ifAbsent: [ ^ true ].
	^ (last first = #answered and: [ aReading notNil and: [ aReading - (last at: 2) < someMicros ] ]) not
]

{ #category : #shedding }
TesseraProbes >> noteShed: aHome oid: anOid at: aReading [
	"An attempt that declares anOid of aHome was shed early at aReading (§1.2 rule 8): counted, and its record kept, the last 256, { at. home. failedAt. oid }."
	shed := shed + 1.
	sheds add: { aReading. aHome. (outcomes at: aHome) at: 2. anOid } asReadOnlyCopy.
	sheds size > 256 ifTrue: [ sheds removeFirst ]
]

{ #category : #shedding }
TesseraProbes >> shedOidOf: aHome since: aReading [
	"The object of aHome that the last attempt shed for it at or after aReading declared, or nil where none was shed since: an attempt for aHome that came while a probe of it was on its way, and asks for the probe after it (TesseraHome probeDeadline:)."
	^ (sheds reversed detect: [ :each | (each at: 2) = aHome and: [ aReading notNil and: [ each first >= aReading ] ] ] ifNone: [ ^ nil ]) at: 4
]
