"TesseraLeasedNodeLoopTest's three node loops and the authority's loop, whose issuer moves its epoch on every periodMillis (TESSERA §6.5.3, 'Epoch and floor'; TM7's slice 7g), in real time. Every machine enrolls by itself, and each node's is kept certified by its keeper on the channel where it stays (TesseraCredentialKeeper); the caller's asks where it needs to. My own case alone runs here.

The case: a caller commits without a pause while the floor passes, several times over, the credentials that its session, the leases and every channel rested on. A session that no home has seen until then rests on evidence whose signer is refused by now, and is stated anew by the authority; every voter holds a lease at the end; and the nodes' machines never enroll again."
Class {
	#name : #TesseraRisingNodeLoopTest,
	#superclass : #TesseraLeasedNodeLoopTest,
	#instVars : [ 'keeper' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraRisingNodeLoopTest class >> testSelectors [
	"Mine alone: what I inherit runs in its own class."
	^ #(#testCommitsGoOnWhileTheFloorRises)
]

{ #category : #bounds }
TesseraRisingNodeLoopTest class >> periodMillis [
	"A rotation period of this test: far below what a gate run may scale it to (Appendix A, Credentials: 60 s), since nothing here is reported for one."
	^ 1500
]

{ #category : #running }
TesseraRisingNodeLoopTest class >> loopsAt: someAddresses homes: someHomes group: aGroup authorityPort: aPort [
	"TesseraNodeLoopTest's loops, each over the connections of a keeper that enrolled its machine and stays on its channel to the issuer's."
	| loops |
	loops := ((1 to: someAddresses size) collect: [ :i | | made keeper |
		made := TesseraNodeLoop
			address: (someAddresses at: i)
			peers: ((1 to: someAddresses size) reject: [ :each | each = i ])
			group: aGroup
			store: (TesseraFileStore node: i disk: TesseraMemoryDisk empty quota: 64 * 1024 * 1024)
			home: (someHomes at: i)
			timing: TesseraNodeLoop defaultTiming.
		keeper := TesseraCredentialKeeper
			store: (TesseraTestDeployment storeOf: 'node-' , i printString deployment: 'tessera-node')
			at: aPort
			telling: [ :why | made note: { #keeper. why } ].
		keeper staying: true.
		keeper settle.
		made connections: keeper connections machines: TesseraTestDeployment voters group: 1.
		made keeper: keeper.
		made ]) asArray.
	TesseraTestDeployment listen: loops.
	^ loops
]

{ #category : #running }
TesseraRisingNodeLoopTest class >> runLoopsAt: someAddresses homes: someHomes group: aGroup facts: someFacts authorityPort: aPort [
	| loops |
	loops := self loopsAt: someAddresses homes: someHomes group: aGroup authorityPort: aPort.
	^ TesseraTestDeployment run: loops after: [ loops do: [ :each |
		each
			lease: (TesseraNodeMain holderFor: each id facts: someFacts suite: TesseraTestDeployment suite)
			authority: TesseraTestDeployment authorityMachine
			port: aPort ] ]
]

{ #category : #running }
TesseraRisingNodeLoopTest >> startAuthority: anInbox cell: aCell [
	| lease period |
	lease := self leaseMillis.
	period := self class periodMillis.
	^ Task execute: [
		TesseraTestDeployment
			runAuthorityOf: 'tessera-node'
			leaseMillis: lease
			homes: 1
			inbox: anInbox
			port: aCell
			periodMillis: period
			admitting: #('node-1' 'node-2' 'node-3' 'alice') ]
]

{ #category : #helpers }
TesseraRisingNodeLoopTest >> clientAs: aMachine [
	"alice's machine. Its credential is asked for before each attempt: that of a moment ago may be refused by now, and no further attempt under it would help."
	| var client |
	keeper isNil ifTrue: [
		keeper := TesseraCredentialKeeper
			store: (TesseraTestDeployment storeOf: aMachine deployment: 'tessera-node')
			at: (portCell at: 1)
			telling: [ :why | why ] ].
	client := nil.
	self assert: (self waitUntil: [
		keeper refreshWithin: 5000.
		client := TesseraAuthorityClient
			to: TesseraTestDeployment authorityMachine
			port: (portCell at: 1)
			role: (TesseraTestDeployment roleOf: aMachine)
			over: keeper connections
			within: 2000.
		client notNil ] millis: self patience) description: 'a channel to the authority'.
	^ client
]

{ #category : #helpers }
TesseraRisingNodeLoopTest >> fromAuthority: aBlock [
	"aBlock's answer, given a client of alice's machine; asked again where the floor ended the channel first (§6.5.4, 'Ending')."
	| var answer |
	answer := nil.
	self assert: (self waitUntil: [ | client |
		client := self clientAs: 'alice'.
		answer := [ [ aBlock value: client ] on: NetError do: [ :e | e return: nil ] ] ensure: [ client close ].
		answer notNil ] millis: self patience) description: 'the authority''s answer'.
	^ answer
]

{ #category : #helpers }
TesseraRisingNodeLoopTest >> sessionFor: aCallerName [
	^ self fromAuthority: [ :client | TesseraSession caller: aCallerName utf8Encoded statement: (client sessionFor: aCallerName) ]
]

{ #category : #helpers }
TesseraRisingNodeLoopTest >> statedAnew: aSession [
	"aSession with the evidence of it that the authority signs now (§6.5.5, 'Re-attestation')."
	^ self fromAuthority: [ :client | TesseraSession caller: 'alice' utf8Encoded statement: (client attest: aSession session as: 'alice') ]
]

{ #category : #tests }
TesseraRisingNodeLoopTest >> testCommitsGoOnWhileTheFloorRises [
	"§6.4.3, 'A lease whose signer is refused'; §6.5.3, 'Epoch and floor'; §6.5.4, 'Ending'; §6.5.5, 'Re-attestation'. A rise costs work: each channel is opened anew, which holds the commits up for a quarter of a second here, and for as much longer as the machine is slower or has other work. So I count no commits in a time: I wait until a commit was made after the floor had risen since the one before, four times. The first may have been under way at its rise. The floor may rise once more while a session is stated anew; its caller asks again then, under the same key."
	| alice late var leader var made var refused var risen var epoch ended events answer |
	leader := self openOnLeader.
	alice := self sessionFor: 'alice'.
	late := self sessionFor: 'alice'.
	epoch := self floorEpoch.
	made := 0.
	refused := 0.
	risen := 0.
	ended := self waitUntil: [
			(self submit: #replenish: with: #(1) token: 'token ' , made printString as: alice to: leader) isCommitted
				ifTrue: [ | now |
					made := made + 1.
					now := self floorEpoch.
					now > epoch ifTrue: [
						epoch := now.
						risen := risen + 1 ] ]
				ifFalse: [
					refused := refused + 1.
					self leader ifNotNil: [ :now | leader := now ] ].
			risen > 3 and: [ made > (refused + 5) ] ] millis: self patience.
	events := (self statuses collect: [ :each | each isNil ifTrue: [ #() ] ifFalse: [ each at: 8 ] ]) asArray.
	self assert: ended description: { made. refused. risen. events } printString.
	answer := self submit: #replenish: with: #(1) token: 'first' as: late to: leader.
	self assert: answer kind equals: #notAdmitted.
	self assert: answer text equals: #SessionUnverified.
	self
		assert: (self waitUntil: [ (self submit: #replenish: with: #(1) token: 'first' as: (self statedAnew: late) to: leader) isCommitted ] millis: self patience)
		description: 'the session stated anew'.
	self assert: (self waitUntil: [ self leases allSatisfy: [ :each | each notNil and: [ each first ] ] ] millis: self patience) description: 'every voter holds a lease'.
	self assert: (events allSatisfy: [ :each | each noneSatisfy: [ :its | (its at: 2) == #keeper ] ]) description: events printString
]

{ #category : #helpers }
TesseraRisingNodeLoopTest >> floorEpoch [
	"The epoch of the newest floor that every node's loop told its home, 0 while one told none."
	^ (self statuses collect: [ :each | | told |
		told := each isNil ifTrue: [ #() ] ifFalse: [ (each at: 8) select: [ :its | (its at: 2) == #trust ] ].
		told isEmpty ifTrue: [ 0 ] ifFalse: [ told last at: 4 ] ]) inject: 1000000 into: [ :least :each | least min: each ]
]
