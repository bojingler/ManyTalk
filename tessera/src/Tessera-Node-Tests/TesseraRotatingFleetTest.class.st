"The keys of a whole deployment are rotated while its homes commit (TESSERA §7.10, 'A rotation of the fleet'; §6.5.3, 'Key rotation'; TM7's slice 7z), on the ground of TesseraLeasedSeveralHomesNodeLoopTest: three voters with a replica of each of two homes, and the identity authority's machine, all under leases, in real time. Each voter has a directory of keys of its own (TesseraKeyRingSuite), enrolls by itself, and stays on its channel to the issuer's machine (TesseraCredentialKeeper), where it hears of the order. An operator orders one machine after the other, the authority's last: the next once both homes have committed three times since the last transition. A floor lists four revocations here, so that the rotation has epochs advanced early. A caller writes to both homes at once, without a pause.

What must hold: after every transition both homes commit, each machine changed its key once, none enrolled again, and nobody is marked. The run prints the numbers of the report, and for each machine the longest time without a commit of a home and the two times that §7.10's 'A rotation' asks for: from the order to the transition, and to the last peer's floor. The authority's rotation ends every lease, since its new floor refuses the credential that signed them (§6.4.3, 'A lease whose signer is refused'); the leader waits for its next one in its role (TesseraRaftNode isPaused; TesseraLeaseTest testLeasesThatEndTogetherCostNoElection has it in simulated time), so that no election follows unless the grant takes longer than the shortest election timeout. TesseraKeyRotationTest's testTheFleetRotates orders five machines at the same instant."
Class {
	#name : #TesseraRotatingFleetTest,
	#superclass : #TesseraLeasedSeveralHomesNodeLoopTest,
	#instVars : [ 'session', 'roots', 'counts', 'longest', 'lastAt' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraRotatingFleetTest class >> testSelectors [
	"Mine alone: what I inherit runs in its own class."
	^ #(#testEveryHomeCommitsWhileTheFleetRotates)
]

{ #category : #bounds }
TesseraRotatingFleetTest class >> timing [
	"Elections after 1 to 2 s, half the port's (TesseraNodeLoop defaultTiming): the loops cost some 23 million steps a second whatever they do, and with two workers a test has 200 million, scaled by the image's size, for all that its worker runs. "
	^ #(1000 2000 100 8)
]

{ #category : #running }
TesseraRotatingFleetTest class >> runAuthority: anInbox port: aCell [
	| authority |
	authority := TesseraTestDeployment authorityOf: 'tessera-node' leaseMillis: 4000 homes: 2.
	#('node-1' 'node-2' 'node-3') do: [ :each | authority issuer provision: each utf8Encoded roles: (TesseraTestDeployment rolesOf: each) ].
	authority issuer period: TesseraProfile credentialRotationMicros bound: 4.
	^ TesseraOperatedAuthorityLoop run: authority inbox: anInbox port: aCell
]

{ #category : #running }
TesseraRotatingFleetTest class >> keeperOf: aName at: aPort telling: aBlock [
	"The keeper of that machine, enrolled and on the channel where it stays."
	| store keeper |
	store := TesseraTrustStore on: TesseraTrustJournal inMemory suite: (TesseraKeyRingSuite over: Set new).
	store
		provisionRootKey: (TesseraTestDeployment suite publicKeyOf: 'root')
		deployment: 'tessera-node' utf8Encoded
		lineage: 1
		machine: aName utf8Encoded
		issuerMachine: TesseraTestDeployment authorityMachine
		number: 1.
	keeper := TesseraCredentialKeeper store: store at: aPort telling: aBlock.
	keeper staying: true.
	keeper settle.
	^ keeper
]

{ #category : #running }
TesseraRotatingFleetTest class >> runLoopsAt: someAddresses homes: someHomes group: aGroup ranges: someRanges facts: someFacts authorityPort: aPort [
	"As my superclass's, each loop over the connections of its machine's keeper."
	| loops ports |
	loops := ((1 to: someAddresses size) collect: [ :i | | made keeper |
		made := TesseraNodeLoop
			address: (someAddresses at: i)
			peers: ((1 to: someAddresses size) reject: [ :each | each = i ])
			group: aGroup
			store: (TesseraFileStore node: i disk: TesseraMemoryDisk empty quota: self storeQuota)
			homes: (someHomes at: i)
			timing: self timing.
		keeper := self keeperOf: 'node-' , i printString at: aPort telling: [ :why | made note: { #keeper. why } ].
		made telling: [ :event | (event at: 2) == #trust ifTrue: [ made note: { #floorAt. event at: 3. SystemClock monotonicMillis } ] ].
		made connections: keeper connections machines: TesseraTestDeployment voters group: 1.
		made keeper: keeper.
		made firstRanges: someRanges.
		made ]) asArray.
	ports := (loops collect: [ :each | each listenOn: 0 ]) asArray.
	loops do: [ :each |
		each peerPorts: ports.
		each
			lease: (TesseraNodeMain holderFor: each id facts: someFacts suite: TesseraTestDeployment suite)
			authority: TesseraTestDeployment authorityMachine
			port: aPort ].
	^ TesseraNodeLoop run: loops
]

{ #category : #running }
TesseraRotatingFleetTest >> startAuthority: anInbox cell: aCell [
	| runner |
	runner := self class.
	^ Task execute: [ runner runAuthority: anInbox port: aCell ]
]

{ #category : #helpers }
TesseraRotatingFleetTest >> askAuthority: aSelector with: someArguments [
	| cell |
	cell := SharedQueue new: 1.
	(SharedQueue on: authorityInbox) nextPut: { aSelector. someArguments asReadOnlyCopy. cell reference } asReadOnlyCopy.
	self assert: (self waitUntil: [ cell isEmpty not ] millis: 5000) description: 'the authority answers'.
	^ cell next
]

{ #category : #helpers }
TesseraRotatingFleetTest >> commitRound: aNumber [
	"A request to each home, both on their way at once, into its queue as a node's server hands it over (queued:index:), so that the wait for the answers sleeps; a home whose request committed is counted. Without a leader nothing is sent, and the loops get a moment without questions: an election takes seconds, and each question costs them steps."
	| leader cells |
	leader := self leader.
	leader isNil ifTrue: [ ^ SystemClock sleepMillis: 150 ].
	cells := (1 to: 2) collect: [ :index | | cell attempt |
		cell := SharedQueue new: 1.
		attempt := Tessera
			attemptOn: (RemoteStandIn for: TesseraShopFixture oid: (roots at: index) timeline: 1)
			requestId: (session requestId: 'round ' , aNumber printString)
			send: #stock:count:
			withArguments: { 'widget'. 1 }
			attempt: 1.
		(self replicaOf: index at: leader) send: #worldServe: withArguments: { { { attempt. #submit:. cell reference } asReadOnlyCopy } asReadOnlyCopy }.
		cell ].
	self assert: (self waitUntil: [ cells allSatisfy: [ :each | each isEmpty not ] ] millis: self patience) description: 'both homes answer'.
	cells doWithIndex: [ :cell :index |
		cell next isCommitted ifTrue: [ | now |
			now := SystemClock monotonicMillis.
			counts at: index put: (counts at: index) + 1.
			longest := longest max: now - (lastAt at: index).
			lastAt at: index put: now ] ]
]

{ #category : #helpers }
TesseraRotatingFleetTest >> floorsFrom: aSequence at: someNodes [
	"When each of someNodes, by their numbers, took a floor of aSequence or a later one, in the process's milliseconds (runLoopsAt:homes:group:ranges:facts:authorityPort:), and nil for one that has not."
	^ (someNodes collect: [ :node | | status taken |
		status := self ask: #status with: #() at: node.
		taken := status isNil
			ifTrue: [ nil ]
			ifFalse: [ (status at: 8) detect: [ :event | (event at: 2) == #floorAt and: [ (event at: 3) >= aSequence ] ] ifNone: [ nil ] ].
		taken isNil ifTrue: [ nil ] ifFalse: [ taken at: 4 ] ]) asArray
]

{ #category : #tests }
TesseraRotatingFleetTest >> testEveryHomeCommitsWhileTheFleetRotates [
	| leader names began var round var report gaps times |
	self openAll.
	session := self sessionOf: 'alice'.
	leader := self leader.
	roots := ((1 to: 2) collect: [ :index | ((self replicaOf: index at: leader) request: #rootReference) observation value oid ]) asArray.
	counts := Array with: 0 with: 0.
	longest := 0.
	lastAt := Array with: SystemClock monotonicMillis with: SystemClock monotonicMillis.
	round := 0.
	self assert: (self waitUntil: [ self commitRound: (round := round + 1). counts allSatisfy: [ :each | each >= 3 ] ] millis: self patience) description: 'both homes commit'.
	report := self askAuthority: #records with: #().
	self assert: report first isEmpty.
	self assert: (report at: 3) equals: 3.
	names := #('node-1' 'node-2' 'node-3' 'authority').
	began := SystemClock monotonicMillis.
	times := OrderedCollection new.
	gaps := names collect: [ :name | | done ordered var transition var target var taken |
		longest := 0.
		done := report first size + 1.
		target := nil.
		ordered := self askAuthority: #order with: { name }.
		self assert: (self waitUntil: [
				self commitRound: (round := round + 1).
				target isNil ifTrue: [
					report := self askAuthority: #records with: #().
					report first size = done ifTrue: [ target := (counts collect: [ :each | each + 3 ]) asArray ] ].
				target notNil and: [ (1 to: 2) allSatisfy: [ :index | (counts at: index) >= (target at: index) ] ] ] millis: self patience)
			description: name , ': ' , { report. counts. target } printString.
		transition := report first last.
		self assert: transition first equals: name utf8Encoded.
		taken := #().
		self assert: (self waitUntil: [
				transition := (self askAuthority: #records with: #()) first last.
				taken := self floorsFrom: (transition at: 3) at: ((1 to: 3) reject: [ :each | (names at: each) = name ]).
				(transition at: 4) notNil and: [ taken allSatisfy: [ :each | each notNil ] ] ] millis: self patience)
			description: name , ', every peer takes the floor: ' , { transition. taken } printString.
		times add: { (transition at: 4) - ordered. (taken inject: 0 into: [ :last :each | last max: each ]) - ordered }.
		longest ].
	self assert: report first size equals: names size.
	self assert: (report first allSatisfy: [ :each | (each at: 2) <= 4 ]).
	self assert: (report at: 2) > 0.
	self assert: (report at: 3) equals: 3.
	self assert: (report at: 4) equals: 0.
	Transcript show: 'a fleet of 4 machines, one after the other in ' , (SystemClock monotonicMillis - began) printString , ' ms, while two homes made ' , counts printString , ' commits; the longest time without a commit for each of ' , names printString , ': ' , gaps asArray printString , ' ms; from each order to its transition and to the last peer''s floor: ' , times asArray printString , ' ms; at most ' , (report first inject: 0 into: [ :most :each | most max: (each at: 2) ]) printString , ' revocations on the list, ' , (report at: 2) printString , ' epochs advanced early'; cr
]
