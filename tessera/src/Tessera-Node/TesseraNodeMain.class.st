"I start one TESSERA node in a process of its own (the TESSERA session's TM3 design, slice 3c), class side only: manytalk run --project tessera --kernel corpus --build-dir <node>/build --data-dir <node>/data --no-step-limit --connect <the other nodes' peer ports>… --eval 'TesseraNodeMain runNode: 1 peerPorts: #(7401 7402 7403) clientPorts: #(7411 7412 7413) deployment: ''tessera-tm3'' root: #TesseraStock classes: #(#TesseraStock)'. runNode:… builds the home's configuration as every node of the deployment builds it (configurationFrom:…: Phase 0's authority is deterministic, so that a fresh one over the same deployment issues the same home ID, reservations, credential and floor in every process), spawns the home's replica, starts its loop (TesseraNodeLoop) over a file store in the process's data directory (SystemData, hood item H5) listening on its peer port, and serves its callers on its client port in a Task of its own (serve:…): the home is opened by whichever node leads first (TesseraHome openIfLeading, asked every 200 ms until this node's replica holds the root), then callers are served one connection after the other (TesseraNodeServer). It writes 'tessera node <n> ready' on the Transcript once its loop listens, and runs until the process ends. Sessions come from each process's own copy of the authority, so a caller asks one node for its sessions (Phase 0's single authority, §6.4)."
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

{ #category : #running }
TesseraNodeMain class >> runNode: anId peerPorts: somePorts clientPorts: someClientPorts deployment: aName root: aRootName classes: someNames [
	"Run node anId of the group whose nodes listen for their peers on somePorts and for callers on someClientPorts, by node id, until the process ends; answer how many passes its loop ran."
	| deployment authority configuration address home loop facts clientPort runner |
	deployment := aName utf8Encoded.
	authority := self newAuthority: deployment.
	configuration := self configurationFrom: authority deployment: deployment root: aRootName classes: someNames.
	address := TesseraNodeAddress node: anId inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife.
	home := TesseraHome spawnWith: configuration log: address.
	loop := TesseraNodeLoop
		address: address
		peers: ((1 to: somePorts size) reject: [ :each | each = anId ])
		group: configuration group
		store: (TesseraFileStore node: anId disk: SystemData quota: self quota)
		home: home
		timing: TesseraNodeLoop defaultTiming.
	loop listenOn: (somePorts at: anId).
	loop peerPorts: somePorts.
	facts := { configuration timeline. configuration home. nil } asReadOnlyCopy.
	clientPort := someClientPorts at: anId.
	runner := self.
	Task execute: [ runner serve: home authority: authority facts: facts port: clientPort ].
	Transcript show: 'tessera node ' , anId printString , ' ready'; cr.
	^ TesseraNodeLoop run: { loop }
]

{ #category : #running }
TesseraNodeMain class >> serve: aHome authority: anAuthority facts: someFacts port: aPort [
	"A node's callers, in a Task of their own: the home opened once a node leads (this node's replica asked every 200 ms until it holds the root), then callers served one connection after the other until the process ends."
	| server |
	server := TesseraNodeServer home: aHome authority: anAuthority facts: someFacts port: aPort.
	[ (aHome request: #openIfLeading) observation value isNil ] whileTrue: [ SystemClock sleepMillis: 200 ].
	server serveUntilStopped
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
	"The deployment's facts (TM4's slice 4f4): those cached in aDisk's file deployment when it holds them, else asked of the identity authority's process on aPort until it answers (askFactsAt:) and then cached, the record written whole and synced, so that a node starts again while the authority is down (§7.2 L2385). A cache that is damaged or does not read, and facts of another deployment than someBytes, are refused (TesseraAuthorityRefused): the node does not start."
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
	"Run node anId of the group whose nodes listen for their peers on somePorts and for callers on someClientPorts, by node id, under the identity authority's process on anAuthorityPort (TM4's slice 4f4), until the process ends; answer how many passes its loop ran. The home's configuration and the voter's lease holder are built from the deployment's facts (deploymentFactsAt:deployment:disk:, cached in the data directory); the loop holds the voter's lease from the authority (TesseraNodeLoop lease:authorityPort:); callers' sessions are relayed to the authority. A process where the continuous clock fails (H13) does not start."
	| deployment facts configuration address home loop serverFacts clientPort runner |
	SystemClock continuousMicros.
	deployment := aName utf8Encoded.
	facts := self deploymentFactsAt: anAuthorityPort deployment: deployment disk: SystemData.
	configuration := self configurationFromFacts: facts root: aRootName classes: someNames.
	address := TesseraNodeAddress node: anId inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife.
	home := TesseraHome spawnWith: configuration log: address.
	loop := TesseraNodeLoop
		address: address
		peers: ((1 to: somePorts size) reject: [ :each | each = anId ])
		group: configuration group
		store: (TesseraFileStore node: anId disk: SystemData quota: self quota)
		home: home
		timing: TesseraNodeLoop defaultTiming.
	loop lease: (self holderFor: anId facts: facts) authorityPort: anAuthorityPort.
	loop listenOn: (somePorts at: anId).
	loop peerPorts: somePorts.
	serverFacts := { configuration timeline. configuration home. nil } asReadOnlyCopy.
	clientPort := someClientPorts at: anId.
	runner := self.
	Task execute: [ runner serve: home authorityPort: anAuthorityPort facts: serverFacts port: clientPort ].
	Transcript show: 'tessera node ' , anId printString , ' ready'; cr.
	^ TesseraNodeLoop run: { loop }
]

{ #category : #running }
TesseraNodeMain class >> serve: aHome authorityPort: anAuthorityPort facts: someFacts port: aPort [
	"A node's callers, in a Task of their own, as serve:authority:facts:port: serves them, their sessions relayed to the identity authority's process on anAuthorityPort."
	| server |
	server := TesseraNodeServer home: aHome authorityPort: anAuthorityPort facts: someFacts port: aPort.
	[ (aHome request: #openIfLeading) observation value isNil ] whileTrue: [ SystemClock sleepMillis: 200 ].
	server serveUntilStopped
]
