"I start TESSERA's identity authority in a process of its own (TM4's slice 4f4; Phase 0's single authority, §6.4.1), class side only: manytalk run --project tessera --kernel corpus --build-dir <authority>/build --data-dir <authority>/data --no-step-limit --eval 'TesseraAuthorityMain runAuthority: 7400 deployment: ''tessera-tm3'' voters: 3 leaseMillis: 20000'. authorityOn:deployment:voters:leaseMillis: makes the authority over its journal in a disk's directory authority (TesseraAuthorityJournal over a TesseraFileStore): at its first start the genesis of the deployment, whose one group's voters are node-1 to node-<voters> and whose leases last leaseMillis (a gate run's scaled lease, T39); after a restart its state as the journal rebuilds it, the genesis's values taken over. Then the deployment's home, home 1, and its first reservations, each made only while missing (TesseraAuthority ensureGenesisHome), so that a process killed in the middle of its genesis completes it when it starts again. runAuthority:… does this over the process's data directory (SystemData, hood item H5), refuses to start where the continuous clock fails (hood item H13: the authority's clock goes on by it), listens on its port, writes 'tessera authority lease <L> ms, margin <M> ms, guard <G> ms' and then 'tessera authority ready' on the Transcript, and runs its loop (TesseraAuthorityLoop) until the process ends."
Class {
	#name : #TesseraAuthorityMain,
	#superclass : #IdentityObject,
	#category : 'Tessera-Node'
}

{ #category : #configuration }
TesseraAuthorityMain class >> authorityOn: aDisk deployment: someBytes voters: aCount leaseMillis: aMillis [
	"The authority of the deployment someBytes over its journal in aDisk's directory authority, with the deployment's home and its first reservations (authorityOn:deployment:voters:leaseMillis:homes: with one home)."
	^ self authorityOn: aDisk deployment: someBytes voters: aCount leaseMillis: aMillis homes: 1
]

{ #category : #running }
TesseraAuthorityMain class >> runAuthority: aPort deployment: aName voters: aCount leaseMillis: aMillis [
	"Run the authority of the deployment aName, of one home, on the loopback port aPort until the process ends (runAuthority:deployment:voters:leaseMillis:homes:); answer how many passes its loop ran."
	^ self runAuthority: aPort deployment: aName voters: aCount leaseMillis: aMillis homes: 1
]

{ #category : #configuration }
TesseraAuthorityMain class >> authorityOn: aDisk deployment: someBytes voters: aCount leaseMillis: aMillis homes: aHomeCount [
	"The authority of the deployment someBytes over its journal in aDisk's directory authority, with the deployment's aHomeCount homes, all of its one group, and the first reservations of each (TesseraAuthority ensureGenesisHomes:; TM5's slice 5i1)."
	| authority |
	authority := TesseraAuthority new
		setDeployment: someBytes
		machines: (TesseraAuthority machinesOf: aCount)
		lease: aMillis * 1000
		journal: (self journalOn: aDisk).
	authority ensureGenesisHomes: aHomeCount.
	^ authority
]

{ #category : #running }
TesseraAuthorityMain class >> runAuthority: aPort deployment: aName voters: aCount leaseMillis: aMillis homes: aHomeCount [
	"Run the authority of the deployment aName, with its aHomeCount homes in one group (TM5's slice 5i1), on the loopback port aPort until the process ends; answer how many passes its loop ran."
	| authority loop lease |
	SystemClock continuousMicros.
	authority := self authorityOn: SystemData deployment: aName utf8Encoded voters: aCount leaseMillis: aMillis homes: aHomeCount.
	loop := TesseraAuthorityLoop authority: authority home: 1 inbox: nil.
	loop listenOn: aPort.
	lease := authority leaseFacts.
	Transcript show: 'tessera authority lease ' , ((lease at: 4) // 1000) printString , ' ms, margin ' , ((TesseraProfile leaseMarginMicrosFor: (lease at: 4)) // 1000) printString , ' ms, guard ' , ((lease at: 5) // 1000) printString , ' ms'; cr.
	Transcript show: 'tessera authority ready'; cr.
	^ TesseraNodeLoop run: { loop }
]

{ #category : #configuration }
TesseraAuthorityMain class >> issuingAuthorityOn: aDisk suite: aSuite voters: aCount leaseMillis: aMillis [
	"The authority of a deployment with keys (TesseraIssuingAuthority; TM7's slice 7e) over its machine's trust store and its journal in aDisk; at its first start the genesis is written, as authorityOn:deployment:voters:leaseMillis: writes it. Refused where the machine is not provisioned (TesseraTrustSetup)."
	| store |
	store := TesseraTrustStore on: (TesseraTrustJournal onDisk: aDisk) suite: aSuite.
	store isProvisioned ifFalse: [ ^ TesseraAuthorityRefused new signal: 'this machine is not provisioned' ].
	^ TesseraIssuingAuthority
		store: store
		machines: (TesseraAuthority machinesOf: aCount)
		lease: aMillis * 1000
		journal: (self journalOn: aDisk)
]

{ #category : #configuration }
TesseraAuthorityMain class >> journalOn: aDisk [
	"The authority's journal in aDisk's directory authority."
	^ TesseraAuthorityJournal on: (TesseraFileStore node: 0 disk: aDisk prefix: 'authority' segmentBytes: 8388608 quota: TesseraAuthorityJournal quota) incarnation: 1
]

{ #category : #configuration }
TesseraAuthorityMain class >> issuingAuthorityOn: aDisk suite: aSuite [
	"The authority with keys that aDisk holds, as its genesis made it; refused where there is none."
	(self journalOn: aDisk) size = 0 ifTrue: [ ^ TesseraAuthorityRefused new signal: 'no authority was begun here' ].
	^ self issuingAuthorityOn: aDisk suite: aSuite voters: TesseraProfile leasesPerGroup leaseMillis: TesseraProfile leaseDurationMicros // 1000
]
