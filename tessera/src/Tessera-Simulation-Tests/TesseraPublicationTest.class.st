"Observations of publication at the object's home on a simulated group of three (TESSERA §2.3, 'Observations of publication'; §1.2 rule 5; TM5's slice 5e1), on the ground of TesseraStagingCase: a request of another home's leader (TesseraObservationRequest, requesters 7, 8 and 9 standing in for other homes' leaders until slice 5e2 sends them) is delivered to a replica of the first home, and its answer (TesseraObservationAnswer) and the home's log are examined. The leader holds the latest request of each requester without a position and answers every request held with one logged observation (OBP), read from the state at its revision; the next state-dependent entry is an observation unless the preceding one was and other work waits, and where nothing else waits an observation follows an observation with no entry between them (§2.3 L963; TESSERA v1.6, slice 5l, which dropped the port's NoOp there). The cases are §7.2 L2276 and L2277 at the object's home, L2278, L2302 (a request just after an observation began is answered by the next entry), and §2.3's 'No queue', 'Within two entries' and 'Coalesced'; the requester's side, the wait and the decision come with slices 5e2 and 5e3."
Class {
	#name : #TesseraPublicationTest,
	#superclass : #TesseraStagingCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraPublicationTest >> busyAttempt: aToken [
	"Alice's attempt to publish a catalogue, delivered to the leader now, which holds the slot while its entry commits: answers the queue its response comes back on."
	^ self deliver: (self attempt: #publishCatalogue:of: with: #(0 0) token: aToken session: alice attempt: 1) operation: #submit: at: self leader after: 0
]

{ #category : #helpers }
TesseraPublicationTest >> observe: someOids for: aRequester at: aNode after: someTicks [
	"Have a request of the home aRequester for an observation of publication of someOids delivered to aNode's replica of the first home someTicks from now, without running the world; answers the queue its answer comes back on (responseOn:)."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:at:replyTo: withArguments: { TesseraObservationRequest requester: aRequester timeline: configuration timeline oids: someOids. #observePublication:. aNode. self now + someTicks. replies reference } asReadOnlyCopy) observation value.
	^ replies
]

{ #category : #helpers }
TesseraPublicationTest >> publicationEntries [
	"The observations of publication in the first home's committed log, of log type publicationObservation (TESSERA v1.6 L915; slice 5o), each { index. revision }, in log order."
	^ (((self ask: #committedLog) select: [ :each | each home = configuration home and: [ each type = #publicationObservation ] ])
		collect: [ :each | { each index. (TesseraTce decode: each payload) at: 3 } ]) asArray
]

{ #category : #helpers }
TesseraPublicationTest >> report [
	"The first home's leader's record of requests: { received. observations made. requests replaced. fillers }."
	^ self at: { configuration } ask: #publicationReport
]

{ #category : #helpers }
TesseraPublicationTest >> slotKinds [
	"The record codes of the first home's committed entries that take its slot — TRN 64, OBV 66, NOP 69, SCL 75, OBP 77 —, in log order."
	^ ((((self ask: #committedLog) select: [ :each | each home = configuration home ]) collect: [ :each | (TesseraTce decode: each payload) first ])
		select: [ :each | #(64 66 69 75 77) includes: each ]) asArray
]

{ #category : #tests }
TesseraPublicationTest >> testAReplicaThatDoesNotLeadRedirectsARequest [
	"§2.3: only the home's leader makes an observation; a follower answers a request with a redirect, and nothing is logged."
	| follower replies response |
	follower := (#(1 2 3) reject: [ :each | each = self leader ]) first.
	replies := self observe: { self unusedOid } for: 7 at: follower after: 0.
	self runFor: 200.
	response := self responseOn: replies.
	self assert: #redirect equals: response kind.
	self assert: self publicationEntries isEmpty
]

{ #category : #tests }
TesseraPublicationTest >> testAnObservationAnswersFromTheStateAtItsRevision [
	"§2.3 'Observations of publication', 'What it records'; §7.2 L2276 at the object's home: the leader answers a request with one logged observation, OBP [77, home, revision], whose revision the answer names; an OID under which an object is published is answered published, one of the leader's block that no turn took unpublished; the answer carries the home, its timeline and the answering machine's credential."
	| published unused replies answer entries report |
	published := self publish: #publishCatalogue:of: with: #(0 0) token: 'catalogue'.
	unused := self unusedOid.
	replies := self observe: { published. unused } for: 7 at: self leader after: 0.
	self runFor: 200.
	answer := self responseOn: replies.
	self assert: (answer isKindOf: TesseraObservationAnswer) description: 'no answer: ' , answer printString.
	self assert: #published equals: (answer codeOf: published).
	self assert: #unpublished equals: (answer codeOf: unused).
	self assert: configuration home equals: answer home.
	self assert: configuration timeline equals: answer timeline.
	self assert: answer credential notNil.
	entries := self publicationEntries.
	self assert: 1 equals: entries size.
	self assert: entries first last equals: answer revision.
	report := self report.
	self assert: 1 equals: report first.
	self assert: 1 equals: (report at: 2).
	self deny: (self slotKinds includes: 69)
]

{ #category : #tests }
TesseraPublicationTest >> testAnObservationComesWithinTwoEntriesOfItsReceipt [
	"§2.3 'Within two entries', 'Coalesced'; §7.2 L2300 and L2301 at a small scale: with six attempts ready and requests of three homes arriving among them, each request is answered, at most two state-dependent entries come between a request's receipt and its observation, no two observations follow each other while attempts wait (§2.3 L963: other work then goes first), there is at most one observation for every two entries, and one more, and the leader makes no NoOp to make room for one."
	| pendings requests kinds report |
	pendings := (1 to: 6) collect: [ :each | self busyAttempt: 'ready-' , each printString ].
	requests := (7 to: 9) collect: [ :each | self observe: { self unusedOid } for: each at: self leader after: (each - 6) * 3 ].
	self runFor: 2000.
	pendings do: [ :each | self assert: (self responseOn: each) isCommitted ].
	requests do: [ :each | self assert: ((self responseOn: each) isKindOf: TesseraObservationAnswer) ].
	(self at: { configuration } ask: #publicationRecords) do: [ :each | self assert: (each at: 3) <= 2 description: 'an observation more than two entries after its request: ' , each printString ].
	kinds := self slotKinds.
	1 to: kinds size - 1 do: [ :i | self deny: ((kinds at: i) = 77 and: [ (kinds at: i + 1) = 77 ]) ].
	self assert: self publicationEntries size <= (kinds size // 2 + 1).
	self deny: (kinds includes: 69).
	report := self report.
	self assert: 3 equals: report first
]

{ #category : #tests }
TesseraPublicationTest >> testAnObservationFollowsTheEvaluationThatHoldsTheSlot [
	"§7.2 L2278; §2.3 'Within two entries': a request that arrives while an evaluation that publishes an object holds the slot is answered by an observation that follows that evaluation's entry, and shows the object published."
	| first next pending replies response answer trn |
	first := self publish: #publishCatalogue:of: with: #(0 0) token: 'first'.
	next := (1 to: 8) collect: [ :each | TesseraOids oidOfHome: configuration home serial: (TesseraOids serialOf: first) + each ].
	pending := self busyAttempt: 'second'.
	replies := self observe: next for: 7 at: self leader after: 1.
	self runFor: 1000.
	response := self responseOn: pending.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	answer := self responseOn: replies.
	self assert: #published equals: (answer codeOf: response result oid).
	trn := ((self ask: #committedLog) select: [ :each | each type = #mutationCompletion ]) last index.
	self assert: 1 equals: self publicationEntries size.
	self assert: self publicationEntries first first > trn
]

{ #category : #tests }
TesseraPublicationTest >> testAnOidOfAnEarlierTermIsAnsweredSpent [
	"§1.1.1 'Spent OIDs'; §7.2 L2277 at the object's home: an OID of the leader's block that no turn took is answered unpublished; once another leader is ready, in a later term, the same OID is answered spent, at a later revision."
	| unused firstReplies before oldLeader laterReplies after |
	unused := self unusedOid.
	firstReplies := self observe: { unused } for: 7 at: self leader after: 0.
	self runFor: 200.
	before := self responseOn: firstReplies.
	self assert: #unpublished equals: (before codeOf: unused).
	oldLeader := self leader.
	self fault: { #crash. oldLeader } asReadOnlyCopy.
	self runFor: 3000.
	self deny: self leader = oldLeader.
	laterReplies := self observe: { unused } for: 7 at: self leader after: 0.
	self runFor: 200.
	after := self responseOn: laterReplies.
	self assert: #spent equals: (after codeOf: unused).
	self assert: after revision > before revision
]

{ #category : #tests }
TesseraPublicationTest >> testOneObservationAnswersEveryRequestReceivedBeforeIt [
	"§2.3 'Coalesced': requests of two homes received while an evaluation holds the slot are answered by one observation, the entry right after the evaluation's; a later request finds the last entry an observation and nothing else waiting, so the observation that answers it follows the first at once, with no entry between them (§2.3 L963; TESSERA v1.6, slice 5l, where the port made a NoOp first until then)."
	| unused pending fromA fromC later answerA answerC answerLater kinds after report |
	unused := self unusedOid.
	pending := self busyAttempt: 'busy'.
	fromA := self observe: { unused } for: 7 at: self leader after: 1.
	fromC := self observe: { unused } for: 8 at: self leader after: 1.
	self runFor: 500.
	self assert: (self responseOn: pending) isCommitted.
	answerA := self responseOn: fromA.
	answerC := self responseOn: fromC.
	self assert: answerA revision equals: answerC revision.
	self assert: 1 equals: self publicationEntries size.
	kinds := self slotKinds.
	self assert: #(64 77) asArray equals: (kinds copyFrom: kinds size - 1 to: kinds size).
	later := self observe: { unused } for: 7 at: self leader after: 0.
	self runFor: 500.
	answerLater := self responseOn: later.
	self assert: answerA revision + 1 equals: answerLater revision.
	self assert: 2 equals: self publicationEntries size.
	after := self slotKinds.
	self assert: #(64 77 77) asArray equals: (after copyFrom: after size - 2 to: after size).
	report := self report.
	self assert: 3 equals: report first.
	self assert: 2 equals: (report at: 2).
	self assert: 0 equals: (report at: 3)
]

{ #category : #tests }
TesseraPublicationTest >> testTheLatestRequestOfAHomeReplacesItsEarlier [
	"§2.3 'No queue': the leader keeps only the latest request of each other home; an earlier one is dropped unanswered, its requester having sent the later one in its place."
	| published unused pending earlier latest answer report |
	published := self publish: #publishCatalogue:of: with: #(0 0) token: 'catalogue'.
	unused := self unusedOid.
	pending := self busyAttempt: 'busy'.
	earlier := self observe: { unused } for: 7 at: self leader after: 1.
	latest := self observe: { published } for: 7 at: self leader after: 1.
	self runFor: 500.
	self assert: (self responseOn: pending) isCommitted.
	self assert: (self responseOn: earlier) isNil.
	answer := self responseOn: latest.
	self assert: #published equals: (answer codeOf: published).
	self assert: (answer codeOf: unused) isNil.
	report := self report.
	self assert: 2 equals: report first.
	self assert: 1 equals: (report at: 2).
	self assert: 1 equals: (report at: 3)
]

{ #category : #helpers }
TesseraPublicationTest >> unusedOid [
	"An OID of the first home that its leader's latest allocation block holds and that no turn has taken: the block's last serial."
	| blocks |
	blocks := (((self ask: #committedLog) select: [ :each | each home = configuration home ]) collect: [ :each | TesseraTce decode: each payload ]) select: [ :each | each first = 68 ].
	^ TesseraOids oidOfHome: configuration home serial: (blocks last at: 5)
]

{ #category : #tests }
TesseraPublicationTest >> testARequestJustAfterAnObservationBeganIsAnsweredByTheNext [
	"§7.2 L2302; §2.3 L963, 'Within two entries': 'Where no other work waits, an observation follows an observation, and the leader makes no entry between them to make room for it' (TESSERA v1.6, slice 5l): with nothing queued at the first home, a request of one home reaches its leader, which begins an observation, and a request of another home arrives a tick later, while that observation's entry is unresolved. The first is answered by the first observation; the second is taken by none of it, and the home's next state-dependent entry is the observation that answers it, one revision later, with no entry before it. A leader that makes no observation after an observation until some other entry has been made would leave the second request unanswered, or answer it after a NoOp, as the port did until slice 5l."
	| unused before first second answerFirst answerSecond kinds |
	unused := self unusedOid.
	before := self slotKinds size.
	first := self observe: { unused } for: 7 at: self leader after: 0.
	second := self observe: { unused } for: 8 at: self leader after: 1.
	self runFor: 500.
	answerFirst := self responseOn: first.
	answerSecond := self responseOn: second.
	self assert: (answerFirst isKindOf: TesseraObservationAnswer) description: 'the first request was not answered: ' , answerFirst printString.
	self assert: (answerSecond isKindOf: TesseraObservationAnswer) description: 'the second request was not answered: ' , answerSecond printString.
	self assert: answerFirst revision + 1 equals: answerSecond revision.
	kinds := self slotKinds.
	self assert: #(77 77) asArray equals: (kinds copyFrom: before + 1 to: kinds size).
	self assert: 2 equals: self publicationEntries size.
	self assert: { 2. 2. 0 } equals: self report.
	Transcript show: 'a request just after an observation began, L2302: answered by the next state-dependent entry, an observation at revision ' , answerSecond revision printString , ', right after the one at ' , answerFirst revision printString; cr
]
