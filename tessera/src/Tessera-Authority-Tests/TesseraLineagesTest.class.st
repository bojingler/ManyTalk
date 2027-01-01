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
	authority giveUpBodyOf: 1 caller: self keeper key: (self bytes: 4).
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
