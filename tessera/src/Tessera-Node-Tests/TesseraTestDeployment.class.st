"I make the machines of a deployment for tests of the loops and the wires (TM7's slice 7d), class side only, under TesseraDigestSuite, whose signatures are checked and whose keys are names. A machine is named by a string and has the role its name says (roleOf:): 'authority' the identity authority, 'journal' the test journal and the test recipient, 'node-1' and so on a replica of group 1, and any other name the caller of that name.

Everything I answer is made anew, and of the same bytes each time, so that each Task of a test builds its own machines and no trust object crosses between processes: authorityOf:leaseMillis:homes: the identity authority over a journal on a memory disk, the issuer begun; trustOf:deployment: what a machine trusts once such an authority admitted it; connectionsOf:deployment: its connections; clientAs:deployment:port: a client of the authority's loop. runAuthorityOf:leaseMillis:homes:inbox:port: is the authority's process."
Class {
	#name : #TesseraTestDeployment,
	#superclass : #IdentityObject,
	#category : 'Tessera-Node-Tests'
}

{ #category : #machines }
TesseraTestDeployment class >> authorityMachine [
	^ 'authority' utf8Encoded
]

{ #category : #machines }
TesseraTestDeployment class >> authorityOf: aDeploymentName leaseMillis: aMillis homes: aHomeCount [
	"The identity authority of the deployment, on its own machine, with its homes and their first reservations."
	| store authority |
	store := TesseraTrustStore on: TesseraTrustJournal inMemory suite: self suite.
	store
		provisionRootKey: (self suite publicKeyOf: 'root')
		deployment: aDeploymentName utf8Encoded
		lineage: 1
		machine: self authorityMachine
		issuerMachine: self authorityMachine
		number: 1.
	authority := TesseraIssuingAuthority
		store: store
		others: [ :lineage | TesseraTrustStore on: TesseraTrustJournal inMemory suite: self suite ]
		machines: self voters
		lease: aMillis * 1000
		journal: (TesseraAuthorityMain journalOn: TesseraMemoryDisk empty).
	authority beginWith: (self suite
		signRecord: (TesseraTrustRecords issuerSuite: self suite suiteNumber deployment: aDeploymentName utf8Encoded lineage: 1 publicKey: (self suite publicKeyOf: TesseraTrustSuite issuerKeyName))
		key: 'root').
	authority ensureGenesisHomes: aHomeCount.
	^ authority
]

{ #category : #connections }
TesseraTestDeployment class >> clientAs: aMachine deployment: aDeploymentName port: aPort [
	"A client of the authority's loop on aPort, tried again for ten seconds, aMachine speaking in its role; nil where no channel opens."
	^ self clientAs: aMachine deployment: aDeploymentName port: aPort within: 10000
]

{ #category : #connections }
TesseraTestDeployment class >> clientAs: aMachine deployment: aDeploymentName port: aPort within: someMillis [
	^ TesseraAuthorityClient
		to: self authorityMachine
		port: aPort
		role: (self roleOf: aMachine)
		over: (self connectionsOf: aMachine deployment: aDeploymentName)
		within: someMillis
]

{ #category : #connections }
TesseraTestDeployment class >> connectionsOf: aMachine deployment: aDeploymentName [
	^ TesseraConnections trust: (self trustOf: aMachine deployment: aDeploymentName)
]

{ #category : #loops }
TesseraTestDeployment class >> equip: aLoop deployment: aDeploymentName [
	"Give aLoop, a node's, the connections of the machine node-<its id>, a voter of the three of group 1."
	aLoop
		connections: (self connectionsOf: 'node-' , aLoop id printString deployment: aDeploymentName)
		machines: self voters
		group: 1
]

{ #category : #machines }
TesseraTestDeployment class >> roleOf: aMachine [
	"The first role of aMachine."
	^ (self rolesOf: aMachine) first
]

{ #category : #machines }
TesseraTestDeployment class >> rolesOf: aMachine [
	aMachine = 'authority' ifTrue: [ ^ { TesseraTrustRecords identityAuthority } ].
	aMachine = 'journal' ifTrue: [ ^ { TesseraTrustRecords journal. TesseraTrustRecords recipient } ].
	(aMachine size > 5 and: [ (aMachine copyFrom: 1 to: 5) = 'node-' ]) ifTrue: [ ^ { TesseraTrustRecords replicaOfGroup: 1 } ].
	^ { TesseraTrustRecords caller: aMachine utf8Encoded }
]

{ #category : #loops }
TesseraTestDeployment class >> listen: someLoops [
	"Have each of someLoops listen on a port the system chooses, and tell each the ports of all. Where this process is ended meanwhile, as that of a test that is cut off at its limit, nobody goes on listening."
	[ | ports |
	ports := (someLoops collect: [ :each | each listenOn: 0 ]) asArray.
	someLoops do: [ :each | each peerPorts: ports ] ]
		ifCurtailed: [ self stop: someLoops ]
]

{ #category : #loops }
TesseraTestDeployment class >> answerTo: aSelector with: someArguments at: anInbox of: aTask within: milliseconds [
	"What the loop that aTask runs answers to a question on anInbox, or nil when nothing comes in time. Where aTask ended on an error instead, as that of an authority which finds its port taken when it comes back, the error is signalled here at once, and no test waits for what nobody answers."
	| cell deadline |
	cell := SharedQueue new: 1.
	(SharedQueue on: anInbox) nextPut: { aSelector. someArguments asReadOnlyCopy. cell reference } asReadOnlyCopy.
	deadline := SystemClock monotonicMillis + milliseconds.
	[ cell isEmpty ] whileTrue: [
		(aTask observation isPending not and: [ cell isEmpty ]) ifTrue: [
			aTask value.
			^ nil ].
		SystemClock monotonicMillis > deadline ifTrue: [ ^ nil ].
		SystemClock sleepMillis: 20 ].
	^ cell next
]

{ #category : #loops }
TesseraTestDeployment class >> runToComeBack: aLoop port: aCell [
	"Run aLoop until it is stopped, its port on aCell once it listens. A test may have it down for a while and back on that port (TesseraAuthorityLoop crash, restart), which nobody else may take meanwhile: see signBeside:. The sign stands for as long as I run aLoop, whether aLoop listens or not."
	| var sign |
	^ [ self run: { aLoop } after: [
		sign := self signBeside: aLoop.
		aCell at: 1 put: sign port - 1 ] ]
			ensure: [ sign isNil ifFalse: [ sign close ] ]
]

{ #category : #loops }
TesseraTestDeployment class >> signBeside: aLoop [
	"Have aLoop listen on loopback at an even port from 10,002 to 19,998, and answer a listener at the odd one above it, which nobody connects to: whoever runs a loop so, in this process or another, takes both or neither, and so passes over the pair of a loop that is down. The ports lie below those that Linux, macOS and Windows give out by themselves unless they are told otherwise, where a port that is free for a moment goes to any connection of any process, and below 20,000, where the cases across processes begin to draw theirs (free_ports in crates/manytalk/tests/tessera_harness)."
	| random var why |
	random := Random new.
	200 timesRepeat: [ | sign |
		sign := [ TesseraConnections listenerAt: 10001 + (2 * (random nextInt: 4999)) ] on: NetError do: [ :e | why := e messageText. e return: nil ].
		sign isNil ifFalse: [ | taken |
			taken := [ aLoop listenOn: sign port - 1 ] on: NetError do: [ :e | why := e messageText. e return: nil ].
			taken isNil ifFalse: [ ^ sign ].
			sign close ] ].
	^ self error: 'no two free ports for a loop that is to come back: ' , why printString
]

{ #category : #loops }
TesseraTestDeployment class >> run: someLoops after: aBlock [
	"Run someLoops until each is stopped (TesseraNodeLoop class >> run:), after aBlock, what is left to do for them once they listen, or before. A process that is ended in aBlock, as that of a test that is cut off at its limit, stops them too: a listener that stays open holds the tests that come after it in the same process to its rule on pending connections."
	^ [ aBlock value.
	TesseraNodeLoop run: someLoops ]
		ensure: [ self stop: someLoops ]
]

{ #category : #loops }
TesseraTestDeployment class >> stop: someLoops [
	"Stop those of someLoops that are not stopped yet."
	someLoops do: [ :each | each isStopped ifFalse: [ each stop ] ]
]

{ #category : #loops }
TesseraTestDeployment class >> runAuthorityOf: aDeploymentName leaseMillis: aMillis homes: aHomeCount inbox: anInbox port: aCell [
	"Run the authority's loop in this process, listening on a port that is its own while it is down too (runToComeBack:port:), which goes on aCell, until it is stopped."
	| authority loop |
	authority := self authorityOf: aDeploymentName leaseMillis: aMillis homes: aHomeCount.
	loop := TesseraAuthorityLoop authority: authority home: 1 inbox: anInbox connections: (TesseraConnections trust: authority trust).
	^ self runToComeBack: loop port: aCell
]

{ #category : #machines }
TesseraTestDeployment class >> suite [
	^ TesseraDigestSuite new
]

{ #category : #machines }
TesseraTestDeployment class >> trustOf: aMachine deployment: aDeploymentName [
	"What aMachine trusts and shows for itself once the authority admitted it, its private key named as it is."
	| given trust |
	given := (self authorityOf: aDeploymentName leaseMillis: 4000 homes: 1)
		admit: aMachine utf8Encoded
		over: (self suite publicKeyOf: aMachine)
		roles: (self rolesOf: aMachine).
	trust := TesseraMachineTrust
		suite: self suite
		rootKey: (self suite publicKeyOf: 'root')
		deployment: aDeploymentName utf8Encoded
		lineage: 1
		machine: aMachine utf8Encoded.
	trust meetFloor: (given at: 2) issuer: (trust issuerFrom: given first).
	trust installIssuer: given first credential: (given at: 3) key: aMachine.
	^ trust
]

{ #category : #waiting }
TesseraTestDeployment class >> patienceMillis [
	"How long a test waits for what comes within a second or two on a machine that has time for it, 55 s: long enough for one that is loaded, or slowed by a collection at every few hundred allocations, and less than the minute that the checks give a test (--timeout 60), so that the test itself says what did not come."
	^ 55000
]

{ #category : #waiting }
TesseraTestDeployment class >> sleepsInRealTime [
	"Whether a sleep here takes real time, or none, as on the virtual clock of manytalk test's reference executor: three sleeps of 50 ms, where the first that ends sooner says no. On the virtual clock each ends at once; one alone took the time between two readings of the real clock for a sleep, where a busy machine had held the process up in that moment, and a test then ran that has to be skipped there. That would have to happen in each of the three now."
	3 timesRepeat: [ | began |
		began := SystemClock monotonicMillis.
		SystemClock sleepMillis: 50.
		SystemClock monotonicMillis - began < 40 ifTrue: [ ^ false ] ].
	^ true
]

{ #category : #waiting }
TesseraTestDeployment class >> stoppingMillis [
	"How long a tearDown waits for what it stopped, 20 s. It is less than patienceMillis: the runner gives a test that it has cut off as long again as its limit, for its tearDown, and goes on in a new process where that was not enough."
	^ 20000
]

{ #category : #waiting }
TesseraTestDeployment class >> until: aBlock step: anotherBlock [
	"Value anotherBlock, a round of everybody that a test steps by hand, until aBlock holds, for patienceMillis; whether it came to hold. A bound in time and not in rounds: where a channel of the test holds what nobody reads, every wait ends at once (TesseraConnections class >> wait:millis:), and rounds pass faster than a refused machine's rest of 5 s; and on a busy machine a round may find nothing done since the last."
	| deadline |
	deadline := SystemClock monotonicMillis + self patienceMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		aBlock value ifTrue: [ ^ true ].
		anotherBlock value ].
	^ aBlock value
]

{ #category : #machines }
TesseraTestDeployment class >> voters [
	"The machines of group 1's three voters, by node id."
	^ TesseraAuthority machinesOf: 3
]

{ #category : #loops }
TesseraTestDeployment class >> runAuthorityOf: aDeploymentName leaseMillis: aMillis homes: aHomeCount inbox: anInbox port: aCell periodMillis: aPeriod admitting: someMachines [
	"runAuthorityOf:leaseMillis:homes:inbox:port: with an issuer whose rotation period is aPeriod, and which certifies the machines named, once each asks over a connection (storeOf:deployment:)."
	| authority loop |
	authority := self authorityOf: aDeploymentName leaseMillis: aMillis homes: aHomeCount.
	someMachines do: [ :each | authority issuer provision: each utf8Encoded roles: (self rolesOf: each) ].
	authority issuer period: aPeriod * 1000 bound: TesseraProfile revocationsBound.
	loop := TesseraAuthorityLoop authority: authority home: 1 inbox: anInbox connections: (TesseraConnections trust: authority trust).
	loop enrollingWith: TesseraTrustSuite masterSecretName announcing: [ :line | Transcript show: line; cr ].
	^ self runToComeBack: loop port: aCell
]

{ #category : #machines }
TesseraTestDeployment class >> storeOf: aMachine deployment: aDeploymentName [
	"The trust store of aMachine as an operator's provisioning leaves it: it enrolls by itself (TesseraCredentialKeeper)."
	| store |
	store := TesseraTrustStore on: TesseraTrustJournal inMemory suite: self suite.
	store
		provisionRootKey: (self suite publicKeyOf: 'root')
		deployment: aDeploymentName utf8Encoded
		lineage: 1
		machine: aMachine utf8Encoded
		issuerMachine: self authorityMachine
		number: 1.
	^ store
]

{ #category : #machines }
TesseraTestDeployment class >> renewalOf: aMachine deployment: aDeploymentName [
	"What the machine of trustOf:deployment: installs once the next epoch began, over the same key: { the signed issuer. the floor it holds. its signed credential }."
	| trust its |
	trust := self trustOf: aMachine deployment: aDeploymentName.
	its := trust credential.
	^ {
		trust issuer signed.
		trust floor signed.
		self suite
			signRecord: (TesseraTrustRecords
				machineCredentialSuite: self suite suiteNumber
				deployment: aDeploymentName utf8Encoded
				lineage: 1
				epoch: its epoch + 1
				machine: aMachine utf8Encoded
				roles: its roles
				publicKey: its publicKey)
			key: TesseraTrustSuite issuerKeyName } asReadOnlyCopy
]
