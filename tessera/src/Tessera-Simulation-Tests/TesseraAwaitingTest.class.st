"Attempts that await an observation of publication, and the decision NotYetPublished or ObjectGone (TESSERA §1.2 rule 5, 'An object under whose OID nothing is published'; §2.3, 'Observations of publication'; §7.2 L2222–L2225, L2265, L2270; TM5's slice 5e2), on the ground of TesseraStagingCase: the case's home is the object's home, and setUp opens a stager in the same group with four places (stager). A supplier's reply that nothing is published under a declared OID decides nothing: once nothing is left that the attempt knows to fetch from that home, it awaits the home, and the stager's leader sends a request for observations of publication to the home's leader (requesterReport, requesterRecords; the world's observationLog). The answer is staged as a fact; a turn that sends to the object, or tests its flag, is recorded Rejected(NotYetPublished) — Rejected(ObjectGone) where the OID is spent —, naming the OID, its home and the observation's revision (unpublished:oid:home:position:, assert:isRecordedAs:), and a turn that does not send to it commits. An object of the turn's own home is decided from the home's own state. An answer serves only the stagings that began before its request was sent."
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
	"§1.2 rule 5; §7.2 L2270: a request that declares an OID under which nothing is published, and does not send to it, awaits the answer, which is staged as a fact at one fact charge, and commits."
	| unused response |
	unused := self unusedOidOf: configuration home.
	response := self submit: #stock:count: with: { 'widget'. 2 } reading: { self standInOf: unused } testing: #() token: 'd1' attempt: 1.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self assert: 1 equals: (self publicationRevisionsOf: configuration home) size.
	self assert: 1 equals: (self at: stager ask: #requesterReport) first
]

{ #category : #tests }
TesseraAwaitingTest >> testAFlagTestOfAnUnpublishedObjectIsNeverAnsweredFalse [
	"§7.2 L2224; §1.1.3; §1.2 rule 5: isDeeplyImmutable of an object of another home under whose OID nothing is published, declared for testing, and publishDeeplyImmutable of it, are each recorded Rejected(NotYetPublished), naming the OID, its home and the revision of the observation the attempt's request made; so is isDeeplyImmutable of an OID of the turn's own home under which nothing is published, decided from that home's state and naming it. No turn is answered false."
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
	"§7.2 L2225; §1.1.1 'Spent OIDs': once another leader is ready, in a later term, the OIDs of the earlier term's blocks that no turn took are spent: a send to the first home's is recorded Rejected(ObjectGone) at the revision of the observation, one to the turn's own home's Rejected(ObjectGone) from that home's state."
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
	self assert: #(2 2 0) equals: (self at: stager ask: #requesterReport)
]

{ #category : #tests }
TesseraAwaitingTest >> testAnOidNeverGivenOutIsNotYetPublishedAtAnObservation [
	"§7.2 L2265; §1.2 rule 5: a request at the stager that declares an OID of the first home's block that no turn took, and sends to it, finds it unpublished at a supplier, awaits the first home, and is recorded Rejected(NotYetPublished), naming the OID, the first home and the revision of the one observation the stager's request had made there; a retry under the same key returns the same rejection."
	| unused standIn response revisions retry |
	unused := self unusedOidOf: configuration home.
	standIn := self standInOf: unused.
	response := self submit: #labelOf: with: { standIn } reading: { standIn } testing: #() token: 'n1' attempt: 1.
	revisions := self publicationRevisionsOf: configuration home.
	self assert: 1 equals: revisions size.
	self assert: response isRecordedAs: (self unpublished: #NotYetPublished oid: unused home: configuration home position: revisions first).
	self assert: #(1 1 0) equals: (self at: stager ask: #requesterReport).
	retry := self submit: #labelOf: with: { standIn } reading: { standIn } testing: #() token: 'n1' attempt: 2.
	self assert: retry isRecordedAs: (self unpublished: #NotYetPublished oid: unused home: configuration home position: revisions first)
]
