"The steps of a restoration as an operator and the machines of the new group ask them of the identity authority's process, over channels (TESSERA §6.4.3; TM9's slice 9g1): TesseraRestorer, the wire, its roles, TesseraAuthorityLoop and TesseraRestorationDesk together, each step refused to whoever may not take it."
Class {
	#name : #TesseraRestorerTest,
	#superclass : #TesseraRestoringAuthorityCase,
	#instVars : [ 'disk' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraRestorerTest >> callerNamed: aName [
	"An open channel of a machine of that name, certified in lineage 1 for the caller of that name."
	| store |
	self expect: aName roles: { TesseraTrustRecords caller: aName utf8Encoded }.
	store := self storeOf: aName number: 1.
	self ask: store.
	^ self channelOf: store
]

{ #category : #helpers }
TesseraRestorerTest >> nextNamed: aName roles: someRoles [
	"An open channel of a machine of that name, certified in lineage 2, where it is not provisioned yet if someRoles are given."
	| store |
	someRoles isNil ifFalse: [ self expect: aName roles: someRoles ].
	store := self storeOfNext: aName number: 1.
	self ask: store.
	^ self channelOf: store
]

{ #category : #helpers }
TesseraRestorerTest >> prepare [
	"An authority that restores, for a test, by the order of chief, and gives bodies up by keeper's; its files are on disk."
	authority restores: true; restoredBy: #('chief') bodiesGivenUpBy: #('keeper'); obeying: #('ops').
	disk := TesseraMemoryDisk empty.
	loop provisioningBy: (TesseraTrustSetup disk: disk suite: self suite)
]

{ #category : #helpers }
TesseraRestorerTest >> rootSigns [
	"The operator carries the request to the trust root's machine, and the certificate back."
	| root |
	root := TesseraMemoryDisk empty.
	root replace: 'issuer.l2.req' bytes: (disk bytesOf: 'issuer.l2.req').
	(TesseraTrustSetup disk: root suite: self suite) certifyIssuer: 'issuer.l2.req'.
	disk replace: 'issuer.l2.cert' bytes: (root bytesOf: 'issuer.l2.cert')
]

{ #category : #helpers }
TesseraRestorerTest >> grantALease [
	"node-2, a voter of lineage 1, is given a lease, which has to run out before anything of lineage 2 is activated."
	| store link var payload |
	self expect: 'node-2'.
	store := self storeOf: 'node-2' number: 1.
	self ask: store.
	link := self channelOf: store.
	link write: (TesseraAuthorityWire leaseRequest: { 'node-2' utf8Encoded. 1. ByteArray new: 16 }).
	payload := nil.
	self stepUntil: [ (payload := link nextPayload) notNil ].
	self assert: (TesseraAuthorityWire answerFrom: payload) first equals: #grant
]

{ #category : #helpers }
TesseraRestorerTest >> newGroup [
	^ { { 2. #('node-4' 'node-5' 'node-6'). TesseraTce hexOf: digest } }
]

{ #category : #helpers }
TesseraRestorerTest >> storageOf: aName [
	^ (self suite digest: aName utf8Encoded) copyFrom: 1 to: 16
]

{ #category : #helpers }
TesseraRestorerTest >> step: aName argument: anArgument on: aLink [
	"The answer to the step asked on aLink, or the reason where it is refused."
	^ [ (self restorerOver: aLink) step: aName argument: anArgument ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ]
]

{ #category : #tests }
TesseraRestorerTest >> testARestorationIsOrderedOverChannels [
	"From the backup to the return to service. The fence ends the operator's own channel after its answer, which names the files that provision this machine for lineage 2, where the operator goes on."
	| var chief var keeper var link var words nodes |
	self prepare; backUp.
	keeper := self callerNamed: 'keeper'.
	self grantALease.
	link := self callerNamed: 'chief'.
	chief := self restorerOver: link.
	words := chief standing.
	self assert: (words beginsWith: 'lineage 1, in service').
	self assert: (words includesSubstring: (TesseraTce hexOf: digest) , ', by node-1, lineage 1, group 1, through entry 5, homes 1').
	words := chief reserve: self newGroup lineage: 1.
	self assert: words equals: 'lineage 2 is reserved to take the place of lineage 1; every home is in a backup named'.
	self assert: (chief reserve: self newGroup lineage: 1) equals: 'lineage 2 is reserved so already'.
	self assert: (chief standing includesSubstring: 'lineage 2, reserved').
	self should: [ chief endLineage: 1 for: 2 ] raise: TesseraAuthorityRefused.
	self should: [ chief beginIssuer ] raise: TesseraAuthorityRefused.
	self assert: (chief makeIssuer includesSubstring: 'issuer request').
	self rootSigns.
	self assert: chief beginIssuer equals: 'the issuer of lineage 2 has begun; the present lineage may be fenced'.
	self should: [ chief endLineage: 1 for: 3 ] raise: TesseraAuthorityRefused.
	self assert: authority lineage equals: 1.
	words := chief endLineage: 1 for: 2.
	self assert: words equals: 'lineage 1 has ended, and lineage 2 begun. provisioned chief under number 1, its secret chief.p1.l2'.
	self assert: (disk sizeOf: 'chief.prov') notNil.
	self stepUntil: [
		all do: [ :each | each read: { link. keeper } do: [ :one :payload | self fail: 'an answer after the fence' ] ].
		link isClosed and: [ keeper isClosed ] ].
	chief := self restorerOver: (self nextNamed: 'chief' roles: nil).
	words := chief standing.
	self assert: (words includesSubstring: 'lineage 1, fenced through session 1000').
	self assert: (words includesSubstring: 'lineage 2, waiting for its baseline').
	self assert: (words includesSubstring: 'not running yet: node-4, node-5, node-6').
	self assert: (words includesSubstring: 'a lease of a fenced lineage may last another ').
	self assert: ((chief endLineage: 1 for: 2) includesSubstring: 'this machine is provisioned for lineage 2 already').
	loop letPass: 20000000.
	self deny: (chief standing includesSubstring: 'a lease of a fenced lineage').
	nodes := #('node-4' 'node-5') collect: [ :each | | node answer |
		node := self nextNamed: each roles: { TesseraTrustRecords replicaOfGroup: 2 }.
		answer := self step: #confirm argument: { 2. self storageOf: each } on: node.
		self assert: (answer asArray collect: [ :one | (TesseraStatement fromSigned: one) statementType ]) equals: #(15 4) asArray.
		self assert: ((self step: #confirm argument: { 2. self storageOf: 'another' } on: node) isString).
		self assert: (self step: #show argument: { 1. self storageOf: each } on: node) equals: 'a step that only a machine of that group takes'.
		self assert: (TesseraStatement fromSigned: (self step: #show argument: { 2. self storageOf: each } on: node)) statementType equals: 4.
		node ].
	authority reserveOidsFor: 1 incarnation: (authority incarnationOf: 1); reserveEffectIdsFor: 1 incarnation: (authority incarnationOf: 1).
	nodes first write: TesseraAuthorityWire deploymentRequest.
	self stepUntil: [ (words := nodes first nextPayload) notNil ].
	self assert: ((TesseraAuthorityWire answerFrom: words) at: 3) equals: 'lineage 2 began from a backup, of which these facts do not tell'.
	self should: [ chief returnToService: 2 accepting: #() ] raise: TesseraAuthorityRefused.
	self should: [ chief returnToService: 2 accepting: #('node-6' 'node-9') ] raise: TesseraAuthorityRefused.
	self should: [ chief returnToService: 2 accepting: #('node-5' 'node-6') ] raise: TesseraAuthorityRefused.
	self assert: (chief returnToService: 2 accepting: #('node-6')) equals: 'lineage 2 is in service'.
	self should: [ chief giveUpBodyOf: 1 ] raise: TesseraAuthorityRefused.
	keeper := self restorerOver: (self nextNamed: 'keeper' roles: { TesseraTrustRecords caller: 'keeper' utf8Encoded }).
	self should: [ keeper standing ] raise: TesseraAuthorityRefused.
	self assert: (keeper giveUpBodyOf: 1) equals: 'the body of lineage 1 is given up'.
	self assert: (keeper giveUpBodyOf: 1) equals: 'the body of lineage 1 is given up'.
	self assert: ((chief destroyed: (TesseraTce hexOf: digest)) endsWith: 'counts as destroyed').
	words := chief standing.
	self assert: (words includesSubstring: 'its body given up').
	self assert: (words includesSubstring: 'lineage 2, in service').
	self assert: (words includesSubstring: 'homes that no usable backup holds: 1')
]

{ #category : #tests }
TesseraRestorerTest >> testNobodyElseTakesAStep [
	"An operator who may revoke and exclude, a caller with the right to give a body up, and a voter are refused every step that is not theirs, and nothing is recorded; a caller is refused what only a machine of the group may say."
	| ops keeper node store size replica steps |
	self prepare; backUp.
	ops := self callerNamed: 'ops'.
	keeper := self callerNamed: 'keeper'.
	self expect: 'node-2'.
	store := self storeOf: 'node-2' number: 1.
	self ask: store.
	node := self channelOf: store.
	size := authority journal size.
	steps := {
		{ #reserve. { 1. #() } }. { #makeIssuer. nil }. { #beginIssuer. nil }. { #fence. { 1. 2 } }. { #recover. { 2. 2. #[1] } }.
		{ #declare. { 2. #() } }. { #destroy. digest }. { #standing. nil } }.
	steps do: [ :each |
		self assert: (self step: each first argument: each last on: ops) equals: 'this caller is not authorized to order a restoration'.
		self assert: (self step: each first argument: each last on: keeper) equals: 'this caller is not authorized to order a restoration'.
		self assert: (self step: each first argument: each last on: node) equals: 'a step that only a caller asks for' ].
	self assert: (self step: #surrender argument: 1 on: ops) equals: 'this caller is not authorized to give up a lineage''s body'.
	self assert: (self step: #surrender argument: 1 on: node) equals: 'a step that only a caller asks for'.
	self assert: (self step: #register argument: { #[1]. #[2]. #[3] } on: ops) equals: 'this caller is not authorized to order a restoration'.
	replica := 'a step that only a machine of that group takes'.
	self assert: (self step: #confirm argument: { 1. self storageOf: 'ops' } on: ops) equals: replica.
	self assert: (self step: #show argument: { 1. self storageOf: 'ops' } on: keeper) equals: replica.
	self assert: { authority journal size - size. authority lineage. authority lineages reserved } equals: { 0. 1. nil }
]

{ #category : #tests }
TesseraRestorerTest >> testTheProfileDisablesRestoring [
	"The decision T95: whoever has the right is refused all the same where the authority was not begun for a test, before the fence and whatever is asked."
	| chief |
	self prepare; backUp.
	authority restores: TesseraProfile restoreActivation.
	chief := self callerNamed: 'chief'.
	{ { #reserve. { 1. #() } }. { #makeIssuer. nil }. { #fence. { 1. 2 } }. { #standing. nil } } do: [ :each |
		self assert: (self step: each first argument: each last on: chief) equals: 'restoring is disabled in profile ' , TesseraProfile channelProfile ]
]

{ #category : #tests }
TesseraRestorerTest >> testABackupIsRegisteredOverAChannel [
	"By the replica that made it, on its own channel; and brought by the operator, whose word counts for nothing without the replica's signature."
	| chief store node copy var backup parts |
	self prepare.
	chief := self callerNamed: 'chief'.
	self expect: 'node-1'.
	store := self storeOf: 'node-1' number: 1.
	self ask: store.
	node := self channelOf: store.
	copy := self suite digest: 'a copy' utf8Encoded.
	parts := [ :through :key |
		backup := TesseraBackupRecord suite: self suite suiteNumber profile: TesseraProfile channelProfile deployment: 'shop' utf8Encoded lineage: 1 group: 1 base: { 0. 0 } position: { through. 1 } homes: { { 1. 1. through. through. copy } } entriesDigest: copy.
		{ backup bytes. self wordOf: backup under: store trust credential signed key: key. store trust credential signed } ].
	self assert: (self step: #register argument: (parts value: 5 value: store trust keyName) on: node) equals: backup digest.
	self assert: (self step: #register argument: (parts value: 6 value: store trust keyName) on: chief) equals: backup digest.
	self assert: (self step: #register argument: (parts value: 7 value: 'chief') on: chief) isString.
	self assert: authority lineages usableBackups size equals: 2
]

{ #category : #tests }
TesseraRestorerTest >> testFilesOfTheNextIssuerThatCannotBeWritten [
	"The process goes on, the operator is told, and the same step asked again makes them with the same key."
	| chief first |
	self prepare; backUp.
	disk := TesseraStoppingDisk empty.
	disk failingWith: SystemDataError.
	loop provisioningBy: (TesseraTrustSetup disk: disk suite: self suite).
	chief := self restorerOver: (self callerNamed: 'chief').
	chief reserve: self newGroup lineage: 1.
	disk changesLeft: 0.
	self should: [ chief makeIssuer ] raise: TesseraAuthorityRefused.
	self assert: { authority isStopped. authority lineages reserved } equals: { false. 2 }.
	disk changesLeft: nil.
	first := chief makeIssuer.
	self assert: chief makeIssuer equals: first
]

{ #category : #tests }
TesseraRestorerTest >> testAnOperatorsMachineThatIsNotProvisioned [
	"Where its files cannot be written after the fence, the fence stands and the answer says what is left to do."
	| chief words |
	self prepare; backUp.
	disk := TesseraStoppingDisk empty.
	disk failingWith: SystemDataError.
	loop provisioningBy: (TesseraTrustSetup disk: disk suite: self suite).
	chief := self restorerOver: (self callerNamed: 'chief').
	chief reserve: self newGroup lineage: 1.
	chief makeIssuer.
	self rootSigns.
	chief beginIssuer.
	disk changesLeft: 0.
	words := chief endLineage: 1 for: 2.
	self assert: (words includesSubstring: 'this machine is not provisioned for lineage 2, which is to be done at the authority''s machine').
	self assert: { authority lineage. authority credential lineage } equals: { 2. 2 }
]
