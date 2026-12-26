"Attempts that await an observation of publication, and the decision NotYetPublished or ObjectGone (TESSERA §1.2 rule 5, 'An object under whose OID nothing is published'; §2.3, 'Observations of publication'; §7.2 L2237–L2240, L2280, L2285; TM5's slice 5e2), on the ground of TesseraStagingCase: the case's home is the object's home, and setUp opens a stager in the same group with four places (stager). A supplier's reply that nothing is published under a declared OID decides nothing: once nothing is left that the attempt knows to fetch from that home, it awaits the home, and the stager's leader sends a request for observations of publication to the home's leader (requesterReport, requesterRecords; the world's observationLog). The answer is staged as a fact; a turn that sends to the object, or tests its flag, is recorded Rejected(NotYetPublished) — Rejected(ObjectGone) where the OID is spent —, naming the OID, its home and the observation's revision (unpublished:oid:home:position:, assert:isRecordedAs:), and a turn that does not send to it commits. An object of the turn's own home is decided from the home's own state. An answer serves only the stagings that began before its request was sent."
Class {
	#name : #TesseraAwaitingTest,
	#superclass : #TesseraStagingCase,
	#instVars : [ 'stager' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraAwaitingTest >> detailOf: aResponse [
	"The detail of a recorded rejection, [reference, home, position] (R7)."
	^ aResponse outcomeRecord at: 3
]

{ #category : #running }
TesseraAwaitingTest >> setUp [
	super setUp.
	stager := self stager: self places: 4
]

{ #category : #helpers }
TesseraAwaitingTest >> submit: aSelector with: someArguments reading: someReads testing: someTests token: aToken attempt: anInteger [
	"Alice's attempt anInteger of aSelector at the stager's root, delivered now to its leader, the world run for three seconds: the response its caller received, or nil."
	| replies |
	replies := self at: stager send: aSelector with: someArguments reading: someReads testing: someTests token: aToken attempt: anInteger.
	self runFor: 3000.
	^ self responseOn: replies
]

{ #category : #tests }
TesseraAwaitingTest >> testADeclaredOidTheTurnDoesNotSendToCommits [
	"§1.2 rule 5; §7.2 L2285: a request that declares an OID under which nothing is published, and does not send to it, awaits the answer, which is staged as a fact at one fact charge, and commits."
	| unused response |
	unused := self unusedOidOf: configuration home.
	response := self submit: #stock:count: with: { 'widget'. 2 } reading: { self standInOf: unused } testing: #() token: 'd1' attempt: 1.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self assert: 1 equals: (self publicationRevisionsOf: configuration home) size.
	self assert: 1 equals: (self at: stager ask: #requesterReport) first
]

{ #category : #tests }
TesseraAwaitingTest >> testAFlagTestOfAnUnpublishedObjectIsNeverAnsweredFalse [
	"§7.2 L2239; §1.1.3; §1.2 rule 5: isDeeplyImmutable of an object of another home under whose OID nothing is published, declared for testing, and publishDeeplyImmutable of it, are each recorded Rejected(NotYetPublished), naming the OID, its home and the revision of the observation the attempt's request made; so is isDeeplyImmutable of an OID of the turn's own home under which nothing is published, decided from that home's state and naming it. No turn is answered false."
	| unused standIn tested published own ownTested |
	unused := self unusedOidOf: configuration home.
	standIn := self standInOf: unused.
	tested := self submit: #isImmutable: with: { standIn } reading: #() testing: { standIn } token: 'f1' attempt: 1.
	self assert: tested isRecordedAs: (self unpublished: #NotYetPublished oid: unused home: configuration home position: (self publicationRevisionsOf: configuration home) last).
	published := self submit: #republish: with: { standIn } reading: #() testing: { standIn } token: 'f2' attempt: 1.
	self assert: published isRecordedAs: (self unpublished: #NotYetPublished oid: unused home: configuration home position: (self publicationRevisionsOf: configuration home) last).
	own := self unusedOidOf: stager first home.
	ownTested := self submit: #isImmutable: with: { self standInOf: own } reading: #() testing: #() token: 'f3' attempt: 1.
	self assert: (ownTested notNil and: [ ownTested isRejected ]) description: 'not rejected: ' , ownTested printString.
	self assert: 10 equals: ownTested reason.
	self assert: stager first home equals: ((self detailOf: ownTested) at: 2)
]

{ #category : #tests }
TesseraAwaitingTest >> testAfterAChangeOfLeaderTheOidsAreGone [
	"§7.2 L2240; §1.1.1 'Spent OIDs': once another leader is ready, in a later term, the OIDs of the earlier term's blocks that no turn took are spent: a send to the first home's is recorded Rejected(ObjectGone) at the revision of the observation, one to the turn's own home's Rejected(ObjectGone) from that home's state."
	| unused own oldLeader gone ownGone |
	unused := self unusedOidOf: configuration home.
	own := self unusedOidOf: stager first home.
	oldLeader := self leader.
	self fault: { #crash. oldLeader } asReadOnlyCopy.
	self runFor: 3000.
	self deny: self leader = oldLeader.
	gone := self submit: #labelOf: with: { self standInOf: unused } reading: { self standInOf: unused } testing: #() token: 'g1' attempt: 1.
	self assert: gone isRecordedAs: (self unpublished: #ObjectGone oid: unused home: configuration home position: (self publicationRevisionsOf: configuration home) last).
	ownGone := self submit: #isImmutable: with: { self standInOf: own } reading: #() testing: #() token: 'g2' attempt: 1.
	self assert: (ownGone notNil and: [ ownGone isRejected ]) description: 'not rejected: ' , ownGone printString.
	self assert: 11 equals: ownGone reason.
	self assert: stager first home equals: ((self detailOf: ownGone) at: 2)
]

{ #category : #tests }
TesseraAwaitingTest >> testAnAnswerServesOnlyTheStagingsThatBeganBeforeItsRequest [
	"§1.2 rule 5: 'One request may serve every attempt that began staging before it was sent, of any key, and it serves no attempt that began after.' A second attempt that declares the same unpublished OID begins staging just after the first attempt's request is sent: the first answer decides the first attempt alone, the second waits for a request of its own, sent at once when the first is answered (§2.3, 'The next at once'), and its rejection names the later observation."
	| unused standIn first var waited second firstResponse secondResponse revisions |
	unused := self unusedOidOf: configuration home.
	standIn := self standInOf: unused.
	first := self at: stager send: #labelOf: with: { standIn } reading: { standIn } testing: #() token: 's1' attempt: 1.
	waited := 0.
	[ (self ask: #observationLog) isEmpty and: [ waited < 500 ] ] whileTrue: [
		self runFor: 1.
		waited := waited + 1 ].
	self deny: (self ask: #observationLog) isEmpty.
	second := self at: stager send: #labelOf: with: { standIn } reading: { standIn } testing: #() token: 's2' attempt: 1.
	self runFor: 3000.
	firstResponse := self responseOn: first.
	secondResponse := self responseOn: second.
	revisions := self publicationRevisionsOf: configuration home.
	self assert: 2 equals: revisions size.
	self assert: firstResponse isRecordedAs: (self unpublished: #NotYetPublished oid: unused home: configuration home position: revisions first).
	self assert: secondResponse isRecordedAs: (self unpublished: #NotYetPublished oid: unused home: configuration home position: revisions last).
	self assert: #(2 2 0) asArray equals: (self at: stager ask: #requesterReport)
]

{ #category : #tests }
TesseraAwaitingTest >> testAnOidNeverGivenOutIsNotYetPublishedAtAnObservation [
	"§7.2 L2280; §1.2 rule 5: a request at the stager that declares an OID of the first home's block that no turn took, and sends to it, finds it unpublished at a supplier, awaits the first home, and is recorded Rejected(NotYetPublished), naming the OID, the first home and the revision of the one observation the stager's request had made there; a retry under the same key returns the same rejection."
	| unused standIn response revisions retry |
	unused := self unusedOidOf: configuration home.
	standIn := self standInOf: unused.
	response := self submit: #labelOf: with: { standIn } reading: { standIn } testing: #() token: 'n1' attempt: 1.
	revisions := self publicationRevisionsOf: configuration home.
	self assert: 1 equals: revisions size.
	self assert: response isRecordedAs: (self unpublished: #NotYetPublished oid: unused home: configuration home position: revisions first).
	self assert: #(1 1 0) asArray equals: (self at: stager ask: #requesterReport).
	retry := self submit: #labelOf: with: { standIn } reading: { standIn } testing: #() token: 'n1' attempt: 2.
	self assert: retry isRecordedAs: (self unpublished: #NotYetPublished oid: unused home: configuration home position: revisions first)
]

{ #category : #tests }
TesseraAwaitingTest >> testAnOidGivenOutLaterLeavesTheFirstKeyRejected [
	"§7.2 L2283; §1.4 (a recorded key is decided); §1.2 rule 5 (TM5's slice 5e2b): the next OID the first home will give out — two catalogues apart, as publishing one takes as many OIDs as the last (TesseraOids serialOf:) — is declared and sent to, and recorded Rejected(NotYetPublished); then the first home gives it out and commits a catalogue under it. A new key that sends to it commits, following §1.1.4; a delivery of the first key with a fresh attempt, after the commit, is answered with the recorded rejection and does not run."
	| first second next rejection rejected later retry |
	first := TesseraOids serialOf: (self publish: #publishCatalogue:of: with: #(1 8) token: 'p1').
	second := TesseraOids serialOf: (self publish: #publishCatalogue:of: with: #(1 8) token: 'p2').
	next := TesseraOids oidOfHome: configuration home serial: second + (second - first).
	rejected := self submit: #labelOf: with: { self standInOf: next } reading: { self standInOf: next } testing: #() token: 'k1' attempt: 1.
	rejection := self unpublished: #NotYetPublished oid: next home: configuration home position: (self publicationRevisionsOf: configuration home) last.
	self assert: rejected isRecordedAs: rejection.
	self assert: next equals: (self publish: #publishCatalogue:of: with: #(1 8) token: 'p3').
	later := self submit: #labelOf: with: { self standInOf: next } reading: { self standInOf: next } testing: #() token: 'k2' attempt: 1.
	self assert: (later notNil and: [ later isCommitted ]) description: 'not committed: ' , later printString.
	self assert: 'catalogue' equals: later result.
	retry := self submit: #labelOf: with: { self standInOf: next } reading: { self standInOf: next } testing: #() token: 'k1' attempt: 2.
	self assert: retry isRecordedAs: rejection
]

{ #category : #tests }
TesseraAwaitingTest >> testAnObservationDuringTheEvaluationThatGivesTheOidOut [
	"§7.2 L2282; §2.3 'Within two entries'; §1.1.1 'Spent OIDs' (TM5's slice 5e2b): the first home's evaluation that gives out the next OID and the stager's attempt that declares it are delivered together, so that the request for an observation may reach the first home while that evaluation holds its slot (TesseraPublicationTest testAnObservationFollowsTheEvaluationThatHoldsTheSlot pins that order at the object's home). Whatever the order, the key is never recorded Rejected(ObjectGone) — the OID is of the leader's own term —, and never Rejected(NotYetPublished) at an observation made after the entry that published the object: it commits reading the catalogue, or is rejected at an observation before that entry."
	| first second next published declared publishing response |
	first := TesseraOids serialOf: (self publish: #publishCatalogue:of: with: #(1 8) token: 'p1').
	second := TesseraOids serialOf: (self publish: #publishCatalogue:of: with: #(1 8) token: 'p2').
	next := TesseraOids oidOfHome: configuration home serial: second + (second - first).
	published := self deliver: (self attempt: #publishCatalogue:of: with: #(1 8) token: 'p3' session: alice attempt: 1) toHome: configuration home.
	declared := self at: stager send: #labelOf: with: { self standInOf: next } reading: { self standInOf: next } testing: #() token: 'k1' attempt: 1.
	self runFor: 3000.
	publishing := self responseOn: published.
	self assert: (publishing notNil and: [ publishing isCommitted ]) description: 'not published: ' , publishing printString.
	self assert: next equals: publishing result oid.
	response := self responseOn: declared.
	self assert: response notNil description: 'no answer'.
	response isCommitted
		ifTrue: [ self assert: 'catalogue' equals: response result ]
		ifFalse: [ | detail |
			self assert: response isRejected description: 'neither committed nor rejected: ' , response printString.
			self assert: 10 equals: response reason.
			detail := self detailOf: response.
			self assert: (detail at: 3) < publishing revision description: 'NotYetPublished at an observation after the publication: ' , detail printString ]
]

{ #category : #helpers }
TesseraAwaitingTest >> lastSerialOf: aHome [
	"The highest serial whose version aHome's latest completion records: after a completion that published objects, the last OID its leader gave out."
	| transition |
	transition := ((self ask: #committedLog) select: [ :each | each home = aHome and: [ each type = #mutationCompletion ] ]) last.
	^ ((TesseraHomeEntries versionsOf: (TesseraTce decode: transition payload)) collect: [ :each | TesseraOids serialOf: (TesseraObjectVersions oidOf: each) ]) inject: 0 into: [ :highest :each | highest max: each ]
]

{ #category : #tests }
TesseraAwaitingTest >> testTwoRunsToOnePrefixAnswerAlike [
	"§7.2 L2281, 'Two runs, one prefix'; §1.1.1 'Spent OIDs' (TM5's slice 5e2b): two runs of one seed to one committed prefix of the first home, in one of which an evaluation takes X and ends NotAdmitted (runBurning:). Before the first home's leader changes, both sends to X are recorded alike, Rejected(NotYetPublished) naming X and the first home at an observation that finds X unpublished and unspent; after the change, X and an OID of the old term's block never given out are each Rejected(ObjectGone) in both runs, and X is never published in either."
	| burned clean |
	burned := self runBurning: true.
	self tearDown.
	self setUp.
	clean := self runBurning: false.
	self assert: burned first equals: clean first.
	self assert: (burned at: 2) outcome equals: (clean at: 2) outcome.
	{ burned. clean } do: [ :run |
		self assert: ((run at: 2) notNil and: [ (run at: 2) isRejected ]) description: 'not rejected: ' , (run at: 2) printString.
		self assert: 10 equals: (run at: 2) reason.
		self assert: configuration home equals: ((self detailOf: (run at: 2)) at: 2).
		(run copyFrom: 3 to: 4) do: [ :each |
			self assert: (each notNil and: [ each isRejected ]) description: 'not rejected: ' , each printString.
			self assert: 11 equals: each reason ].
		self deny: (run at: 5) = run first.
		self assert: (TesseraOids serialOf: (run at: 5)) > (TesseraOids serialOf: run first) ]
]

{ #category : #helpers }
TesseraAwaitingTest >> runBurning: aBoolean [
	"One run of §7.2 L2281 in this case's world: after a catalogue at the first home, X is the next OID of its leader's block and the other the block's last; where aBoolean, an evaluation at the first home takes X and ends NotAdmitted, recording nothing (TesseraShopFixture publishPriceList:of: past the transition bound). The stager then declares X and sends to it; the first home's leader crashes, and under new keys the stager sends to X and to the other, and the first home publishes a catalogue. Answers { X. the first response. the response for X after the change. the one for the other. the new catalogue's OID }."
	| oid unused var refused notYet gone neverGone later |
	self publish: #publishCatalogue:of: with: #(1 8) token: 'p1'.
	oid := TesseraOids oidOfHome: configuration home serial: (self lastSerialOf: configuration home) + 1.
	unused := self unusedOidOf: configuration home.
	aBoolean ifTrue: [
		refused := self submit: (self attempt: #publishPriceList:of: with: #(3 400000) token: 't1' session: alice attempt: 1) at: self leader.
		self assert: (refused notNil and: [ refused kind = #notAdmitted ]) description: 'the evaluation that takes X was admitted: ' , refused printString ].
	notYet := self submit: #labelOf: with: { self standInOf: oid } reading: { self standInOf: oid } testing: #() token: 'k1' attempt: 1.
	self fault: { #crash. self leader } asReadOnlyCopy.
	self runFor: 3000.
	gone := self submit: #labelOf: with: { self standInOf: oid } reading: { self standInOf: oid } testing: #() token: 'k2' attempt: 1.
	neverGone := self submit: #labelOf: with: { self standInOf: unused } reading: { self standInOf: unused } testing: #() token: 'k3' attempt: 1.
	later := self publish: #publishCatalogue:of: with: #(1 8) token: 'p2'.
	^ { oid. notYet. gone. neverGone. later }
]

{ #category : #tests }
TesseraAwaitingTest >> testABindingOfOneUnpublishedOidFitsAtOneFactCharge [
	"§7.2 L2285; §1.2 rules 5 and 6 (TM5's slice 5e2b): a stager whose staged-byte bound is one fact charge (TesseraProfile factCharge) declares only an OID of the first home that it has not given out, and sends to it. The answer of the observation is staged as a fact at one fact charge, so the binding fits: the key is recorded Rejected(NotYetPublished) naming the OID, the first home and the observation's position, never NotAdmitted for the bound."
	| narrow unused replies response revisions |
	narrow := self openStager: [ :each | each withStagedBytes: TesseraProfile factCharge places: 4 deadline: self deadlineMicros ].
	unused := self unusedOidOf: configuration home.
	replies := self at: narrow send: #labelOf: with: { self standInOf: unused } reading: { self standInOf: unused } testing: #() token: 'n1' attempt: 1.
	self runFor: 3000.
	response := self responseOn: replies.
	self assert: (response notNil and: [ response isRejected ]) description: 'not rejected: ' , response printString.
	revisions := self publicationRevisionsOf: configuration home.
	self assert: 1 equals: revisions size.
	self assert: response isRecordedAs: (self unpublished: #NotYetPublished oid: unused home: configuration home position: revisions first)
]
