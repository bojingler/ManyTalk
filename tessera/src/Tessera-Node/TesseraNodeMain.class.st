"I start one TESSERA node in a process of its own (the TESSERA session's TM3 design, slice 3c; under the identity authority's process since TM4's slice 4f4; over channels since TM7's slice 7d): manytalk run --project tessera --kernel corpus --build-dir <node>/build --data-dir <node>/data --keys-dir <node>/keys --no-step-limit --connect <the other nodes' peer ports>… --connect <the authority's port> --eval '(TesseraNodeMain node: 1 peerPorts: #(7401 7402 7403) clientPorts: #(7411 7412 7413) authorityPort: 7400) root: #TesseraStock classes: #(#TesseraStock); run', the operator's steps done first (TesseraTrustSetup). Between machines a port is an address with its port wherever one is named (TesseraConnections), and a node is told --listen for its own two as well. I am made with the node's id and the group's ports by node id, then told what else holds: the deployment's one home (root:classes:) or its homes (homes:), a gate run's scaled intervals (scaled:) and bound on the channels of callers (callerChannels:), the test journal's process that the homes dispatch to (journal:port:outboxQuota:), and whether a harness may read the group's log (givesEvidence:) and hears of the loop's events (tellsEvents:). Every node of a group is told the same.

run opens the machine's trust store in the process's data directory and has the machine renew its credential, or enroll where it holds none that stands (TesseraCredentialKeeper startOn:suite:at:telling:; slice 7f, --secrets-dir <node>/secrets with the machine's enrollment secret); it does not start without one. It asks the identity authority, on the machine that the provisioning names, for the deployment's facts, and with them for the credential that signs its statements, until it answers, or reads them from the copy it cached, so that a node starts again while the authority is down (deploymentFactsAt:machine:role:over:disk:; §7.2 L2401), and judges them; it does not start on facts of another deployment, where its machine is not voter <n> of the group, on a damaged cache, or where the continuous clock fails (hood item H13).

From the facts it builds each home's configuration (configurationFromFacts:index:root:classes:trust:), which a caller's history header builds too (TesseraNodeCaller), and its voter's lease holder (holderFor:facts:suite:); it spawns the homes' replicas and starts its loop (TesseraNodeLoop) over a file store in the data directory (SystemData, hood item H5), listening on its peer port and holding its voter's lease from the authority.

Two Tasks run beside the loop, and a third where the node is told to make backups (backsUpEvery:keeping:; TesseraBackupKeeper). One serves the callers on the client port (serve:group:trust:suite:port:evidence:callers:listening:, TesseraNodeServer) over connections and a trust of its own, which the loop keeps equal to the machine's (TesseraSharedTrust; slice 7g): whatever a caller does to its channel, the voter's loop goes on. The other opens the homes: each is opened by whichever node leads first (TesseraHome openIfLeading), asked every 200 ms until this node's replica holds the root. 'tessera node <n> ready' goes on the Transcript once both listen; a node that cannot listen for its callers does not start. It runs until the process ends."
Class {
	#name : #TesseraNodeMain,
	#superclass : #IdentityObject,
	#instVars : [ 'id', 'peerPorts', 'clientPorts', 'authorityPort', 'homes', 'intervals', 'journalMachine', 'journalPort', 'outboxQuota', 'evidence', 'callersBound', 'tells', 'backups', 'origin' ],
	#category : 'Tessera-Node'
}

{ #category : #bounds }
TesseraNodeMain class >> quota [
	"The bytes of payload a node's store keeps: 64 MiB."
	^ 64 * 1024 * 1024
]

{ #category : #configuration }
TesseraNodeMain class >> configurationFromFacts: someFacts root: aRootName classes: someNames [
	"The configuration of the deployment's first home from the facts the identity authority's process answers (TM4's slice 4f4; TesseraAuthority factsOfHome:), under the open suite: its home and timeline, its first reservations, the authority's credential and floor, the deployment's bytes as the manifest's source and, with 'group ', as the group. A process's is configurationFromFacts:index:root:classes:trust:."
	^ self inLineageOf: someFacts index: 1 the: (TesseraHomeConfiguration
		home: (someFacts at: 3)
		timeline: (someFacts at: 2)
		group: (self groupNameFrom: someFacts)
		root: aRootName
		classes: someNames
		serials: (someFacts at: 4)
		effects: (someFacts at: 5)
		manifest: (TesseraSha384 digestOf: someFacts first)
		credential: (someFacts at: 6)
		floor: (someFacts at: 7))
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> lineageOf: someFacts [
	"The recovery lineage that the facts speak of: the first, where they do not say."
	^ someFacts size = 13 ifTrue: [ someFacts last first ] ifFalse: [ 1 ]
]

{ #category : #configuration }
TesseraNodeMain class >> groupNameFrom: someFacts [
	"The name of the group's log, which its entries carry and the identifiers of its homes' transitions: another in each recovery lineage, since each begins a log of its own (§6.4.3, step 3)."
	^ ('group ' utf8Encoded , someFacts first) , (TesseraTrustSuite suffixOf: (self lineageOf: someFacts)) utf8Encoded
]

{ #category : #configuration }
TesseraNodeMain class >> inLineageOf: someFacts index: anIndex the: aConfiguration [
	"aConfiguration, the anIndex-th home's, in the lineage of someFacts, its reservations those of the home's present allocation incarnation."
	(self lineageOf: someFacts) = 1 ifTrue: [ ^ aConfiguration ].
	^ aConfiguration inLineage: (self lineageOf: someFacts) incarnation: ((someFacts last at: 3) at: anIndex)
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> cachedFactsIn: aDisk [
	"The facts cached in aDisk, or nil when there are none; a cache whose record fails its checksum or whose body is not the authority's answer of facts is refused."
	| size body answer |
	size := aDisk sizeOf: self factsPath.
	size isNil ifTrue: [ ^ nil ].
	body := TesseraFileStore bodyOfRecord: (aDisk read: self factsPath from: 0 count: size).
	body isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'the cached deployment facts are damaged' ].
	answer := [ TesseraAuthorityWire answerFrom: body ] on: TesseraFrameError do: [ :e | e return: nil ].
	(answer notNil and: [ answer first = #facts ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'the cached deployment facts do not read' ].
	^ answer at: 2
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> factsPath [
	"The file of a node's data directory that caches the deployment's facts."
	^ 'deployment'
]

{ #category : #configuration }
TesseraNodeMain class >> configurationFromFacts: someFacts index: anIndex root: aRootName classes: someNames [
	"The configuration of the deployment's anIndex-th home as every node builds it from the facts (TM5's slice 5i1): the first home's as configurationFromFacts:root:classes: builds it, a further home's from the facts' twelfth field, { home. oidRange. effectRange } (TesseraAuthority deploymentFactsOf:), with the deployment's timeline, group, manifest, credential and floor."
	| further |
	anIndex = 1 ifTrue: [ ^ self configurationFromFacts: someFacts root: aRootName classes: someNames ].
	(someFacts size > 11 and: [ anIndex - 1 <= (someFacts at: 12) size ]) ifFalse: [
		^ TesseraAuthorityRefused new signal: 'the deployment has no home ' , anIndex printString ].
	further := (someFacts at: 12) at: anIndex - 1.
	^ self inLineageOf: someFacts index: anIndex the: (TesseraHomeConfiguration
		home: further first
		timeline: (someFacts at: 2)
		group: (self groupNameFrom: someFacts)
		root: aRootName
		classes: someNames
		serials: (further at: 2)
		effects: (further at: 3)
		manifest: (TesseraSha384 digestOf: someFacts first)
		credential: (someFacts at: 6)
		floor: (someFacts at: 7))
]

{ #category : #configuration }
TesseraNodeMain class >> scale: aConfiguration by: someIntervalsOrNil [
	"aConfiguration under a gate run's scaled intervals { tickMicros. retireMicros. inclusionLagMicros }, and a fourth, when given, the certification interval in microseconds (Appendix A L3362's 6 hours scaled with T_retire; TM6's slice 6k), the count Appendix A's 1,024; aConfiguration as it is when none are given."
	| scaled |
	someIntervalsOrNil isNil ifTrue: [ ^ aConfiguration ].
	scaled := (aConfiguration withTicksOf: someIntervalsOrNil first rateBound: TesseraProfile timerRateBound)
		withRetirementAfter: (someIntervalsOrNil at: 2) inclusionLag: (someIntervalsOrNil at: 3).
	^ someIntervalsOrNil size >= 4
		ifTrue: [ scaled withCertificationEvery: (someIntervalsOrNil at: 4) count: TesseraProfile certificationCount ]
		ifFalse: [ scaled ]
]

{ #category : #configuration }
TesseraNodeMain class >> dispatch: aConfiguration quota: aByteCountOrNil [
	"aConfiguration dispatching its outbox to the non-production journal and recipient (#nonProduction, §6.4.5; TM6's slice 6k2), under an outbox quota of aByteCountOrNil bytes for the home and its group alike where that is given: a run's scaled value, which it reports (Appendix A, Outbox quota)."
	| dispatching |
	dispatching := aConfiguration withDispatchMode: #nonProduction.
	aByteCountOrNil isNil ifTrue: [ ^ dispatching ].
	^ dispatching withOutboxQuota: aByteCountOrNil group: aByteCountOrNil
]

{ #category : #configuration }
TesseraNodeMain class >> configurationFromFacts: someFacts index: anIndex root: aRootName classes: someNames trust: aTrust [
	"The configuration of the deployment's anIndex-th home (configurationFromFacts:index:root:classes:) on a machine that trusts what aTrust does: under its suite, with the public key of its credential's issuer (TM7's slice 7d)."
	^ (self configurationFromFacts: someFacts index: anIndex root: aRootName classes: someNames)
		withSuite: aTrust suite
		issuerKey: aTrust issuer publicKey
]

{ #category : #configuration }
TesseraNodeMain class >> holderFor: anId facts: someFacts suite: aSuite [
	"The lease holder of node anId's voter (TM4's slice 4f4): its machine ID the facts' anId-th voter, the group, serving epoch, credential and floor theirs, verifying under aSuite, its request IDs drawn from the process's wall clock at its start (4f's Q1)."
	^ TesseraLeaseHolder
		machine: ((someFacts at: 10) at: anId)
		group: (someFacts at: 8)
		servingEpoch: (someFacts at: 9)
		suite: aSuite
		credential: (someFacts at: 6)
		floor: (someFacts at: 7)
		bootNonce: SystemClock wallMillis
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> deploymentFactsAt: aPort machine: aMachineId role: aRole over: someConnections disk: aDisk homes: aCount [
	"The deployment's facts (TM4's slice 4f4) for a machine with someConnections: those cached in aDisk's file deployment (cachedFactsIn:standingFor:), else asked, in the role aRole, of the identity authority on the machine aMachineId, which listens on aPort, until it answers (askFactsAt:machine:role:over:), and then cached (keep:on:), so that a node starts again while the authority is down (§7.2 L2401). Cached facts that name fewer than the aCount homes that the node was told are older than a home that was added, and are asked for again. In a later recovery lineage they are cached only once the node's store has begun: until then the group may be given something else to begin from. Both are judged (facts:judgedBy:): a disk is no better witness than a channel. A cache that is damaged or does not read, and facts of another deployment, are refused (TesseraAuthorityRefused): the node does not start."
	| trust cached facts |
	trust := someConnections trust.
	cached := self cachedFactsIn: aDisk standingFor: trust.
	(cached notNil and: [ (self homesNamedIn: cached) >= aCount ]) ifTrue: [ ^ cached ].
	facts := self facts: (self askFactsAt: aPort machine: aMachineId role: aRole over: someConnections) judgedBy: trust.
	(self lineageOf: facts) = 1 ifTrue: [ self keep: facts on: aDisk ].
	^ facts
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> homesKeptIn: aDisk standingFor: aTrust [
	"How many homes the facts cached in aDisk name; 0 where there are none that stand. Those that do are not written anew at a start, which a full disk would end."
	^ (self cachedFactsIn: aDisk standingFor: aTrust) ifNil: [ 0 ] ifNotNil: [ :cached | self homesNamedIn: cached ]
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> homesNamedIn: someFacts [
	^ someFacts size > 11 ifTrue: [ 1 + (someFacts at: 12) size ] ifFalse: [ 1 ]
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> keep: someFacts on: aDisk [
	"Cache someFacts, the record written whole and synced, where aDisk does not hold the very same."
	| record size |
	record := TesseraFileStore recordOf: (TesseraAuthorityWire factsBytes: someFacts).
	size := aDisk sizeOf: self factsPath.
	(size = record size and: [ (aDisk read: self factsPath from: 0 count: size) = record ]) ifFalse: [ aDisk replace: self factsPath bytes: record ]
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> facts: someFacts judgedBy: aTrust [
	"someFacts, once they are of aTrust's deployment (TesseraAuthorityRefused otherwise) and the floor and the credential in them verify as the issuer's, the credential the identity authority's and standing (§6.5.5; TesseraTrustRefused otherwise). Their floor is met and the authority's credential held (takeAuthority:issuer:), and the floor and the newest credential of the authority that this machine then holds take their places: facts kept from before a rise go on naming the deployment."
	someFacts first = aTrust deployment ifFalse: [
		^ TesseraAuthorityRefused new signal: 'the facts are of deployment ' , someFacts first utf8Decoded printString , ', not of ' , aTrust deployment utf8Decoded printString ].
	(self lineageOf: someFacts) = aTrust lineage ifFalse: [
		^ TesseraTrustRefused new signal: 'the facts are of lineage ' , (self lineageOf: someFacts) printString , ', and this machine is provisioned for lineage ' , aTrust lineage printString ].
	aTrust meetFloor: (someFacts at: 7) issuer: aTrust issuer.
	[ aTrust takeAuthority: (someFacts at: 6) issuer: aTrust issuer ]
		on: TesseraTrustRefused
		do: [ :e | aTrust authorities isEmpty ifTrue: [ e pass ] ifFalse: [ e return: false ] ].
	^ ((someFacts copyFrom: 1 to: 5) , { aTrust authorities first signed. aTrust floor signed } , (someFacts copyFrom: 8 to: someFacts size)) asReadOnlyCopy
]

{ #category : #starting }
TesseraNodeMain class >> ask: aStep argument: anArgument at: aPort machine: aMachineId role: aRole over: someConnections [
	"What the identity authority answers to a step of a restoration that this machine takes before its node runs, asked every 200 ms until it answers. TesseraAuthorityRefused where it refuses it."
	[ true ] whileTrue: [ | client answer |
		client := TesseraAuthorityClient to: aMachineId port: aPort role: aRole over: someConnections.
		answer := client isNil ifTrue: [ nil ] ifFalse: [ [
			[ client step: aStep argument: anArgument key: ByteArray new within: TesseraAuthorityClient answerMillis ]
				on: NetError, TesseraFrameError
				do: [ :e | e return: nil ] ] ensure: [ client close ] ].
		answer notNil ifTrue: [ ^ answer ].
		SystemClock sleepMillis: 200 ]
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> askFactsAt: aPort machine: aMachineId role: aRole over: someConnections [
	"The deployment's facts, asked of the identity authority on the machine aMachineId, which listens on aPort, every 200 ms until it answers. TesseraTrustRefused where this machine refuses the authority, or itself."
	[ true ] whileTrue: [ | client facts |
		client := TesseraAuthorityClient to: aMachineId port: aPort role: aRole over: someConnections.
		facts := client isNil ifTrue: [ nil ] ifFalse: [ [ [ client facts ] on: NetError, TesseraFrameError do: [ :e | e return: nil ] ] ensure: [ client close ] ].
		facts notNil ifTrue: [ ^ facts ].
		SystemClock sleepMillis: 200 ]
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> cachedFactsIn: aDisk standingFor: aTrust [
	"The facts cached in aDisk, judged by aTrust; nil where there are none, or where they no longer stand, the authority's credential in them refused by the floor: they are asked for again."
	| cached |
	cached := self cachedFactsIn: aDisk.
	cached isNil ifTrue: [ ^ nil ].
	^ [ self facts: cached judgedBy: aTrust ] on: TesseraTrustRefused do: [ :e | e return: nil ]
]

{ #category : #'instance creation' }
TesseraNodeMain class >> node: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: aPort [
	"Node anId of the group whose nodes listen for their peers on somePorts and for callers on someClientPorts, by node id, under the identity authority's process on aPort, each a loopback port or, between machines, an address with its port, '192.0.2.7:7401' (TesseraConnections); not yet running (run), and to be told its homes."
	^ self new setNode: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: aPort
]

{ #category : #configuration }
TesseraNodeMain class >> replicaRoleOf: aTrust [
	"The role in which a node's machine speaks: the first replica's in the credential that aTrust holds; TesseraTrustRefused where it was certified for none."
	^ aTrust credential roles
		detect: [ :each | TesseraWireRoles isReplica: each ]
		ifNone: [ TesseraTrustRefused new signal: 'this machine is certified as no replica' ]
]

{ #category : #running }
TesseraNodeMain class >> serve: someServed group: aGroupNumber trust: someEnds suite: aSuite port: aPort evidence: aBoolean callers: aCount telling: aNameOrNil listening: aStorage [
	"A node's callers, in the Task that evaluates me, until the process ends (TesseraNodeServer): someServed holds { replica. facts } for each home, someEnds what the machine trusts and shows, now and later (TesseraSharedTrust ends); aCount channels with callers are open at a time at most. Under the name aNameOrNil, where it is not nil, each end of a caller's channel is a line, '<name>, callers: ended <machine> <why>' (tellsEvents:). aStorage's cell says 1 once I listen."
	| server shared connections |
	shared := TesseraSharedTrust task: someEnds suite: aSuite.
	connections := TesseraConnections
		trust: shared first
		pools: (TesseraChannelPools callers: aCount others: TesseraProfile otherChannelsBound).
	aNameOrNil isNil ifFalse: [
		connections reporter: [ :link :why |
			Transcript show: aNameOrNil , ', callers: ended ' , (link peerMachine ifNil: [ 'nobody' ] ifNotNil: [ :it | it utf8Decoded ]) , ' ' , why; cr ] ].
	server := TesseraNodeServer homes: someServed group: aGroupNumber connections: connections.
	server eachPass: (shared at: 2).
	server givesEvidence: aBoolean.
	server listenOn: aPort.
	aStorage at: 1 put: 1.
	^ TesseraNodeLoop run: { server }
]

{ #category : #running }
TesseraNodeMain class >> open: someServed [
	"Have each home opened, once a node leads: this node's replica of each is asked every 200 ms until it holds the home's root (TesseraHome openIfLeading). In a Task of its own, since a replica's turn waits for the group."
	someServed do: [ :each |
		[ (each first request: #openIfLeading) observation value isNil ] whileTrue: [ SystemClock sleepMillis: 200 ] ]
]

{ #category : #'what the node is told' }
TesseraNodeMain >> callerChannels: aCountOrNil [
	"A gate run's bound on the channels that callers have open at this node at a time, in place of the profile's (§6.5.4, 'Open channels'; Appendix A, which has a run report it: 'tessera node <n> channels with callers <aCount>' on the Transcript); nil for the profile's."
	callersBound := aCountOrNil
]

{ #category : #'what the node is told' }
TesseraNodeMain >> tellsEvents: aBoolean [
	"Whether each event of the node's loop goes on the Transcript as it happens (TesseraNodeLoop telling:), 'tessera node <n> at <milliseconds> ms: <event>': a leader or a follower, a lease, an end of a channel and why, another floor; and the end of a caller's channel. That its voter stopped, or that the authority refuses it leases because its log is on another storage, a node always says, once and with the reason (§2.1): it goes on running, and answers nobody. The end of a caller's channel reads 'tessera node <n>, callers: ended <machine> <why>'. For a harness's run; false unless told."
	tells := aBoolean
]

{ #category : #running }
TesseraNodeMain >> lineOf: anEvent [
	"An event of my loop as a line (tellsEvents:); it names a machine by its identity's bytes."
	| line |
	line := WriteStream on: String new.
	line nextPutAll: 'tessera node ' , id printString , ' at ' , anEvent first printString , ' ms:'.
	(anEvent copyFrom: 2 to: anEvent size) do: [ :each |
		line space.
		line nextPutAll: (each isSymbol
			ifTrue: [ each asString ]
			ifFalse: [ each class == ByteArray ifTrue: [ each utf8Decoded ] ifFalse: [ each isString ifTrue: [ each ] ifFalse: [ each printString ] ] ]) ].
	^ line contents
]

{ #category : #'what the node is told' }
TesseraNodeMain >> givesEvidence: aBoolean [
	"Whether the node's server gives a caller the group's committed log, for the checker of a harness's run (decision T27). It shows every caller's requests: false unless told."
	evidence := aBoolean
]

{ #category : #'what the node is told' }
TesseraNodeMain >> backsUpEvery: someSeconds keeping: aCount [
	"Have a backup of my group made every someSeconds, no more often than every ten minutes (TesseraBackupKeeper leastMillis), and registered with the identity authority, the last aCount of them kept under backups in the data directory (TM9's slice 9g2). Each is a file that the operator copies to another disk. Not told, a node makes none. That a backup was registered goes on the Transcript of a node that tells its events; why there is none does at every node."
	^ self backsUpEvery: someSeconds keeping: aCount testing: false
]

{ #category : #'what the node is told' }
TesseraNodeMain >> backsUpEvery: someSeconds keeping: aCount testing: aBoolean [
	"backsUpEvery:keeping:, and where aBoolean is true as often as a test wants."
	((someSeconds isKindOf: SmallInteger) and: [ someSeconds > 0 and: [ (aCount isKindOf: SmallInteger) and: [ aCount > 0 ] ] ])
		ifFalse: [ ^ self error: 'a backup is made every so many seconds, and one at least is kept' ].
	(aBoolean or: [ someSeconds * 1000 >= TesseraBackupKeeper leastMillis ])
		ifFalse: [ ^ self error: 'a backup is made every ' , (TesseraBackupKeeper leastMillis // 1000) printString , ' seconds at most' ].
	backups := { someSeconds * 1000. aCount } asReadOnlyCopy
]

{ #category : #'what the node is told' }
TesseraNodeMain >> beginningFrom: aPath [
	"The file in my data directory from which my group begins in its lineage: the backup, or the state recovered in its place, that the identity authority names (TesseraRestoredStore; TM9's slice 9g3). It is read at the first start alone; told later or in the first lineage, it changes nothing."
	origin := aPath
]

{ #category : #'what the node is told' }
TesseraNodeMain >> homes: someHomes [
	"The deployment's homes, in its order, a replica of each on this node: { rootName. classNames } each (TM5's slice 5i1; T52)."
	homes := someHomes asArray asReadOnlyCopy
]

{ #category : #'what the node is told' }
TesseraNodeMain >> journal: aMachineName port: aPort outboxQuota: aByteCountOrNil [
	"Each home's outbox is dispatched to the non-production journal's process on the machine aMachineName, listening on aPort (TM6's slice 6k2; TESSERA §6.4.5 L1789), under an outbox quota of aByteCountOrNil bytes for the home and its group alike where that is given (dispatch:quota:). Not told, the homes dispatch nothing, as in Phase 0a."
	journalMachine := aMachineName utf8Encoded.
	journalPort := aPort.
	outboxQuota := aByteCountOrNil
]

{ #category : #'what the node is told' }
TesseraNodeMain >> root: aRootName classes: someNames [
	"The deployment's one home (homes:)."
	self homes: { { aRootName. someNames } }
]

{ #category : #'what the node is told' }
TesseraNodeMain >> scaled: someIntervalsOrNil [
	"A gate run's scaled intervals { tickMicros. retireMicros. inclusionLagMicros }, and a fourth, when given, the interval of the leader's requests for certification (scale:by:; Appendix A: T_retire no less than 60 seconds, the others with it; reported by the run); nil for the profile's."
	intervals := someIntervalsOrNil
]

{ #category : #running }
TesseraNodeMain >> checkVoter: someFacts trust: aTrust [
	"Refuse to run where the deployment's id-th voter is not this machine, or the machine is certified for another group: a lease would be refused to it at every request, and its peers would end its channels."
	| voters |
	voters := someFacts at: 10.
	((id between: 1 and: voters size) and: [ (voters at: id) = aTrust machineId ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine, ' , aTrust machineId utf8Decoded , ', is not voter ' , id printString , ' of the deployment''s group' ].
	(aTrust credential hasRoleKind: 1 scope: (someFacts at: 8))
		ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine is certified as no replica of group ' , (someFacts at: 8) printString ]
]

{ #category : #running }
TesseraNodeMain >> configurationsFrom: someFacts trust: aTrust [
	"The configuration of each home that I was told, scaled and dispatching as I was told."
	^ ((1 to: homes size) collect: [ :index | | made scaled |
		made := self class configurationFromFacts: someFacts index: index root: (homes at: index) first classes: ((homes at: index) at: 2) trust: aTrust.
		scaled := self class scale: made by: intervals.
		journalPort isNil ifTrue: [ scaled ] ifFalse: [ self class dispatch: scaled quota: outboxQuota ] ]) asArray asReadOnlyCopy
]

{ #category : #running }
TesseraNodeMain >> run [
	"Run the node over the process's directories, under TS-1, until the process ends; answer how many passes its loop ran."
	^ self runOn: SystemData suite: TesseraSignedSuite new
]

{ #category : #starting }
TesseraNodeMain class >> storePathIn: aLineage [
	"The directory of the voter's store in a node's data directory: another in each recovery lineage, so that a machine which serves in the next one too keeps what its old voter left (§6.4.3, 'A record of what was kept')."
	^ 'raft' , (TesseraTrustSuite suffixOf: aLineage)
]

{ #category : #starting }
TesseraNodeMain class >> storeOf: anId homes: someHomes on: aDisk lineage: aLineage [
	"The voter's store, told its homes: on a node of one home too, whose loop is not given the home's ID. Else a base record of an earlier version would go on naming no homes, and one that is added later could not open (TesseraFileStore startOf:)."
	| store |
	store := TesseraFileStore node: anId disk: aDisk prefix: (self storePathIn: aLineage) segmentBytes: 8388608 quota: self quota.
	store homes: someHomes.
	^ store
]

{ #category : #running }
TesseraNodeMain >> runOn: aDisk suite: aSuite [
	"Run the node over aDisk under aSuite (my class comment)."
	| keeper trust connections facts configurations named base replicas served store loop shared told |
	SystemClock continuousMicros.
	TesseraChannelPools check: NetSocket descriptorLimit callers: callersBound.
	TesseraFileStore removeLeftoversIn: '' of: aDisk.
	keeper := TesseraCredentialKeeper startOn: aDisk suite: aSuite at: authorityPort staying: true telling: [ :why | Transcript show: 'tessera node ' , id printString , ': ' , why; cr ].
	trust := keeper trust.
	connections := keeper connections.
	facts := self class deploymentFactsAt: authorityPort machine: keeper store issuerMachine role: (self class replicaRoleOf: trust) over: connections disk: aDisk homes: homes size.
	self checkVoter: facts trust: trust.
	configurations := self configurationsFrom: facts trust: trust.
	TesseraStoredClasses checkClassesOf: configurations on: aDisk.
	named := homes size > 1.
	base := TesseraNodeAddress node: id inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife.
	replicas := (configurations collect: [ :each |
		{ named ifTrue: [ each home ] ifFalse: [ nil ].
		  TesseraHome spawnWith: each log: (named ifTrue: [ base forHome: each home ] ifFalse: [ base ]) } asReadOnlyCopy ]) asArray asReadOnlyCopy.
	served := ((1 to: configurations size) collect: [ :index |
		{ (replicas at: index) last. { (configurations at: index) timeline. (configurations at: index) home. nil } asReadOnlyCopy } asReadOnlyCopy ]) asArray asReadOnlyCopy.
	store := self class storeOf: id homes: (configurations collect: [ :each | each home ]) on: aDisk lineage: trust lineage.
	(TesseraRestoredStore store: store facts: facts trust: trust)
		beginFrom: (origin ifNotNil: [ :path | TesseraBackupFile on: aDisk at: path ])
		homes: configurations
		asking: [ :step :argument | self class ask: step argument: argument at: authorityPort machine: keeper store issuerMachine role: (self class replicaRoleOf: trust) over: connections ].
	(self class homesKeptIn: aDisk standingFor: trust) < homes size ifTrue: [ self class keep: facts on: aDisk ].
	loop := TesseraNodeLoop
		address: base
		peers: ((1 to: peerPorts size) reject: [ :each | each = id ])
		group: configurations first group
		store: store
		homes: replicas
		timing: TesseraNodeLoop defaultTiming.
	loop connections: connections machines: (facts at: 10) group: (facts at: 8).
	loop lease: (self class holderFor: id facts: facts suite: aSuite) authority: keeper store issuerMachine port: authorityPort.
	loop keeper: keeper.
	trust lineage = 1 ifFalse: [ loop showing: store storageId ].
	loop firstRanges: (configurations collect: [ :each | { each home. each lowSerial. each highSerial } ]).
	journalPort isNil ifFalse: [ loop journal: journalMachine port: journalPort ].
	loop listenOn: (peerPorts at: id).
	loop peerPorts: peerPorts.
	shared := TesseraSharedTrust of: trust.
	loop sharing: shared.
	told := Set new.
	loop telling: [ :event | (tells or: [ (#(#stopped #otherStorage) includes: (event at: 2)) and: [ (told includes: (event at: 2)) not ] ]) ifTrue: [
		told add: (event at: 2).
		Transcript show: (self lineOf: event); cr ] ].
	self startServing: served group: (facts at: 8) trust: shared suite: aSuite.
	backups isNil ifFalse: [ self startKeepingOn: aDisk asking: base of: { facts first. facts at: 2. facts at: 8. trust lineage. aSuite suiteNumber } homes: configurations ].
	Transcript show: 'tessera node ' , id printString , ' ready'; cr.
	^ TesseraNodeLoop run: { loop }
]

{ #category : #initialization }
TesseraNodeMain >> setNode: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: aPort [
	id := anId.
	peerPorts := somePorts asArray.
	clientPorts := someClientPorts asArray.
	authorityPort := aPort.
	homes := #().
	evidence := false.
	callersBound := nil.
	tells := false.
	backups := nil.
	origin := nil
]

{ #category : #running }
TesseraNodeMain class >> keepBackupsOn: aDisk asking: anAddress of: someFacts homes: someConfigurations every: someMillis keeping: aCount telling: aBoolean [
	"In the Task that evaluates me, until the node's loop is gone."
	^ TesseraBackupKeeper
		run: anAddress newPort
		from: (TesseraBackupKeeper begin: (TesseraBackupKeeper lookMillis min: someMillis))
		rounds: [ :state | Task execute: [ self roundOn: aDisk asking: anAddress of: someFacts homes: someConfigurations every: someMillis keeping: aCount telling: aBoolean from: state ] ]
		telling: [ :event | self tellBackup: event of: anAddress node all: aBoolean ]
]

{ #category : #running }
TesseraNodeMain class >> roundOn: aDisk asking: anAddress of: someFacts homes: someConfigurations every: someMillis keeping: aCount telling: aBoolean from: aState [
	| keeper |
	keeper := TesseraBackupKeeper disk: aDisk port: anAddress newPort node: anAddress node of: someFacts homes: someConfigurations.
	keeper every: someMillis keeping: aCount telling: [ :event | self tellBackup: event of: anAddress node all: aBoolean ].
	keeper state: aState; step.
	^ keeper state
]

{ #category : #running }
TesseraNodeMain class >> tellBackup: anEvent of: aNode all: aBoolean [
	"Why there is no backup goes on the Transcript of every node; that one was registered, where the node tells its events."
	| name |
	name := 'tessera node ' , aNode printString.
	anEvent first == #noBackup ifTrue: [ ^ Transcript show: name , ': no backup: ' , anEvent last; cr ].
	aBoolean ifTrue: [ Transcript show: name , ': the backup ' , anEvent last , ' is registered'; cr ]
]

{ #category : #running }
TesseraNodeMain >> startKeepingOn: aDisk asking: anAddress of: someFacts homes: someConfigurations [
	"The Task that makes the node's backups (backsUpEvery:keeping:). It is not watched as the one that serves callers is: a node without backups serves its group as before."
	| main facts millis count telling |
	main := self class.
	facts := someFacts asReadOnlyCopy.
	millis := backups first.
	count := backups last.
	telling := tells.
	^ Task execute: [ main keepBackupsOn: aDisk asking: anAddress of: facts homes: someConfigurations every: millis keeping: count telling: telling ]
]

{ #category : #running }
TesseraNodeMain >> startServing: someServed group: aGroupNumber trust: aSharedTrust suite: aSuite [
	"Start the Task that serves the callers and the one that has the homes opened, and wait until the first listens; where it fails instead, so do I, and where one fails later, so does the loop's pass (TesseraSharedTrust watch:). The Tasks capture values alone."
	| main port gives bound listening task someEnds name |
	someEnds := aSharedTrust ends.
	main := self class.
	port := clientPorts at: id.
	gives := evidence.
	name := tells ifTrue: [ 'tessera node ' , id printString ] ifFalse: [ nil ].
	bound := callersBound ifNil: [ TesseraChannelPools callersWithin: NetSocket descriptorLimit ].
	callersBound isNil
		ifTrue: [ (TesseraChannelPools shortageWithin: NetSocket descriptorLimit) ifNotNil: [ :words | Transcript show: 'tessera node ' , id printString , ' ' , words; cr ] ]
		ifFalse: [ Transcript show: 'tessera node ' , id printString , ' channels with callers ' , bound printString; cr ].
	listening := SharedStorage size: 1 initial: 0.
	task := Task execute: [ main serve: someServed group: aGroupNumber trust: someEnds suite: aSuite port: port evidence: gives callers: bound telling: name listening: listening ].
	[ (listening at: 1) = 0 ] whileTrue: [
		task observation isPending ifFalse: [ ^ task value ].
		SystemClock sleepMillis: 5 ].
	aSharedTrust watch: task; watch: (Task execute: [ main open: someServed ])
]
