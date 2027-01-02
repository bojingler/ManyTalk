"I start TESSERA's identity authority in a process of its own (TM4's slice 4f4; Phase 0's single authority, §6.4.1; with keys and over channels since TM7's slices 7d and 7e), class side only: manytalk run --project tessera --kernel corpus --build-dir <authority>/build --data-dir <authority>/data --keys-dir <authority>/keys --no-step-limit --eval 'TesseraAuthorityMain runAuthority: 7400'. The operator's steps come first (TesseraTrustSetup): makeIssuerFor:machine:root: provisions the machine, and beginIssuer:voters:leaseMillis:homes: records the genesis of the deployment — the machines of its one group's voters, node-1 to node-<voters>, how long their leases last, its homes and their first reservations, the issuer that the trust root certified and the first floor — through issuingAuthorityOn:suite:voters:leaseMillis:, each part made only while missing, so that a step killed in the middle is completed by running it again.

issuingAuthorityOn:suite: opens what they left: the machine's trust store and the authority's journal in the disk's directory authority (TesseraAuthorityJournal over a TesseraFileStore), whose values are the genesis's. runAuthority: does this over the process's data directory (SystemData, hood item H5) under TS-1, does not start where no authority was begun, where the machine's credential does not stand, or where the continuous clock fails (hood item H13: the authority's clock goes on by it), listens on its port, writes 'tessera authority lease <L> ms, margin <M> ms, guard <G> ms', the rotation period, the deployment's session rate (TesseraTrustSetup sessionRate:), how long it keeps old data (TesseraTrustSetup keepOldData:) and then 'tessera authority ready' on the Transcript, and runs its loop (TesseraAuthorityLoop) until the process ends. Machines enroll at its port where the process holds the enrollment master secret (--secrets-dir <authority>/secrets; TesseraTrustSetup makeEnrollmentSecret; slice 7f); that one is contested goes on the Transcript, once.

runAuthority:obeying: names the callers whose acts as an operator the authority carries out (TesseraAdministrator; §6.3; slice 7g); runAuthority: obeys nobody. The credential epoch moves on by the profile's rotation period, 30 days, and a floor lists 1,024 revocations at most (Appendix A); a gate run scales both with runAuthority:obeying:period:bound:, the period in seconds and never under 60, which writes the two on the Transcript, so that its report can say them."
Class {
	#name : #TesseraAuthorityMain,
	#superclass : #IdentityObject,
	#category : 'Tessera-Node'
}

{ #category : #configuration }
TesseraAuthorityMain class >> issuingAuthorityOn: aDisk suite: aSuite voters: aCount leaseMillis: aMillis [
	"The authority of a deployment with keys (TesseraIssuingAuthority; TM7's slice 7e) over its machine's trust store and its journal in aDisk; at its first start the genesis is written, as authorityOn:deployment:voters:leaseMillis: writes it. Refused where the machine is not provisioned (TesseraTrustSetup)."
	| store |
	store := TesseraTrustStore on: (TesseraTrustJournal onDisk: aDisk) suite: aSuite.
	store isProvisioned ifFalse: [ ^ TesseraAuthorityRefused new signal: 'this machine is not provisioned' ].
	^ TesseraIssuingAuthority
		store: store
		others: [ :lineage | TesseraTrustStore on: aDisk lineage: lineage suite: aSuite ]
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

{ #category : #running }
TesseraAuthorityMain class >> runAuthority: aPort [
	"runAuthority:obeying: for a deployment whose process takes no act of an operator."
	^ self runAuthority: aPort obeying: #()
]

{ #category : #running }
TesseraAuthorityMain class >> runAuthority: aPort obeying: someCallerNames [
	"runAuthority:obeying:period:bound: with the profile's rotation period and bound."
	^ self runAuthority: aPort obeying: someCallerNames period: TesseraProfile credentialRotationMicros // 1000000 bound: TesseraProfile revocationsBound
]

{ #category : #running }
TesseraAuthorityMain class >> runAuthority: aPort obeying: someCallerNames period: someSeconds bound: aCount [
	"Run the authority that the process's data directory holds at the place aPort (TesseraConnections) until the process ends, the callers someCallerNames alone authorized for the acts of an operator (§6.3); a gate run scales the credentials' rotation period, to 60 seconds at least, and the revocations that a floor lists, and reports both (Appendix A, Credentials). Answers how many passes its loop ran."
	^ self runAuthority: aPort obeying: someCallerNames period: someSeconds bound: aCount testing: false
]

{ #category : #running }
TesseraAuthorityMain class >> runAuthority: aPort obeying: someCallerNames period: someSeconds bound: aCount testing: aBoolean [
	"runAuthority:obeying:period:bound:, and where aBoolean is true, at a rotation period of any length, for a test in a check, which shows the mechanism in seconds and is no gate run; its line about the period says so."
	^ self runAuthority: aPort obeying: someCallerNames restoredBy: #() bodiesGivenUpBy: #() lossesDecidedBy: #() oneHolder: false period: someSeconds bound: aCount testing: aBoolean
]

{ #category : #running }
TesseraAuthorityMain class >> runAuthority: aPort obeying: someCallerNames restoredBy: someCallers bodiesGivenUpBy: moreCallers lossesDecidedBy: otherCallers oneHolder: declared period: someSeconds bound: aCount testing: aBoolean [
	"runAuthority:obeying:period:bound:testing: of a deployment that gives someCallers the right to order a restoration, moreCallers the one to give up a body and otherCallers the one to decide about lost changes; declared is true only where one person runs the deployment and holds both, since otherwise whoever had a part in a restoration does not decide about what it lost (TesseraAuthority restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder:; TM9's slice 9g1). The first is best given for the time of a restoration alone. Restoring is disabled in the profile: whatever the rights, the authority refuses it, except where aBoolean is true, for a test, and then a line says so."
	| authority loop lease say |
	SystemClock continuousMicros.
	TesseraChannelPools check: NetSocket descriptorLimit callers: nil.
	authority := self issuingAuthorityOn: SystemData suite: TesseraSignedSuite new.
	authority checkStanding.
	authority obeying: someCallerNames.
	authority restoredBy: someCallers bodiesGivenUpBy: moreCallers lossesDecidedBy: otherCallers oneHolder: declared.
	(aBoolean and: [ someCallers notEmpty ]) ifTrue: [ authority restores: true ].
	say := [ :line | Transcript show: 'tessera authority: ' , line; cr ].
	aBoolean
		ifTrue: [ authority issuer period: someSeconds * 1000000 bound: aCount ]
		ifFalse: [ authority period: someSeconds * 1000000 bound: aCount ].
	loop := TesseraAuthorityLoop authority: authority home: 1 inbox: nil connections: (TesseraConnections trust: authority trust).
	loop provisioningBy: TesseraTrustSetup here.
	(authority trust suite holdsSecret: authority masterSecretName) ifTrue: [
		loop enrollingWith: authority masterSecretName announcing: say ].
	loop announcing: say.
	loop listenOn: aPort.
	lease := authority leaseFacts.
	Transcript show: 'tessera authority lease ' , ((lease at: 4) // 1000) printString , ' ms, margin ' , ((TesseraProfile leaseMarginMicrosFor: (lease at: 4)) // 1000) printString , ' ms, guard ' , ((lease at: 5) // 1000) printString , ' ms'; cr.
	Transcript show: 'tessera authority rotation period ' , someSeconds printString , ' s, revocations ' , aCount printString , (aBoolean ifTrue: [ ', a test''s: a gate run''s has 60 s at least' ] ifFalse: [ '' ]); cr.
	Transcript show: 'tessera authority session rate ' , authority sessionRate printString , ' a minute to one caller'; cr.
	Transcript show: 'tessera authority keeps old data ' , (TesseraLineages wordsForRetention: authority oldDataKept); cr.
	someCallers isEmpty ifFalse: [ Transcript show: 'tessera authority ' , (aBoolean ifTrue: [ 'restores, for a test: the profile disables it' ] ifFalse: [ 'restores nothing: the profile disables it' ]); cr ].
	(TesseraChannelPools shortageWithin: NetSocket descriptorLimit) ifNotNil: [ :words | Transcript show: 'tessera authority ' , words; cr ].
	Transcript show: 'tessera authority ready'; cr.
	^ TesseraNodeLoop run: { loop }
]
