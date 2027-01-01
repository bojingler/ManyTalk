"The recovery lineages of a deployment at its identity authority (TesseraLineages, TesseraAuthority; TESSERA §6.4.3, §6.4.4, §6.5.5; TM9's slice 9a2): each step of a restoration, what it refuses, and what a restart rebuilds of it. The authority here restores, which no profile lets one do yet, and obeys 'operator' for a restoration and 'keeper' for giving up a body. Times are in microseconds on the authority's clock."
Class {
	#name : #TesseraLineagesTest,
	#superclass : #TestCase,
	#instVars : [ 'store', 'incarnation' ],
	#category : 'Tessera-Authority-Tests'
}

{ #category : #running }
TesseraLineagesTest >> setUp [
	super setUp.
	store := TesseraMemoryStore node: 0 quota: 1000000.
	incarnation := 0
]

{ #category : #fixtures }
TesseraLineagesTest >> authority [
	"The authority on my store, started once more: what it holds is what its journal says."
	incarnation > 0 ifTrue: [ store detach: incarnation ].
	incarnation := incarnation + 1.
	^ TesseraAuthority new
		setDeployment: 'deployment-1' utf8Encoded machines: TesseraAuthority defaultMachines lease: TesseraProfile leaseDurationMicros journal: (TesseraAuthorityJournal on: store incarnation: incarnation);
		restores: true;
		restoredBy: #('operator') bodiesGivenUpBy: #('keeper') lossesDecidedBy: #('judge') oneHolder: false;
		yourself
]

{ #category : #fixtures }
TesseraLineagesTest >> operator [
	^ 'operator' utf8Encoded
]

{ #category : #fixtures }
TesseraLineagesTest >> keeper [
	^ 'keeper' utf8Encoded
]

{ #category : #fixtures }
TesseraLineagesTest >> bytes: aByte [
	"16 bytes that name a storage, a lease request or a key."
	^ ByteArray withAll: ((1 to: 16) collect: [ :i | aByte ]) asArray
]

{ #category : #fixtures }
TesseraLineagesTest >> machine: anIndex of: aLineage [
	"The first lineage's machines are node-1 to node-3; each later one has machines of its own."
	^ (aLineage = 1 ifTrue: [ 'node-' , anIndex printString ] ifFalse: [ 'r' , aLineage printString , '-node-' , anIndex printString ]) utf8Encoded
]

{ #category : #fixtures }
TesseraLineagesTest >> machinesOf: aLineage [
	^ ((1 to: 3) collect: [ :each | self machine: each of: aLineage ]) asArray
]

{ #category : #fixtures }
TesseraLineagesTest >> backupOf: someHomes group: aGroup lineage: aLineage at: anIndex [
	| digest |
	digest := TesseraSha384 digestOf: 'a copy' utf8Encoded.
	^ TesseraBackupRecord
		suite: 0
		profile: TesseraProfile channelProfile
		deployment: 'deployment-1' utf8Encoded
		lineage: aLineage
		group: aGroup
		base: { 0. 0 }
		position: { anIndex. 1 }
		homes: (someHomes collect: [ :each | { each. 1. anIndex. anIndex. digest } ]) asArray
		entriesDigest: digest
]

{ #category : #fixtures }
TesseraLineagesTest >> credentialOf: aMachineId group: aGroup lineage: aLineage [
	^ TesseraOpenSuite open
		signRecord: (TesseraTrustRecords machineCredentialSuite: 0 deployment: 'deployment-1' utf8Encoded lineage: aLineage epoch: 1 machine: aMachineId roles: { TesseraTrustRecords replicaOfGroup: aGroup } publicKey: aMachineId)
		key: TesseraTrustSuite issuerKeyName
]

{ #category : #fixtures }
TesseraLineagesTest >> wordOf: signedCredential type: aType group: aGroup epoch: anEpoch lineage: aLineage body: aBody [
	^ TesseraOpenSuite open
		signRecord: (TesseraTrustRecords statementSuite: 0 deployment: 'deployment-1' utf8Encoded lineage: aLineage type: aType signer: (TesseraCredential fromSigned: signedCredential) identity subject: { nil. nil. aGroup } fence: { 7. anEpoch } body: aBody)
		key: 'the replica''s'
]

{ #category : #fixtures }
TesseraLineagesTest >> register: aBackup at: anAuthority [
	"The first voter of the backup's group registers it, and I answer its digest."
	| credential |
	credential := self credentialOf: (self machine: 1 of: aBackup lineage) group: aBackup group lineage: aBackup lineage.
	^ anAuthority
		registerBackup: aBackup bytes
		statement: (self wordOf: credential type: 11 group: aBackup group epoch: (anAuthority lineages at: aBackup lineage) epoch lineage: aBackup lineage body: aBackup digest)
		credential: credential
]

{ #category : #fixtures }
TesseraLineagesTest >> refusalOf: aBlock [
	"The words of the refusal that aBlock ends in, or nil where it is not refused."
	^ [ aBlock value. nil ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ]
]

{ #category : #fixtures }
TesseraLineagesTest >> lease: aMachineId group: aGroup storage: aByte id: anotherByte [
	^ { aMachineId. aGroup. self bytes: anotherByte. self bytes: aByte }
]

{ #category : #fixtures }
TesseraLineagesTest >> readyToFence [
	"A deployment of home 1 with its ranges and a backup of it, two sessions, a lease of node-1 given at a second, and lineage 2 reserved, whose group 2 starts from the backup."
	| authority digest |
	authority := self authority.
	authority ensureGenesisHome.
	authority issueSessionTo: 'alice' utf8Encoded.
	authority issueSessionTo: 'bob' utf8Encoded.
	digest := self register: (self backupOf: #(1) group: 1 lineage: 1 at: 5) at: authority.
	authority requestLease: (self lease: (self machine: 1 of: 1) group: 1 storage: 1 id: 1) at: 1000000.
	authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000.
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. digest } } caller: self operator key: (self bytes: 1).
	^ authority
]

{ #category : #fixtures }
TesseraLineagesTest >> fenced [
	"readyToFence, and lineage 1 fenced for lineage 2."
	| authority |
	authority := self readyToFence.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	self sayLost: 1 at: authority.
	^ authority
]

{ #category : #fixtures }
TesseraLineagesTest >> readOf: aLineage at: anAuthority [
	"What stands for what is said now of the voters of aLineage."
	^ TesseraLineages digestOfRows: (anAuthority lineages keptOf: aLineage)
]

{ #category : #fixtures }
TesseraLineagesTest >> sayKept: aNumber of: aGroup in: aLineage at: anAuthority [
	"That voter is kept, as a copy, and no other is spoken of."
	anAuthority keep: (self machine: aNumber of: aGroup) of: aGroup in: aLineage as: 2 digest: (TesseraSha384 digestOf: (ByteArray with: aLineage with: aNumber)) caller: self operator key: (self bytes: 200 + (aLineage * 10) + (aGroup * 3) + aNumber)
]

{ #category : #fixtures }
TesseraLineagesTest >> sayLost: aLineage at: anAuthority [
	"No voter of aLineage is kept, without which no machine of the next one begins."
	1 to: 3 do: [ :each | anAuthority keep: (self machine: each of: aLineage) of: aLineage in: aLineage as: 0 digest: nil caller: self operator key: (self bytes: aLineage * 10 + 90 + each) ]
]

{ #category : #fixtures }
TesseraLineagesTest >> installed [
	"fenced, the wait after the old lineage's lease over, and the backup confirmed to the three machines of group 2 on the storages 21 to 23."
	| authority |
	authority := self fenced.
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 2.
	1 to: 3 do: [ :each | authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each) ].
	^ authority
]

{ #category : #fixtures }
TesseraLineagesTest >> showAll: anAuthority [
	1 to: 3 do: [ :each | anAuthority showStorage: (self bytes: 20 + each) of: (self machine: each of: 2) in: 2 ]
]

{ #category : #fixtures }
TesseraLineagesTest >> restored [
	"installed, and lineage 2 in service with every place taken."
	| authority |
	authority := self installed.
	self showAll: authority.
	authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3).
	^ authority
]

{ #category : #tests }
TesseraLineagesTest >> testTheFenceEndsTheOldLineageInOneRecord [
	"§6.4.3, step 2: one durable step stops the old lineage's sessions and leases, closes every session it issued and records S_fence, the highest of them."
	| authority size statement next |
	authority := self readyToFence.
	size := authority journal size.
	statement := TesseraStatement fromSigned: (authority fenceLineage: 1 caller: self operator key: (self bytes: 2)).
	self assert: authority journal size equals: size + 1.
	self assert: (authority stateOfSession: 1001) equals: #closed.
	self assert: (authority stateOfSession: 1002) equals: #closed.
	self assert: authority closedRuns equals: { { 1001. 1002 } }.
	self assert: authority openSessionCount equals: 0.
	self assert: authority lineage equals: 2.
	self assert: statement statementType equals: 4.
	self assert: statement lineage equals: 2.
	self assert: statement subject equals: { nil. nil. nil }.
	self assert: statement fence equals: { 2. 1002 }.
	self assert: statement body equals: { { { 1. 1. 1002 } }. 0 }.
	self
		shouldnt: [ statement verifiedWith: TesseraOpenSuite open signer: (TesseraCredential fromSigned: authority credentialBytes) floor: (TesseraFloor fromSigned: authority floorBytes) roleKind: 2 ]
		raise: TesseraTrustRefused.
	next := TesseraStatement fromSigned: (authority issueSessionTo: 'carol' utf8Encoded).
	self assert: next lineage equals: 2.
	self assert: next body first equals: 1003.
	self assert: ((1001 to: 1003) collect: [ :each | authority lineageOfSession: each ]) asArray equals: { 1. 1. 2 }.
	self assert: (self refusalOf: [ authority lineageOfSession: 1004 ]) equals: 'no session 1004'
]

{ #category : #tests }
TesseraLineagesTest >> testARestartRebuildsEveryStep [
	"Each act is one record of the journal: an authority started again after each step answers as before, and the whole restoration goes through with a restart after every step."
	| var authority digest whole |
	authority := self readyToFence.
	digest := (authority lineages at: 2) groups first last last.
	authority := self authority.
	self assert: authority lineages reserved equals: 2.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority := self authority.
	self assert: authority lineages fences equals: { { 1. 1. 1002 } }.
	self assert: authority lineage equals: 2.
	self assert: authority lineages activationAt equals: 1000000 + (TesseraProfile leaseGuardMicrosFor: TesseraProfile leaseDurationMicros).
	self assert: authority lastGrantReading isNil.
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 2.
	self sayLost: 1 at: authority.
	1 to: 3 do: [ :each | authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each) ].
	authority := self authority.
	self assert: authority emptyPlaces size = 3 description: 'who runs is not recorded: each voter shows it again'.
	self showAll: authority.
	self assert: authority emptyPlaces isEmpty.
	authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3).
	authority := self authority.
	self assert: (TesseraStatement fromSigned: authority fenceStatement) body equals: { { { 1. 1. 1002 } }. 1 }.
	authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 4).
	whole := self authority.
	self assert: (whole lineages at: 1) hasBody not.
	self assert: (whole lineages at: 1) fence equals: 1002.
	self assert: (whole lineages backupOf: digest) last not description: 'the backup is no part of the body'
]

{ #category : #tests }
TesseraLineagesTest >> testNoLeaseInANewLineageWhileAnOldOneMayBeInForce [
	"§6.4.3, 'Timing rules': nothing is activated until Δ_guard after the last lease of the old lineage. The old lineage's voters get none from the fence on, neither for a new request nor for the repeat of one that was granted."
	| authority guard asked |
	authority := self readyToFence.
	authority requestLease: (self lease: (self machine: 2 of: 1) group: 1 storage: 2 id: 2) at: 1000001.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	self assert: authority waitingCount equals: 0.
	self assert: (self refusalOf: [ authority requestLease: (self lease: (self machine: 1 of: 1) group: 1 storage: 1 id: 1) at: 1000002 ]) equals: 'no group 1 in lineage 2'.
	self assert: (self refusalOf: [ authority requestLease: (self lease: (self machine: 1 of: 1) group: 2 storage: 1 id: 9) at: 1000002 ]) notNil.
	self sayLost: 1 at: authority.
	authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21).
	guard := 1000000 + (TesseraProfile leaseGuardMicrosFor: TesseraProfile leaseDurationMicros).
	self assert: authority lineages activationAt equals: guard.
	asked := self lease: (self machine: 1 of: 2) group: 2 storage: 21 id: 3.
	self assert: (self refusalOf: [ authority requestLease: asked at: guard - 1 ]) equals: 'no lease in lineage 2 yet: one of the old lineage may still be in force'.
	self assert: (authority requestLease: asked at: guard) equals: #waiting.
	self assert: (TesseraStatement fromSigned: (authority commitGrants: (authority proposeGrantsAt: guard) at: guard) first last) fence equals: { 7. 2 }.
	self assert: (self refusalOf: [ authority requestLease: (self lease: (self machine: 2 of: 2) group: 2 storage: 22 id: 4) at: guard ]) equals: 'that voter has installed no backup'.
	self assert: ((self refusalOf: [ authority requestLease: (self lease: (self machine: 1 of: 2) group: 2 storage: 22 id: 5) at: guard ]) beginsWith: TesseraAuthority otherStorage)
]

{ #category : #tests }
TesseraLineagesTest >> testTheConfirmationIsGivenToOneStorageOnce [
	"The approved formats, 3: a machine asks before it installs, and gets the registration and the fences; the same storage gets the same again, another none, and nobody once the lineage is in service."
	| authority answer registration size |
	authority := self fenced.
	answer := authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21).
	registration := TesseraStatement fromSigned: answer first.
	self assert: registration statementType equals: 15.
	self assert: registration lineage equals: 2.
	self assert: registration subject equals: { nil. nil. 2 }.
	self assert: registration fence equals: { 7. 2 }.
	self assert: registration body equals: { 1. 1. { 5. 1 }. (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest }.
	self assert: (TesseraStatement fromSigned: answer last) statementType equals: 4.
	size := authority journal size.
	self assert: (authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21)) equals: answer.
	self assert: authority journal size equals: size.
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 24) ]) equals: 'that place has its backup on another storage'.
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 2 of: 2) in: 2 storage: (self bytes: 21) ]) equals: 'that storage holds another voter'.
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 2 of: 2) in: 2 storage: (self bytes: 1) ]) = 'that storage holds another voter' description: 'the old lineage''s node-1 has its log there'.
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 1) in: 2 storage: (self bytes: 25) ]) equals: 'no such place in lineage 2'.
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 2 of: 2) in: 1 storage: (self bytes: 25) ]) equals: 'no such place in lineage 2'.
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 2 of: 2) in: 2 storage: (ByteArray withAll: #(1) asArray) ]) equals: 'a storage is named by 16 bytes'
]

{ #category : #tests }
TesseraLineagesTest >> testNoConfirmationOnceTheLineageIsInService [
	"The approved formats, 3: a backup installed then would roll a running group back."
	| authority |
	authority := self restored.
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21) ]) equals: 'lineage 2 is in service: no backup is installed any more'.
	self assert: (self refusalOf: [ self authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21) ]) equals: 'lineage 2 is in service: no backup is installed any more'
]

{ #category : #tests }
TesseraLineagesTest >> testAnEmptyPlaceIsAcceptedByName [
	"The approved formats, 7: a voter that has not shown within a minute that it runs on its storage leaves its place empty. The return to service names exactly the empty places, and never leaves a group without a majority."
	| authority third declare |
	authority := self installed.
	third := { 2. self machine: 3 of: 2 }.
	declare := [ :places | self refusalOf: [ authority declareBaselineOf: 2 accepting: places caller: self operator key: (self bytes: 3) ] ].
	1 to: 2 do: [ :each | authority showStorage: (self bytes: 20 + each) of: (self machine: each of: 2) in: 2 ].
	self assert: (self refusalOf: [ authority showStorage: (self bytes: 24) of: (self machine: 3 of: 2) in: 2 ]) equals: 'that storage is not the one confirmed for the place'.
	self assert: authority emptyPlaces equals: { third }.
	self assert: ((declare value: #()) endsWith: 'is empty, and was not accepted so').
	self assert: ((declare value: { third. { 2. self machine: 1 of: 2 } }) endsWith: 'is not empty').
	authority advanceTo: authority clock + 60000000.
	self assert: authority emptyPlaces equals: { third }.
	authority advanceTo: authority clock + 1.
	self assert: authority emptyPlaces size = 3 description: 'a word older than a minute counts for nothing'.
	authority showStorage: (self bytes: 21) of: (self machine: 1 of: 2) in: 2.
	self assert: (declare value: { { 2. self machine: 2 of: 2 }. third }) equals: 'group 2 has no majority'.
	authority showStorage: (self bytes: 22) of: (self machine: 2 of: 2) in: 2.
	self assert: (declare value: { third }) isNil.
	self assert: (declare value: { third }) isNil description: 'the repeat of a request is answered as it was'.
	self assert: (authority lineages at: 2) isDeclared
]

{ #category : #tests }
TesseraLineagesTest >> testNoReturnToServiceBeforeTheWaitIsOver [
	| authority |
	authority := self fenced.
	1 to: 3 do: [ :each | authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each) ].
	self showAll: authority.
	self assert: (self refusalOf: [ authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3) ]) equals: 'a lease of the old lineage may still be in force'.
	self assert: (self refusalOf: [ authority declareBaselineOf: 1 accepting: #() caller: self operator key: (self bytes: 3) ]) equals: 'lineage 1 is not the current one'
]

{ #category : #tests }
TesseraLineagesTest >> testAVoterThatAsksForALeaseShowsItsStorage [
	| authority |
	authority := self installed.
	self assert: authority emptyPlaces size equals: 3.
	authority requestLease: (self lease: (self machine: 2 of: 2) group: 2 storage: 22 id: 6) at: authority clock.
	self assert: authority emptyPlaces equals: { { 2. self machine: 1 of: 2 }. { 2. self machine: 3 of: 2 } }
]

{ #category : #tests }
TesseraLineagesTest >> testWhatAReservationRefuses [
	"Before anything is stopped: the new groups and machines are new, every group starts from a registered backup, each home comes into one group, and none that a backup holds is left behind."
	| authority one two both reserve |
	authority := self authority.
	authority ensureGenesisHomes: 3.
	one := self register: (self backupOf: #(1) group: 1 lineage: 1 at: 5) at: authority.
	two := self register: (self backupOf: #(2) group: 1 lineage: 1 at: 6) at: authority.
	both := self register: (self backupOf: #(1 2) group: 1 lineage: 1 at: 7) at: authority.
	reserve := [ :groups | self refusalOf: [ authority reserveLineageFor: 1 groups: groups caller: self operator key: (self bytes: 1) ] ].
	self assert: (reserve value: #()) equals: 'a lineage without a group'.
	self assert: (reserve value: { { 1. self machinesOf: 2. both } }) equals: 'group 1 is of lineage 1'.
	self assert: ((reserve value: { { 2. { self machine: 1 of: 2. self machine: 3 of: 1 }. both } }) endsWith: 'is a voter of lineage 1').
	self assert: (reserve value: { { 2. #(). both } }) equals: 'group 2 without its machines, or with one twice'.
	self assert: (reserve value: { { 2. { self machine: 1 of: 2. self machine: 1 of: 2 }. both } }) equals: 'group 2 without its machines, or with one twice'.
	self assert: (reserve value: { { 2. self machinesOf: 2. TesseraSha384 digestOf: 'none' utf8Encoded } }) equals: 'group 2 names no registered backup'.
	self assert: (reserve value: { { 2. self machinesOf: 2. one }. { 2. self machinesOf: 3. two } }) equals: 'group 2 twice'.
	self assert: (reserve value: { { 2. self machinesOf: 2. one }. { 3. self machinesOf: 3. both } }) equals: 'home 1 would come into two groups'.
	self assert: (reserve value: { { 2. self machinesOf: 2. one } }) equals: 'home 2 stands in a registered backup, and in none of those named. Where that backup''s file is gone, say so (destroyed:)'.
	self assert: (self refusalOf: [ authority reserveLineageFor: 2 groups: { { 2. self machinesOf: 2. both } } caller: self operator key: (self bytes: 1) ]) equals: 'lineage 2 is not the current one'.
	self assert: (self refusalOf: [ authority fenceLineage: 1 caller: self operator key: (self bytes: 2) ]) equals: 'no lineage is reserved to take the place of lineage 1'.
	self assert: (authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. one }. { 3. self machinesOf: 3. two } } caller: self operator key: (self bytes: 1)) equals: { 2. { 3 } }.
	self assert: authority lineage = 1 description: 'a reservation changes nothing for the present lineage'
]

{ #category : #tests }
TesseraLineagesTest >> testALaterReservationTakesThePlaceOfTheStandingOne [
	"A reservation is no step that cannot be taken back: the next one replaces it, under a number of its own, and the repeat of the first is still answered with the first's."
	| authority digest groups |
	authority := self readyToFence.
	digest := (authority lineages at: 2) groups first last last.
	groups := { { 5. self machinesOf: 3. digest } }.
	self assert: (authority reserveLineageFor: 1 groups: groups caller: self operator key: (self bytes: 7)) equals: { 3. #() asArray }.
	self assert: (self refusalOf: [ authority lineages at: 2 ]) equals: 'no lineage 2'.
	self assert: (authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. digest } } caller: self operator key: (self bytes: 1)) first equals: 2.
	self assert: authority lineages reserved equals: 3.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	self assert: authority lineage equals: 3.
	self assert: (authority lineages at: 1) successor equals: 3
]

{ #category : #tests }
TesseraLineagesTest >> testAKeyNamesOneAct [
	"§6.3: the repeat of a keyed request has no further effect and the same answer; a key that named another act is refused, and so is another caller."
	| authority size answer |
	authority := self readyToFence.
	self assert: (self refusalOf: [ authority fenceLineage: 1 caller: self operator key: (self bytes: 1) ]) equals: 'the key names another request'.
	self assert: (self refusalOf: [ authority fenceLineage: 1 caller: self keeper key: (self bytes: 2) ]) equals: 'this caller is not authorized to order a restoration'.
	answer := authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	size := authority journal size.
	self assert: (authority fenceLineage: 1 caller: self operator key: (self bytes: 2)) equals: answer.
	self assert: (self authority fenceLineage: 1 caller: self operator key: (self bytes: 2)) equals: answer.
	self assert: store lastIndex equals: size.
	self assert: (self refusalOf: [ self authority fenceLineage: 1 caller: self operator key: (self bytes: 5) ]) equals: 'lineage 1 is not the current one'
]

{ #category : #tests }
TesseraLineagesTest >> testWhatWasKeptOfAnOldVoterIsRecorded [
	"§6.4.3, 'A record of what was kept': by whoever may order a restoration, once no lease of the old lineage can be in force; what is said later takes the place of what was said before; a restart rebuilds it; and once the body is given up every voter counts as not retained, and nothing more is recorded."
	| var authority digest keep rows node size backup |
	digest := TesseraSha384 digestOf: 'a directory' utf8Encoded.
	node := self machine: 1 of: 1.
	keep := [ :place :kind :bytes :key | self refusalOf: [ authority keep: place last of: place first in: 1 as: kind digest: bytes caller: self operator key: (self bytes: key) ] ].
	rows := [ (authority lineages keptOf: 1) collect: [ :each | each copyFrom: 3 to: 5 ] ].
	authority := self readyToFence.
	self assert: (keep value: { 1. node } value: 1 value: digest value: 30) equals: 'lineage 1 is not fenced'.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	self assert: (keep value: { 1. node } value: 1 value: digest value: 30) equals: 'a lease of lineage 1 may still be in force, and its voter still write'.
	self assert: (keep value: { 1. self machine: 3 of: 1 } value: 0 value: nil value: 29) isNil.
	authority advanceTo: authority lineages activationAt - 1.
	self assert: (keep value: { 1. node } value: 1 value: digest value: 30) notNil.
	authority advanceTo: authority lineages activationAt.
	self assert: (self refusalOf: [ authority keep: node of: 1 in: 1 as: 1 digest: digest caller: self keeper key: (self bytes: 30) ]) equals: 'this caller is not authorized to order a restoration'.
	self assert: (keep value: { 1. self machine: 1 of: 2 } value: 1 value: digest value: 30) equals: 'no such place in lineage 1'.
	self assert: (keep value: { 2. node } value: 1 value: digest value: 30) equals: 'no such place in lineage 1'.
	self assert: (keep value: { 1. self machine: 2 of: 1 } value: 1 value: digest value: 30) equals: 'that voter never had a lease, and nothing that it holds shows anything'.
	{ { 0. digest }. { 1. nil }. { 2. nil }. { 4. digest }. { 1. #[1 2 3] } } do: [ :bad |
		self assert: ((keep value: { 1. node } value: bad first value: bad last value: 30) beginsWith: 'a voter is kept in place or as a copy') ].
	self assert: (self refusalOf: [ authority keep: node of: 1 in: 7 as: 1 digest: digest caller: self operator key: (self bytes: 30) ]) equals: 'no lineage 7'.
	size := authority journal size.
	self assert: rows value asArray equals: { { self bytes: 1. nil. nil }. { nil. nil. nil }. { nil. 0. nil } }.
	self assert: (keep value: { 1. node } value: 1 value: digest value: 30) isNil.
	self assert: (keep value: { 1. node } value: 1 value: digest value: 30) isNil.
	self assert: (keep value: { 1. node } value: 1 value: digest value: 31) isNil.
	self assert: authority journal size - size equals: 1.
	self assert: (keep value: { 1. node } value: 2 value: digest value: 30) equals: 'the key names another request'.
	self assert: (keep value: { 1. self machine: 2 of: 1 } value: 0 value: nil value: 32) isNil.
	authority := self authority.
	self assert: rows value asArray equals: { { self bytes: 1. 1. digest }. { nil. 0. nil }. { nil. 0. nil } }.
	self assert: (keep value: { 1. node } value: 0 value: nil value: 33) isNil.
	self assert: (keep value: { 1. node } value: 1 value: digest value: 30) isNil.
	self assert: rows value first asArray equals: { self bytes: 1. 0. nil }.
	self assert: (keep value: { 1. node } value: 2 value: digest value: 34) isNil.
	self assert: rows value first asArray equals: { self bytes: 1. 2. digest }.
	self assert: ((self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21) ]) beginsWith: 'what the old voters of lineage 1 hold beyond the backup was not brought back yet').
	backup := self backupOf: #(1) group: 1 lineage: 1 at: 5.
	self assert: (self refusalOf: [ authority recoverGroup: 2 in: 2 from: backup bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 36) ]) isNil.
	self assert: ((authority standingOfLineages at: 11) first at: 4) first asArray equals: { 1. true }.
	authority := self authority.
	self assert: authority lineages usableBackups size equals: 1.
	self assert: ((authority lineages backupOf: backup digest) first) equals: (self machine: 1 of: 1).
	1 to: 3 do: [ :each | authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each) ].
	self showAll: authority.
	authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3).
	authority giveUpUnaskedTheBodyOf: 1 caller: self keeper key: (self bytes: 4).
	self assert: rows value asArray equals: { { self bytes: 1. 0. nil }. { nil. 0. nil }. { nil. 0. nil } }.
	self assert: (keep value: { 1. node } value: 1 value: digest value: 35) equals: 'the body of lineage 1 is given up'.
	authority := self authority.
	self assert: rows value first asArray equals: { self bytes: 1. 0. nil }
]

{ #category : #tests }
TesseraLineagesTest >> testALineageThatServedFromALaterBackupIsAskedFor [
	"Lineage 2 served from the backup through entry 5. That file reads no more, and lineage 3 is reserved with one through entry 4: the same log, an earlier entry. Lineage 2's voters hold everything after it."
	| authority other |
	authority := self restored.
	other := self register: (self backupOf: #(1) group: 1 lineage: 1 at: 4) at: authority.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. other } } caller: self operator key: (self bytes: 11).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 12).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 9.
	self assert: ((self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 3) in: 3 storage: (self bytes: 31) ]) beginsWith: 'nobody said yet what became of r2-node-1 of lineage 2')
]

{ #category : #tests }
TesseraLineagesTest >> testEveryLineageAfterTheBackupIsAskedFor [
	"Lineage 2 served and made a backup of its own, from which lineage 3 began and served. Lineage 4 is reserved with the first one of all: the voters of both could take it further, and nobody is passed over."
	| authority first second why |
	authority := self restored.
	first := (authority lineages at: 2) groups first last last.
	second := self register: (self backupOf: #(1) group: 2 lineage: 2 at: 20) at: authority.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. second } } caller: self operator key: (self bytes: 11).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 12).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 9.
	self sayLost: 2 at: authority.
	1 to: 3 do: [ :each |
		authority confirmBackupTo: (self machine: each of: 3) in: 3 storage: (self bytes: 30 + each).
		authority showStorage: (self bytes: 30 + each) of: (self machine: each of: 3) in: 3 ].
	authority declareBaselineOf: 3 accepting: #() caller: self operator key: (self bytes: 14).
	authority reserveLineageFor: 3 groups: { { 4. self machinesOf: 4. first } } caller: self operator key: (self bytes: 15).
	authority fenceLineage: 3 caller: self operator key: (self bytes: 16).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 20.
	why := self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 4) in: 4 storage: (self bytes: 41) ].
	self assert: (why beginsWith: 'nobody said yet what became of r3-node-1 of lineage 3') description: why
]

{ #category : #tests }
TesseraLineagesTest >> testAnotherBackupIsTakenWhereTheFirstIsGone [
	"Lineage 2 is to begin from the backup through entry 6, which holds homes 1 and 2. Once lineage 1 is fenced that file is lost, before any machine began. The one through entry 5 is left, of before home 2 was created. The operator says that the first is gone; nothing begins with it any more, and lineage 3 is reserved with the other."
	| authority small large reserve |
	authority := self authority.
	authority ensureGenesisHomes: 2.
	small := self register: (self backupOf: #(1) group: 1 lineage: 1 at: 5) at: authority.
	large := self register: (self backupOf: #(1 2) group: 1 lineage: 1 at: 6) at: authority.
	authority requestLease: (self lease: (self machine: 1 of: 1) group: 1 storage: 1 id: 1) at: 1000000.
	authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000.
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. large } } caller: self operator key: (self bytes: 1).
	self assert: ((self refusalOf: [ authority destroyBackup: large caller: self operator key: (self bytes: 4) ]) beginsWith: 'the reserved lineage starts from that backup').
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 9.
	self sayLost: 1 at: authority.
	reserve := [ :key | self refusalOf: [ authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. small } } caller: self operator key: (self bytes: key) ] ].
	self assert: ((reserve value: 3) beginsWith: 'home 2 stands in a registered backup').
	authority destroyBackup: large caller: self operator key: (self bytes: 5).
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21) ]) equals: 'the backup that group 2 starts from was destroyed: another lineage has to be reserved'.
	self assert: (reserve value: 3) isNil
]

{ #category : #tests }
TesseraLineagesTest >> testAStateThatWasGoneIsThereAgain [
	"Group 2 began from a recovered state, whose file was lost and said to be destroyed before a machine had it. The old voter that showed it is still kept, and shows it again: the group begins from it after all."
	| var authority recovered recover |
	authority := self readyToFence.
	recovered := self backupOf: #(1) group: 1 lineage: 1 at: 9.
	recover := [ :key | self refusalOf: [ authority recoverGroup: 2 in: 2 from: recovered bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: key) ] ].
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: authority lineages activationAt.
	self sayKept: 1 of: 1 in: 1 at: authority.
	self assert: (recover value: 7) isNil.
	authority destroyBackup: recovered digest caller: self operator key: (self bytes: 8).
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21) ]) notNil.
	self assert: (recover value: 9) isNil.
	authority := self authority.
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21) ]) isNil
]

{ #category : #tests }
TesseraLineagesTest >> testAWordSaidWhileTheVotersAreReadCounts [
	"The state was brought back from node-1 alone. Before it is ordered node-2 is said to be kept: it was not read, so the order is refused, and nothing says that it was."
	| authority recovered read |
	authority := self readyToFence.
	authority requestLease: (self lease: (self machine: 2 of: 1) group: 1 storage: 2 id: 2) at: 1000000.
	authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000.
	recovered := self backupOf: #(1) group: 1 lineage: 1 at: 9.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: authority lineages activationAt.
	self sayLost: 1 at: authority.
	self sayKept: 1 of: 1 in: 1 at: authority.
	read := self readOf: 1 at: authority.
	authority keep: (self machine: 1 of: 1) of: 1 in: 1 as: 3 digest: ((authority lineages keptOf: 1) first at: 5) caller: self operator key: (self bytes: 60).
	self deny: (self readOf: 1 at: authority) = read description: 'the same directory, now said to be an early copy'.
	authority keep: (self machine: 1 of: 1) of: 1 in: 1 as: 2 digest: ((authority lineages keptOf: 1) first at: 5) caller: self operator key: (self bytes: 61).
	self assert: (self readOf: 1 at: authority) equals: read.
	self sayKept: 2 of: 1 in: 1 at: authority.
	self assert: (self refusalOf: [ authority recoverGroup: 2 in: 2 from: recovered bytes reading: 1 as: read caller: self operator key: (self bytes: 7) ]) equals: 'what is said of the voters of lineage 1 has changed since they were read: read them again'.
	self assert: ((authority standingOfLineages at: 11) first at: 4) first asArray equals: { 1. false }
]

{ #category : #tests }
TesseraLineagesTest >> testADiskFoundOnceAMachineHasBegunHoldsUpNobody [
	"All three were said to be lost, and the first machine has begun with the backup. Then node-1's disk is found. The other machines begin as the first did, and the group can return to service."
	| authority |
	authority := self readyToFence.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: authority lineages activationAt.
	self sayLost: 1 at: authority.
	authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21).
	self sayKept: 1 of: 1 in: 1 at: authority.
	2 to: 3 do: [ :each | authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each) ].
	self showAll: authority.
	authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3).
	self assert: authority lineages current isDeclared
]

{ #category : #tests }
TesseraLineagesTest >> testNoMachineBeginsBeforeTheOldVotersWereLookedAt [
	"The first machine that begins settles what its group begins from. So it waits until somebody said of each old voter what became of it, and names those that are missing; the operator reads why."
	| authority why |
	authority := self readyToFence.
	authority requestLease: (self lease: (self machine: 3 of: 1) group: 1 storage: 3 id: 3) at: 1000000.
	authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000.
	why := [ ((authority standingOfLineages at: 11) first at: 3) ifNotNil: [ :words | words utf8Decoded ] ].
	self assert: why value isNil.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority keep: (self machine: 2 of: 1) of: 1 in: 1 as: 0 digest: nil caller: self operator key: (self bytes: 40).
	self assert: why value equals: 'nobody said yet what became of node-1 of lineage 1, node-3 of lineage 1: what it holds may go beyond the backup'.
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21) ]) equals: why value.
	self assert: (authority lineages storageOf: { 2. self machine: 1 of: 2 }) isNil.
	self sayLost: 1 at: authority.
	self assert: why value isNil.
	self assert: (self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21) ]) isNil
]

{ #category : #tests }
TesseraLineagesTest >> orderOfKind: aKind named: aByte [
	"An order for a home (TesseraHome carryOut:): the list of findings, 0, a report that settles nothing, 1, or a decision about a key of session 1001, 2."
	aKind = 0 ifTrue: [ ^ TesseraTce encode: { 0. #[]. aByte } ].
	aKind = 1 ifTrue: [ ^ TesseraTce encode: { 1. { 1. #(). #(). self bytes: aByte. #(). #() } } ].
	^ self decisionOn: (self keyIn: 1001) named: aByte
]

{ #category : #fixtures }
TesseraLineagesTest >> keyIn: aSession [
	"The bytes of a KEY of home 1 in that session."
	^ TesseraTce encode: { 10. 1. 1. 'alice' utf8Encoded. aSession. #[7] }
]

{ #category : #fixtures }
TesseraLineagesTest >> decisionOn: someKeyBytes named: aByte [
	^ TesseraTce encode: { 2. someKeyBytes. self bytes: aByte }
]

{ #category : #fixtures }
TesseraLineagesTest >> judge [
	^ 'judge' utf8Encoded
]

{ #category : #tests }
TesseraLineagesTest >> testWhoOrdersWhatAHomeCommits [
	"T102. What a reconciliation settles, whoever may order a restoration orders, and that a person decided about a lost change, whoever may decide that, neither by the other's right; whoever has one of the three rights may look, and nobody else. For a home and a group of the present lineage, once it is in service."
	| authority give |
	authority := self installed.
	give := [ :kind :home :group :caller | self refusalOf: [ authority take: (self orderOfKind: kind named: 1) for: home in: group caller: caller key: (self bytes: 50 + kind) ] ].
	self assert: (give value: 1 value: 1 value: 2 value: self operator) equals: 'lineage 2 is not in service yet'.
	self showAll: authority.
	authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3).
	self assert: (give value: 1 value: 1 value: 1 value: self operator) equals: 'no group 1 of lineage 2 was restored'.
	self assert: (give value: 1 value: 7 value: 2 value: self operator) equals: 'no home 7'.
	{ self keeper. self judge } do: [ :caller |
		self assert: (give value: 1 value: 1 value: 2 value: caller) equals: 'this caller is not authorized to order a restoration' ].
	{ self keeper. self operator } do: [ :caller |
		self assert: (give value: 2 value: 1 value: 2 value: caller) equals: 'this caller is not authorized to decide about lost changes' ].
	0 to: 2 do: [ :kind | self assert: (give value: kind value: 1 value: 2 value: 'alice' utf8Encoded) equals: 'this caller has no right in a restoration' ].
	self assert: authority lineages orders equals: #() asArray.
	{ self keeper. self operator. self judge } do: [ :caller | self assert: (give value: 0 value: 1 value: 2 value: caller) isNil ].
	self assert: authority lineages orders isEmpty description: 'to look changes nothing, and is not recorded'.
	self assert: (give value: 1 value: 1 value: 2 value: self operator) isNil.
	self assert: (give value: 2 value: 1 value: 2 value: self judge) isNil.
	self assert: authority lineages orders size equals: 2.
	authority restoredBy: #('operator') bodiesGivenUpBy: #('keeper').
	{ self keeper. self operator } do: [ :caller |
		self assert: (give value: 2 value: 1 value: 2 value: caller) equals: 'this caller is not authorized to decide about lost changes' ].
	self assert: (give value: 2 value: 1 value: 2 value: self judge) equals: 'this caller has no right in a restoration'.
	authority restores: TesseraProfile restoreActivation.
	0 to: 2 do: [ :kind | self assert: ((give value: kind value: 1 value: 2 value: self operator) beginsWith: 'restoring is disabled') ]
]

{ #category : #tests }
TesseraLineagesTest >> testWhoOrderedStaysRecorded [
	"T102. An order is recorded before a home gets it, with the caller, the home, what it is about and the digests of its evidence and of itself; once under each request key, however often it comes with that; the record is there after the authority started again, and the giving up of the old body leaves it."
	| var authority report decision expected size |
	authority := self restored.
	report := self orderOfKind: 1 named: 4.
	decision := self orderOfKind: 2 named: 5.
	size := authority journal size.
	authority take: report for: 1 in: 2 caller: self operator key: (self bytes: 60).
	authority take: report for: 1 in: 2 caller: self operator key: (self bytes: 60).
	authority take: report for: 1 in: 2 caller: self operator key: (self bytes: 61).
	self assert: (self refusalOf: [ authority take: (self orderOfKind: 1 named: 6) for: 1 in: 2 caller: self operator key: (self bytes: 60) ]) equals: 'the key names another request'.
	authority take: decision for: 1 in: 2 caller: self judge key: (self bytes: 60).
	self assert: authority journal size - size equals: 3.
	expected := {
		{ self operator. 2. 2. 1. 1. nil. self bytes: 4. TesseraSha384 digestOf: report. false. false }.
		{ self operator. 2. 2. 1. 1. nil. self bytes: 4. TesseraSha384 digestOf: report. false. false }.
		{ self judge. 2. 2. 1. 2. self keyIn: 1001. self bytes: 5. TesseraSha384 digestOf: decision. false. false } }.
	self assert: (authority lineages orders collect: [ :each | each asArray ]) asArray equals: expected.
	authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 62).
	authority := self authority.
	self assert: (authority lineages orders collect: [ :each | each asArray ]) asArray equals: expected.
	self assert: { (authority standingOfLineages at: 13) size. (authority standingOfLineages at: 14) } equals: { 3. 3 }.
	authority take: report for: 1 in: 2 caller: self operator key: (self bytes: 60).
	self assert: authority lineages orders size equals: 3
]

{ #category : #tests }
TesseraLineagesTest >> testWhoRestoredDoesNotDecideAboutWhatWasLost [
	"Finding 54 (T107). The operator ordered the restoration, and holds the right to decide as well: refused all the same, unless the deployment has declared that one person holds both, and then the record says so. Somebody else decides without that. A key of another home, and a session never issued, are refused."
	| var authority decide |
	authority := self restored.
	decide := [ :caller :session :byte | self refusalOf: [ authority take: (self decisionOn: (self keyIn: session) named: byte) for: 1 in: 2 caller: caller key: (self bytes: byte) ] ].
	authority restoredBy: #('operator') bodiesGivenUpBy: #() lossesDecidedBy: #('operator' 'judge') oneHolder: false.
	self assert: (decide value: self operator value: 1001 value: 80) equals: 'this caller had a part in the restoration that lost that change, and somebody else has to decide about it'.
	self assert: authority lineages orders isEmpty.
	self assert: (decide value: self judge value: 1001 value: 81) isNil.
	authority wasCarriedOut: (TesseraSha384 digestOf: (self decisionOn: (self keyIn: 1001) named: 81)) by: 1 in: 2.
	self assert: (decide value: self judge value: 9999 value: 82) equals: 'no session 9999'.
	self assert: (self refusalOf: [ authority take: (self decisionOn: (TesseraTce encode: { 10. 1. 2. #[1]. 1001. #[7] }) named: 1) for: 1 in: 2 caller: self judge key: (self bytes: 83) ]) equals: 'that request is of home 2'.
	authority restoredBy: #('operator') bodiesGivenUpBy: #() lossesDecidedBy: #('operator') oneHolder: true.
	self assert: (authority standingOfLineages at: 15).
	self assert: (decide value: self operator value: 1001 value: 84) equals: 'it was decided about that request already, by judge in lineage 2'.
	self assert: (decide value: self operator value: 1002 value: 84) isNil.
	self assert: (authority lineages orders collect: [ :each | { each first. each at: 9 } ]) asArray equals: { { self judge. false }. { self operator. true } }.
	authority := self authority.
	authority restoredBy: #('operator') bodiesGivenUpBy: #() lossesDecidedBy: #('operator') oneHolder: false.
	self assert: (self refusalOf: [ authority take: (self decisionOn: (self keyIn: 1002) named: 85) for: 1 in: 2 caller: self operator key: (self bytes: 85) ])
		equals: 'this caller had a part in the restoration that lost that change, and somebody else has to decide about it'
]

{ #category : #tests }
TesseraLineagesTest >> testWhoHadAPartInARestoration [
	"Finding 54 (T107): whoever reserved the lineage that came to be, fenced, said what was kept, declared the baseline, or had a home commit a reconciliation; not whoever reserved one that another took the place of, or that was withdrawn; and only as to the lineages before."
	| var authority digest had other |
	other := 'second' utf8Encoded.
	authority := self readyToFence.
	authority restoredBy: #('operator' 'second') bodiesGivenUpBy: #() lossesDecidedBy: #() oneHolder: false.
	had := [ :since | { self operator. other } collect: [ :each | authority lineages restored: each since: since ] ].
	self assert: (had value: 1) asArray = { false. false } description: 'a lineage that is only reserved has lost nothing'.
	digest := (authority lineages at: 2) groups first last last.
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. digest } } caller: other key: (self bytes: 90).
	self assert: authority lineages reserved equals: 3.
	authority fenceLineage: 1 caller: other key: (self bytes: 91).
	self assert: (had value: 1) asArray = { false. true } description: 'the operator''s reservation was replaced'.
	self assert: (had value: 3) asArray equals: { false. false }.
	authority := self authority.
	self assert: (had value: 1) asArray equals: { false. true }
]

{ #category : #tests }
TesseraLineagesTest >> testEachPartInARestorationCounts [
	"Finding 54 (T107): each act under the right to restore by a caller of its own, and the same after the authority started again; who only said a backup destroyed, or whose reservation was withdrawn, had none."
	| var authority names bytes had digest recovered |
	names := #('takes back' 'reserves' 'fences' 'keeps' 'recovers' 'declares' 'settles' 'destroys').
	bytes := (names collect: [ :each | each utf8Encoded ]) asArray.
	authority := self authority.
	authority restoredBy: names bodiesGivenUpBy: #() lossesDecidedBy: #('settles') oneHolder: false.
	authority ensureGenesisHome.
	authority issueSessionTo: 'alice' utf8Encoded.
	digest := self register: (self backupOf: #(1) group: 1 lineage: 1 at: 5) at: authority.
	authority requestLease: (self lease: (self machine: 1 of: 1) group: 1 storage: 1 id: 1) at: 1000000.
	authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000.
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 3. digest } } caller: bytes first key: (self bytes: 1).
	authority withdrawReservationOf: 2 caller: bytes first key: (self bytes: 2).
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. digest } } caller: (bytes at: 2) key: (self bytes: 1).
	authority fenceLineage: 1 caller: (bytes at: 3) key: (self bytes: 1).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 2.
	authority keep: (self machine: 1 of: 1) of: 1 in: 1 as: 2 digest: (TesseraSha384 digestOf: #[1]) caller: (bytes at: 4) key: (self bytes: 1).
	recovered := self backupOf: #(1) group: 1 lineage: 1 at: 9.
	authority recoverGroup: 2 in: 3 from: recovered bytes reading: 1 as: (self readOf: 1 at: authority) caller: (bytes at: 5) key: (self bytes: 1).
	1 to: 3 do: [ :each |
		authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each).
		authority showStorage: (self bytes: 20 + each) of: (self machine: each of: 2) in: 2 ].
	authority declareBaselineOf: 3 accepting: #() caller: (bytes at: 6) key: (self bytes: 1).
	had := [ (bytes select: [ :each | authority lineages restored: each since: 1 ]) collect: [ :each | each utf8Decoded ] ].
	self assert: had value asArray equals: { 'reserves'. 'fences'. 'keeps'. 'recovers'. 'declares' }.
	authority take: (self orderOfKind: 0 named: 1) for: 1 in: 2 caller: (bytes at: 7) key: (self bytes: 1).
	authority take: (self decisionOn: (self keyIn: 1001) named: 1) for: 1 in: 2 caller: (bytes at: 7) key: (self bytes: 1).
	self assert: had value size = 5 description: 'to look, and to decide, are no part'.
	authority take: (self orderOfKind: 1 named: 1) for: 1 in: 2 caller: (bytes at: 7) key: (self bytes: 2).
	authority destroyBackup: digest caller: (bytes at: 8) key: (self bytes: 1).
	self assert: had value asArray equals: { 'reserves'. 'fences'. 'keeps'. 'recovers'. 'declares'. 'settles' }.
	authority := self authority.
	self assert: had value asArray equals: { 'reserves'. 'fences'. 'keeps'. 'recovers'. 'declares'. 'settles' }
]

{ #category : #tests }
TesseraLineagesTest >> testNoBodyIsGivenUpWhileALineageIsReserved [
	"Finding 51 (T105): a restoration is under way from the reservation of its lineage, when the lineage before is still the current one and in service. Withdrawn before any fence, the present lineage goes on, the body may be given up, and the number is spent."
	| var authority digest give |
	authority := self restored.
	digest := (authority lineages at: 2) groups first last last.
	give := [ :byte | self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: byte) ] ].
	self assert: (authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. digest } } caller: self operator key: (self bytes: 165)) first equals: 3.
	self assert: (give value: 166) equals: 'lineage 3 is reserved, and may still need what the machines of lineage 1 kept: withdraw the reservation, or wait until that lineage is in service'.
	self assert: (self refusalOf: [ authority withdrawReservationOf: 3 caller: self keeper key: (self bytes: 167) ]) equals: 'this caller is not authorized to order a restoration'.
	self assert: (self refusalOf: [ authority withdrawReservationOf: 2 caller: self operator key: (self bytes: 167) ]) equals: 'lineage 2 is not reserved'.
	self assert: (authority withdrawReservationOf: 3 caller: self operator key: (self bytes: 167)) equals: 3.
	self assert: (authority withdrawReservationOf: 3 caller: self operator key: (self bytes: 167)) equals: 3.
	self assert: (self refusalOf: [ authority withdrawReservationOf: 3 caller: self operator key: (self bytes: 168) ]) equals: 'lineage 3 is not reserved'.
	authority := self authority.
	self assert: { authority lineage. authority lineages reserved } equals: { 2. nil }.
	self assert: (self refusalOf: [ authority fenceLineage: 2 caller: self operator key: (self bytes: 169) ]) equals: 'no lineage is reserved to take the place of lineage 2'.
	self assert: (authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. digest } } caller: self operator key: (self bytes: 170)) first equals: 4.
	self assert: (give value: 166) isNil not.
	self assert: (authority withdrawReservationOf: 4 caller: self operator key: (self bytes: 171)) equals: 4.
	self assert: (give value: 166) isNil
]

{ #category : #tests }
TesseraLineagesTest >> testWhatIsNoOrderIsRefused [
	"Before anything is recorded, and before a home sees it."
	| authority |
	authority := self restored.
	{ #[]. #[1 2 3]. TesseraTce encode: 1. TesseraTce encode: { 3. #[]. 1 }. TesseraTce encode: { 1. #[1] }. TesseraTce encode: { 1. { 1. 2. 3 } }. TesseraTce encode: { 1. { 1. #(). #(). 7. #(). #() } }.
		TesseraTce encode: { 2. #[1] }. TesseraTce encode: { 2. 1. #[1] }. TesseraTce encode: { 2. #[1]. 1 }. TesseraTce encode: { 0. #[] }. TesseraTce encode: { 0. 1. 1 } } do: [ :bytes |
			self assert: (self refusalOf: [ authority take: bytes for: 1 in: 2 caller: self operator key: (self bytes: 70) ]) equals: 'these bytes are no order for a home' ].
	{ #[1]. TesseraTce encode: 7. TesseraTce encode: { 10. 1. 1. #[1]. 1001 }. TesseraTce encode: { 11. 1. 1. #[1]. 1001. #[7] }. TesseraTce encode: { 10. 1. 1. #[1]. 'x' utf8Encoded. #[7] } } do: [ :bytes |
		self assert: (self refusalOf: [ authority take: (self decisionOn: bytes named: 1) for: 1 in: 2 caller: self judge key: (self bytes: 70) ]) equals: 'these bytes are no order for a home' ].
	self assert: authority lineages orders equals: #() asArray
]

{ #category : #tests }
TesseraLineagesTest >> testABodyIsGivenUpByItsOwnRightAndNotBeforeTheBaseline [
	"§6.4.3, 'Giving the body up': an act of its own, refused before the restoration has declared its baseline; the fence outlives it, and no backup of the lineage is registered any more."
	| var authority give late |
	give := [ :caller :key | self refusalOf: [ authority giveUpBodyOf: 1 caller: caller key: (self bytes: key) ] ].
	authority := self installed.
	self assert: (give value: self operator value: 8) equals: 'this caller is not authorized to give up a lineage''s body'.
	self assert: (give value: self keeper value: 8) equals: 'lineage 2 has not declared its baseline yet, and may still need what the machines of lineage 1 kept'.
	self assert: (self refusalOf: [ authority giveUpBodyOf: 2 caller: self keeper key: (self bytes: 8) ]) equals: 'lineage 2 is not fenced'.
	self showAll: authority.
	authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3).
	late := self backupOf: #(1) group: 1 lineage: 1 at: 9.
	self assert: (self refusalOf: [ self register: late at: authority ]) isNil description: 'one made before the fence may be registered late'.
	self assert: (give value: self keeper value: 8) isNil.
	self assert: (give value: self keeper value: 8) isNil.
	self assert: (give value: self keeper value: 9) equals: 'the body of lineage 1 is given up already'.
	self assert: (self refusalOf: [ self register: (self backupOf: #(1) group: 1 lineage: 1 at: 10) at: authority ]) equals: 'the body of lineage 1 is given up'.
	self assert: (TesseraStatement fromSigned: authority fenceStatement) body first equals: { { 1. 1. 1002 } }
]

{ #category : #tests }
TesseraLineagesTest >> testRestoringOnceMoreFromTheSameBackup [
	"§6.4.4, 'Restoring more than once': lineage 2 loses its majority before it is in service and has no backup of its own. Lineage 3 starts from lineage 1's. A session belongs to the lineage that issued it, and one that issued none gives its fence to no session."
	| authority digest statement |
	authority := self installed.
	digest := (authority lineages at: 2) groups first last last.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. digest } } caller: self operator key: (self bytes: 11).
	self assert: (self refusalOf: [ authority destroyBackup: digest caller: self operator key: (self bytes: 12) ]) equals: 'the reserved lineage starts from that backup: reserve another in its place first'.
	statement := TesseraStatement fromSigned: (authority fenceLineage: 2 caller: self operator key: (self bytes: 13)).
	self assert: statement body equals: { { { 1. 1. 1002 }. { 2. 2. 1002 } }. 0 }.
	self assert: ((authority standingOfLineages at: 10) collect: [ :each | TesseraTce encode: (each at: 3) ]) asArray equals: { TesseraTce encode: { { 1. 0. nil } }. TesseraTce encode: { { 2. 5. { 1. 1. digest } } } }.
	self sayLost: 2 at: authority.
	authority issueSessionTo: 'carol' utf8Encoded.
	self assert: (authority lineageOfSession: 1002) equals: 1.
	self assert: (authority lineageOfSession: 1003) equals: 3.
	self assert: authority lineages activationAt = (1000000 + (TesseraProfile leaseGuardMicrosFor: TesseraProfile leaseDurationMicros)) description: 'lineage 2 gave no lease, and lineage 1''s wait still counts'.
	1 to: 2 do: [ :each |
		authority confirmBackupTo: (self machine: each of: 3) in: 3 storage: (self bytes: 30 + each).
		authority showStorage: (self bytes: 30 + each) of: (self machine: each of: 3) in: 3 ].
	authority declareBaselineOf: 3 accepting: { { 3. self machine: 3 of: 3 } } caller: self operator key: (self bytes: 14).
	authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 15).
	authority giveUpBodyOf: 2 caller: self keeper key: (self bytes: 16).
	self assert: (authority destroyBackup: digest caller: self operator key: (self bytes: 17)) equals: digest.
	self assert: (self refusalOf: [ authority reserveLineageFor: 3 groups: { { 4. self machinesOf: 4. digest } } caller: self operator key: (self bytes: 18) ]) equals: 'group 4 names no registered backup'
]

{ #category : #tests }
TesseraLineagesTest >> testAtMostSixtyFourLineagesAreFenced [
	"The approved formats, 4: the bound is met at the reservation, while the present lineage still serves."
	| authority digest |
	authority := self authority.
	authority ensureGenesisHome.
	digest := self register: (self backupOf: #(1) group: 1 lineage: 1 at: 5) at: authority.
	1 to: 64 do: [ :each |
		authority reserveLineageFor: each groups: { { each + 1. self machinesOf: each + 1. digest } } caller: self operator key: (self bytes: 1) , (self bytes: each).
		authority fenceLineage: each caller: self operator key: (self bytes: 2) , (self bytes: each) ].
	self assert: authority lineages fences size equals: 64.
	self assert: authority lineage equals: 65.
	self
		assert: (self refusalOf: [ authority reserveLineageFor: 65 groups: { { 66. self machinesOf: 66. digest } } caller: self operator key: (self bytes: 3) ])
		equals: '64 lineages are fenced, and no further one may be'
]

{ #category : #tests }
TesseraLineagesTest >> testWhatARegistrationRefuses [
	"§6.5.5, 'Artifacts that outlive their group': the authority verifies the word of a replica of that group when the backup is made. Each word here is wrong in one place."
	| authority backup credential word register |
	authority := self authority.
	authority ensureGenesisHome.
	backup := self backupOf: #(1) group: 1 lineage: 1 at: 5.
	credential := self credentialOf: (self machine: 1 of: 1) group: 1 lineage: 1.
	word := [ :type :group :epoch :body | self wordOf: credential type: type group: group epoch: epoch lineage: 1 body: body ].
	register := [ :its :signed :by | self refusalOf: [ authority registerBackup: its bytes statement: signed credential: by ] ].
	#(#(12 1) #(11 2)) do: [ :each |
		self assert: (register value: backup value: (word value: each first value: 1 value: each last value: backup digest) value: credential) equals: 'that statement does not speak of this backup' ].
	self assert: (register value: backup value: (word value: 11 value: 1 value: 1 value: (self backupOf: #(1) group: 1 lineage: 1 at: 6) digest) value: credential) equals: 'that statement does not speak of this backup'.
	self should: [ register value: backup value: (word value: 11 value: 2 value: 1 value: backup digest) value: credential ] raise: TesseraTrustRefused.
	self should: [ register value: backup value: (self wordOf: (self credentialOf: (self machine: 1 of: 1) group: 1 lineage: 2) type: 11 group: 1 epoch: 1 lineage: 2 body: backup digest) value: (self credentialOf: (self machine: 1 of: 1) group: 1 lineage: 2) ] raise: TesseraTrustRefused.
	self assert: (self refusalOf: [ self register: (self backupOf: #(1 2) group: 1 lineage: 1 at: 5) at: authority ]) equals: 'no home 2 in timeline 1'.
	self assert: (self refusalOf: [ self register: (self backupOf: #(1) group: 2 lineage: 1 at: 5) at: authority ]) equals: 'no group 2 in lineage 1'.
	self assert: (register value: backup value: (self wordOf: (self credentialOf: 'node-9' utf8Encoded group: 1 lineage: 1) type: 11 group: 1 epoch: 1 lineage: 1 body: backup digest) value: (self credentialOf: 'node-9' utf8Encoded group: 1 lineage: 1)) equals: 'that machine is no voter of the group'.
	self assert: (register value: backup value: (word value: 11 value: 1 value: 1 value: backup digest) value: credential) isNil.
	self assert: (self register: backup at: authority) equals: backup digest.
	authority destroyBackup: backup digest caller: self operator key: (self bytes: 1).
	self assert: (self refusalOf: [ self register: backup at: authority ]) equals: 'that backup was destroyed'
]

{ #category : #tests }
TesseraLineagesTest >> testNothingIsRestoredUnlessItIsSwitchedOn [
	"Appendix A, Restore fencing: activation is disabled in the profile, and nobody has either right unless the deployment names them. A backup may be registered all the same: one that is not can never be restored."
	| authority digest |
	authority := TesseraAuthority new
		setDeployment: 'deployment-1' utf8Encoded machines: TesseraAuthority defaultMachines lease: TesseraProfile leaseDurationMicros journal: TesseraAuthorityJournal inMemory;
		yourself.
	authority ensureGenesisHome.
	digest := self register: (self backupOf: #(1) group: 1 lineage: 1 at: 5) at: authority.
	authority restoredBy: #('operator') bodiesGivenUpBy: #('keeper').
	self assert: ((self refusalOf: [ authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. digest } } caller: self operator key: (self bytes: 1) ]) beginsWith: 'restoring is disabled in profile ').
	self assert: ((self refusalOf: [ authority fenceLineage: 1 caller: self operator key: (self bytes: 2) ]) beginsWith: 'restoring is disabled in profile ').
	self assert: ((self refusalOf: [ authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21) ]) beginsWith: 'restoring is disabled in profile ').
	self assert: (self refusalOf: [ authority fenceStatement ]) equals: 'no lineage is fenced'.
	authority restores: true.
	authority restoredBy: #() bodiesGivenUpBy: #().
	self assert: (self refusalOf: [ authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. digest } } caller: self operator key: (self bytes: 1) ]) equals: 'this caller is not authorized to order a restoration'.
	self assert: (self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 1) ]) equals: 'this caller is not authorized to give up a lineage''s body'
]

{ #category : #tests }
TesseraLineagesTest >> testARestoredHomeHasNewRanges [
	"§1.1.1: the old incarnation's ranges stay spent as a whole; the new group's leader gets further ones for the home's next incarnation, and the old one's gets none."
	| authority old new |
	authority := self readyToFence.
	old := authority rangesOf: 1.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	self assert: (authority incarnationOf: 1) equals: 2.
	self assert: (self refusalOf: [ authority range: 2 of: #oids for: 1 incarnation: 1 ]) equals: 'incarnation 1 is not the current one of home 1'.
	new := authority range: 1 of: #oids for: 1 incarnation: 2.
	self assert: new first equals: old first last + 1.
	self assert: (authority homeOfOid: (TesseraOids oidOfHome: 1 serial: 5)) equals: 1
]

{ #category : #tests }
TesseraLineagesTest >> testNoHomeIsLeftBehindUnsaidByTheFence [
	"The reservation's answer names the homes that would be lost. One that was created after it, and one that a backup registered since holds, are in no answer: the fence is refused, and a new reservation says it."
	| authority digest fence |
	authority := self readyToFence.
	digest := (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest.
	fence := [ :key | self refusalOf: [ authority fenceLineage: 1 caller: self operator key: (self bytes: key) ] ].
	authority createHome.
	self assert: ((fence value: 2) includesSubstring: 'home 2 was created since the reservation').
	self assert: (authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. digest } } caller: self operator key: (self bytes: 3)) last asArray equals: { 2 }.
	self register: (self backupOf: #(2) group: 1 lineage: 1 at: 9) at: authority.
	self assert: ((fence value: 2) includesSubstring: 'home 2 stands in a registered backup').
	self assert: authority lineage equals: 1
]

{ #category : #tests }
TesseraLineagesTest >> testAGroupBeginsFromTheStateThatWasRecovered [
	"Between the end of the old lineage's leases and the first confirmation, on the order of whoever may restore, and with nothing less than the backup holds. The confirmation to each machine then names the recovered state, also after a start of the authority."
	| authority recovered refusal digest var word size |
	recovered := self backupOf: #(1) group: 1 lineage: 1 at: 9.
	authority := self readyToFence.
	refusal := [ :lineage :group :backup :caller | (self refusalOf: [ authority recoverGroup: group in: lineage from: backup bytes reading: 1 as: (self readOf: 1 at: authority) caller: caller key: (self bytes: 7) ]) ifNil: [ '' ] ].
	self assert: ((refusal value: 2 value: 2 value: recovered value: self operator) includesSubstring: 'lineage 2 is not the current one').
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	self assert: ((refusal value: 2 value: 2 value: recovered value: self operator) includesSubstring: 'may still be in force').
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 2.
	self deny: (refusal value: 2 value: 2 value: recovered value: 'alice' utf8Encoded) = ''.
	self assert: ((refusal value: 2 value: 3 value: recovered value: self operator) includesSubstring: 'no group 3').
	self assert: ((refusal value: 2 value: 2 value: (self backupOf: #(1) group: 2 lineage: 1 at: 9) value: self operator) includesSubstring: 'no state of the group').
	self assert: ((refusal value: 2 value: 2 value: (self backupOf: #(1) group: 1 lineage: 1 at: 4) value: self operator) includesSubstring: 'lacks something').
	self assert: ((refusal value: 2 value: 2 value: (self backupOf: #(7) group: 1 lineage: 1 at: 9) value: self operator) includesSubstring: 'no home 7').
	self assert: (refusal value: 2 value: 2 value: recovered value: self operator) equals: 'no voter of lineage 1 that group 2 could go on from is kept'.
	self sayKept: 1 of: 1 in: 1 at: authority.
	digest := authority recoverGroup: 2 in: 2 from: recovered bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 7).
	self assert: digest equals: recovered digest.
	self assert: (authority recoverGroup: 2 in: 2 from: recovered bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 7)) equals: digest.
	word := TesseraStatement fromSigned: (authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21)) first.
	self assert: word body asArray equals: { 1. 1. recovered position. recovered digest }.
	size := authority journal size.
	self assert: (authority recoverGroup: 2 in: 2 from: recovered bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 9)) equals: digest.
	self assert: authority journal size = size description: 'it stands already: a lost file was written again'.
	self assert: ((refusal value: 2 value: 2 value: (self backupOf: #(1) group: 1 lineage: 1 at: 12) value: self operator) includesSubstring: 'the key names another request').
	self assert: ((self refusalOf: [ authority recoverGroup: 2 in: 2 from: (self backupOf: #(1) group: 1 lineage: 1 at: 12) bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 8) ]) includesSubstring: 'has its backup already').
	authority crash.
	authority restart.
	word := TesseraStatement fromSigned: (authority confirmBackupTo: (self machine: 2 of: 2) in: 2 storage: (self bytes: 22)) first.
	self assert: word body last equals: recovered digest
]

{ #category : #tests }
TesseraLineagesTest >> testARecoveredStateBringsNoHomeIntoTwoGroups [
	"The approved formats, 3: within a new lineage each home is restored into one group only. Group 2 is to begin from home 1's backup and group 3 from home 2's; the state recovered for group 2 holds home 2 as well."
	| authority one two |
	authority := self authority.
	authority ensureGenesisHomes: 2.
	one := self register: (self backupOf: #(1) group: 1 lineage: 1 at: 5) at: authority.
	two := self register: (self backupOf: #(2) group: 1 lineage: 1 at: 6) at: authority.
	authority requestLease: (self lease: (self machine: 1 of: 1) group: 1 storage: 1 id: 1) at: 1000000.
	authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000.
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. one }. { 3. self machinesOf: 3. two } } caller: self operator key: (self bytes: 1).
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 2.
	self sayKept: 1 of: 1 in: 1 at: authority.
	self assert: ((self refusalOf: [ authority recoverGroup: 2 in: 2 from: (self backupOf: #(1 2) group: 1 lineage: 1 at: 9) bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 7) ]) includesSubstring: 'into two groups').
	self assert: (authority recoverGroup: 2 in: 2 from: (self backupOf: #(1) group: 1 lineage: 1 at: 9) bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 8)) equals: (self backupOf: #(1) group: 1 lineage: 1 at: 9) digest
]

{ #category : #tests }
TesseraLineagesTest >> testAStateOfTheLineageBetween [
	"Lineage 2 begins from lineage 1's backup and serves; lineage 3 begins from the same one, no other having been made, and then from what lineage 2's voters show. That is a state of lineage 2's group, whose body has to be there; lineage 1's is not given up meanwhile, though lineage 2 had declared its baseline (T103): lineage 3 may still need it. Another group of lineage 2 is none that began from that backup."
	| authority digest recover |
	authority := self restored.
	digest := (authority lineages at: 2) groups first last last.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. digest } } caller: self operator key: (self bytes: 11).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 12).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 9.
	self assert: (self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 13) ]) equals: 'lineage 3 has not declared its baseline yet, and may still need what the machines of lineage 1 kept'.
	self assert: (authority lineages at: 1) hasBody.
	recover := [ :group :of :key | self refusalOf: [ authority recoverGroup: 3 in: 3 from: (self backupOf: #(1) group: group lineage: of at: 40) bytes reading: 2 as: (self readOf: 2 at: authority) caller: self operator key: (self bytes: key) ] ].
	self assert: (recover value: 1 value: 1 value: 14) equals: 'that is no state of the group that this one starts from'.
	self assert: (recover value: 7 value: 2 value: 15) equals: 'that is no state of the group that this one starts from'.
	self assert: (recover value: 1 value: 7 value: 16) equals: 'that is no state of the group that this one starts from'.
	self assert: (recover value: 2 value: 2 value: 17) equals: 'no voter of lineage 2 that group 3 could go on from is kept'.
	self sayKept: 1 of: 2 in: 2 at: authority.
	self assert: (recover value: 2 value: 2 value: 17) equals: 'nobody said yet what became of r2-node-2 of lineage 2, r2-node-3 of lineage 2: what is taken now may shut it out'.
	2 to: 3 do: [ :each | authority keep: (self machine: each of: 2) of: 2 in: 2 as: 0 digest: nil caller: self operator key: (self bytes: 240 + each) ].
	self assert: (recover value: 2 value: 2 value: 17) isNil.
	self assert: ((authority lineages current groupNumbered: 3) at: 3) asArray equals: { 2. 2. (self backupOf: #(1) group: 2 lineage: 2 at: 40) digest }
]

{ #category : #tests }
TesseraLineagesTest >> testAStateOfAnotherGroupOfTheLineageBetween [
	"Group 3 of lineage 2 began from home 2's backup, and group 4 of lineage 3 is to begin from home 1's."
	| authority one two |
	authority := self authority.
	authority ensureGenesisHomes: 2.
	one := self register: (self backupOf: #(1) group: 1 lineage: 1 at: 5) at: authority.
	two := self register: (self backupOf: #(2) group: 1 lineage: 1 at: 6) at: authority.
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. one }. { 3. self machinesOf: 3. two } } caller: self operator key: (self bytes: 1).
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	2 to: 3 do: [ :group | authority confirmBackupTo: (self machine: 1 of: group) in: group storage: (self bytes: 20 + group) ].
	authority reserveLineageFor: 2 groups: { { 4. self machinesOf: 4. one }. { 5. self machinesOf: 5. two } } caller: self operator key: (self bytes: 3).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 4).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 9.
	2 to: 3 do: [ :group | self sayKept: 1 of: group in: 2 at: authority ].
	self assert: (self refusalOf: [ authority recoverGroup: 4 in: 3 from: (self backupOf: #(1) group: 3 lineage: 2 at: 40) bytes reading: 2 as: (self readOf: 2 at: authority) caller: self operator key: (self bytes: 5) ]) equals: 'that is no state of the group that this one starts from'.
	self assert: (self refusalOf: [ authority recoverGroup: 4 in: 3 from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) bytes reading: 2 as: (TesseraLineages digestOfRows: ((authority lineages keptOf: 2) select: [ :row | row first = 2 ])) caller: self operator key: (self bytes: 6) ]) isNil
]

{ #category : #'review-tm9d' }
TesseraLineagesTest >> testAStateOfAGroupThatBeganFromARecoveredOne [
	"Lineage 2 began from what lineage 1's voters showed beyond the backup (record 127), served, and is given up before a backup of its own was made. Lineage 3 is reserved with the one backup that a machine ever made, and may begin from what lineage 2's voters show."
	| authority digest recovered refused |
	authority := self readyToFence.
	digest := (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest.
	recovered := self backupOf: #(1) group: 1 lineage: 1 at: 9.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 2.
	self sayKept: 1 of: 1 in: 1 at: authority.
	authority recoverGroup: 2 in: 2 from: recovered bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 7).
	authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21).
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. digest } } caller: self operator key: (self bytes: 11).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 12).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 9.
	self sayKept: 1 of: 2 in: 2 at: authority.
	refused := self refusalOf: [ authority recoverGroup: 3 in: 3 from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) bytes reading: 2 as: (self readOf: 2 at: authority) caller: self operator key: (self bytes: 17) ].
	self assert: refused isNil description: refused printString
]

{ #category : #'review-tm9d' }
TesseraLineagesTest >> testARecoveredStateMayBeNamedInAReservation [
	"The state that lineage 2 began from, which no machine registered, is one that lineage 3 can begin from."
	| authority recovered |
	authority := self readyToFence.
	recovered := self backupOf: #(1) group: 1 lineage: 1 at: 9.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 2.
	self sayKept: 1 of: 1 in: 1 at: authority.
	authority recoverGroup: 2 in: 2 from: recovered bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 7).
	authority confirmBackupTo: (self machine: 1 of: 2) in: 2 storage: (self bytes: 21).
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. recovered digest } } caller: self operator key: (self bytes: 11).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 12).
	authority advanceTo: 1000000 + TesseraProfile leaseDurationMicros * 9.
	self sayKept: 1 of: 2 in: 2 at: authority.
	self assert: (self refusalOf: [ authority recoverGroup: 3 in: 3 from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) bytes reading: 2 as: (self readOf: 2 at: authority) caller: self operator key: (self bytes: 17) ]) isNil
]

{ #category : #tests }
TesseraLineagesTest >> testEachOrderIsRecordedWithItsRequestKey [
	"Finding 54: each order, and each decision, is recorded with the caller, its request key and the digest. The same one ordered anew under another key is given to the home again (TesseraRestorationDesk settle:as:home:group:by:key:), so that key has to name it from then on."
	| authority refused |
	authority := self restored.
	authority take: (self orderOfKind: 2 named: 5) for: 1 in: 2 caller: self judge key: (self bytes: 60).
	authority take: (self orderOfKind: 2 named: 5) for: 1 in: 2 caller: self judge key: (self bytes: 61).
	refused := [ :byte | self refusalOf: [ authority take: (self orderOfKind: 2 named: 6) for: 1 in: 2 caller: self judge key: (self bytes: byte) ] ].
	self assert: (refused value: 60) equals: 'the key names another request'.
	self assert: (refused value: 61) equals: 'the key names another request'
]

{ #category : #tests }
TesseraLineagesTest >> testADecisionStandsOnceItsHomeCarriedItOut [
	"Finding 54: nobody decides anew about a request, in a later lineage neither, and the same decision may be given again. One that was only ordered is none yet, since its home may refuse it; who gave it stays recorded."
	| var authority first decide var told size |
	authority := self restored.
	first := self orderOfKind: 2 named: 5.
	decide := [ :byte :key | self refusalOf: [ authority take: (self orderOfKind: 2 named: byte) for: 1 in: 2 caller: self judge key: (self bytes: key) ] ].
	told := [ ((authority decisionsAbout: 1 from: 1) first collect: [ :each | { (each at: 4) first. each last } ]) asArray ].
	self assert: (decide value: 5 value: 60) isNil.
	self assert: (decide value: 6 value: 61) isNil.
	size := authority journal size.
	authority wasCarriedOut: (TesseraSha384 digestOf: #[1]) by: 1 in: 2.
	authority wasCarriedOut: (TesseraSha384 digestOf: first) by: 2 in: 2.
	authority wasCarriedOut: (TesseraSha384 digestOf: first) by: 1 in: 3.
	self assert: told value equals: { { 5. false }. { 6. false } }.
	self assert: authority journal size = size description: 'a word about nothing that was ordered is not recorded'.
	authority take: (self orderOfKind: 1 named: 4) for: 1 in: 2 caller: self operator key: (self bytes: 65).
	authority wasCarriedOut: (TesseraSha384 digestOf: (self orderOfKind: 1 named: 4)) by: 1 in: 2.
	authority wasCarriedOut: (TesseraSha384 digestOf: first) by: 1 in: 2.
	told := [ | before |
		before := authority journal size.
		authority wasCarriedOut: (TesseraSha384 digestOf: first) by: 1 in: 2.
		{ authority journal size - before. ((authority decisionsAbout: 1 from: 1) first collect: [ :each | each last ]) asArray } ].
	self assert: told value equals: { 0. { true. false } }.
	self assert: (decide value: 6 value: 62) equals: 'it was decided about that request already, by judge in lineage 2'.
	self assert: (decide value: 5 value: 63) isNil.
	authority := self authority.
	self assert: told value equals: { 0. { true. false. false } }.
	self assert: (authority lineages orders collect: [ :each | each last ]) asArray equals: { true. false. false. false }.
	self assert: (authority decisionsAbout: 2 from: 1) asArray equals: { #() asArray. nil }.
	self assert: (decide value: 6 value: 64) equals: 'it was decided about that request already, by judge in lineage 2'
]

{ #category : #tests }
TesseraLineagesTest >> testNoDecisionAboutWhatIsNoKey [
	"Bytes that no home can take for a KEY of its own are recorded for good as a decision, and standing lists them so: a caller and a token that are no bytes, a timeline that the deployment has not."
	| authority told |
	authority := self restored.
	told := ({ { 10. 1. 1. nil. 1001. nil }. { 10. 99. 1. #[1]. 1001. #[7] } } collect: [ :key |
		self refusalOf: [ authority take: (self decisionOn: (TesseraTce encode: key) named: 1) for: 1 in: 2 caller: self judge key: (self bytes: 70 + (key at: 2)) ] ]) asArray.
	self assert: { told. (authority standingOfLineages at: 14) } equals: { { 'these bytes are no order for a home'. 'these bytes are no order for a home' }. 0 }
]

{ #category : #tests }
TesseraLineagesTest >> testThreeLineagesAndTheirRestorers [
	"'operator' restores into lineage 2 and 'second' into lineage 3: about a request of lineage 1 neither decides, about one of lineage 2 'operator' may and 'second' may not; the same after a start. No body is given up from the reservation of lineage 3 to its baseline, at whatever moment the authority starts again, and the withdrawal of a reservation before that baseline changes nothing."
	| var authority digest second decide give |
	second := 'second' utf8Encoded.
	authority := self restored.
	authority issueSessionTo: 'carol' utf8Encoded.
	digest := (authority lineages at: 2) groups first last last.
	give := [ :byte | self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: byte) ] ].
	authority restoredBy: #('operator' 'second') bodiesGivenUpBy: #('keeper') lossesDecidedBy: #('operator' 'second' 'judge') oneHolder: false.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. digest } } caller: second key: (self bytes: 100).
	self assert: (give value: 101) notNil.
	authority fenceLineage: 2 caller: second key: (self bytes: 102).
	self assert: (give value: 101) notNil.
	authority reserveLineageFor: 3 groups: { { 4. self machinesOf: 4. digest } } caller: second key: (self bytes: 103).
	authority := self authority.
	authority restoredBy: #('operator' 'second') bodiesGivenUpBy: #('keeper') lossesDecidedBy: #('operator' 'second' 'judge') oneHolder: false.
	self assert: (give value: 101) notNil.
	authority withdrawReservationOf: 4 caller: second key: (self bytes: 104).
	self assert: (give value: 101) equals: 'lineage 3 has not declared its baseline yet, and may still need what the machines of lineage 1 kept'.
	{ 1. 2 } do: [ :old | 1 to: 3 do: [ :each | authority keep: (self machine: each of: old) of: old in: old as: 0 digest: nil caller: second key: (self bytes: old * 10 + 110 + each) ] ].
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 9).
	1 to: 3 do: [ :each |
		authority confirmBackupTo: (self machine: each of: 3) in: 3 storage: (self bytes: 30 + each).
		authority showStorage: (self bytes: 30 + each) of: (self machine: each of: 3) in: 3 ].
	authority declareBaselineOf: 3 accepting: #() caller: second key: (self bytes: 105).
	decide := [ :caller :session :byte | (self refusalOf: [ authority take: (self decisionOn: (self keyIn: session) named: byte) for: 1 in: 3 caller: caller key: (self bytes: byte) ]) isNil ].
	self assert: { authority lineageOfSession: 1002. authority lineageOfSession: 1003 } equals: { 1. 2 }.
	self assert: { decide value: self operator value: 1002 value: 140. decide value: second value: 1002 value: 141. decide value: self judge value: 1002 value: 142 } equals: { false. false. true }.
	self assert: { decide value: self operator value: 1003 value: 143. decide value: second value: 1003 value: 144 } equals: { true. false }.
	self assert: (give value: 101) isNil
]

{ #category : #tests }
TesseraLineagesTest >> numberedDecision: aNumber [
	^ self decisionOn: (TesseraTce encode: { 10. 1. 1. 'alice' utf8Encoded. 1001. aNumber printString utf8Encoded }) named: 1
]

{ #category : #tests }
TesseraLineagesTest >> testAListOfDecisionsToldInPagesIsWhole [
	"1,001 decisions, told 500 at a time; between the pages one is carried out, and another is ordered."
	| authority told var from |
	authority := self restored.
	1 to: 1001 do: [ :i | authority take: (self numberedDecision: i) for: 1 in: 2 caller: self judge key: i printString utf8Encoded ].
	told := OrderedCollection new.
	from := 1.
	[ from isNil ] whileFalse: [ | page |
		page := authority decisionsAbout: 1 from: from.
		told add: page first size.
		from := page last.
		told size = 1 ifTrue: [
			authority wasCarriedOut: (TesseraSha384 digestOf: (self numberedDecision: 1)) by: 1 in: 2.
			authority take: (self numberedDecision: 1002) for: 1 in: 2 caller: self judge key: '1002' utf8Encoded ] ].
	self assert: told asArray equals: { 500. 500. 2 }
]

{ #category : #tests }
TesseraLineagesTest >> testAPageFarBehindTheListIsEmpty [
	"The number comes from the wire as it is (TesseraAuthorityWire isStep:), and the authority's loop handles a refusal alone."
	| authority told |
	authority := self restored.
	authority take: (self numberedDecision: 1) for: 1 in: 2 caller: self judge key: #[1].
	told := #(0 1 2 3 1000000) collect: [ :from | [ (authority decisionsAbout: 1 from: from) first size ] on: Error do: [ :e | e return: e class name asString ] ].
	self assert: told asArray equals: { 1. 1. 0. 0. 0 }
]

{ #category : #tests }
TesseraLineagesTest >> testADecisionStandsInALaterLineage [
	"Decided and carried out in lineage 2; and given to lineage 3's home again: that of lineage 2 stands, also after a start, and no other reason is taken."
	| var authority digest |
	authority := self restored.
	authority take: (self numberedDecision: 1) for: 1 in: 2 caller: self judge key: #[1].
	authority wasCarriedOut: (TesseraSha384 digestOf: (self numberedDecision: 1)) by: 1 in: 2.
	digest := (authority lineages at: 2) groups first last last.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. digest } } caller: self operator key: (self bytes: 150).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 152).
	self sayLost: 2 at: authority.
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 9).
	1 to: 3 do: [ :each |
		authority confirmBackupTo: (self machine: each of: 3) in: 3 storage: (self bytes: 30 + each).
		authority showStorage: (self bytes: 30 + each) of: (self machine: each of: 3) in: 3 ].
	authority declareBaselineOf: 3 accepting: #() caller: self operator key: (self bytes: 155).
	authority take: (self numberedDecision: 1) for: 1 in: 3 caller: self judge key: #[2].
	authority := self authority.
	authority wasCarriedOut: (TesseraSha384 digestOf: (self numberedDecision: 1)) by: 1 in: 3.
	self assert: ((authority lineages decisionAbout: (TesseraTce encode: { 10. 1. 1. 'alice' utf8Encoded. 1001. '1' utf8Encoded })) at: 2) equals: 2.
	self assert: (authority lineages orders collect: [ :each | each last ]) asArray equals: { true. true }.
	self assert: ((authority decisionsAbout: 1 from: 1) first collect: [ :each | { each at: 3. each last } ]) asArray equals: { { 2. true }. { 3. true } }.
	self assert: (self refusalOf: [ authority take: (self decisionOn: (TesseraTce encode: { 10. 1. 1. 'alice' utf8Encoded. 1001. '1' utf8Encoded }) named: 2) for: 1 in: 3 caller: self judge key: #[3] ]) equals: 'it was decided about that request already, by judge in lineage 2'
]

{ #category : #tests }
TesseraLineagesTest >> testADecisionStandsInTheNameOfWhoGaveItLast [
	"The judge's decision was refused by the home, which had no such finding. The judge then ordered a reconciliation, which brought it, and may not decide any more. Somebody else decides for the same reason, and the home carries that out."
	| var authority digest decision |
	authority := self restored.
	authority restoredBy: #('operator' 'judge') bodiesGivenUpBy: #() lossesDecidedBy: #('judge' 'second') oneHolder: false.
	decision := self decisionOn: (self keyIn: 1001) named: 7.
	digest := TesseraSha384 digestOf: decision.
	authority take: decision for: 1 in: 2 caller: self judge key: #[1].
	authority take: (self orderOfKind: 1 named: 4) for: 1 in: 2 caller: self judge key: #[2].
	self assert: (self refusalOf: [ authority take: decision for: 1 in: 2 caller: self judge key: #[3] ]) notNil.
	authority take: decision for: 1 in: 2 caller: 'second' utf8Encoded key: #[1].
	authority wasCarriedOut: digest by: 1 in: 2.
	self assert: (authority lineages decisionAbout: (self keyIn: 1001)) first utf8Decoded equals: 'second'.
	self assert: (authority lineages orders collect: [ :each | { each first utf8Decoded. each at: 5. each last } ]) asArray equals: { { 'judge'. 2. false }. { 'judge'. 1. false }. { 'second'. 2. true } }
]

{ #category : #tests }
TesseraLineagesTest >> testNoPageLeavesADecisionOut [
	"As testAListOfDecisionsToldInPagesIsWhole, by what is told and not by how much."
	| authority told var from |
	authority := self restored.
	1 to: 1001 do: [ :i | authority take: (self numberedDecision: i) for: 1 in: 2 caller: self judge key: i printString utf8Encoded ].
	told := OrderedCollection new.
	from := 1.
	[ from isNil ] whileFalse: [ | page |
		page := authority decisionsAbout: 1 from: from.
		told addAll: (page first collect: [ :each | (((TesseraTce decode: each first) at: 6) utf8Decoded) asInteger ]).
		from isNil ifFalse: [ authority wasCarriedOut: (TesseraSha384 digestOf: (self numberedDecision: from)) by: 1 in: 2 ].
		from := page last ].
	self assert: told asArray equals: (1 to: 1001) asArray
]

{ #category : #tests }
TesseraLineagesTest >> testAWordThatComesTwiceConfirmsNobodyElse [
	"As testADecisionStandsInTheNameOfWhoGaveItLast was, and the word that the home carried it out comes twice, as it does where two machines led one after the other. The first confirms the last order; the second the one before, which is the judge's, and the first confirmed is the one that stands."
	| var authority digest decision told |
	authority := self restored.
	authority restoredBy: #('operator' 'judge') bodiesGivenUpBy: #() lossesDecidedBy: #('judge' 'second') oneHolder: false.
	decision := self decisionOn: (self keyIn: 1001) named: 7.
	digest := TesseraSha384 digestOf: decision.
	authority take: decision for: 1 in: 2 caller: self judge key: #[1].
	authority take: (self orderOfKind: 1 named: 4) for: 1 in: 2 caller: self judge key: #[2].
	authority take: decision for: 1 in: 2 caller: 'second' utf8Encoded key: #[1].
	told := (1 to: 2) collect: [ :i |
		authority wasCarriedOut: digest by: 1 in: 2.
		(authority lineages decisionAbout: (self keyIn: 1001)) first utf8Decoded ].
	authority := self authority.
	self assert: (told asArray copyWith: (authority lineages decisionAbout: (self keyIn: 1001)) first utf8Decoded) equals: { 'second'. 'second'. 'second' }
]

{ #category : #tests }
TesseraLineagesTest >> testAHomesListMakesNoDecisionOfItsOwn [
	"For another reason, of another home, about another request, or where only a report was ordered: nothing stands. Once it does, telling it again records nothing; the same after a start."
	| var authority key reason size |
	authority := self restored.
	key := self keyIn: 1001.
	reason := self bytes: 7.
	authority take: (self orderOfKind: 1 named: 7) for: 1 in: 2 caller: self operator key: #[1].
	authority wasDecided: key because: reason by: 1.
	authority take: (self decisionOn: key named: 7) for: 1 in: 2 caller: self judge key: #[1].
	authority wasDecided: key because: (self bytes: 8) by: 1.
	authority wasDecided: key because: reason by: 2.
	authority wasDecided: (self keyIn: 1002) because: reason by: 1.
	self assert: (authority lineages decisionAbout: key) isNil.
	authority wasDecided: key because: reason by: 1.
	self assert: (authority lineages decisionAbout: key) first equals: self judge.
	size := authority journal size.
	authority wasDecided: key because: reason by: 1.
	self assert: authority journal size equals: size.
	authority := self authority.
	self assert: (authority lineages decisionAbout: key) first equals: self judge
]

{ #category : #tests }
TesseraLineagesTest >> testALongListIsNoted [
	"At every look the desk asks about every decided request that the home tells (TesseraRestorationDesk noteResult:of:by:in:). Of 300 decisions that stand nothing is recorded again, however often the list is looked at."
	| authority keys size |
	store := TesseraMemoryStore node: 0 quota: 10000000.
	incarnation := 0.
	authority := self restored.
	keys := (1 to: 300) collect: [ :i | | key |
		authority take: (self numberedDecision: i) for: 1 in: 2 caller: self judge key: i printString utf8Encoded.
		key := TesseraTce encode: { 10. 1. 1. 'alice' utf8Encoded. 1001. i printString utf8Encoded }.
		authority wasDecided: key because: (self bytes: 1) by: 1.
		key ].
	size := authority journal size.
	3 timesRepeat: [ keys do: [ :each | authority wasDecided: each because: (self bytes: 1) by: 1 ] ].
	self assert: authority journal size equals: size.
	self assert: (authority lineages decisionAbout: keys last) notNil
]

{ #category : #fixtures }
TesseraLineagesTest >> servingWithAVoterKeptOf: someHomes [
	"Lineage 2 in service with group 2, begun from a backup of someHomes through entry 5, and node-1 of lineage 1 kept as a copy, which showed no more than that. Sessions 1001 and 1002 are lineage 1's."
	| authority backup |
	authority := self authority.
	authority ensureGenesisHomes: someHomes size.
	authority issueSessionTo: 'alice' utf8Encoded.
	authority issueSessionTo: 'bob' utf8Encoded.
	backup := self backupOf: someHomes group: 1 lineage: 1 at: 5.
	self register: backup at: authority.
	authority requestLease: (self lease: (self machine: 1 of: 1) group: 1 storage: 1 id: 1) at: 1000000.
	authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000.
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. backup digest } } caller: self operator key: (self bytes: 1).
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 2).
	self sayKept: 1 of: 1 in: 1 at: authority.
	authority recoverGroup: 2 in: 2 from: backup bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 5).
	1 to: 3 do: [ :each | authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each) ].
	self showAll: authority.
	authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3).
	^ authority
]

{ #category : #fixtures }
TesseraLineagesTest >> assertAnswer: aStructure is: anotherStructure [
	"The same when encoded, as the wire carries it."
	self assert: (TesseraTce encode: aStructure) = (TesseraTce encode: anotherStructure) description: aStructure printString
]

{ #category : #fixtures }
TesseraLineagesTest >> wordsFor: aBackup [
	"How a refusal names it."
	^ (TesseraTce hexOf: aBackup digest) , ' (by ' , (self machine: 1 of: aBackup lineage) utf8Decoded , ', group ' , aBackup group printString , ' of lineage ' , aBackup lineage printString , ', through entry ' , aBackup position first printString , ')'
]

{ #category : #tests }
TesseraLineagesTest >> testOldDataAreKeptWhileABackupNeedsThem [
	"Finding 53 (T109), the rule that holds where a deployment states none: the body of lineage 1 is not given up before the home knows what became of every request of it, nor while a backup may be restored that lacks that. One that was cut before the home settled them and registered after its word came lacks it; one that ends at the index that the home told holds it. What the home said is recorded once, and a start keeps it. The refusal names each, and the ways out of it."
	| var authority give first before after size var why |
	authority := self servingWithAVoterKeptOf: #(1).
	first := self backupOf: #(1) group: 1 lineage: 1 at: 5.
	before := self backupOf: #(1) group: 2 lineage: 2 at: 29.
	after := self backupOf: #(1) group: 2 lineage: 2 at: 30.
	give := [ self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ] ].
	self assert: { authority oldDataKept. (authority standingOfLineages at: 16) } equals: { #whileABackupNeedsThem. true }.
	why := 'not every home has said that it knows what became of the requests of lineage 1 (missing: home 1)'.
	self assert: (give value beginsWith: why) description: give value.
	self deny: (give value includesSubstring: 'that step does not tell') description: 'lineage 1 has none before it: ' , give value.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. first digest } } caller: self operator key: (self bytes: 93).
	self assert: (give value beginsWith: 'lineage 3 is reserved') description: 'what holds under every policy is said first: ' , give value.
	authority withdrawReservationOf: 3 caller: self operator key: (self bytes: 94).
	size := authority journal size.
	authority isOpen: { { 1002. 1002 } } at: 1 in: 2 through: 20.
	self assert: authority journal size equals: size.
	self assert: (give value beginsWith: why) description: give value.
	authority isOpen: { { 1. 1000 }. { 1003. 1010 } } at: 1 in: 2 through: 30.
	self assert: authority journal size equals: size.
	authority isOpen: { { 1003. 1010 } } at: 1 in: 2 through: 30.
	self assert: authority journal size equals: size + 1.
	authority isOpen: #() at: 1 in: 2 through: 40.
	self assert: authority journal size equals: size + 1.
	self register: after at: authority.
	self register: before at: authority.
	authority := self authority.
	why := give value.
	self assert: (why beginsWith: 'what became of the requests of lineage 1 is not known to be in 2 of the backups that may still be restored') description: why.
	self assert: (why includesSubstring: (self wordsFor: before) , ', ' , (self wordsFor: first) , '. ') description: why.
	self deny: (why includesSubstring: (self wordsFor: after)).
	#('destroyed:' 'destroyedAllThatIsReplacedBy:' 'keepOldData:' 'giveUpUnaskedTheBodyOf:') do: [ :each | self assert: (why includesSubstring: each) description: each ].
	authority destroyBackup: before digest caller: self operator key: (self bytes: 91).
	self assert: (give value includesSubstring: 'not known to be in 1 of the backups') description: give value.
	authority destroyBackup: first digest caller: self operator key: (self bytes: 92).
	self assertAnswer: (authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90)) is: { 1. #(). #(). #(). 0 }.
	self deny: ((authority journal records select: [ :each | each first = 125 ]) last at: 6) description: 'the journal shows that it was not asked for whatever is open'.
	self deny: (authority lineages at: 1) hasBody
]

{ #category : #tests }
TesseraLineagesTest >> testADeploymentNeedNotWaitForBackups [
	"T109: the policy is changed in one place, and each change is one record, which a start keeps; stating what holds writes none, so that an older authority opens the journal of a deployment that never stated one. Under #untilSettled no backup is waited for, and the answer says which lack what was settled. The home's word and the end of a restoration are waited for all the same."
	| var authority give size digest answer |
	authority := self servingWithAVoterKeptOf: #(1).
	give := [ self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ] ].
	size := authority journal size.
	self assert: (authority keepOldData: #whileABackupNeedsThem) equals: #whileABackupNeedsThem.
	{ nil. 1. #untilsettled. 'x' } do: [ :each |
		self assert: (self refusalOf: [ authority keepOldData: each ]) equals: 'old data are kept #whileABackupNeedsThem or #untilSettled, and in no other way' ].
	self assert: authority journal size equals: size.
	self assert: (authority keepOldData: #untilSettled) equals: #untilSettled.
	authority keepOldData: #untilSettled.
	self assert: authority journal size equals: size + 1.
	authority := self authority.
	self assert: { authority oldDataKept. (authority standingOfLineages at: 16) } equals: { #untilSettled. false }.
	self assert: (give value includesSubstring: '(missing: home 1)') description: give value.
	authority isOpen: #() at: 1 in: 2 through: 30.
	digest := (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. digest } } caller: self operator key: (self bytes: 91).
	self assert: (give value beginsWith: 'lineage 3 is reserved') description: 'finding 51 holds under every policy'.
	authority withdrawReservationOf: 3 caller: self operator key: (self bytes: 92).
	authority keepOldData: #whileABackupNeedsThem.
	self assert: (give value beginsWith: 'what became of the requests of lineage 1 is not known to be in 1 of the backups') description: give value.
	authority keepOldData: #untilSettled.
	authority := self authority.
	answer := authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90).
	self assertAnswer: answer is: { 1. #(). #(). { { digest. self machine: 1 of: 1. 1. 1. 5 } }. 1 }.
	self assertAnswer: (authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90)) is: answer
]

{ #category : #tests }
TesseraLineagesTest >> testWhatIsGivenUpUnaskedIsToldWithWhatItLeaves [
	"T109. Whoever holds the right gives a body up on any day outside a restoration, and is told which homes do not know everything and which backups lack it: four by name, the newest first, and how many. Neither is looked at where nothing is kept, since nothing is lost then."
	| authority digests answer |
	authority := self servingWithAVoterKeptOf: #(1).
	digests := (20 to: 24) collect: [ :i | self register: (self backupOf: #(1) group: 2 lineage: 2 at: i) at: authority ].
	self assert: (self refusalOf: [ authority giveUpUnaskedTheBodyOf: 1 caller: self operator key: (self bytes: 90) ]) equals: 'this caller is not authorized to give up a lineage''s body'.
	answer := authority giveUpUnaskedTheBodyOf: 1 caller: self keeper key: (self bytes: 90).
	self assertAnswer: answer is: { 1. { 1 }. #(). (#(5 4 3 2) collect: [ :i | { digests at: i. self machine: 1 of: 2. 2. 2. 19 + i } ]) asArray. 6 }.
	self assert: ((TesseraLineages wordsForBackups: (answer at: 4) of: answer last) endsWith: ', through entry 21) and 2 more').
	self deny: (authority lineages at: 1) hasBody.
	self assert: authority journal size equals: (authority isOpen: #() at: 1 in: 2 through: 30; journal) size.
	authority destroyBackup: digests last caller: self operator key: (self bytes: 91).
	self assertAnswer: (authority giveUpUnaskedTheBodyOf: 1 caller: self keeper key: (self bytes: 90)) is: answer.
	self assertAnswer: (self authority giveUpUnaskedTheBodyOf: 1 caller: self keeper key: (self bytes: 90)) is: answer.
	self assert: ((authority journal records select: [ :each | each first = 125 ]) last at: 6).
	store := TesseraMemoryStore node: 0 quota: 1000000.
	incarnation := 0.
	self assertAnswer: (self restored giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90)) is: { 1. #(). #(). #(). 0 }
]

{ #category : #tests }
TesseraLineagesTest >> testEachHomeOfABackupCounts [
	"T109. Home 1 settled everything by entry 10 and home 2 by entry 20. The body is kept until both said so, and a backup of both that ends between lacks what home 2 settled."
	| authority give lacking |
	authority := self servingWithAVoterKeptOf: #(1 2).
	give := [ self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ] ].
	self assert: (give value includesSubstring: '(missing: home 1, home 2)') description: give value.
	authority isOpen: #() at: 1 in: 2 through: 10.
	self assert: (give value includesSubstring: '(missing: home 2)') description: give value.
	authority isOpen: #() at: 2 in: 2 through: 20.
	{ #(1 2) -> 9. #(1 2) -> 10. #(1 2) -> 19. #(1 2) -> 20. #(1) -> 11. #(2) -> 12 } do: [ :each | self register: (self backupOf: each key group: 2 lineage: 2 at: each value) at: authority ].
	lacking := ((authority lineages backupsLacking: 1) collect: [ :each | each at: 5 ]) asArray.
	self assert: lacking equals: #(19 12 10 9 5) asArray.
	self assert: (give value includesSubstring: 'not known to be in 5 of the backups') description: give value
]

{ #category : #tests }
TesseraLineagesTest >> testWhatALineageBetweenSettledIsInItsBackups [
	"T109. Lineage 2 settled the requests of lineage 1 by entry 30, and was lost after entry 40; lineage 3 began from its backup through 40. About lineage 1 that backup holds all, and so does every state of lineage 3, whose home need not be asked; one through entry 20 does not. About lineage 2 itself neither tells everything, whatever its homes said: of lineage 3's own backups those count that end where its home said so or later."
	| authority lacking give |
	authority := self servingWithAVoterKeptOf: #(1).
	authority issueSessionTo: 'carol' utf8Encoded.
	authority isOpen: #() at: 1 in: 2 through: 30.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 20) at: authority.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	self assert: (authority lineages sessionsOf: 1) runs equals: { { 1. 1002 } }.
	self replaceLineageTwoAt: authority from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) declaring: true.
	self assert: (authority lineages sessionsOf: 2) runs equals: { { 1003. 1003 } }.
	lacking := [ :old | ((authority lineages backupsLacking: old) collect: [ :each | { each at: 3. each at: 5 } ]) asArray ].
	give := [ self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ] ].
	self assert: (lacking value: 1) equals: { { 2. 20 }. { 1. 5 } }.
	self assert: (give value includesSubstring: 'not known to be in 2 of the backups') description: give value.
	authority isOpen: { { 1003. 1003 } } at: 1 in: 3 through: 50.
	49 to: 50 do: [ :i | self register: (self backupOf: #(1) group: 3 lineage: 3 at: i) at: authority ].
	self assert: (lacking value: 1) equals: { { 2. 20 }. { 1. 5 } }.
	self assert: (lacking value: 2) equals: { { 3. 50 }. { 3. 49 }. { 2. 40 }. { 2. 20 }. { 1. 5 } }.
	authority isOpen: #() at: 1 in: 3 through: 50.
	self assert: (lacking value: 2) equals: { { 3. 49 }. { 2. 40 }. { 2. 20 }. { 1. 5 } }.
	self assertAnswer: (authority giveUpBodyOf: 2 caller: self keeper key: (self bytes: 95)) is: { 2. #(). #(). #(). 0 }.
	self assert: (authority lineages at: 1) hasBody description: 'nothing of lineage 2 was kept, and something of lineage 1 is'
]

{ #category : #fixtures }
TesseraLineagesTest >> replaceLineageTwoAt: anAuthority from: aBackup declaring: aBoolean [
	"Lineage 3 takes the place of lineage 2, from aBackup; no voter of lineage 2 is kept, and what was said of lineage 1's stays. In service where aBoolean is true."
	anAuthority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. aBackup digest } } caller: self operator key: (self bytes: 150).
	anAuthority fenceLineage: 2 caller: self operator key: (self bytes: 151).
	anAuthority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 9).
	self sayLost: 2 at: anAuthority.
	1 to: 3 do: [ :each |
		anAuthority confirmBackupTo: (self machine: each of: 3) in: 3 storage: (self bytes: 30 + each).
		anAuthority showStorage: (self bytes: 30 + each) of: (self machine: each of: 3) in: 3 ].
	aBoolean ifTrue: [ anAuthority declareBaselineOf: 3 accepting: #() caller: self operator key: (self bytes: 153) ]
]

{ #category : #tests }
TesseraLineagesTest >> testALineageReplacedBeforeItServed [
	"T109. Lineage 2 was fenced before it was in service, issued nothing and made no backup; lineage 3 began from lineage 1's. Nothing is heard of a home before its lineage serves. Once it does, one word settles the requests of lineage 1; lineage 2 had none of its own, and began with nothing that lineage 3 lacks."
	| authority var size |
	authority := self installed.
	size := authority journal size.
	authority isOpen: #() at: 1 in: 2 through: 7.
	self assert: authority journal size equals: size.
	self replaceLineageTwoAt: authority from: (self backupOf: #(1) group: 1 lineage: 1 at: 5) declaring: false.
	size := authority journal size.
	authority isOpen: #() at: 1 in: 3 through: 8.
	self assert: authority journal size equals: size.
	authority declareBaselineOf: 3 accepting: #() caller: self operator key: (self bytes: 153).
	size := authority journal size.
	authority isOpen: #() at: 1 in: 2 through: 9.
	self assert: authority journal size equals: size.
	authority isOpen: #() at: 1 in: 3 through: 9.
	self assert: authority journal size equals: size + 1.
	self register: (self backupOf: #(1) group: 3 lineage: 3 at: 9) at: authority.
	self assert: ((authority lineages backupsLacking: 1) collect: [ :each | each at: 5 ]) asArray equals: { 5 }.
	self assert: (authority lineages backupsLacking: 2) isEmpty.
	#(1 2) do: [ :old | self assertAnswer: (authority giveUpBodyOf: old caller: self keeper key: (self bytes: 104 + old)) is: { old. #(). #(). #(). 0 } ]
]

{ #category : #tests }
TesseraLineagesTest >> testAWordOfAnotherFormIsPassedOver [
	"It comes from another process, and the authority's has to go on. Nothing is recorded of it."
	| authority size |
	authority := self servingWithAVoterKeptOf: #(1).
	size := authority journal size.
	{ nil. 5. { 5 }. { { 1 } }. { { 1. nil } }. { { #[1]. 2 } }. { { 1. 2. 3 } } } do: [ :each | authority isOpen: each at: 1 in: 2 through: 30 ].
	{ nil. -1. #[1]. 1 / 2 } do: [ :each | authority isOpen: #() at: 1 in: 2 through: each ].
	{ nil. 9. #[1] } do: [ :each | authority isOpen: #() at: each in: 2 through: 30 ].
	{ 1. 7. nil } do: [ :each | authority isOpen: #() at: 1 in: each through: 30 ].
	self assert: authority journal size equals: size.
	authority isOpen: #() at: 1 in: 2 through: 30.
	self assert: authority journal size equals: size + 1
]

{ #category : #tests }
TesseraLineagesTest >> testAllThatABackupStandsInForIsDestroyedAtOnce [
	"T109: the deployment says with one act that every backup is destroyed which another can stand in for: an earlier state of its own history that holds no home which the other lacks. What is newer is left, and so is what holds a home that the other does not; how many those are is told. Each is one record, which a start keeps. Refused where that backup cannot be restored itself, while a restoration is under way, and to whoever may not order one."
	| var authority say usable newest size |
	authority := self servingWithAVoterKeptOf: #(1 2).
	newest := self backupOf: #(1) group: 2 lineage: 2 at: 30.
	{ #(1) -> 28. #(1) -> 29. #(1 2) -> 27. #(2) -> 26. #(1) -> 31 } do: [ :each | self register: (self backupOf: each key group: 2 lineage: 2 at: each value) at: authority ].
	self register: newest at: authority.
	usable := [ (authority lineages usableBackups collect: [ :each | { each at: 3. each at: 5 } ]) asArray ].
	say := [ :digest :caller :byte | self refusalOf: [ authority destroyBackupsReplacedBy: digest caller: caller key: (self bytes: byte) ] ].
	{ newest digest. (self backupOf: #(1 2) group: 1 lineage: 1 at: 5) digest } do: [ :each | self assert: (say value: each value: self keeper value: 100) equals: 'this caller is not authorized to order a restoration' ].
	self assert: (say value: (self bytes: 1) value: self operator value: 100) equals: 'no backup of that digest is registered'.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. (self backupOf: #(1 2) group: 2 lineage: 2 at: 27) digest } } caller: self operator key: (self bytes: 101).
	self assert: (say value: newest digest value: self operator value: 100) equals: 'a restoration is under way, and may need one of them'.
	authority withdrawReservationOf: 3 caller: self operator key: (self bytes: 102).
	size := authority journal size.
	self assertAnswer: (authority destroyBackupsReplacedBy: (self backupOf: #(1 2) group: 1 lineage: 1 at: 5) digest caller: self operator key: (self bytes: 99)) is: { 0. 0. 6 }.
	self assertAnswer: (authority destroyBackupsReplacedBy: newest digest caller: self operator key: (self bytes: 100)) is: { 2. 0. 4 }.
	self assert: authority journal size equals: size + 2.
	self assert: usable value equals: { { 2. 31 }. { 2. 30 }. { 2. 27 }. { 2. 26 }. { 1. 5 } }.
	self assertAnswer: (authority destroyBackupsReplacedBy: newest digest caller: self operator key: (self bytes: 100)) is: { 2. 0. 4 }.
	self assertAnswer: (authority destroyBackupsReplacedBy: newest digest caller: self operator key: (self bytes: 98)) is: { 0. 0. 4 }.
	self assert: authority journal size equals: size + 2.
	self assertAnswer: (authority destroyBackupsReplacedBy: (self backupOf: #(1 2) group: 2 lineage: 2 at: 27) digest caller: self operator key: (self bytes: 103)) is: { 2. 0. 2 }.
	authority := self authority.
	self assert: usable value equals: { { 2. 31 }. { 2. 30 }. { 2. 27 } }.
	self assert: (say value: (self backupOf: #(1) group: 2 lineage: 2 at: 28) digest value: self operator value: 104) equals: 'that backup is destroyed itself'
]

{ #category : #tests }
TesseraLineagesTest >> testABackupStandsInForNoneOfAnotherGroup [
	"Lineage 2 has the groups 2 and 3, and both hold home 1 in the backups told here: where the entries of two logs are counted apart, a smaller number says nothing of which is older."
	| its lineages |
	lineages := TesseraLineages beginningWith: (TesseraLineage number: 1 mechanisms: #(3) epoch: 1 groups: { { 1. self machinesOf: 1. nil }. { 2. self machinesOf: 2. nil } } lease: 60000000 declared: true).
	its := [ :group :end | | backup record |
		backup := self backupOf: #(1) group: group lineage: 1 at: end.
		record := lineages registrationOf: backup by: (self machine: 1 of: group) at: 1.
		lineages apply: record guardEndsAt: nil.
		backup digest ].
	its value: 1 value: 5.
	its value: 2 value: 6.
	self assert: (lineages backupsReplacedBy: (its value: 2 value: 9)) equals: { { (self backupOf: #(1) group: 2 lineage: 1 at: 6) digest }. 1 }
]

{ #category : #tests }
TesseraLineagesTest >> testManyOlderBackupsGoInTurns [
	"Sixty-four at a time, the newest first, and how many are left, so that nobody else waits long for the authority."
	| var authority newest say |
	store := TesseraMemoryStore node: 0 quota: 10000000.
	incarnation := 0.
	authority := self restored.
	1 to: 70 do: [ :i | self register: (self backupOf: #(1) group: 2 lineage: 2 at: 10 + i) at: authority ].
	newest := (self backupOf: #(1) group: 2 lineage: 2 at: 80) digest.
	say := [ :byte | authority destroyBackupsReplacedBy: newest caller: self operator key: (self bytes: byte) ].
	self assertAnswer: (say value: 100) is: { 64. 6. 0 }.
	self assertAnswer: (say value: 100) is: { 64. 6. 0 }.
	authority := self authority.
	self assertAnswer: (say value: 100) is: { 64. 6. 0 }.
	self assert: (authority lineages usableBackups collect: [ :each | each at: 5 ]) asArray equals: #(80 15 14 13 12 11 5) asArray.
	self assertAnswer: (say value: 101) is: { 6. 0. 0 }.
	self assert: authority lineages usableBackups size equals: 1
]

{ #category : #tests }
TesseraLineagesTest >> testNoBackupIsGivenAwayBeforeTheGroupServes [
	"The fence has fallen, and the new group is not in service: another lineage may still have to begin from an older backup."
	| authority newer say |
	authority := self readyToFence.
	newer := self register: (self backupOf: #(1) group: 1 lineage: 1 at: 9) at: authority.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	say := [ self refusalOf: [ authority destroyBackupsReplacedBy: newer caller: self operator key: (self bytes: 100) ] ].
	self assert: say value equals: 'a restoration is under way, and may need one of them'.
	self assert: authority lineages usableBackups size equals: 2
]

{ #category : #fixtures }
TesseraLineagesTest >> lineageThreeFromALaterBackupAt: authority [
	"Lineage 2 began from the backup through entry 5 and served: it issued carol's session, its three voters have storages. Then a later backup of lineage 1, through entry 6, turns up, and lineage 3 begins from that one. Lineage 2's log does not go on from it."
	| later |
	authority issueSessionTo: 'carol' utf8Encoded.
	later := self backupOf: #(1) group: 1 lineage: 1 at: 6.
	self register: later at: authority.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. later digest } } caller: self operator key: (self bytes: 150).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 151).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 9).
	authority recoverGroup: 3 in: 3 from: later bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 152).
	1 to: 3 do: [ :each |
		authority confirmBackupTo: (self machine: each of: 3) in: 3 storage: (self bytes: 30 + each).
		authority showStorage: (self bytes: 30 + each) of: (self machine: each of: 3) in: 3 ].
	authority declareBaselineOf: 3 accepting: #() caller: self operator key: (self bytes: 153)
]

{ #category : #tests }
TesseraLineagesTest >> testVotersOfWhichNobodySpokeMayBeKept [
	"Nobody said anything of lineage 2's voters, and nobody was asked to. The home of lineage 3 never said that it knows what became of carol's requests. giveUpBodyOf: 2 has to be refused."
	| authority rows why |
	authority := self servingWithAVoterKeptOf: #(1).
	self lineageThreeFromALaterBackupAt: authority.
	rows := authority lineages keptOf: 2.
	self assert: (rows allSatisfy: [ :each | (each at: 3) notNil and: [ (each at: 4) isNil ] ]) description: 'each had a storage, and of none anything was said'.
	authority isOpen: { { 1003. 1003 } } at: 1 in: 3 through: 50.
	why := self refusalOf: [ authority giveUpBodyOf: 2 caller: self keeper key: (self bytes: 90) ].
	self assert: why notNil description: 'the body of lineage 2 is given up, its home having said that session 1003 is open there'
]

{ #category : #tests }
TesseraLineagesTest >> testWhatIsToldOfVotersOfWhichNobodySpoke [
	"The same, by giveUpUnaskedTheBodyOf:, which has to say what it leaves."
	| authority answer |
	authority := self servingWithAVoterKeptOf: #(1).
	self lineageThreeFromALaterBackupAt: authority.
	authority isOpen: { { 1003. 1003 } } at: 1 in: 3 through: 50.
	answer := authority giveUpUnaskedTheBodyOf: 2 caller: self keeper key: (self bytes: 90).
	self assert: (answer at: 2) asArray = { 1 } description: 'told: ' , answer printString
]

{ #category : #tests }
TesseraLineagesTest >> testOneLostAndTheOthersUnspokenOf [
	"node-1 is said to be lost, and nobody said anything of r2-node-2 and r2-node-3, which had storages."
	| authority why |
	authority := self servingWithAVoterKeptOf: #(1).
	self lineageThreeFromALaterBackupAt: authority.
	authority keep: (self machine: 1 of: 2) of: 2 in: 2 as: 0 digest: nil caller: self operator key: (self bytes: 160).
	why := self refusalOf: [ authority giveUpBodyOf: 2 caller: self keeper key: (self bytes: 90) ].
	self assert: (why includesSubstring: 'Nobody has said yet what became of r2-node-2, r2-node-3 (keep:of:lineage:in:as: or lost:of:lineage:).') description: why.
	self assert: (why includesSubstring: 'what may be left of r2-node-2, r2-node-3 may show it') description: why
]

{ #category : #tests }
TesseraLineagesTest >> testAGivenUpBodyIsToldAsItWas [
	"The home knew everything and every backup held it as lineage 1's body was given up. Lineage 2 is replaced, and the operator asks the same once more, under the same key."
	| authority first again |
	authority := self servingWithAVoterKeptOf: #(1).
	authority isOpen: #() at: 1 in: 2 through: 30.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	authority destroyBackup: (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest caller: self operator key: (self bytes: 92).
	first := authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90).
	self assertAnswer: first is: { 1. #(). #(). #(). 0 }.
	self replaceLineageTwoAt: authority from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) declaring: true.
	self register: (self backupOf: #(1) group: 3 lineage: 3 at: 60) at: authority.
	again := authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90).
	self assertAnswer: again is: first.
	self assertAnswer: (self authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90)) is: first
]

{ #category : #tests }
TesseraLineagesTest >> testABackupRegisteredAfterTheBodyIsGoneIsMarked [
	"One that node-3 of group 2 cut before the home settled, and could not register for a while. It is registered once the body is gone, since one that is not could never be restored; and whoever looks is told that it may lack what nothing can show any more."
	| authority marks |
	authority := self servingWithAVoterKeptOf: #(1).
	marks := [ ((authority standingOfLineages at: 18) collect: [ :each | each asArray ]) asArray ].
	authority isOpen: #() at: 1 in: 2 through: 30.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	authority destroyBackup: (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest caller: self operator key: (self bytes: 92).
	self assertAnswer: (authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90)) is: { 1. #(). #(). #(). 0 }.
	self assertAnswer: marks value is: { #() }.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 29) at: authority.
	self assertAnswer: marks value is: { #(). { 1 } }
]

{ #category : #tests }
TesseraLineagesTest >> testAHomeThatNoGroupServesMayStandInTheBodyAlone [
	"Home 2 was created in lineage 1 after the last backup, and no old machine showed it: no group serves it. Nothing can ever say a word for it, and what the old machines kept may be all that shows it. So the refusal says that, and does not send the operator to settle:. Given up all the same, it is told. The same holds of lineage 2, whose nodes may have served that home, begun empty."
	| authority backup why |
	authority := self authority.
	authority ensureGenesisHome.
	authority issueSessionTo: 'alice' utf8Encoded.
	backup := self backupOf: #(1) group: 1 lineage: 1 at: 5.
	self register: backup at: authority.
	authority createHome.
	authority requestLease: (self lease: (self machine: 1 of: 1) group: 1 storage: 1 id: 1) at: 1000000.
	authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000.
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. backup digest } } caller: self operator key: (self bytes: 1).
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 2).
	self sayKept: 1 of: 1 in: 1 at: authority.
	authority recoverGroup: 2 in: 2 from: backup bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 5).
	1 to: 3 do: [ :each | authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each) ].
	self showAll: authority.
	authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3).
	authority issueSessionTo: 'bob' utf8Encoded.
	authority isOpen: #() at: 1 in: 2 through: 30.
	authority destroyBackup: backup digest caller: self operator key: (self bytes: 92).
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	why := self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ].
	self assert: (why beginsWith: 'a later lineage began without home 2, and what the machines of lineage 1 kept may be all that shows what it had') description: why.
	self assertAnswer: (authority giveUpUnaskedTheBodyOf: 1 caller: self keeper key: (self bytes: 90)) is: { 1. #(). { 2 }. #(). 0 }.
	self replaceLineageTwoAt: authority from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) declaring: true.
	self assert: (authority lineages sessionsOf: 2) runs equals: { { 1002. 1002 } }.
	self assert: (authority lineages homesLostSince: 2) equals: { 2 }
]

{ #category : #tests }
TesseraLineagesTest >> testBackupsOfAGroupThatBeganWithWhatWasSettled [
	"Lineage 3 began from a backup of lineage 2 that holds what became of lineage 1's requests. Every state of lineage 3 holds it then. Its home is asked only as the body is to be given up, at entry 500, and the daily backups through 100 and 200 hold it all the same."
	| authority why |
	authority := self servingWithAVoterKeptOf: #(1).
	authority isOpen: #() at: 1 in: 2 through: 30.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	self replaceLineageTwoAt: authority from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) declaring: true.
	#(100 200) do: [ :i | self register: (self backupOf: #(1) group: 3 lineage: 3 at: i) at: authority ].
	authority destroyBackup: (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest caller: self operator key: (self bytes: 92).
	authority isOpen: #() at: 1 in: 3 through: 500.
	why := self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ].
	self assert: why isNil description: why
]

{ #category : #tests }
TesseraLineagesTest >> testAGroupThatBeganWithWhatWasSettledKnowsIt [
	"The same group; nobody asked its home yet. It knows everything since its first entry, and the operator is told so."
	| authority answer |
	authority := self servingWithAVoterKeptOf: #(1).
	authority isOpen: #() at: 1 in: 2 through: 30.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	self replaceLineageTwoAt: authority from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) declaring: true.
	self register: (self backupOf: #(1) group: 3 lineage: 3 at: 100) at: authority.
	authority destroyBackup: (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest caller: self operator key: (self bytes: 92).
	answer := authority giveUpUnaskedTheBodyOf: 1 caller: self keeper key: (self bytes: 90).
	self assertAnswer: answer is: { 1. #(). #(). #(). 0 }
]

{ #category : #tests }
TesseraLineagesTest >> testAHomeCreatedLaterHasNothingToKnow [
	"Home 2 is created in lineage 2, which issued nothing for it before. Home 1 settled everything by entry 30; the backup of both homes through 40 holds all there is to know of lineage 1."
	| authority why |
	authority := self servingWithAVoterKeptOf: #(1).
	authority isOpen: #() at: 1 in: 2 through: 30.
	authority createHome.
	self register: (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) at: authority.
	authority destroyBackup: (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest caller: self operator key: (self bytes: 92).
	authority isOpen: #() at: 2 in: 2 through: 50.
	why := self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ].
	self assert: why isNil description: why
]

{ #category : #tests }
TesseraLineagesTest >> testRunsInAnotherOrderSettleNothing [
	"Runs that are not sorted, overlap, are reversed, or go below zero: none of them settles lineage 1 while one of its sessions is named, and the authority goes on."
	| authority size |
	authority := self servingWithAVoterKeptOf: #(1).
	size := authority journal size.
	{ { { 1003. 1010 }. { 1002. 1002 } }. { { 1002. 1005 }. { 1003. 1004 } }. { { -5. 1 } }. { { 1002. 1002 }. { 1002. 1001 } }. { { 900. 1100 }. { 1. 2 } } } do: [ :each |
		authority isOpen: each at: 1 in: 2 through: 30 ].
	self assert: authority journal size equals: size
]

{ #category : #tests }
TesseraLineagesTest >> testAWordOfTheGroupBeforeChangesNothing [
	"A word of group 2 that comes once lineage 3 is current changes nothing."
	| var authority size |
	authority := self servingWithAVoterKeptOf: #(1).
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	self replaceLineageTwoAt: authority from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) declaring: true.
	authority := self authority.
	size := authority journal size.
	authority isOpen: #() at: 1 in: 2 through: 30.
	self assert: authority journal size equals: size.
	self assert: (authority lineages backupsLacking: 1) size equals: 2.
	self assert: ((self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ]) includesSubstring: '(missing: home 1)')
]

{ #category : #tests }
TesseraLineagesTest >> testADestroyedBackupIsNotRegisteredAgain [
	"A backup that was destroyed cannot be registered again; so it does not count again."
	| authority first |
	authority := self servingWithAVoterKeptOf: #(1).
	first := self backupOf: #(1) group: 1 lineage: 1 at: 5.
	authority destroyBackup: first digest caller: self operator key: (self bytes: 92).
	self assert: (self refusalOf: [ self register: first at: authority ]) equals: 'that backup was destroyed'.
	self assert: (authority lineages backupsLacking: 1) isEmpty
]

{ #category : #fixtures }
TesseraLineagesTest >> standingAfterTheStepsOf: aBlock [
	"The policy, the homes' words, two more backups, a third lineage and both bodies given up; aBlock is given the authority after each step and answers the one to go on with. Everything that an operator is told at the end, and each answer on the way, as bytes."
	| var authority told next var last |
	told := OrderedCollection new.
	authority := aBlock value: (self servingWithAVoterKeptOf: #(1)).
	next := [ :step |
		last := [ step value: authority ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText utf8Encoded ].
		told add: (TesseraTce encode: { last isSymbol ifTrue: [ last asString utf8Encoded ] ifFalse: [ (last isKindOf: TesseraAuthority) ifTrue: [ nil ] ifFalse: [ last ] ] }).
		authority := aBlock value: authority ].
	next value: [ :it | it keepOldData: #untilSettled ].
	next value: [ :it | it giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ].
	next value: [ :it | it isOpen: #() at: 1 in: 2 through: 30. nil ].
	next value: [ :it | it keepOldData: #whileABackupNeedsThem ].
	next value: [ :it | self register: (self backupOf: #(1) group: 2 lineage: 2 at: 29) at: it ].
	next value: [ :it | self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: it ].
	next value: [ :it | it giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ].
	next value: [ :it | it issueSessionTo: 'carol' utf8Encoded. nil ].
	next value: [ :it | self replaceLineageTwoAt: it from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) declaring: true. nil ].
	next value: [ :it | it isOpen: { { 1003. 1003 } } at: 1 in: 3 through: 50. nil ].
	next value: [ :it | it destroyBackup: (self backupOf: #(1) group: 2 lineage: 2 at: 29) digest caller: self operator key: (self bytes: 91) ].
	next value: [ :it | it giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ].
	next value: [ :it | it destroyBackup: (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest caller: self operator key: (self bytes: 92) ].
	next value: [ :it | it giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ].
	next value: [ :it | it giveUpBodyOf: 2 caller: self keeper key: (self bytes: 93) ].
	"Which machines showed their storage lately is kept in memory alone, and the clock stands still while the authority is down: the sixth and the eighth are left out."
	#(1 2 3 4 5 7 9 10 11 12 13 14 15 16) do: [ :i | told add: (TesseraTce encode: { i. authority standingOfLineages at: i }) ].
	^ told asArray
]

{ #category : #tests }
TesseraLineagesTest >> testAStartBetweenAnyTwoStepsOfGivingUp [
	"The authority started again after each step tells the operator the same as one that never stopped."
	| first second |
	first := self standingAfterTheStepsOf: [ :it | it ].
	store := TesseraMemoryStore node: 0 quota: 1000000.
	incarnation := 0.
	second := self standingAfterTheStepsOf: [ :it | self authority ].
	self assert: second size equals: first size.
	1 to: first size do: [ :i | self assert: (second at: i) = (first at: i) description: 'step ' , i printString , ': ' , (TesseraTce decode: (first at: i)) printString , ' or ' , (TesseraTce decode: (second at: i)) printString ]
]

{ #category : #tests }
TesseraLineagesTest >> testALineageThatIssuedNothingMayShowTheOneBefore [
	"Lineage 2 was replaced before it served and issued nothing; one of its voters is kept. Where it began from the backup from which lineage 3 began too, its voter shows nothing that lineage 3 lacks. Where it began with what was recovered of lineage 1, through entry 9, it may be all that shows that, and is needed until the home knows what became of lineage 1's requests."
	| authority why |
	self assert: (self lineageThreeBesideAKeptVoterOfTwo lineages needOf: 2) isNil.
	store := TesseraMemoryStore node: 0 quota: 1000000.
	incarnation := 0.
	authority := self lineageThreeBesideLineageTwoThrough: 9.
	self assert: (authority lineages sessionsOf: 2) isEmpty.
	self assert: (authority lineages knownAt: 1 in: 3 group: 3 of: 2) equals: 0.
	why := self refusalOf: [ authority giveUpBodyOf: 2 caller: self keeper key: (self bytes: 90) ].
	self assert: (why includesSubstring: 'what became of the requests of the lineages 1 to 2 (missing: home 1)') description: why.
	self assert: (why includesSubstring: 'the requests made before lineage 2 began, that step does not tell: only another restoration brings it back') description: why.
	authority isOpen: #() at: 1 in: 3 through: 15.
	self register: (self backupOf: #(1) group: 3 lineage: 3 at: 16) at: authority.
	self assertAnswer: (authority destroyBackupsReplacedBy: (self backupOf: #(1) group: 3 lineage: 3 at: 16) digest caller: self operator key: (self bytes: 91)) is: { 1. 0. 1 }.
	self assert: (authority lineages usableBackups collect: [ :each | { each at: 3. each at: 5 } ]) asArray equals: { { 3. 16 }. { 1. 9 } }.
	self assert: ((authority lineages backupsLacking: 1) collect: [ :each | each at: 5 ]) asArray equals: { 9 }.
	self assert: (authority lineages needOf: 2) isNil description: 'the state through entry 9 has all that lineage 2 began with'.
	self assertAnswer: (authority giveUpBodyOf: 2 caller: self keeper key: (self bytes: 90)) is: { 2. #(). #(). #(). 0 }
]

{ #category : #fixtures }
TesseraLineagesTest >> lineageThreeBesideLineageTwoThrough: anIndex [
	"Lineage 2 began with what node-1 of lineage 1 showed through that entry and was replaced before it served; lineage 3 began from lineage 1's backup through entry 5, and serves. Nothing of lineage 1 is kept any more, and one voter of lineage 2 is."
	| authority backup |
	authority := self readyToFence.
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 2).
	self sayKept: 1 of: 1 in: 1 at: authority.
	authority recoverGroup: 2 in: 2 from: (self backupOf: #(1) group: 1 lineage: 1 at: anIndex) bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 5).
	1 to: 3 do: [ :each | authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each) ].
	self sayLost: 1 at: authority.
	backup := self backupOf: #(1) group: 1 lineage: 1 at: 5.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. backup digest } } caller: self operator key: (self bytes: 150).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 151).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 9).
	self sayLost: 2 at: authority.
	1 to: 3 do: [ :each |
		authority confirmBackupTo: (self machine: each of: 3) in: 3 storage: (self bytes: 30 + each).
		authority showStorage: (self bytes: 30 + each) of: (self machine: each of: 3) in: 3 ].
	authority declareBaselineOf: 3 accepting: #() caller: self operator key: (self bytes: 153).
	self sayKept: 1 of: 2 in: 2 at: authority.
	^ authority
]

{ #category : #fixtures }
TesseraLineagesTest >> lineageThreeBesideAKeptVoterOfTwo [
	| authority backup |
	authority := self installed.
	backup := self backupOf: #(1) group: 1 lineage: 1 at: 5.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. backup digest } } caller: self operator key: (self bytes: 150).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 151).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 9).
	self sayKept: 1 of: 2 in: 2 at: authority.
	2 to: 3 do: [ :each | authority keep: (self machine: each of: 2) of: 2 in: 2 as: 0 digest: nil caller: self operator key: (self bytes: 160 + each) ].
	authority recoverGroup: 3 in: 3 from: backup bytes reading: 2 as: (self readOf: 2 at: authority) caller: self operator key: (self bytes: 152).
	1 to: 3 do: [ :each |
		authority confirmBackupTo: (self machine: each of: 3) in: 3 storage: (self bytes: 30 + each).
		authority showStorage: (self bytes: 30 + each) of: (self machine: each of: 3) in: 3 ].
	authority declareBaselineOf: 3 accepting: #() caller: self operator key: (self bytes: 153).
	^ authority
]

{ #category : #tests }
TesseraLineagesTest >> testStandingWhileARestorationIsUnderWay [
	"Everything of lineage 1 is known, and then lineage 3 is reserved: nothing may be given up, and standing has to say so (element 17), since the guide sends the operator there."
	| authority rows why |
	authority := self servingWithAVoterKeptOf: #(1).
	authority isOpen: #() at: 1 in: 2 through: 30.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	authority destroyBackup: (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest caller: self operator key: (self bytes: 92).
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. (self backupOf: #(1) group: 2 lineage: 2 at: 40) digest } } caller: self operator key: (self bytes: 150).
	why := self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ].
	self assert: (why beginsWith: 'lineage 3 is reserved').
	rows := authority standingOfLineages at: 17.
	self assertAnswer: rows is: { { 1. #(). why utf8Encoded. 0 } }
]

{ #category : #tests }
TesseraLineagesTest >> testABackupOfAHistoryThatTheOtherDoesNotGoOnFromIsLeft [
	"Lineage 2 began from lineage 1's backup through entry 5. Another one through entry 6 turned up since: its last entry is none of lineage 2's. Lineage 2's backup holds not all of it, and cannot stand in for it."
	| authority newer later |
	authority := self servingWithAVoterKeptOf: #(1).
	later := self backupOf: #(1) group: 1 lineage: 1 at: 6.
	self register: later at: authority.
	newer := self backupOf: #(1) group: 2 lineage: 2 at: 40.
	self register: newer at: authority.
	self deny: (authority lineages origins doesState: { 2. 2. 40. newer digest } goOnFrom: { 1. 1. 6. later digest }).
	self assert: (authority lineages backupsReplacedBy: newer digest) equals: { { (self backupOf: #(1) group: 1 lineage: 1 at: 5) digest }. 1 }
]

{ #category : #tests }
TesseraLineagesTest >> testAHomeThatTheLineageBetweenBeganWithoutIsAsked [
	"Lineage 1 had homes 1 and 2, lineage 2 began from a backup that lacks home 2, and lineage 3 from a later one of lineage 1 that has it. Home 2 was asked nothing in lineage 2, which never served it. Lineage 2's nodes may have served home 2 all the same, begun empty, and the authority can't know: so home 2 has to say that nothing of lineage 2 is open there, as home 1 did."
	| authority early late open |
	authority := self authority.
	authority ensureGenesisHomes: 2.
	authority issueSessionTo: 'alice' utf8Encoded.
	early := self backupOf: #(1) group: 1 lineage: 1 at: 5.
	self register: early at: authority.
	authority requestLease: (self lease: (self machine: 1 of: 1) group: 1 storage: 1 id: 1) at: 1000000.
	authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000.
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. early digest } } caller: self operator key: (self bytes: 1).
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 2).
	self sayLost: 1 at: authority.
	1 to: 3 do: [ :each | authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each) ].
	self showAll: authority.
	authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3).
	authority issueSessionTo: 'carol' utf8Encoded.
	late := self backupOf: #(1 2) group: 1 lineage: 1 at: 6.
	self register: late at: authority.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. late digest } } caller: self operator key: (self bytes: 150).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 151).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 9).
	1 to: 3 do: [ :each |
		authority confirmBackupTo: (self machine: each of: 3) in: 3 storage: (self bytes: 30 + each).
		authority showStorage: (self bytes: 30 + each) of: (self machine: each of: 3) in: 3 ].
	authority declareBaselineOf: 3 accepting: #() caller: self operator key: (self bytes: 153).
	authority isOpen: #() at: 1 in: 3 through: 50.
	open := authority lineages homesOpenIn: 2.
	self assert: open equals: { { 3. 2 } }.
	authority isOpen: #() at: 2 in: 3 through: 60.
	self assert: (authority lineages homesOpenIn: 2) isEmpty
]

{ #category : #fixtures }
TesseraLineagesTest >> uniqueBytes: aNumber [
	^ (TesseraSha384 digestOf: (TesseraTce encode: { 77. aNumber })) copyFrom: 1 to: 16
]

{ #category : #fixtures }
TesseraLineagesTest >> historyOf: aSeed steps: aCount [
	"A random history of one group over several lineages, with a model of what each state really holds: truth maps { lineage. home. old lineage } to the index of that lineage's log from which it holds what became of every request of the old one. After every step no answer of knownAt:in:group:of:, homesOpenIn: and doesBackup:showSettled: may say more than the model. Answers { how many answers were not nil and true. how many faults, in words. lineages }."
	| var authority var random draw var unique key var clock truth members ends begins sessions births backups var faults var right registerAt restart check holds restoreFrom var kept |
	store := TesseraMemoryStore node: 0 quota: 20000000.
	incarnation := 0.
	random := aSeed * 7919 + 13.
	draw := [ :n | random := random * 1103515245 + 12345 \\ 2147483648. (random // 65536 \\ n) + 1 ].
	unique := 0.
	key := [ unique := unique + 1. self uniqueBytes: unique ].
	clock := 1000000.
	truth := Dictionary new.
	members := Dictionary new.
	ends := Dictionary new.
	begins := Dictionary new.
	sessions := Dictionary new.
	births := Dictionary new.
	backups := OrderedCollection new.
	kept := Set new.
	faults := OrderedCollection new.
	right := 0.
	authority := self authority.
	authority ensureGenesisHomes: 2.
	members at: 1 put: { { 1. 1 }. { 2. 2 } }.
	births at: 1 put: 1.
	births at: 2 put: 1.
	ends at: 1 put: 10.
	begins at: 1 put: 0.
	authority requestLease: { self machine: 1 of: 1. 1. key value. key value } at: clock.
	authority commitGrants: (authority proposeGrantsAt: clock) at: clock.
	holds := [ :lineage :home :old |
		((births at: home) > old or: [ (sessions at: old ifAbsent: [ 0 ]) = 0 ]) ifTrue: [ 0 ] ifFalse: [ truth at: { lineage. home. old } ifAbsent: [ nil ] ] ].
	restart := [ authority := self authority ].
	registerAt := [ :lineage :end | | homes var backup |
		homes := ((members at: lineage) select: [ :each | each last <= end ]) collect: [ :each | each first ].
		homes isEmpty ifFalse: [
			backup := self backupOf: homes asArray group: lineage lineage: lineage at: end.
			(authority lineages backupOf: backup digest) isNil ifTrue: [
				self register: backup at: authority.
				backups add: { lineage. end. homes asArray. backup } ] ] ].
	check := [ | now fenced |
		now := authority lineage.
		fenced := (authority lineages fenced collect: [ :each | each number ]) asArray.
		1 to: now do: [ :lineage | fenced do: [ :old | (births keys) do: [ :home | | said real |
			said := authority lineages knownAt: home in: lineage group: lineage of: old.
			real := holds value: lineage value: home value: old.
			said isNil ifFalse: [
				(real notNil and: [ real <= said ])
					ifTrue: [ right := right + 1 ]
					ifFalse: [ faults add: { #known. lineage. home. old. said. real } printString ] ] ] ] ].
		fenced do: [ :old | | open |
			open := ((authority lineages homesOpenIn: old) collect: [ :each | each last ]) asArray.
			(members at: now) do: [ :each | ((open includes: each first) not and: [ (holds value: now value: each first value: old) isNil ]) ifTrue: [ faults add: { #notOpen. now. each first. old } printString ] ].
			authority lineages usableBackups do: [ :row |
				((authority lineages doesBackup: row showSettled: old) and: [ row last anySatisfy: [ :home | | real |
					real := holds value: (row at: 3) value: home value: old.
					real isNil or: [ real > (row at: 5) ] ] ]) ifTrue: [ faults add: { #backup. row at: 3. row at: 5. row last. old } printString ] ] ] ].
	restoreFrom := [ :chosen :further | | now next var homes var origin var state |
		now := authority lineage.
		next := now + 1.
		backups copy do: [ :each |
			((each at: 3) allSatisfy: [ :home | (chosen at: 3) includes: home ]) ifFalse: [
				authority destroyBackup: each last digest caller: self operator key: key value.
				backups remove: each ] ].
		authority reserveLineageFor: now groups: { { next. self machinesOf: next. chosen last digest } } caller: self operator key: key value.
		(draw value: 3) = 1 ifTrue: [ restart value ].
		authority fenceLineage: now caller: self operator key: key value.
		clock := clock + (TesseraProfile leaseDurationMicros * 3).
		authority advanceTo: clock.
		kept do: [ :old | authority keep: (self machine: 1 of: old) of: old in: old as: 0 digest: nil caller: self operator key: key value ].
		kept := Set new.
		state := chosen.
		(further notNil and: [ chosen first = now and: [ further > (chosen at: 2) ] ])
			ifTrue: [
				authority keep: (self machine: 1 of: now) of: now in: now as: 2 digest: (TesseraSha384 digestOf: key value) caller: self operator key: key value.
				2 to: 3 do: [ :i | authority keep: (self machine: i of: now) of: now in: now as: 0 digest: nil caller: self operator key: key value ].
				kept add: now.
				homes := ((members at: now) select: [ :each | each last <= further ]) collect: [ :each | each first ].
				origin := self backupOf: homes asArray group: now lineage: now at: further.
				authority recoverGroup: next in: next from: origin bytes reading: now as: (self readOf: now at: authority) caller: self operator key: key value.
				state := { now. further. homes asArray. origin }.
				(backups anySatisfy: [ :each | each last digest = origin digest ]) ifFalse: [ backups add: state ] ]
			ifFalse: [ 1 to: 3 do: [ :i | authority keep: (self machine: i of: now) of: now in: now as: 0 digest: nil caller: self operator key: key value ] ].
		1 to: 3 do: [ :i | | storage |
			storage := key value.
			authority confirmBackupTo: (self machine: i of: next) in: next storage: storage.
			authority showStorage: storage of: (self machine: i of: next) in: next ].
		authority declareBaselineOf: next accepting: #() caller: self operator key: key value.
		members at: next put: ((state at: 3) collect: [ :home | { home. state at: 2 } ]) asArray.
		begins at: next put: (state at: 2).
		ends at: next put: (state at: 2) + 1.
		(state at: 3) do: [ :home | 1 to: now do: [ :old | | real |
			real := holds value: state first value: home value: old.
			(real notNil and: [ real <= (state at: 2) ]) ifTrue: [ truth at: { next. home. old } put: (state at: 2) ] ] ] ].
	1 to: aCount do: [ :step | | now what |
		now := authority lineage.
		ends at: now put: (ends at: now) + (draw value: 4).
		what := draw value: 20.
		what <= 2 ifTrue: [ restart value ].
		what = 3 ifTrue: [ | var home |
			births size < 6 ifTrue: [
				home := authority createHome.
				births at: home put: now.
				members at: now put: ((members at: now) copyWith: { home. ends at: now }) ] ].
		(what between: 4 and: 5) ifTrue: [
			authority issueSessionTo: 'alice' utf8Encoded.
			sessions at: now put: (sessions at: now ifAbsent: [ 0 ]) + 1 ].
		(what between: 6 and: 9) ifTrue: [ | var home var old |
			"The home settles everything of an old lineage at this entry."
			now > 1 ifTrue: [
				home := ((members at: now) at: (draw value: (members at: now) size)) first.
				old := draw value: now - 1.
				(holds value: now value: home value: old) isNil ifTrue: [ truth at: { now. home. old } put: (ends at: now) ] ] ].
		(what between: 10 and: 13) ifTrue: [ | var home var open |
			"It says what is open there."
			home := ((members at: now) at: (draw value: (members at: now) size)) first.
			open := OrderedCollection new.
			1 to: now - 1 do: [ :old | (holds value: now value: home value: old) isNil ifTrue: [ open addAll: (authority lineages sessionsOf: old) runs ] ].
			authority isOpen: open asArray at: home in: now through: (ends at: now) ].
		(what between: 14 and: 16) ifTrue: [ registerAt value: now value: (ends at: now) ].
		what = 17 ifTrue: [ | var lineage |
			"One that was cut earlier, in any lineage, and is registered only now."
			lineage := draw value: now.
			registerAt value: lineage value: (begins at: lineage) + (draw value: (ends at: lineage) - (begins at: lineage)) ].
		(what >= 18 and: [ backups notEmpty and: [ now < 7 ] ]) ifTrue: [ | var chosen |
			chosen := backups at: (draw value: backups size).
			restoreFrom value: chosen value: ((draw value: 2) = 1 ifTrue: [ (chosen at: 2) + (draw value: 1 + (0 max: (ends at: now) - (chosen at: 2))) - 1 ] ifFalse: [ nil ]) ].
		(step \\ 5 = 0 or: [ what >= 18 ]) ifTrue: [ check value ] ].
	^ { right. faults asArray. authority lineage }
]

{ #category : #fixtures }
TesseraLineagesTest >> assertHistories: someSeeds [
	| var right var lineages faults |
	right := 0.
	lineages := 0.
	faults := OrderedCollection new.
	someSeeds do: [ :seed | | told |
		told := self historyOf: seed steps: 30.
		right := right + told first.
		lineages := lineages + told last.
		(told at: 2) do: [ :each | faults add: 'seed ' , seed printString , ' ' , each ] ].
	self assert: faults isEmpty description: faults size printString , ' faults, the first ' , (faults isEmpty ifTrue: [ '' ] ifFalse: [ faults first ]).
	self assert: (right > 100 and: [ lineages > (someSeeds size * 3) ]) description: right printString , ' true answers, ' , lineages printString , ' lineages'
]

{ #category : #tests }
TesseraLineagesTest >> testNothingIsCalledKnownThatIsNot1 [
	"Random histories (historyOf:steps:)."
	self assertHistories: #(1 2 3 4 5)
]

{ #category : #tests }
TesseraLineagesTest >> testNothingIsCalledKnownThatIsNot2 [
	"Random histories (historyOf:steps:)."
	self assertHistories: #(6 7 8 9 10)
]

{ #category : #tests }
TesseraLineagesTest >> testNothingIsCalledKnownThatIsNot3 [
	"Random histories (historyOf:steps:)."
	self assertHistories: #(11 12 13 14 15)
]

{ #category : #tests }
TesseraLineagesTest >> testNothingIsCalledKnownThatIsNot4 [
	"Random histories (historyOf:steps:)."
	self assertHistories: #(16 17 18 19 20)
]

{ #category : #tests }
TesseraLineagesTest >> testNothingIsCalledKnownThatIsNot5 [
	"Random histories (historyOf:steps:)."
	self assertHistories: #(21 22 23 24 25)
]

{ #category : #tests }
TesseraLineagesTest >> testNothingIsCalledKnownThatIsNot6 [
	"Random histories (historyOf:steps:)."
	self assertHistories: #(26 27 28 29 30)
]

{ #category : #tests }
TesseraLineagesTest >> testNothingIsCalledKnownThatIsNot7 [
	"Random histories (historyOf:steps:)."
	self assertHistories: #(31 32 33 34 35)
]

{ #category : #tests }
TesseraLineagesTest >> testNothingIsCalledKnownThatIsNot8 [
	"Random histories (historyOf:steps:)."
	self assertHistories: #(36 37 38 39 40)
]

{ #category : #tests }
TesseraLineagesTest >> testWhatThePolicyDoesNotWaitForIsTold [
	"The policy waits for no backup, and lineage 1's is usable and lacks what was settled. Nothing holds the body back (needOf: is nil), and standing tells how many backups may miss it, as giving it up does (leftBy:)."
	| authority left |
	authority := self servingWithAVoterKeptOf: #(1).
	authority keepOldData: #untilSettled.
	authority isOpen: #() at: 1 in: 2 through: 30.
	left := authority lineages leftBy: 1.
	self assert: left last equals: 1.
	self assert: (authority lineages needOf: 1) isNil.
	self assertAnswer: (authority standingOfLineages at: 17) is: { { 1. #(). nil. 1 } }
]

{ #category : #tests }
TesseraLineagesTest >> testARepeatOfTheStepForManyIsAnsweredAsTheFirst [
	"The answer to the first 64 was lost, and the operator's tool asks again under the same key (TesseraAdministrator asking:). It is told of the next ones alone, and its sum lacks 64."
	| authority newest first again |
	store := TesseraMemoryStore node: 0 quota: 10000000.
	incarnation := 0.
	authority := self restored.
	1 to: 70 do: [ :i | self register: (self backupOf: #(1) group: 2 lineage: 2 at: 10 + i) at: authority ].
	newest := (self backupOf: #(1) group: 2 lineage: 2 at: 80) digest.
	first := authority destroyBackupsReplacedBy: newest caller: self operator key: (self bytes: 100).
	again := authority destroyBackupsReplacedBy: newest caller: self operator key: (self bytes: 100).
	self assertAnswer: again is: first
]

{ #category : #tests }
TesseraLineagesTest >> testAHomeThatALineageServedBegunEmptyIsAsked [
	"Home 2 was lost with lineage 1, and lineage 2's nodes serve it all the same, begun empty; lineage 3 began from its backup of both homes. What home 2 was asked in lineage 2 stands in lineage 2's log, and what it had in lineage 1 in none of the states since: for each of the two it is asked."
	| authority |
	authority := self homeTwoLost.
	self register: (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) at: authority.
	self replaceLineageTwoAt: authority from: (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) declaring: true.
	authority isOpen: #() at: 1 in: 3 through: 50.
	#(1 2) do: [ :old | self assert: (authority lineages homesOpenIn: old) equals: { { 3. 2 } } ]
]

{ #category : #fixtures }
TesseraLineagesTest >> homeTwoLost [
	"Homes 1 and 2 are lineage 1's; lineage 2 began from a backup of home 1 alone, and serves. node-1 is kept. Carol's session is lineage 2's."
	| authority backup |
	store := TesseraMemoryStore node: 0 quota: 1000000.
	incarnation := 0.
	authority := self authority.
	authority ensureGenesisHomes: 2.
	authority issueSessionTo: 'alice' utf8Encoded.
	backup := self backupOf: #(1) group: 1 lineage: 1 at: 6.
	self register: backup at: authority.
	authority requestLease: (self lease: (self machine: 1 of: 1) group: 1 storage: 1 id: 1) at: 1000000.
	authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000.
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. backup digest } } caller: self operator key: (self bytes: 1).
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 2).
	self sayLost: 1 at: authority.
	1 to: 3 do: [ :each | authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each) ].
	self showAll: authority.
	authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3).
	authority issueSessionTo: 'carol' utf8Encoded.
	^ authority
]

{ #category : #tests }
TesseraLineagesTest >> testABackupWithTheOldContentOfALostHomeIsLeft [
	"Lineage 1's node-2 made a backup of both homes through entry 5; the one through entry 6, from which lineage 2 began, is of a node that had not been told of home 2 yet (deploying.md, 'One that still runs without the new home'). The one of both homes is registered only now. Lineage 2 serves home 2, begun empty, and its backup through 40 names both. What home 2 had in lineage 1 stands in the one through 5 alone."
	| authority old |
	authority := self homeTwoLost.
	old := self backupOf: #(1 2) group: 1 lineage: 1 at: 5.
	self register: old at: authority.
	self register: (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) at: authority.
	self deny: ((authority lineages backupsReplacedBy: (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) digest) first includes: old digest) description: 'the new one is said to stand in for it'
]

{ #category : #tests }
TesseraLineagesTest >> testALaterBodyWhereNothingWasLeftOfTheFirst [
	"Every machine of lineage 1 was lost for good, and nothing can tell what its callers asked after the backup: its sessions stay open at the home for ever. Lineage 2 began from that backup and made one of its own through 40, from which lineage 3 began: whatever lineage 2 knew of lineage 1, lineage 3 has. The home settled all of lineage 2's requests, and lineage 1's backup is destroyed. Lineage 2's machines show nothing of lineage 1 that lineage 3 lacks, so that its body is given up by the plain step. Had the home been told in lineage 2 what lineage 1's machines show, that would stand in lineage 2's log, and count."
	| authority why |
	authority := self restored.
	authority issueSessionTo: 'carol' utf8Encoded.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. (self backupOf: #(1) group: 2 lineage: 2 at: 40) digest } } caller: self operator key: (self bytes: 150).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 151).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 9).
	self sayKept: 1 of: 2 in: 2 at: authority.
	2 to: 3 do: [ :each | authority keep: (self machine: each of: 2) of: 2 in: 2 as: 0 digest: nil caller: self operator key: (self bytes: 160 + each) ].
	authority recoverGroup: 3 in: 3 from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) bytes reading: 2 as: (self readOf: 2 at: authority) caller: self operator key: (self bytes: 152).
	1 to: 3 do: [ :each |
		authority confirmBackupTo: (self machine: each of: 3) in: 3 storage: (self bytes: 30 + each).
		authority showStorage: (self bytes: 30 + each) of: (self machine: each of: 3) in: 3 ].
	authority declareBaselineOf: 3 accepting: #() caller: self operator key: (self bytes: 153).
	authority isOpen: { { 1. 1002 } } at: 1 in: 3 through: 50.
	self register: (self backupOf: #(1) group: 3 lineage: 3 at: 60) at: authority.
	authority destroyBackupsReplacedBy: (self backupOf: #(1) group: 3 lineage: 3 at: 60) digest caller: self operator key: (self bytes: 100).
	self assert: authority lineages usableBackups size equals: 1.
	self assert: (authority lineages lineagesShownBy: 2 about: 1 beyond: (authority lineages stateOf: authority lineages current groups first last) by: authority lineages origins) equals: { 2 }.
	why := self refusalOf: [ authority giveUpBodyOf: 2 caller: self keeper key: (self bytes: 90) ].
	self assert: why isNil description: why
]

{ #category : #tests }
TesseraLineagesTest >> testARepeatAfterAStartAndARecovery [
	"The state recovered for lineage 2 is destroyed by the great step, and told so again after a start, under the same key. A state that was destroyed and is there again by a recovery is no longer destroyed, and the repeat of the old step leaves it alone; another step takes it."
	| var authority first state say |
	authority := self servingWithAVoterKeptOf: #(1).
	first := self backupOf: #(1) group: 1 lineage: 1 at: 5.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	say := [ :byte :end :lineage | authority destroyBackupsReplacedBy: (self backupOf: #(1) group: lineage lineage: lineage at: end) digest caller: self operator key: (self bytes: byte) ].
	self assertAnswer: (say value: 100 value: 40 value: 2) is: { 1. 0. 0 }.
	authority := self authority.
	self assertAnswer: (say value: 100 value: 40 value: 2) is: { 1. 0. 0 }.
	"Lineage 3 is to begin from 40, and its voter shows more: 45."
	authority reserveLineageFor: 2 groups: { { 3. self machinesOf: 3. (self backupOf: #(1) group: 2 lineage: 2 at: 40) digest } } caller: self operator key: (self bytes: 150).
	authority fenceLineage: 2 caller: self operator key: (self bytes: 151).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 9).
	self sayKept: 1 of: 2 in: 2 at: authority.
	2 to: 3 do: [ :each | authority keep: (self machine: each of: 2) of: 2 in: 2 as: 0 digest: nil caller: self operator key: (self bytes: 160 + each) ].
	state := self backupOf: #(1) group: 2 lineage: 2 at: 45.
	authority recoverGroup: 3 in: 3 from: state bytes reading: 2 as: (self readOf: 2 at: authority) caller: self operator key: (self bytes: 152).
	authority destroyBackup: state digest caller: self operator key: (self bytes: 154).
	authority recoverGroup: 3 in: 3 from: state bytes reading: 2 as: (self readOf: 2 at: authority) caller: self operator key: (self bytes: 155).
	1 to: 3 do: [ :each |
		authority confirmBackupTo: (self machine: each of: 3) in: 3 storage: (self bytes: 30 + each).
		authority showStorage: (self bytes: 30 + each) of: (self machine: each of: 3) in: 3 ].
	authority declareBaselineOf: 3 accepting: #() caller: self operator key: (self bytes: 153).
	self register: (self backupOf: #(1) group: 3 lineage: 3 at: 60) at: authority.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 47) at: authority.
	self assertAnswer: (say value: 101 value: 60 value: 3) is: { 2. 0. 1 }.
	authority := self authority.
	self assertAnswer: (say value: 101 value: 60 value: 3) is: { 2. 0. 1 }.
	self assert: (authority lineages usableBackups collect: [ :each | each at: 5 ]) asArray equals: #(60 47) asArray
]

{ #category : #tests }
TesseraLineagesTest >> testWhatAHomeWasToldInALineageStandsInItsLog [
	"Lineage 2's home 1 was told what lineage 1's machines show (an order of kind 1), after the backup from which lineage 3 began. That may stand in lineage 2's log alone: so lineage 1's requests count for lineage 2's body too, at home 1 and at no other."
	| authority shown |
	authority := self servingWithAVoterKeptOf: #(1 2).
	authority issueSessionTo: 'carol' utf8Encoded.
	self register: (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) at: authority.
	shown := [ :home | authority lineages lineagesShownBy: 2 about: home beyond: { 2. 2. 40. (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) digest } by: authority lineages origins ].
	authority take: (self orderOfKind: 1 named: 7) for: 1 in: 2 caller: self operator key: #[1].
	self replaceLineageTwoAt: authority from: (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) declaring: true.
	self assert: (shown value: 1) equals: { 1. 2 }.
	self assert: (shown value: 2) equals: { 2 }.
	authority issueSessionTo: 'dora' utf8Encoded.
	authority reserveLineageFor: 3 groups: { { 4. self machinesOf: 4. (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) digest } } caller: self operator key: (self bytes: 170).
	authority fenceLineage: 3 caller: self operator key: (self bytes: 171).
	self assert: (TesseraTce encode: (shown value: 1)) = (TesseraTce encode: { 1. 2 }) description: 'what lineage 3 was asked came later'
]

{ #category : #fixtures }
TesseraLineagesTest >> contentOf: aHome in: aLineage through: anIndex events: someEvents origins: someOrigins [
	"The requests at aHome whose outcome the state of aLineage through anIndex shows: those that the state shows from which the lineage began, where that has the home, and those that came into its own log, { index. home. request } each."
	| found origin |
	found := Set new.
	origin := someOrigins at: aLineage ifAbsent: [ nil ].
	(origin notNil and: [ (origin at: 3) includes: aHome ]) ifTrue: [
		found addAll: (self contentOf: aHome in: origin first through: (origin at: 2) events: someEvents origins: someOrigins) ].
	(someEvents at: aLineage) do: [ :each | ((each at: 2) = aHome and: [ each first <= anIndex ]) ifTrue: [ found add: each last ] ].
	^ found
]

{ #category : #fixtures }
TesseraLineagesTest >> evidenceFrom: aSeed steps: aCount [
	"A random history of a deployment of one group, lost and restored again and again, with a model of where the outcome of each committed request can be seen: in the present state, in each backup, on the disks of each lineage that are left. After every step, of each lineage whose old data the authority calls not needed: every request that they show is shown by the present state too, and by each backup that may be restored and holds its home. And of each backup that another is said to stand in for: the other shows all that it shows, for each of its homes. Answers { how often old data were not needed. how often they were. how often without cause. the faults, in words. the lineages. how often a state recovered from an older lineage than the last was begun with. how many backups were said to be replaced }.

	A report tells of the requests of the lineage alone whose disks were read; a body is given up unasked at times."
	| var authority var random draw var unique key var clock requests events origins members ends begins sessions births backups disks faults var free var held var idle var replaced shows registerAt check restoreFrom lose word guide var older |
	older := 0.
	store := TesseraMemoryStore node: 0 quota: 40000000.
	incarnation := 0.
	random := aSeed * 7919 + 13.
	draw := [ :n | random := random * 1103515245 + 12345 \\ 2147483648. (random // 65536 \\ n) + 1 ].
	unique := 0.
	key := [ unique := unique + 1. self uniqueBytes: unique ].
	clock := 1000000.
	requests := OrderedCollection new.
	events := Dictionary new.
	origins := Dictionary new.
	members := Dictionary new.
	ends := Dictionary new.
	begins := Dictionary new.
	sessions := Dictionary new.
	births := Dictionary new.
	backups := OrderedCollection new.
	disks := OrderedCollection new.
	faults := OrderedCollection new.
	free := 0.
	held := 0.
	idle := 0.
	replaced := 0.
	authority := self authority.
	authority ensureGenesisHomes: 1.
	members at: 1 put: { { 1. 1 } }.
	births at: 1 put: 1.
	ends at: 1 put: 10.
	begins at: 1 put: 0.
	events at: 1 put: OrderedCollection new.
	authority requestLease: { self machine: 1 of: 1. 1. key value. key value } at: clock.
	authority commitGrants: (authority proposeGrantsAt: clock) at: clock.
	shows := [ :home :lineage :index | self contentOf: home in: lineage through: index events: events origins: origins ].
	registerAt := [ :lineage :end | | homes var backup |
		homes := (((members at: lineage) select: [ :each | each last <= end ]) collect: [ :each | each first ]) asArray sorted: [ :a :b | a <= b ].
		homes isEmpty ifFalse: [
			backup := self backupOf: homes group: lineage lineage: lineage at: end.
			(authority lineages at: lineage) hasBody ifTrue: [ (authority lineages backupOf: backup digest) isNil ifTrue: [
				self register: backup at: authority.
				backups add: { lineage. end. homes. backup } ] ] ] ].
	lose := [ :lineage |
		1 to: 3 do: [ :i | authority keep: (self machine: i of: lineage) of: lineage in: lineage as: 0 digest: nil caller: self operator key: key value ].
		disks remove: lineage ifAbsent: [ nil ] ].
	check := [ | now |
		now := authority lineage.
		disks do: [ :old | | need var cause |
			need := authority lineages needOf: old.
			cause := nil.
			(births keys asArray sorted: [ :a :b | a <= b ]) do: [ :home | (shows value: home value: old value: (ends at: old)) do: [ :request |
				cause isNil ifTrue: [
					(((members at: now) anySatisfy: [ :each | each first = home ]) and: [ (shows value: home value: now value: (ends at: now)) includes: request ])
						ifFalse: [ cause := { #now. old. home. request } ].
					backups do: [ :each | (((each at: 3) includes: home) and: [ ((shows value: home value: each first value: (each at: 2)) includes: request) not ])
						ifTrue: [ cause := { #backup. old. home. request. each first. each at: 2 } ] ] ] ] ].
			need isNil
				ifTrue: [ free := free + 1. cause isNil ifFalse: [ faults add: cause printString ] ]
				ifFalse: [ held := held + 1. cause isNil ifTrue: [ idle := idle + 1 ] ] ].
		backups do: [ :each |
			(authority lineages backupsReplacedBy: each last digest) first do: [ :digest | | other |
				other := backups detect: [ :one | one last digest = digest ].
				replaced := replaced + 1.
				(other at: 3) do: [ :home |
					((shows value: home value: other first value: (other at: 2)) allSatisfy: [ :request | (shows value: home value: each first value: (each at: 2)) includes: request ])
						ifFalse: [ faults add: { #replaced. other first. other at: 2. home. each first. each at: 2 } printString ] ] ] ] ].
	word := [ :home :often | | now open known |
		"Under which sessions something is open there: where it lacks a request, and sometimes where it does not."
		now := authority lineage.
		open := OrderedCollection new.
		known := shows value: home value: now value: (ends at: now).
		1 to: now - 1 do: [ :old | ((draw value: often) = 1 or: [ (1 to: requests size) anySatisfy: [ :i | (requests at: i) = { home. old } and: [ (known includes: i) not ] ] ])
			ifTrue: [ open addAll: (authority lineages sessionsOf: old) runs ] ].
		authority isOpen: open asArray at: home in: now through: (ends at: now) ].
	guide := [ | now new |
		"The operator does as the guide says: every home is asked, a backup made after that, and all that it stands in for said to be destroyed."
		now := authority lineage.
		(members at: now) do: [ :each | word value: each first value: 1000 ].
		ends at: now put: (ends at: now) + 1.
		registerAt value: now value: (ends at: now).
		new := backups detect: [ :each | each first = now and: [ (each at: 2) = (ends at: now) ] ].
		check value.
		(authority lineages backupsReplacedBy: new last digest) first do: [ :digest | backups remove: (backups detect: [ :one | one last digest = digest ]) ].
		authority destroyBackupsReplacedBy: new last digest caller: self operator key: key value ].
	restoreFrom := [ :chosen :further :said | | now next var state |
		now := authority lineage.
		next := now + 1.
		"A home of a backup that is left behind has to be in the one chosen."
		backups copy do: [ :each | ((each at: 3) allSatisfy: [ :home | (chosen at: 3) includes: home ]) ifFalse: [
			authority destroyBackup: each last digest caller: self operator key: key value.
			backups remove: each ] ].
		authority reserveLineageFor: now groups: { { next. self machinesOf: next. chosen last digest } } caller: self operator key: key value.
		(draw value: 3) = 1 ifTrue: [ authority := self authority ].
		authority fenceLineage: now caller: self operator key: key value.
		clock := clock + (TesseraProfile leaseDurationMicros * 3).
		authority advanceTo: clock.
		disks add: now.
		said = 1 ifTrue: [ authority keep: (self machine: 1 of: now) of: now in: now as: 2 digest: (TesseraSha384 digestOf: key value) caller: self operator key: key value.
			2 to: 3 do: [ :i | authority keep: (self machine: i of: now) of: now in: now as: 0 digest: nil caller: self operator key: key value ] ].
		said = 2 ifTrue: [ lose value: now ].
		"Said nothing: where the group could go on from its voters it has to be said after all."
		(authority lineages unsaidOf: next) isEmpty ifFalse: [ disks copy do: [ :old | (authority lineages unspokenOf: old) isEmpty ifFalse: [ lose value: old ] ] ].
		state := chosen.
		(said = 1 and: [ chosen first = now ]) ifTrue: [ | homes origin |
			homes := (((members at: now) select: [ :each | each last <= further ]) collect: [ :each | each first ]) asArray sorted: [ :a :b | a <= b ].
			origin := self backupOf: homes group: now lineage: now at: further.
			authority recoverGroup: next in: next from: origin bytes reading: now as: (self readOf: now at: authority) caller: self operator key: key value.
			state := { now. further. homes. origin }.
			(backups anySatisfy: [ :each | each last digest = origin digest ]) ifFalse: [ backups add: state ] ].
		"Or the disks of an older lineage take it further (a recovered state of an older one than the last)."
		(draw value: 2) = 1 ifTrue: [
			((authority lineages keptSourcesOf: next) detect: [ :each | each first < now and: [ (disks includes: each first) and: [ state last = chosen last ] ] ] ifNone: [ nil ]) ifNotNil: [ :source | | old low var far var homes var origin |
				old := source first.
				low := (begins at: old) max: (chosen at: 2).
				(ends at: old) >= low ifTrue: [
					far := low + (draw value: (ends at: old) - low + 1) - 1.
					homes := (((members at: old) select: [ :each | each last <= far ]) collect: [ :each | each first ]) asArray sorted: [ :a :b | a <= b ].
					origin := self backupOf: homes group: old lineage: old at: far.
					[ authority recoverGroup: next in: next from: origin bytes reading: old as: (self readOf: old at: authority) caller: self operator key: key value.
					state := { old. far. homes. origin }.
					older := older + 1.
					(backups anySatisfy: [ :each | each last digest = origin digest ]) ifFalse: [ backups add: state ] ] on: TesseraAuthorityRefused do: [ :e | e return: nil ] ] ] ].
		"What is kept of an older one and goes on from there is read as well, and shows no more; or its disks are given up as lost."
		(authority lineages keptSourcesOf: next) do: [ :each | each last ifFalse: [
			[ authority recoverGroup: next in: next from: state last bytes reading: each first as: (self readOf: each first at: authority) caller: self operator key: key value ]
				on: TesseraAuthorityRefused do: [ :e | e return: (lose value: each first) ] ] ].
		1 to: 3 do: [ :i | | storage |
			storage := key value.
			authority confirmBackupTo: (self machine: i of: next) in: next storage: storage.
			authority showStorage: storage of: (self machine: i of: next) in: next ].
		authority declareBaselineOf: next accepting: #() caller: self operator key: key value.
		origins at: next put: { state first. state at: 2. state at: 3 }.
		members at: next put: ((state at: 3) collect: [ :home | { home. state at: 2 } ]) asArray.
		events at: next put: OrderedCollection new.
		begins at: next put: (state at: 2).
		ends at: next put: (state at: 2) + 1 ].
	1 to: aCount do: [ :step | | now what home |
		now := authority lineage.
		ends at: now put: (ends at: now) + (draw value: 3).
		home := ((members at: now) at: (draw value: (members at: now) size)) first.
		what := draw value: 34.
		what = 1 ifTrue: [ authority := self authority ].
		((what = 2 or: [ what = 31 ]) and: [ births size < 4 ]) ifTrue: [ | new |
			new := authority createHome.
			births at: new put: now.
			members at: now put: ((members at: now) copyWith: { new. ends at: now }) ].
		(what = 3 or: [ what >= 32 ]) ifTrue: [ | lost |
			"The nodes are told of a home that the state lacked: it begins empty."
			lost := births keys asArray reject: [ :each | (members at: now) anySatisfy: [ :one | one first = each ] ].
			lost isEmpty ifFalse: [ members at: now put: ((members at: now) copyWith: { lost first. ends at: now }) ] ].
		(what between: 4 and: 8) ifTrue: [
			(sessions includesKey: now) ifFalse: [
				authority issueSessionTo: 'alice' utf8Encoded.
				sessions at: now put: 1 ].
			requests add: { home. now }.
			(events at: now) add: { ends at: now. home. requests size } ].
		((what between: 9 and: 12) and: [ disks notEmpty ]) ifTrue: [ | old |
			"The home is told what the disks of one lineage show."
			old := disks at: (draw value: disks size).
			authority take: (self orderOfKind: 1 named: unique \\ 200 + 1) for: home in: now caller: self operator key: key value.
			(shows value: home value: old value: (ends at: old)) do: [ :request | (requests at: request) last = old ifTrue: [ (events at: now) add: { ends at: now. home. request } ] ] ].
		(what between: 13 and: 16) ifTrue: [ word value: home value: 15 ].
		(what between: 17 and: 18) ifTrue: [ guide value ].
		(what between: 19 and: 21) ifTrue: [ registerAt value: now value: (ends at: now) ].
		what = 22 ifTrue: [ | lineage |
			"One that was cut earlier, in any lineage, and is registered only now."
			lineage := draw value: now.
			registerAt value: lineage value: (begins at: lineage) + (draw value: (ends at: lineage) - (begins at: lineage)) ].
		(what = 23 and: [ backups size > 1 ]) ifTrue: [ | one |
			one := backups at: (draw value: backups size).
			authority destroyBackup: one last digest caller: self operator key: key value.
			backups remove: one ].
		((what between: 24 and: 26) and: [ backups notEmpty ]) ifTrue: [ | new |
			new := backups inject: backups first into: [ :best :each | (each first > best first or: [ each first = best first and: [ (each at: 2) > (best at: 2) ] ]) ifTrue: [ each ] ifFalse: [ best ] ].
			(authority lineages backupsReplacedBy: new last digest) first do: [ :digest | backups remove: (backups detect: [ :one | one last digest = digest ]) ].
			authority destroyBackupsReplacedBy: new last digest caller: self operator key: key value ].
		(what = 27 and: [ disks notEmpty ]) ifTrue: [ | old |
			old := disks at: (draw value: disks size).
			(authority lineages needOf: old) isNil ifTrue: [
				authority giveUpBodyOf: old caller: self keeper key: key value.
				disks remove: old ] ].
		(what = 27 and: [ disks notEmpty and: [ (draw value: 2) = 1 ] ]) ifTrue: [ | old |
			old := disks at: (draw value: disks size).
			authority giveUpUnaskedTheBodyOf: old caller: self keeper key: key value.
			disks remove: old ].
		((what between: 28 and: 30) and: [ backups notEmpty and: [ now < 6 ] ]) ifTrue: [ | chosen |
			chosen := (draw value: 3) = 1
				ifTrue: [ backups inject: backups first into: [ :few :each | (each at: 3) size < (few at: 3) size ifTrue: [ each ] ifFalse: [ few ] ] ]
				ifFalse: [ backups at: (draw value: backups size) ].
			restoreFrom value: chosen value: ((chosen at: 2) + (draw value: 1 + (0 max: (ends at: now) - (chosen at: 2))) - 1 min: (ends at: now)) value: (draw value: 3) ].
		what > 8 ifTrue: [ check value ] ].
	^ { free. held. idle. faults asArray. authority lineage. older. replaced }
]

{ #category : #fixtures }
TesseraLineagesTest >> assertEvidence: someSeeds [
	| var free var held var idle var lineages var replaced faults |
	free := 0.
	held := 0.
	idle := 0.
	lineages := 0.
	replaced := 0.
	faults := OrderedCollection new.
	someSeeds do: [ :seed | | told |
		told := self evidenceFrom: seed steps: 90.
		free := free + told first.
		held := held + (told at: 2).
		idle := idle + (told at: 3).
		lineages := lineages + (told at: 5).
		replaced := replaced + told last.
		(told at: 4) do: [ :each | faults add: 'seed ' , seed printString , ' ' , each ] ].
	Transcript show: 'evidence: not needed ' , free printString , ', needed ' , held printString , ', of these without cause ' , idle printString , ', replaced ' , replaced printString , ', lineages ' , lineages printString , ', faults ' , faults size printString; cr.
	self assert: faults isEmpty description: faults size printString , ' faults, the first ' , (faults isEmpty ifTrue: [ '' ] ifFalse: [ faults first ]).
	self assert: (free > 20 and: [ held > 20 and: [ replaced > 20 and: [ lineages >= (someSeeds size * 2) ] ] ]) description: { free. held. replaced. lineages } printString
]

{ #category : #tests }
TesseraLineagesTest >> testNoEvidenceIsCalledNotNeeded1 [
	"Random histories (evidenceFrom:steps:), chosen because the two tests notice each of the serious faults that earlier versions had."
	self assertEvidence: #(32 159 213)
]

{ #category : #tests }
TesseraLineagesTest >> testNoEvidenceIsCalledNotNeeded2 [
	"Random histories (evidenceFrom:steps:), chosen because the two tests notice each of the serious faults that earlier versions had."
	self assertEvidence: #(20 100 246)
]

{ #category : #tests }
TesseraLineagesTest >> testAVoterThatNeverHadAStorageKeepsNothing [
	"node-1 of lineage 1 had a lease for its storage and is kept; node-2 and node-3 never showed one, and nothing was said of them. Nothing can be left of them, and nobody is asked to say so."
	| authority why |
	authority := self servingWithAVoterKeptOf: #(1).
	self assert: (authority lineages unspokenOf: 1) isEmpty.
	why := self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ].
	self deny: (why includesSubstring: 'Nobody has said yet') description: why.
	self assert: (why includesSubstring: 'what may be left of node-1 may show it') description: why
]

{ #category : #tests }
TesseraLineagesTest >> testAGroupThatBeganBeforeItWasSettledDoesNotKnowIt [
	"The home of lineage 2 settled lineage 1's requests by entry 30, and lineage 3 began from a backup of lineage 2 through entry 20: its home has to say what it knows, and until then the body is needed."
	| authority why |
	authority := self servingWithAVoterKeptOf: #(1).
	authority isOpen: #() at: 1 in: 2 through: 30.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 20) at: authority.
	self replaceLineageTwoAt: authority from: (self backupOf: #(1) group: 2 lineage: 2 at: 20) declaring: true.
	self assert: (authority lineages knownAt: 1 in: 3 group: 3 of: 1) isNil.
	why := self refusalOf: [ authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 90) ].
	self assert: (why includesSubstring: '(missing: home 1)') description: why
]

{ #category : #tests }
TesseraLineagesTest >> testAHomeThatALineageBeganWithMayBeLostWithIt [
	"Home 2 was created in lineage 1 and came into lineage 2 by its backup. Lineage 3 began from a backup that holds home 1 alone: what lineage 2's machines kept may be all that shows home 2 as it was last."
	| authority |
	authority := self servingWithAVoterKeptOf: #(1 2).
	authority issueSessionTo: 'carol' utf8Encoded.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	authority destroyBackup: (self backupOf: #(1 2) group: 1 lineage: 1 at: 5) digest caller: self operator key: (self bytes: 92).
	self replaceLineageTwoAt: authority from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) declaring: true.
	#(1 2) do: [ :old | self assert: (authority lineages homesLostSince: old) asArray equals: { 2 } ]
]

{ #category : #tests }
TesseraLineagesTest >> testAHomeThatWasLostOneRestorationAgo [
	"Home 2 was lost with lineage 1 and began empty in lineage 2, whose backup names it; lineage 3 began from that. Its home 2 was told the outcomes of lineage 1's requests, and every home knows everything. In lineage 2 the plain step is refused for lineage 1, since its machines may be all that shows what home 2 had. In lineage 3 nothing has changed about that, though the state from which it began names home 2."
	| authority before after |
	authority := self homeTwoBegunEmpty.
	#(1 2) do: [ :home | authority isOpen: #() at: home in: 2 through: 30 ].
	self register: (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) at: authority.
	authority destroyBackupsReplacedBy: (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) digest caller: self operator key: (self bytes: 100).
	before := authority lineages needOf: 1.
	self replaceLineageTwoAt: authority from: (self backupOf: #(1 2) group: 2 lineage: 2 at: 40) declaring: true.
	after := authority lineages needOf: 1.
	self assert: (before beginsWith: 'a later lineage began without home 2') description: before printString.
	self assert: after equals: before
]

{ #category : #fixtures }
TesseraLineagesTest >> homeTwoBegunEmpty [
	"Homes 1 and 2 are lineage 1's; lineage 2 began from a backup of home 1 alone. node-1 of lineage 1 is kept."
	| authority backup |
	authority := self authority.
	authority ensureGenesisHomes: 2.
	authority issueSessionTo: 'alice' utf8Encoded.
	backup := self backupOf: #(1) group: 1 lineage: 1 at: 5.
	self register: backup at: authority.
	authority requestLease: (self lease: (self machine: 1 of: 1) group: 1 storage: 1 id: 1) at: 1000000.
	authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000.
	authority reserveLineageFor: 1 groups: { { 2. self machinesOf: 2. backup digest } } caller: self operator key: (self bytes: 1).
	authority fenceLineage: 1 caller: self operator key: (self bytes: 2).
	authority advanceTo: 1000000 + (TesseraProfile leaseDurationMicros * 2).
	self sayKept: 1 of: 1 in: 1 at: authority.
	authority recoverGroup: 2 in: 2 from: backup bytes reading: 1 as: (self readOf: 1 at: authority) caller: self operator key: (self bytes: 5).
	1 to: 3 do: [ :each | authority confirmBackupTo: (self machine: each of: 2) in: 2 storage: (self bytes: 20 + each) ].
	self showAll: authority.
	authority declareBaselineOf: 2 accepting: #() caller: self operator key: (self bytes: 3).
	^ authority
]

{ #category : #tests }
TesseraLineagesTest >> testAWordCountsAlsoWhereThatBodyIsGone [
	"Lineage 1's body is given up, unasked. Lineage 2's voter is kept, and began with more of lineage 1 than lineage 3 did. So what home 1 says of lineage 1's requests is recorded all the same, and frees lineage 2's body."
	| authority |
	authority := self lineageThreeBesideLineageTwoThrough: 9.
	authority giveUpUnaskedTheBodyOf: 1 caller: self keeper key: (self bytes: 89).
	self assert: (authority lineages homesOpenIn: 2) equals: { { 3. 1 } }.
	authority isOpen: #() at: 1 in: 3 through: 15.
	self assert: (authority lineages knownAt: 1 in: 3 group: 3 of: 1) equals: 15.
	self assert: (authority lineages homesOpenIn: 2) isEmpty
]

{ #category : #tests }
TesseraLineagesTest >> testALostHomeOfALineageThatIssuedNothing [
	"Home 2 was lost with lineage 1, and lineage 2 issued no session. Its nodes may have served the home all the same, begun empty: what either lineage kept may be all that shows what it had."
	| authority |
	authority := self homeTwoBegunEmpty.
	self register: (self backupOf: #(1) group: 2 lineage: 2 at: 40) at: authority.
	self replaceLineageTwoAt: authority from: (self backupOf: #(1) group: 2 lineage: 2 at: 40) declaring: true.
	self assert: (authority lineages sessionsOf: 2) isEmpty.
	#(1 2) do: [ :old | self assert: (authority lineages homesLostSince: old) equals: { 2 } ]
]

{ #category : #tests }
TesseraLineagesTest >> testADecisionAddsNothingToWhatABodyShows [
	"That a person decided about a finding (an order of kind 2) tells the home nothing of a request that it did not know: lineage 1's requests do not count for lineage 2's body by that."
	| authority backup |
	authority := self servingWithAVoterKeptOf: #(1).
	authority issueSessionTo: 'carol' utf8Encoded.
	backup := self backupOf: #(1) group: 2 lineage: 2 at: 40.
	self register: backup at: authority.
	authority take: (self decisionOn: (self keyIn: 1001) named: 7) for: 1 in: 2 caller: self judge key: #[1].
	self replaceLineageTwoAt: authority from: backup declaring: true.
	self assert: (authority lineages lineagesShownBy: 2 about: 1 beyond: { 2. 2. 40. backup digest } by: authority lineages origins) equals: { 2 }
]
