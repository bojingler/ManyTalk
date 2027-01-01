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
TesseraRestorerTest >> grantALeaseOn: aStorage [
	"node-2, a voter of lineage 1, is given a lease for its log on aStorage."
	| store link |
	self expect: 'node-2'.
	store := self storeOf: 'node-2' number: 1.
	self ask: store.
	link := self channelOf: store.
	link write: (TesseraAuthorityWire leaseRequest: { 'node-2' utf8Encoded. 1. ByteArray new: 16. aStorage }).
	self stepUntil: [ link nextPayload notNil ]
]

{ #category : #tests }
TesseraRestorerTest >> testWhatIsKeptOfTheOldVotersIsSaid [
	"Once no old lease can be in force, the operator says of each old voter what became of its state; what does not read whole, or is another voter's, is not taken for kept."
	| kept old link var chief var words path refusal |
	self prepare; backUp.
	kept := TesseraMemoryDisk empty.
	path := 'node-2/raft'.
	old := TesseraFileStore node: 2 disk: kept prefix: path segmentBytes: 400 quota: 1000000.
	old homes: #(1); attach: 1.
	1 to: 5 do: [ :i | old append: (TesseraLogEntry group: #[7 7] term: 1 index: i home: 1 type: #noOp payload: #[1]) by: 1 ].
	TesseraFileStore node: 3 disk: kept prefix: 'node-3/raft' segmentBytes: 400 quota: 1000000.
	self grantALeaseOn: old storageId.
	link := self callerNamed: 'chief'.
	chief := self restorerOver: link.
	refusal := [ :name :lineage :where | [ chief keep: name of: 1 lineage: lineage on: kept at: where as: #itsOwnDisk ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ] ].
	self upToTheFence: chief.
	self assert: (refusal value: 'node-2' value: 1 value: path) equals: 'no fenced lineage 1 with node-2 in its group 1'.
	self deny: (chief standing includesSubstring: 'nothing said yet').
	chief endLineage: 1 for: 2.
	self untilEnded: link.
	chief := self restorerOver: (self nextNamed: 'chief' roles: nil).
	words := refusal value: 'node-2' value: 1 value: path.
	self assert: (words beginsWith: 'a lease of a fenced lineage may last another ') description: words.
	loop letPass: 20000000.
	words := chief standing.
	self assert: (words includesSubstring: '  group 1 on node-1, node-2, node-3; nothing said yet of node-2') description: words.
	self assert: (refusal value: 'node-9' value: 1 value: path) equals: 'no fenced lineage 1 with node-9 in its group 1'.
	self assert: (refusal value: 'node-2' value: 2 value: path) equals: 'no fenced lineage 2 with node-2 in its group 1'.
	words := refusal value: 'node-2' value: 1 value: 'node-3/raft'.
	self assert: (words endsWith: 'a file of it is damaged, missing or another node''s') description: words.
	TesseraFileStore node: 2 disk: kept prefix: 'emptied/raft' segmentBytes: 400 quota: 1000000.
	words := refusal value: 'node-2' value: 1 value: 'emptied/raft'.
	self assert: (words endsWith: 'it is another storage than the one that the authority gave leases to') description: words.
	words := refusal value: 'node-2' value: 1 value: 'node-2/other'.
	self assert: (words endsWith: 'no voter wrote there') description: words.
	words := refusal value: 'node-3' value: 1 value: 'node-3/raft'.
	self assert: (words endsWith: 'it is another storage than the one that the authority gave leases to') description: words.
	kept damage: path , '/log/' , (kept list: path , '/log') first key at: 40.
	words := refusal value: 'node-2' value: 1 value: path.
	self assert: (words endsWith: 'a file of it is damaged, missing or another node''s') description: words.
	words := chief standing.
	self assert: (words includesSubstring: 'nothing said yet of node-2') description: words.
	kept damage: path , '/log/' , (kept list: path , '/log') first key at: 40.
	words := chief keep: 'node-2' of: 1 lineage: 1 on: kept at: path as: #itsOwnDisk.
	self assert: words equals: 'node-2 of group 1 is kept on its own disk: its log from entry 1 to 5'.
	self assert: (chief lost: 'node-1' of: 1 lineage: 1) equals: 'node-1 of group 1 is not kept'.
	words := chief standing.
	self assert: (words includesSubstring: '; kept on its own disk: node-2; not kept: node-1') description: words.
	self assert: ((TesseraKeptDirectory on: kept at: path node: 2) voterRecordedAs: ((authority lineages keptOf: 1) at: 2)) isRead.
	chief lost: 'node-2' of: 1 lineage: 1.
	self assert: ((TesseraKeptDirectory on: kept at: path node: 2) voterRecordedAs: ((authority lineages keptOf: 1) at: 2)) reason equals: #notRetained.
	chief keep: 'node-2' of: 1 lineage: 1 on: kept at: path as: #itsOwnDisk.
	words := chief standing.
	self assert: (words includesSubstring: '; kept on its own disk: node-2; not kept: node-1') description: 'said, taken back, and said again: ' , words.
	chief keep: 'node-2' of: 1 lineage: 1 on: kept at: path as: #copiedAfterTheWait.
	words := chief standing.
	self assert: (words includesSubstring: '; kept as a copy: node-2; not kept: node-1') description: words.
	words := chief keep: 'node-2' of: 1 lineage: 1 on: kept at: path as: #copiedEarlier.
	self assert: (words beginsWith: 'node-2 of group 1 is kept as an early copy, which shows what ran and never what did not') description: words.
	self assert: (chief standing includesSubstring: '; kept as an early copy: node-2; not kept: node-1').
	self assert: ((TesseraKeptDirectory on: kept at: path node: 2) voterRecordedAs: ((authority lineages keptOf: 1) at: 2)) mayLack equals: false.
	self assert: ([ chief keep: 'node-2' of: 1 lineage: 1 on: kept at: path as: true ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ]) equals: 'say what it is: #itsOwnDisk, #copiedAfterTheWait or #copiedEarlier'
]

{ #category : #tests }
TesseraRestorerTest >> testAnOrderReachesAHomeAndItsResultTheOperator [
	"The operator's order waits at the authority until a machine of the group fetches it, and the home's result until the operator asks again; another order takes its place. Nobody else orders or fetches, and nothing before the lineage is in service. Who gave an order is recorded once, before a home gets it (T102); asking for the result, or the same order again, records nothing."
	| link var chief node var order one two digest fetch size other |
	one := self reportNamed: #[1 2 3].
	two := self reportNamed: #[4].
	self prepare; backUp.
	self grantALeaseOn: (self storageOf: 'node-2').
	link := self callerNamed: 'chief'.
	chief := self restorerOver: link.
	order := [ :home :bytes | self step: #settle argument: { 2. home. bytes. #[1] } on: link ].
	self assert: (order value: 1 value: one) equals: 'no group 2 of lineage 1 was restored'.
	self upToTheFence: chief.
	chief endLineage: 1 for: 2.
	self untilEnded: link.
	other := self nextNamed: 'chief' roles: nil.
	chief := self restorerOver: other.
	order := [ :home :bytes | self step: #settle argument: { 2. home. bytes. #[1] } on: other ].
	loop letPass: 20000000.
	node := self nextNamed: 'node-4' roles: { TesseraTrustRecords replicaOfGroup: 2 }.
	self assert: ((self step: #confirm argument: { 2. self storageOf: 'node-4' } on: node) beginsWith: 'nobody said yet what became of node-2 of lineage 1').
	self sayLostBy: chief.
	#('node-4' 'node-5' 'node-6') do: [ :each |
		authority advanceTo: loop reading.
		authority confirmBackupTo: each utf8Encoded in: 2 storage: (self storageOf: each); showStorage: (self storageOf: each) of: each utf8Encoded in: 2 ].
	self assert: (order value: 1 value: one) equals: 'lineage 2 is not in service yet'.
	chief returnToService: 2 accepting: #().
	size := authority journal size.
	fetch := [ :result | self step: #orders argument: { 2. result } on: node ].
	self assert: (fetch value: nil) isNil.
	self assert: (order value: 9 value: one) equals: 'no home 9'.
	self assert: (order value: 1 value: one) isNil.
	self assert: (fetch value: nil) equals: { 1. one }.
	self assert: (fetch value: nil) equals: { 1. one }.
	self assert: (order value: 1 value: one) isNil.
	digest := TesseraSha384 digestOf: one.
	self assert: (fetch value: { 1. TesseraSha384 digestOf: two. #[7] }) equals: { 1. one }.
	self assert: (fetch value: { 1. digest. #[8] }) isNil.
	self assert: (order value: 1 value: one) equals: #[8].
	self assert: (order value: 1 value: one) equals: #[8].
	self assert: (self step: #settle argument: { 2. 1. one. #[2] } on: other) isNil description: 'asked anew, it is ordered anew, and no earlier refusal is told again'.
	self assert: (fetch value: nil) equals: { 1. one }.
	self assert: (fetch value: { 1. digest. #[9] }) isNil.
	self assert: (self step: #settle argument: { 2. 1. one. #[2] } on: other) equals: #[9].
	self assert: (self step: #settle argument: { 2. 1. one. #[2] } on: (self nextNamed: 'keeper' roles: { TesseraTrustRecords caller: 'keeper' utf8Encoded })) equals: 'this caller is not authorized to order a restoration'.
	self assert: (order value: 1 value: two) isNil.
	self assert: (fetch value: { 1. digest. #[8] }) equals: { 1. two }.
	self assert: (self step: #orders argument: { 2. nil } on: other) equals: 'a step that only a machine of that group takes'.
	self assert: (self step: #orders argument: { 1. nil } on: node) equals: 'a step that only a machine of that group takes'.
	self assert: (self step: #settle argument: { 2. 1. two. #[1] } on: node) equals: 'a step that only a caller asks for'.
	self assert: (self step: #settle argument: { 2. 1. two. #[1] } on: (self nextNamed: 'ops' roles: { TesseraTrustRecords caller: 'ops' utf8Encoded })) equals: 'this caller has no right in a restoration'.
	self assert: (order value: 1 value: #[1 2 3]) equals: 'these bytes are no order for a home'.
	self assert: authority journal size - size <= 6 description: 'two orders and two enrollments are recorded'.
	self assert: (authority lineages orders collect: [ :each | (each copyFrom: 1 to: 7) asArray ]) asArray equals: { { 'chief' utf8Encoded. 2. 2. 1. 1. nil. #[1 2 3] }. { 'chief' utf8Encoded. 2. 2. 1. 1. nil. #[4] } }.
	self assert: (chief standing includesSubstring: 'orders that homes were given: 2').
	self assert: (chief standing includesSubstring: '  chief, home 1 of group 2 in lineage 2: what the old machines show, evidence 010203')
]

{ #category : #tests }
TesseraRestorerTest >> testAnOrderIsGivenToItsGroupInItsLineage [
	"The homes with the lower numbers first; none that another group, or a group of another lineage, is to carry out."
	| orders desk fetch |
	self prepare.
	orders := Dictionary new.
	desk := (TesseraRestorationDesk authority: authority setup: nil provisioning: nil) orders: orders; yourself.
	fetch := [ :group | (TesseraAuthorityWire answerFrom: (desk answer: { #orders. { group. nil }. #[] } on: nil)) last ].
	{ { 1. 5. 4 }. { 1. 5. 3 }. { 1. 6. 1 }. { 2. 5. 1 } } do: [ :each | orders at: each asReadOnlyCopy put: { #[0]. ByteArray withAll: each. nil. 0. #[1] } ].
	self assert: (fetch value: 5) equals: { 3. #[1 5 3] }.
	self assert: (fetch value: 5) = { 4. #[1 5 4] } description: 'a home that gives no result holds up no other'.
	self assert: (fetch value: 5) equals: { 3. #[1 5 3] }.
	self assert: (fetch value: 5) equals: { 4. #[1 5 4] }.
	self assert: (fetch value: 6) equals: { 1. #[1 6 1] }.
	self assert: (fetch value: 7) isNil
]

{ #category : #helpers }
TesseraRestorerTest >> sayLostBy: aRestorer [
	"No old voter is kept, without which no machine of the new group begins."
	#('node-1' 'node-2' 'node-3') do: [ :each | aRestorer lost: each of: 1 lineage: 1 ]
]

{ #category : #tests }
TesseraRestorerTest >> testTheListOfFindingsIsToldPageByPage [
	"Three findings, of which a home tells two at a time; and what a person decided is ordered of the home with the digest of the reason."
	| findings asked told restorer key |
	key := { 10. 1. 1. 'alice' utf8Encoded. 1001. 'r1' utf8Encoded }.
	findings := (1 to: 3) collect: [ :i | {
		TesseraTce encode: { 51. key. 1. TesseraSha384 digestOf: #[1]. { 2. i } }.
		TesseraTce encode: { 20. i }.
		TesseraTce encode: { 30. i }.
		i = 3 ifTrue: [ { { #[1 2]. TesseraTce encode: 'post' utf8Encoded } } ] ifFalse: [ #() ].
		TesseraTce encode: { 11. nil. { 1. 'replenish:' utf8Encoded }. { i }. #(). nil } } ].
	asked := OrderedCollection new.
	restorer := TesseraToldRestorer new.
	restorer standing: nil homes: nil answering: [ :home :order |
		asked add: { home. order first. order last }.
		order first = 2 ifTrue: [ { 1. #(). #(). #(). #(). 2 } ] ifFalse: [ { 1. #(). #(). findings copyFrom: order last to: (order last + 1 min: 3). #(). 3 } ] ].
	told := (restorer late: 2 home: 7) collect: [ :each | each isSeparator ifTrue: [ Character space ] ifFalse: [ each ] ].
	self assert: (asked collect: [ :each | each asArray ]) asArray equals: { { 7. 0. 1 }. { 7. 0. 3 } }.
	#('with (1)' 'with (2)' 'with (3)' 'AN EFFECT IS HELD HERE AND NOT SENT AGAIN; look for it at the recipient first: 0102, post') do: [ :each | self assert: (told includesSubstring: each) description: each , ' in ' , told ].
	self assert: (told includesSubstring: 'to decide about it: ' , (TesseraTce hexOf: (TesseraTce encode: key))).
	self assert: (restorer decided: (TesseraTce hexOf: (TesseraTce encode: key)) of: 2 home: 7 because: 'done again') equals: 'decided; still open: 2'.
	self assert: asked last equals: { 7. 2. TesseraSha384 digestOf: 'done again' utf8Encoded }.
	restorer standing: nil homes: nil answering: [ :home :order | { 1. #(). #(). #(). #(). 0 } ].
	self assert: ((restorer late: 2 home: 7) beginsWith: 'none').
	restorer standing: nil homes: nil answering: [ :home :order | { 2. 'this home was not restored' utf8Encoded } ].
	self should: [ restorer late: 2 home: 7 ] raise: TesseraAuthorityRefused.
	self should: [ restorer decided: '00' of: 2 home: 7 because: 'x' ] raise: TesseraAuthorityRefused
]

{ #category : #tests }
TesseraRestorerTest >> testWhyASessionStaysOpenIsTold [
	"Four reasons, each with its own sessions: another lineage's, a home that holds other requests, results that the old group had thrown away, and none of these."
	| stream told runs |
	runs := [ :some | TesseraIdRuns fromRuns: some ].
	stream := WriteStream on: String new.
	TesseraToldRestorer new
		putOpen: (runs value: { { 3. 3 }. { 11. 14 }. { 20. 30 } })
		doubtful: (runs value: { { 12. 12 }. { 40. 40 } })
		discarded: (runs value: { { 12. 13 } })
		by: (TesseraStatedReport new sessions: (runs value: { { 10. 25 } }))
		isWhole: true
		on: stream.
	told := (stream contents collect: [ :each | each isSeparator ifTrue: [ Character space ] ifFalse: [ each ] ]).
	self assert: (told includesSubstring: 'since no old voter that was read shows which of them ran: requests of before under the sessions 11, 14, 20 to 25 ') description: told.
	self assert: (told includesSubstring: 'since the old group had closed them or thrown results of theirs away: those under the sessions 13 ') description: told.
	self assert: (told includesSubstring: 'since this home holds other requests under them than the old voters show: those under the sessions 12 ') description: told.
	self assert: (told includesSubstring: '(settle:lineage:from:reading:like:): those under the sessions 3, 26 to 30 ') description: told.
	self deny: (told includesSubstring: 'every request of before is answered') description: told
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
	| var chief var keeper var link var words nodes facts |
	self prepare; backUp.
	keeper := self callerNamed: 'keeper'.
	self grantALeaseOn: (self storageOf: 'node-2').
	link := self callerNamed: 'chief'.
	chief := self restorerOver: link.
	words := chief standing.
	self assert: (words beginsWith: 'lineage 1, in service').
	self assert: (words includesSubstring: (TesseraTce hexOf: digest) , ', by node-1, lineage 1, group 1, through entry 5, homes 1').
	words := chief reserve: self newGroup lineage: 1.
	self assert: words equals: 'lineage 2 is reserved to take the place of lineage 1; every home is in a backup named'.
	self assert: ((chief reserve: self newGroup lineage: 1) beginsWith: 'lineage 2 is reserved so already').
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
	self assert: (chief standing includesSubstring: 'no machine of group 2 may begin yet: nobody said yet what became of node-2 of lineage 1: ').
	self sayLostBy: chief.
	self deny: (chief standing includesSubstring: 'may begin yet').
	nodes := #('node-4' 'node-5') collect: [ :each | | node answer |
		node := self nextNamed: each roles: { TesseraTrustRecords replicaOfGroup: 2 }.
		answer := self step: #confirm argument: { 2. self storageOf: each } on: node.
		self assert: (answer asArray collect: [ :one | (TesseraStatement fromSigned: one) statementType ]) equals: #(15 4) asArray.
		self assert: ((self step: #confirm argument: { 2. self storageOf: 'another' } on: node) isString).
		self assert: (self step: #show argument: { 1. self storageOf: each } on: node) equals: 'a step that only a machine of that group takes'.
		self assert: (TesseraStatement fromSigned: (self step: #show argument: { 2. self storageOf: each } on: node)) statementType equals: 4.
		node ].
	nodes first write: TesseraAuthorityWire deploymentRequest.
	self stepUntil: [ (words := nodes first nextPayload) notNil ].
	self assert: ((TesseraAuthorityWire answerFrom: words) at: 3) equals: 'lineage 2 began from a backup, of which these facts do not tell'.
	nodes first write: (TesseraAuthorityWire deploymentRequestIn: 2).
	self stepUntil: [ (words := nodes first nextPayload) notNil ].
	facts := (TesseraAuthorityWire answerFrom: words) at: 2.
	self assert: { facts at: 8. facts at: 9. (facts at: 10) size. (facts at: 12) size } equals: { 2. 2. 3. 0 }.
	self assert: { facts last first. facts last at: 3. facts last at: 4 } equals: { 2. { 2 }. { 1. 1. digest } }.
	self assert: { facts at: 4. facts at: 5 } equals: (authority rangesOf: 1) asArray.
	self should: [ chief returnToService: 2 accepting: #() ] raise: TesseraAuthorityRefused.
	self should: [ chief returnToService: 2 accepting: #('node-6' 'node-9') ] raise: TesseraAuthorityRefused.
	self should: [ chief returnToService: 2 accepting: #('node-5' 'node-6') ] raise: TesseraAuthorityRefused.
	self assert: (chief returnToService: 2 accepting: #('node-6')) equals: 'lineage 2 is in service'.
	self should: [ chief giveUpBodyOf: 1 ] raise: TesseraAuthorityRefused.
	self should: [ chief giveUpUnaskedTheBodyOf: 1 ] raise: TesseraAuthorityRefused.
	keeper := self restorerOver: (self nextNamed: 'keeper' roles: { TesseraTrustRecords caller: 'keeper' utf8Encoded }).
	self assert: (keeper standing includesSubstring: 'lineage 2, in service') description: 'the right to give a body up is enough to look'.
	self assert: (keeper giveUpUnaskedTheBodyOf: 1) equals: 'the body of lineage 1 is given up'.
	self assert: (keeper giveUpUnaskedTheBodyOf: 1) equals: 'the body of lineage 1 is given up'.
	self assert: ((chief destroyed: (TesseraTce hexOf: digest)) endsWith: 'counts as destroyed').
	words := chief standing.
	self assert: (words includesSubstring: 'its body given up').
	self assert: (words includesSubstring: 'lineage 2, in service').
	self assert: (words includesSubstring: 'homes that no usable backup holds: 1')
]

{ #category : #tests }
TesseraRestorerTest >> reportNamed: someBytes [
	"An order for a home that settles nothing, with someBytes for the digest of its evidence."
	^ TesseraTce encode: { 1. { 1. #(). #(). someBytes. #(). #() } }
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
		{ #reserve. { 1. #() } }. { #makeIssuer. nil }. { #beginIssuer. nil }. { #fence. { 1. 2 } }. { #recover. { 2. 2. #[1]. 1. #[2] } }.
		{ #declare. { 2. #() } }. { #destroy. digest }. { #keep. { 1. 1. #[1]. 0. nil } } }.
	steps do: [ :each |
		self assert: (self step: each first argument: each last on: ops) equals: 'this caller is not authorized to order a restoration'.
		self assert: (self step: each first argument: each last on: keeper) equals: 'this caller is not authorized to order a restoration'.
		self assert: (self step: each first argument: each last on: node) equals: 'a step that only a caller asks for' ].
	self assert: (self step: #surrender argument: 1 on: ops) equals: 'this caller is not authorized to give up a lineage''s body'.
	{ { #standing. nil }. { #settle. { 1. 1. self reportNamed: #[1]. #[2] } } } do: [ :each |
		self assert: (self step: each first argument: each last on: ops) equals: 'this caller has no right in a restoration'.
		self assert: (self step: each first argument: each last on: node) equals: 'a step that only a caller asks for' ].
	self assert: (self step: #settle argument: { 1. 1. self reportNamed: #[1]. #[2] } on: keeper) equals: 'this caller is not authorized to order a restoration'.
	self assert: (self step: #settle argument: { 1. 1. TesseraTce encode: { 2. #[1]. #[2] }. #[2] } on: keeper) equals: 'this caller is not authorized to decide about lost changes'.
	self assert: (self step: #standing argument: nil on: keeper) first = 1 description: 'whoever has one of the rights may look'.
	self assert: (self step: #surrender argument: 1 on: node) equals: 'a step that only a caller asks for'.
	self assert: (self step: #register argument: { #[1]. #[2]. #[3] } on: ops) equals: 'this caller is not authorized to order a restoration'.
	replica := 'a step that only a machine of that group takes'.
	self assert: (self step: #confirm argument: { 1. self storageOf: 'ops' } on: ops) equals: replica.
	self assert: (self step: #show argument: { 1. self storageOf: 'ops' } on: keeper) equals: replica.
	self assert: { authority journal size - size. authority lineage. authority lineages reserved } equals: { 0. 1. nil }.
	{ ops. node } do: [ :link | | var answer |
		link write: (TesseraAuthorityWire stepRequest: #standing argument: nil key: #[]).
		answer := nil.
		self stepUntil: [ (answer := link nextPayload) notNil ].
		self assert: ((TesseraAuthorityWire answerFrom: answer) copyFrom: 1 to: 2) equals: { #refused. 'standing' utf8Encoded } ]
]

{ #category : #tests }
TesseraRestorerTest >> testTheProfileDisablesRestoring [
	"The decision T94: whoever has the right is refused all the same where the authority was not begun for a test, before the fence and whatever is asked."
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

{ #category : #helpers }
TesseraRestorerTest >> untilEnded: aLink [
	"The fence ends the channel, which its machine sees when it reads."
	self stepUntil: [
		all do: [ :each | each read: { aLink } do: [ :one :payload | self fail: 'an answer after the fence' ] ].
		aLink isClosed ]
]

{ #category : #helpers }
TesseraRestorerTest >> upToTheFence: aChief [
	aChief reserve: self newGroup lineage: 1.
	aChief makeIssuer.
	self rootSigns.
	aChief beginIssuer
]

{ #category : #helpers }
TesseraRestorerTest >> takes: aName at: aPlace [
	"Whether a caller's machine of that name, provisioned for the lineage served now, reaches the authority at aPlace: it asks for its credential there."
	| store link |
	self expect: aName roles: { TesseraTrustRecords caller: aName utf8Encoded }.
	store := authority lineage = 1 ifTrue: [ self storeOf: aName number: 1 ] ifFalse: [ self storeOfNext: aName number: 1 ].
	"No listener of this process is left at the port: the runtime does not even begin a connection there."
	link := [ (self connectionsOf: store) askAt: aPlace millis: 2000 with: [ :exporter | store enrollmentOver: exporter ] ] on: NetError do: [ :e | ^ false ].
	self stepUntil: [ link isClosed ].
	^ store isCertified
]

{ #category : #tests }
TesseraRestorerTest >> testAfterTheFenceTheAuthorityListensWhereItDidBefore [
	"An authority on several machines is told an address (deploying.md), and is reached there after the fence, not at the loopback port of the same number. Here the address is ::1, the other loopback, which needs no grant."
	| place chief number |
	self prepare; backUp.
	number := loop listenOn: '[::1]:0'.
	place := '[::1]:' , number printString.
	self assert: (self takes: 'visitor-1' at: place) description: 'not reached before the fence either'.
	chief := self restorerOver: (self callerNamed: 'chief').
	self upToTheFence: chief.
	chief endLineage: 1 for: 2.
	self stepUntil: [ lines anySatisfy: [ :line | line includesSubstring: 'serves lineage 2 now' ] ].
	self deny: (self takes: 'visitor-2' at: number) description: 'the authority listens on 127.0.0.1, which nobody told it'.
	self assert: (self takes: 'visitor-3' at: place) description: 'the authority no longer listens at ' , place
]

{ #category : #tests }
TesseraRestorerTest >> testAnExcludedMachineOrdersNoFence [
	"§6.5.3, 'Exclusion': while its record is disabled the issuer issues a machine nothing. The administrator excludes chief's machine; its credential stands until the floor passes it. The fence would provision it for the next lineage, so it is refused."
	| link chief words next |
	self prepare; backUp.
	link := self callerNamed: 'chief'.
	chief := self restorerOver: link.
	self upToTheFence: chief.
	authority exclude: 'chief' utf8Encoded caller: 'ops' utf8Encoded.
	self assert: (authority issuesTo: 'chief' utf8Encoded) equals: false.
	words := [ chief endLineage: 1 for: 2 ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ].
	authority lineage = 1 ifTrue: [ ^ self ].
	self untilEnded: link.
	next := self storeOfNext: 'chief' number: 1.
	self ask: next.
	self deny: next isCertified description: 'the excluded machine was provisioned and certified in lineage 2: ' , words
]

{ #category : #tests }
TesseraRestorerTest >> testAReservationIsMadeAgainAfterAHomeWasCreated [
	"A home is added after the reservation, whose answer did not name it among the lost ones. The fence is refused with 'reserve again', and the very same groups are reserved again then."
	| chief why again |
	self prepare; backUp.
	chief := self restorerOver: (self callerNamed: 'chief').
	self upToTheFence: chief.
	authority ensureGenesisHomes: 2.
	why := [ chief endLineage: 1 for: 2. 'fenced' ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ].
	self assert: (why includesSubstring: 'reserve again') description: why.
	again := chief reserve: self newGroup lineage: 1.
	self assert: authority lineages reserved = 3 description: 'the operator is told: ' , again
]

{ #category : #helpers }
TesseraRestorerTest >> recoveredThrough: anIndex [
	| copy |
	copy := TesseraSha384 digestOf: 'a recovered copy' utf8Encoded.
	^ TesseraBackupRecord suite: self suite suiteNumber profile: TesseraProfile channelProfile deployment: 'shop' utf8Encoded lineage: 1 group: 1 base: { anIndex. 1 } position: { anIndex. 1 } homes: { { 1. 1. anIndex. anIndex. copy } } entriesDigest: copy
]

{ #category : #tests }
TesseraRestorerTest >> testTheOperatorIsToldWhatStandsAfterARecovery [
	"A state that a reconciliation recovered stands among the usable backups; no machine made it."
	| link var chief words |
	self prepare; backUp.
	self grantALeaseOn: (self storageOf: 'node-2').
	link := self callerNamed: 'chief'.
	chief := self restorerOver: link.
	self upToTheFence: chief.
	chief endLineage: 1 for: 2.
	self untilEnded: link.
	chief := self restorerOver: (self nextNamed: 'chief' roles: nil).
	loop letPass: 20000000.
	chief step: #keep argument: { 1. 1. 'node-2' utf8Encoded. 2. digest } key: #[1].
	chief step: #recover argument: { 2. 2. (self recoveredThrough: 9) bytes. 1. TesseraLineages digestOfRows: (authority lineages keptOf: 1) }.
	words := [ chief standing ] on: Error do: [ :e | e return: 'standing failed: ' , e class name , ' ' , (e messageText ifNil: [ '' ]) ].
	self assert: (words beginsWith: 'lineage 1, fenced') description: words
]

{ #category : #tests }
TesseraRestorerTest >> testNoBodyIsGivenUpWhereNothingIsRestored [
	"A process that was not begun for a test takes no step at all, one that cannot be taken back least of all, though a test's process restored the deployment before."
	| link chief keeper said |
	self prepare; backUp.
	link := self callerNamed: 'chief'.
	chief := self restorerOver: link.
	self upToTheFence: chief.
	chief endLineage: 1 for: 2.
	self untilEnded: link.
	loop letPass: 20000000.
	authority advanceTo: loop reading.
	self sayLostBy: (self restorerOver: (self nextNamed: 'chief' roles: nil)).
	#('node-4' 'node-5' 'node-6') do: [ :each |
		authority confirmBackupTo: each utf8Encoded in: 2 storage: (self storageOf: each); showStorage: (self storageOf: each) of: each utf8Encoded in: 2 ].
	authority declareBaselineOf: 2 accepting: #() caller: 'chief' utf8Encoded key: #[5].
	authority restores: TesseraProfile restoreActivation.
	keeper := self nextNamed: 'keeper' roles: { TesseraTrustRecords caller: 'keeper' utf8Encoded }.
	said := self step: #surrender argument: 1 on: keeper.
	self assert: (authority lineages at: 1) hasBody description: 'the body is given up: ' , said printString
]

{ #category : #tests }
TesseraRestorerTest >> testABackupIsRegisteredWhereNothingIsRestored [
	"The profile disables restoring, and a voter registers its backup all the same: one that was not registered when it was made could never be restored. A caller who brings one is refused, and so is every other step."
	| store node copy backup size var said |
	self prepare.
	authority restores: TesseraProfile restoreActivation.
	self expect: 'node-1'.
	store := self storeOf: 'node-1' number: 1.
	self ask: store.
	node := self channelOf: store.
	copy := self suite digest: 'a copy' utf8Encoded.
	backup := TesseraBackupRecord suite: self suite suiteNumber profile: TesseraProfile channelProfile deployment: 'shop' utf8Encoded lineage: 1 group: 1 base: { 0. 0 } position: { 5. 1 } homes: { { 1. 1. 5. 5. copy } } entriesDigest: copy.
	size := authority journal size.
	said := self step: #register argument: { backup bytes. self wordOf: backup under: store trust credential signed key: store trust keyName. store trust credential signed } on: node.
	self assert: said equals: backup digest.
	self assert: authority journal size equals: size + 1.
	said := { backup bytes. self wordOf: backup under: store trust credential signed key: store trust keyName. store trust credential signed }.
	self assert: ((self step: #register argument: said on: (self callerNamed: 'chief')) beginsWith: 'restoring is disabled in profile ')
]
