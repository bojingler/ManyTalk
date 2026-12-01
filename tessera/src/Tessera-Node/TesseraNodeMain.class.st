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
