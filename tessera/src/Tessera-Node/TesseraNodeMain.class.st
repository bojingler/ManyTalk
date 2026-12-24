"I start one TESSERA node in a process of its own (the TESSERA session's TM3 design, slice 3c; under the identity authority's process since TM4's slice 4f4), class side only: manytalk run --project tessera --kernel corpus --build-dir <node>/build --data-dir <node>/data --no-step-limit --connect <the other nodes' peer ports>… --connect <the authority's port> --eval 'TesseraNodeMain runNode: 1 peerPorts: #(7401 7402 7403) clientPorts: #(7411 7412 7413) authorityPort: 7400 deployment: ''tessera-tm3'' root: #TesseraStock classes: #(#TesseraStock)', the authority started first (TesseraAuthorityMain). runNode:… asks the authority's process for the deployment's facts until it answers, or reads them from the copy it cached in its data directory, so that it starts again while the authority is down (deploymentFactsAt:deployment:disk:; §7.2 L2386), and refuses to start on a cache that is damaged or of another deployment, or where the continuous clock fails (hood item H13). From the facts it builds the home's configuration (configurationFromFacts:root:classes:, the configuration configurationFrom:… builds from a fresh authority of its own: Phase 0's authority is deterministic, and a caller's history header relies on it, TesseraNodeCaller) and its voter's lease holder (holderFor:facts:), spawns the home's replica, starts its loop (TesseraNodeLoop) over a file store in the process's data directory (SystemData, hood item H5), listening on its peer port and holding its voter's lease from the authority (lease:authorityPort:), and serves its callers on its client port in a Task of its own (serve:authorityPort:facts:port:): the home is opened by whichever node leads first (TesseraHome openIfLeading, asked every 200 ms until this node's replica holds the root), then callers are served one connection after the other (TesseraNodeServer), their sessions relayed to the authority (Phase 0's single authority, §6.4.1). It writes 'tessera node <n> ready' on the Transcript once its loop listens, and runs until the process ends."
Class {
	#name : #TesseraNodeMain,
	#superclass : #IdentityObject,
	#category : 'Tessera-Node'
}

{ #category : #configuration }
TesseraNodeMain class >> configurationFrom: anAuthority deployment: someBytes root: aRootName classes: someNames [
	"The home's configuration as every node of the deployment builds it from a fresh authority: its first home, the home's first reservations, the authority's credential and floor, the deployment's bytes as the manifest's source and, with 'group ', as the group."
	| homeId |
	homeId := (anAuthority request: #createHome) observation value.
	^ TesseraHomeConfiguration
		home: homeId
		timeline: 1
		group: 'group ' utf8Encoded , someBytes
		root: aRootName
		classes: someNames
		serials: (anAuthority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value
		effects: (anAuthority request: #reserveEffectIdsFor:incarnation: with: homeId with: 1) observation value
		manifest: (TesseraSha384 digestOf: someBytes)
		credential: (anAuthority request: #credentialBytes) observation value
		floor: (anAuthority request: #floorBytes) observation value
]

{ #category : #configuration }
TesseraNodeMain class >> newAuthority: someBytes [
	"Phase 0's identity authority for the deployment someBytes."
	^ (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: someBytes ])) reference
]

{ #category : #bounds }
TesseraNodeMain class >> quota [
	"The bytes of payload a node's store keeps: 64 MiB."
	^ 64 * 1024 * 1024
]

{ #category : #configuration }
TesseraNodeMain class >> configurationFromFacts: someFacts root: aRootName classes: someNames [
	"The home's configuration as every node of the deployment builds it from the facts the identity authority's process answers (TM4's slice 4f4; TesseraAuthority factsOfHome:): its home and timeline, its first reservations, the authority's credential and floor, the deployment's bytes as the manifest's source and, with 'group ', as the group — what configurationFrom:… builds from a fresh authority of its own."
	^ TesseraHomeConfiguration
		home: (someFacts at: 3)
		timeline: (someFacts at: 2)
		group: 'group ' utf8Encoded , someFacts first
		root: aRootName
		classes: someNames
		serials: (someFacts at: 4)
		effects: (someFacts at: 5)
		manifest: (TesseraSha384 digestOf: someFacts first)
		credential: (someFacts at: 6)
		floor: (someFacts at: 7)
]

{ #category : #configuration }
TesseraNodeMain class >> holderFor: anId facts: someFacts [
	"The lease holder of node anId's voter (TM4's slice 4f4): its machine ID the facts' anId-th voter, the group, serving epoch, credential and floor theirs, verifying with TS-0's open suite, its request IDs drawn from the process's wall clock at its start (4f's Q1)."
	^ TesseraLeaseHolder
		machine: ((someFacts at: 10) at: anId)
		group: (someFacts at: 8)
		servingEpoch: (someFacts at: 9)
		suite: TesseraOpenSuite open
		credential: (someFacts at: 6)
		floor: (someFacts at: 7)
		bootNonce: SystemClock wallMillis
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> deploymentFactsAt: aPort deployment: someBytes disk: aDisk [
	"The deployment's facts (TM4's slice 4f4): those cached in aDisk's file deployment when it holds them, else asked of the identity authority's process on aPort until it answers (askFactsAt:) and then cached, the record written whole and synced, so that a node starts again while the authority is down (§7.2 L2386). A cache that is damaged or does not read, and facts of another deployment than someBytes, are refused (TesseraAuthorityRefused): the node does not start."
	| cached facts |
	cached := self cachedFactsIn: aDisk.
	cached notNil ifTrue: [ ^ self facts: cached ofDeployment: someBytes ].
	facts := self facts: (self askFactsAt: aPort) ofDeployment: someBytes.
	aDisk replace: self factsPath bytes: (TesseraFileStore recordOf: (TesseraAuthorityWire factsBytes: facts)).
	^ facts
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
TesseraNodeMain class >> facts: someFacts ofDeployment: someBytes [
	"someFacts when they are the deployment someBytes's, refused otherwise."
	someFacts first = someBytes ifFalse: [ ^ TesseraAuthorityRefused new signal: 'the facts are of deployment ' , someFacts first utf8Decoded printString , ', not of ' , someBytes utf8Decoded printString ].
	^ someFacts
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> askFactsAt: aPort [
	"The deployment's facts, asked of the identity authority's process on aPort every 200 ms until it answers."
	[ true ] whileTrue: [ | client facts |
		client := TesseraAuthorityClient connectToPort: aPort.
		facts := client isNil ifTrue: [ nil ] ifFalse: [ [ [ client facts ] on: NetError, TesseraFrameError do: [ :e | e return: nil ] ] ensure: [ client close ] ].
		facts notNil ifTrue: [ ^ facts ].
		SystemClock sleepMillis: 200 ]
]

{ #category : #'deployment facts' }
TesseraNodeMain class >> factsPath [
	"The file of a node's data directory that caches the deployment's facts."
	^ 'deployment'
]

{ #category : #running }
TesseraNodeMain class >> runNode: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: anAuthorityPort deployment: aName root: aRootName classes: someNames [
	"Run node anId of the group whose nodes listen for their peers on somePorts and for callers on someClientPorts, by node id, under the identity authority's process on anAuthorityPort (TM4's slice 4f4), until the process ends, with the profile's intervals; answer how many passes its loop ran (runNode:…scaled:)."
	^ self runNode: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: anAuthorityPort deployment: aName root: aRootName classes: someNames scaled: nil
]

{ #category : #running }
TesseraNodeMain class >> serve: aHome authorityPort: anAuthorityPort facts: someFacts port: aPort [
	"A node's callers for its one home aHome (serveHomes:authorityPort:port:)."
	^ self serveHomes: { { aHome. someFacts } } authorityPort: anAuthorityPort port: aPort
]

{ #category : #running }
TesseraNodeMain class >> runNode: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: anAuthorityPort deployment: aName root: aRootName classes: someNames scaled: someIntervalsOrNil [
	"Run node anId as runNode:…classes: does; someIntervalsOrNil, when given, are a gate run's scaled intervals { tickMicros. retireMicros. inclusionLagMicros } (Appendix A: T_retire no less than 60 seconds, the tick interval with it; reported by the run), so that a completion retires within the run (TM4's slice 4g). The home's configuration and the voter's lease holder are built from the deployment's facts (deploymentFactsAt:deployment:disk:, cached in the data directory); the loop holds the voter's lease from the authority (TesseraNodeLoop lease:authorityPort:); callers' sessions are relayed to the authority. A process where the continuous clock fails (H13) does not start. A deployment of one home: runNode:…homes:scaled: with it alone."
	^ self runNode: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: anAuthorityPort deployment: aName homes: { { aRootName. someNames } } scaled: someIntervalsOrNil
]

{ #category : #configuration }
TesseraNodeMain class >> configurationFromFacts: someFacts index: anIndex root: aRootName classes: someNames [
	"The configuration of the deployment's anIndex-th home as every node builds it from the facts (TM5's slice 5i1): the first home's as configurationFromFacts:root:classes: builds it, a further home's from the facts' twelfth field, { home. oidRange. effectRange } (TesseraAuthority deploymentFactsOf:), with the deployment's timeline, group, manifest, credential and floor."
	| further |
	anIndex = 1 ifTrue: [ ^ self configurationFromFacts: someFacts root: aRootName classes: someNames ].
	(someFacts size > 11 and: [ anIndex - 1 <= (someFacts at: 12) size ]) ifFalse: [
		^ TesseraAuthorityRefused new signal: 'the deployment has no home ' , anIndex printString ].
	further := (someFacts at: 12) at: anIndex - 1.
	^ TesseraHomeConfiguration
		home: further first
		timeline: (someFacts at: 2)
		group: 'group ' utf8Encoded , someFacts first
		root: aRootName
		classes: someNames
		serials: (further at: 2)
		effects: (further at: 3)
		manifest: (TesseraSha384 digestOf: someFacts first)
		credential: (someFacts at: 6)
		floor: (someFacts at: 7)
]

{ #category : #running }
TesseraNodeMain class >> runNode: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: anAuthorityPort deployment: aName homes: someHomes scaled: someIntervalsOrNil [
	"Run node anId as runNode:…classes:scaled: does, with a replica of each of the deployment's homes in someHomes, { rootName. classNames } each in the order of the deployment's homes (TM5's slice 5i1; T52): each home's configuration built from the deployment's facts (configurationFromFacts:index:root:classes:), its replica reaching the one loop through an address that names its home, the loop holding them all (TesseraNodeLoop address:peers:group:store:homes:timing:), and one server answering callers for each home, a delivery going to the home it names (serveHomes:authorityPort:port:). A deployment of one home runs as before, its address and its loop naming no home. someIntervalsOrNil, when given, are a gate run's scaled intervals { tickMicros. retireMicros. inclusionLagMicros }, and a fourth, when given, the interval of the leader's requests for certification (certificationMicros; Appendix A L3329's 6 hours scaled with T_retire; TM6's slice 6k). The server's task captures only values: the replicas' references with each home's facts, read-only. The loop holds the node's machine credential as a replica of the group (machineCredentialFrom:node:), under which the node's replicas answer each other's stagings (TM5's slice 5i2), and the records of the homes' first reservations of OIDs, from the same facts, by which they route a declared OID before they look it up (TesseraNodeLoop firstRanges:; TESSERA v1.6, slice 5m). The homes dispatch nothing (runNode:…journalPort:outboxQuota: with neither)."
	^ self runNode: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: anAuthorityPort deployment: aName homes: someHomes scaled: someIntervalsOrNil journalPort: nil outboxQuota: nil
]

{ #category : #running }
TesseraNodeMain class >> serveHomes: someServed authorityPort: anAuthorityPort port: aPort [
	"A node's callers, in a Task of their own: each home opened once a node leads (this node's replica of each asked every 200 ms until it holds the home's root), then callers served one connection after the other until the process ends, a delivery going to the home it names (TesseraNodeServer homes:authorityPort:port:; TM5's slice 5i1), their sessions relayed to the identity authority's process on anAuthorityPort. someServed holds { replica. facts } for each home."
	| server |
	server := TesseraNodeServer homes: someServed authorityPort: anAuthorityPort port: aPort.
	someServed do: [ :each |
		[ (each first request: #openIfLeading) observation value isNil ] whileTrue: [ SystemClock sleepMillis: 200 ] ].
	server serveUntilStopped
]

{ #category : #running }
TesseraNodeMain class >> machineCredentialFrom: someFacts node: anId [
	"The signed machine credential of node anId as a replica of the deployment's group (machineCredentialFromIssuer:machine:group:; TM5's slice 5i2): issued under the authority's credential the facts carry, for the machine the facts name anId-th, in the role of a replica of the facts' group."
	^ self machineCredentialFromIssuer: (someFacts at: 6) machine: ((someFacts at: 10) at: anId) group: (someFacts at: 8)
]

{ #category : #running }
TesseraNodeMain class >> machineCredentialFromIssuer: someCredentialBytes machine: aMachineId group: aGroupNumber [
	"The signed machine credential of machine aMachineId (bytes) as a replica of group aGroupNumber (edition 16 R9.3, MCRED; TM5's slice 5i2), under which a node's replicas sign what they supply and answer to a stager (TesseraNodeLoop supplierCredential:group:): issued as the identity authority whose signed credential someCredentialBytes is would issue it, in Phase 0 by TS-0's open suite, which signs nothing — of the authority's suite, deployment, lineage and epoch, in the role [1, group] (TesseraTrustRecords replicaOfGroup:) —, as a simulated world issues its machines' (TesseraWorld supplierCredentialOf:home:). A node holds no issuer's key: from TM7's slice 7e on the credential comes from the issuer."
	| issuer |
	issuer := TesseraCredential fromSigned: someCredentialBytes.
	^ TesseraOpenSuite open
		signRecord: (TesseraTrustRecords
			machineCredentialSuite: issuer suiteNumber
			deployment: issuer deployment
			lineage: issuer lineage
			epoch: issuer epoch
			machine: aMachineId
			roles: { TesseraTrustRecords replicaOfGroup: aGroupNumber }
			publicKey: ('TS-0 ' , aMachineId utf8Decoded) utf8Encoded)
		key: TesseraTrustSuite issuerKeyName
]

{ #category : #configuration }
TesseraNodeMain class >> scale: aConfiguration by: someIntervalsOrNil [
	"aConfiguration under a gate run's scaled intervals { tickMicros. retireMicros. inclusionLagMicros }, and a fourth, when given, the certification interval in microseconds (TM6's slice 6k), the count Appendix A's 1,024; aConfiguration as it is when none are given."
	| scaled |
	someIntervalsOrNil isNil ifTrue: [ ^ aConfiguration ].
	scaled := (aConfiguration withTicksOf: someIntervalsOrNil first rateBound: TesseraProfile timerRateBound)
		withRetirementAfter: (someIntervalsOrNil at: 2) inclusionLag: (someIntervalsOrNil at: 3).
	^ someIntervalsOrNil size >= 4
		ifTrue: [ scaled withCertificationEvery: (someIntervalsOrNil at: 4) count: TesseraProfile certificationCount ]
		ifFalse: [ scaled ]
]

{ #category : #running }
TesseraNodeMain class >> runNode: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: anAuthorityPort deployment: aName homes: someHomes scaled: someIntervalsOrNil journalPort: aJournalPortOrNil outboxQuota: aByteCountOrNil [
	"Run node anId as runNode:…homes:scaled: does; where aJournalPortOrNil is given, each home's outbox is dispatched to the non-production journal's process on that loopback port (TM6's slice 6k2; TESSERA §6.4.5 L1778), under an outbox quota of aByteCountOrNil bytes for the home and its group alike where that is given (dispatch:quota:), the loop carrying the homes' calls there (TesseraNodeLoop journalPort:). Without one the homes dispatch nothing, as in Phase 0a."
	| deployment facts named base configurations replicas served loop clientPort runner |
	SystemClock continuousMicros.
	deployment := aName utf8Encoded.
	facts := self deploymentFactsAt: anAuthorityPort deployment: deployment disk: SystemData.
	configurations := ((1 to: someHomes size) collect: [ :index | | made scaled |
		made := self configurationFromFacts: facts index: index root: (someHomes at: index) first classes: ((someHomes at: index) at: 2).
		scaled := self scale: made by: someIntervalsOrNil.
		aJournalPortOrNil isNil ifTrue: [ scaled ] ifFalse: [ self dispatch: scaled quota: aByteCountOrNil ] ]) asArray asReadOnlyCopy.
	named := someHomes size > 1.
	base := TesseraNodeAddress node: anId inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife.
	replicas := (configurations collect: [ :each |
		{ named ifTrue: [ each home ] ifFalse: [ nil ].
		  TesseraHome spawnWith: each log: (named ifTrue: [ base forHome: each home ] ifFalse: [ base ]) } asReadOnlyCopy ]) asArray asReadOnlyCopy.
	served := ((1 to: configurations size) collect: [ :index |
		{ (replicas at: index) last. { (configurations at: index) timeline. (configurations at: index) home. nil } asReadOnlyCopy } asReadOnlyCopy ]) asArray asReadOnlyCopy.
	loop := TesseraNodeLoop
		address: base
		peers: ((1 to: somePorts size) reject: [ :each | each = anId ])
		group: configurations first group
		store: (TesseraFileStore node: anId disk: SystemData quota: self quota)
		homes: replicas
		timing: TesseraNodeLoop defaultTiming.
	loop lease: (self holderFor: anId facts: facts) authorityPort: anAuthorityPort.
	loop supplierCredential: (self machineCredentialFrom: facts node: anId) group: (facts at: 8).
	loop firstRanges: (configurations collect: [ :each | { each home. each lowSerial. each highSerial } ]).
	aJournalPortOrNil isNil ifFalse: [ loop journalPort: aJournalPortOrNil ].
	loop listenOn: (somePorts at: anId).
	loop peerPorts: somePorts.
	clientPort := someClientPorts at: anId.
	runner := self.
	Task execute: [ runner serveHomes: served authorityPort: anAuthorityPort port: clientPort ].
	Transcript show: 'tessera node ' , anId printString , ' ready'; cr.
	^ TesseraNodeLoop run: { loop }
]

{ #category : #running }
TesseraNodeMain class >> runNode: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: anAuthorityPort deployment: aName root: aRootName classes: someNames scaled: someIntervalsOrNil journalPort: aJournalPortOrNil outboxQuota: aByteCountOrNil [
	"Run node anId as runNode:…classes:scaled: does, its home's outbox dispatched to the non-production journal's process on the loopback port aJournalPortOrNil under the outbox quota aByteCountOrNil (runNode:…homes:scaled:journalPort:outboxQuota:; TM6's slice 6k2)."
	^ self runNode: anId peerPorts: somePorts clientPorts: someClientPorts authorityPort: anAuthorityPort deployment: aName homes: { { aRootName. someNames } } scaled: someIntervalsOrNil journalPort: aJournalPortOrNil outboxQuota: aByteCountOrNil
]

{ #category : #configuration }
TesseraNodeMain class >> dispatch: aConfiguration quota: aByteCountOrNil [
	"aConfiguration dispatching its outbox to the non-production journal and recipient (#nonProduction, §6.4.5; TM6's slice 6k2), under an outbox quota of aByteCountOrNil bytes for the home and its group alike where that is given: a run's scaled value, which it reports (Appendix A, Outbox quota)."
	| dispatching |
	dispatching := aConfiguration withDispatchMode: #nonProduction.
	aByteCountOrNil isNil ifTrue: [ ^ dispatching ].
	^ dispatching withOutboxQuota: aByteCountOrNil group: aByteCountOrNil
]
