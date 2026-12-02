"TesseraLeaseHolder against TESSERA §6.4.3's timing rules and Appendix A's leases (TM4's slice 4f2), with a plain TesseraAuthority granting: the first sending counts and a repeat keeps the request's ID; a lease is live strictly before its duration has passed on the holder's timer; renewal at the margin M; a grant for another holder, an unknown request or another type is ignored; a suite that refuses the authority's key ends the lease (T38); request IDs are 16 bytes and unique by counter and boot nonce; the broken variant that measures from the last sending (L2701) keeps a lease past its end."
Class {
	#name : #TesseraLeaseHolderTest,
	#superclass : #TestCase,
	#instVars : [ 'authority' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #fixtures }
TesseraLeaseHolderTest >> grant: aRequest at: aReading [
	"The authority's statement for aRequest, granted in a transition of its own at aReading."
	authority requestLease: aRequest at: aReading.
	^ ((authority commitGrants: (authority proposeGrantsAt: aReading) at: aReading) detect: [ :each | (each at: 2) = (aRequest at: 3) ]) at: 3
]

{ #category : #fixtures }
TesseraLeaseHolderTest >> holder: anIndex [
	^ TesseraLeaseHolder
		machine: ('node-' , anIndex printString) utf8Encoded
		group: 1
		servingEpoch: 1
		suite: TesseraOpenSuite open
		credential: authority credentialBytes
		floor: authority floorBytes
		bootNonce: 7
]

{ #category : #running }
TesseraLeaseHolderTest >> setUp [
	authority := TesseraAuthority new setDeployment: 'deployment-1' utf8Encoded
]

{ #category : #tests }
TesseraLeaseHolderTest >> testAHolderAsksAgainAtTheMarginAndKeepsTheLaterLease [
	"Appendix A: a holder asks again when 30 minutes remain (M); the renewal's lease runs from its own first sending, the later end kept."
	| holder renewal |
	holder := self holder: 1.
	holder take: (self grant: holder requestDue at: 0).
	holder now: TesseraProfile leaseMarginMicros - 1.
	self assert: holder requestDue isNil.
	holder now: TesseraProfile leaseMarginMicros.
	renewal := holder requestDue.
	self assert: renewal notNil.
	self assert: (holder take: (self grant: renewal at: 10)).
	self assert: (holder lease at: 2) equals: TesseraProfile leaseMarginMicros.
	holder now: TesseraProfile leaseDurationMicros.
	self assert: holder isLive
]

{ #category : #tests }
TesseraLeaseHolderTest >> testASuiteThatRefusesTheAuthorityEndsTheLease [
	"T38, through TS-0: once the suite refuses the authority's key, the lease no longer verifies and is dropped (L2394's rule), and no grant is taken."
	| holder refusing |
	holder := self holder: 1.
	holder take: (self grant: holder requestDue at: 0).
	self assert: holder isLive.
	refusing := TesseraOpenSuite withRefusedKeys: { 'TS-0 authority' utf8Encoded }.
	holder suite: refusing.
	self deny: holder isLive.
	holder now: TesseraProfile leaseDurationMicros.
	self deny: (holder take: (self grant: holder requestDue at: 1))
]

{ #category : #tests }
TesseraLeaseHolderTest >> testMeasuringFromTheLastSendingKeepsALeasePastItsEnd [
	"§7.6 L2701's first broken variant: measured from the last sending, a lease outlasts its true end, which the run's oracle catches (4f3)."
	| right wrong |
	right := self holder: 1.
	wrong := self holder: 2.
	wrong measureFromLastSending: true.
	{ right. wrong } do: [ :each | | var request |
		each now: 0.
		request := each requestDue.
		each now: 100000.
		request := each requestDue.
		each take: (self grant: request at: 100000).
		each now: TesseraProfile leaseDurationMicros + 1 ].
	self deny: right isLive.
	self assert: wrong isLive
]

{ #category : #tests }
TesseraLeaseHolderTest >> testRequestIdsAreSixteenBytesAndUniqueForTheHoldersLife [
	"4f's Q1: request IDs from the machine, the group, a boot nonce and a counter."
	| holder |
	holder := self holder: 1.
	self assert: (holder requestIdOf: 1) size equals: 16.
	self deny: (holder requestIdOf: 1) = (holder requestIdOf: 2).
	self deny: (holder requestIdOf: 1) = ((self holder: 2) requestIdOf: 1).
	self deny: (holder requestIdOf: 1) = ((TesseraLeaseHolder machine: 'node-1' utf8Encoded group: 1 servingEpoch: 1 suite: TesseraOpenSuite open credential: authority credentialBytes floor: authority floorBytes bootNonce: 8) requestIdOf: 1)
]

{ #category : #tests }
TesseraLeaseHolderTest >> testTheFirstSendingCountsAndALeaseEndsStrictlyAtItsDuration [
	"§6.4.3 L1694: the holder measures from the first sending, a repeat keeping its ID (L1707) on Appendix A's backoff (L3284); L1710: live while less than the duration has passed on its timer."
	| holder first again |
	holder := self holder: 1.
	holder now: 1000.
	first := holder requestDue.
	self assert: first notNil.
	self assert: (first at: 3) size equals: 16.
	holder now: 40000.
	self assert: holder requestDue isNil description: 'within the first backoff of 50 ms'.
	holder now: 60000.
	again := holder requestDue.
	self assert: (again at: 3) equals: (first at: 3).
	holder now: 150000.
	self assert: (holder take: (self grant: again at: 500)).
	self assert: holder isLive.
	self assert: (holder lease at: 2) equals: 1000.
	holder now: 1000 + TesseraProfile leaseDurationMicros - 1.
	self assert: holder isLive.
	self assert: holder remaining equals: 1.
	holder now: 1000 + TesseraProfile leaseDurationMicros.
	self deny: holder isLive.
	self assert: holder remaining equals: 0
]

{ #category : #tests }
TesseraLeaseHolderTest >> testWhatDoesNotVerifyAsMyLeaseIsIgnored [
	"A grant for another holder, an answer to a request this holder never sent, and another type of statement are ignored."
	| holder other |
	holder := self holder: 1.
	other := self holder: 2.
	holder requestDue.
	self deny: (holder take: (self grant: other requestDue at: 0)).
	self deny: (holder take: (self grant: { 'node-1' utf8Encoded. 1. ByteArray new: 16 } at: 0)).
	self deny: (holder take: (authority issueSessionTo: 'alice' utf8Encoded)).
	self deny: (holder take: #[1 2 3]).
	self deny: holder isLive
]
