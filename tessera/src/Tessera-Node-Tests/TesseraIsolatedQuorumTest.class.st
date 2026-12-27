"Revocation is not a fence (TESSERA §7.10, 'Not a fence'; §6.4.3, fencing mechanism 3; TM7's slice 7z), on TesseraLeasedNodeLoopTest's three node loops and the authority's loop, in real time. Two voters, the leader among them, are cut off from the authority and from the third voter; then every credential of the lineage is revoked at the authority. Nobody tells the two, so that they still commit among themselves: the revocation fences nothing. What fences is the lease: neither gets another, and once theirs have ended nothing commits. Phase 0 activates no replacement, so that the case's last sentence has nothing to refuse here."
Class {
	#name : #TesseraIsolatedQuorumTest,
	#superclass : #TesseraLeasedNodeLoopTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraIsolatedQuorumTest class >> testSelectors [
	"Mine alone: what I inherit runs in its own class."
	^ #(#testAnIsolatedQuorumCommitsUntilItsLeasesEnd)
]

{ #category : #running }
TesseraIsolatedQuorumTest class >> runAuthorityOf: aDeploymentName leaseMillis: aMillis inbox: anInbox port: aCell [
	"The authority's loop, whose issuer has on record the credentials that the machines of the test show (TesseraTestDeployment trustOf:deployment:)."
	| authority |
	authority := TesseraTestDeployment authorityOf: aDeploymentName leaseMillis: aMillis homes: 1.
	#('node-1' 'node-2' 'node-3' 'alice') do: [ :each |
		authority
			admit: each utf8Encoded
			over: (TesseraTestDeployment suite publicKeyOf: each)
			roles: (TesseraTestDeployment rolesOf: each) ].
	^ TesseraOperatedAuthorityLoop run: authority inbox: anInbox port: aCell
]

{ #category : #running }
TesseraIsolatedQuorumTest >> startAuthority: anInbox cell: aCell [
	| lease runner |
	lease := self leaseMillis.
	runner := self class.
	^ Task execute: [ runner runAuthorityOf: 'tessera-node' leaseMillis: lease inbox: anInbox port: aCell ]
]

{ #category : #helpers }
TesseraIsolatedQuorumTest >> stop: aNode [
	(SharedQueue on: (addresses at: aNode) inbox) nextPut: { #stop. #(). nil } asReadOnlyCopy.
	self assert: (self waitUntil: [ ((addresses at: aNode) life at: 1) = 2 ] millis: self patience) description: 'the third voter stopped'
]

{ #category : #helpers }
TesseraIsolatedQuorumTest >> statusesOf: someNodes [
	^ (someNodes collect: [ :each | self ask: #status at: each ]) asArray
]

{ #category : #tests }
TesseraIsolatedQuorumTest >> testAnIsolatedQuorumCommitsUntilItsLeasesEnd [
	| leader alice third quorum floor credentials began var made var last ended after var statuses |
	leader := self openOnLeader.
	alice := self sessionFor: 'alice'.
	self assert: (self submit: #replenish: with: #(1) token: 'before' as: alice to: leader) isCommitted.
	self assert: (self waitUntil: [ self leases allSatisfy: [ :each | each notNil and: [ each first ] ] ] millis: self patience).
	third := (1 to: 3) detect: [ :each | each ~= leader ].
	quorum := (1 to: 3) reject: [ :each | each = third ].
	self stop: third.
	"Read before the revocation, since the leases run from then on."
	credentials := (#('node-1' 'node-2' 'node-3' 'alice') collect: [ :each | (TesseraTestDeployment trustOf: each deployment: 'tessera-node') credential ]) asArray
		, { TesseraCredential fromSigned: configuration credential }.
	floor := TesseraFloor fromSigned: (self askAuthority: #revokeAll).
	began := SystemClock monotonicMillis.

	made := 0.
	last := 0.
	statuses := self statusesOf: quorum.
	[ (statuses allSatisfy: [ :each | (each at: 9) first ]) and: [ SystemClock monotonicMillis - began <= (self leaseMillis + 2000) ] ] whileTrue: [
		(self submit: #replenish: with: #(1) token: 'alone ' , made printString as: alice to: leader) isCommitted ifTrue: [
			made := made + 1.
			last := SystemClock monotonicMillis - began ].
		statuses := self statusesOf: quorum ].
	ended := SystemClock monotonicMillis - began.
	"How many is the machine's matter: one that has no time for these processes makes two or three in a lease."
	self assert: made > 0 description: 'the isolated quorum commits; a lease had ended after ' , ended printString , ' of ' , self leaseMillis printString , ' ms'.
	credentials do: [ :each | self assert: (floor refuses: each) description: 'the floor refuses every credential from before' ].
	self assert: last <= (self leaseMillis + 500) description: 'the last commit after ' , last printString , ' ms'.
	self assert: ended <= (self leaseMillis + 3000) description: 'a request sent as the lease ended waits until the leader steps down (TesseraRaftNode isPaused)'.

	self assert: (self waitUntil: [ (self statusesOf: quorum) noneSatisfy: [ :each | (each at: 9) first ] ] millis: self leaseMillis * 2) description: 'both leases end'.
	after := (self statusesOf: quorum) collect: [ :each | each at: 4 ].
	1 to: 3 do: [ :each |
		self deny: (self submit: #replenish: with: #(1) token: 'late ' , each printString as: alice to: leader) isCommitted.
		SystemClock sleepMillis: 300 ].
	self assert: ((self statusesOf: quorum) collect: [ :each | each at: 4 ]) equals: after.
	Transcript show: 'an isolated quorum: ' , made printString , ' commits after every credential of the lineage was revoked, the last after ' , last printString , ' ms; a lease of ' , self leaseMillis printString , ' ms had ended after ' , ended printString , ' ms, and nothing committed since'; cr
]
