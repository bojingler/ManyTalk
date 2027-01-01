"I carry out, in the identity authority's process, the steps of a restoration that are asked over its channels (TESSERA §6.4.3; TM9's slice 9g1): TesseraAuthorityLoop hands me each with its channel, and I answer what the wire carries (TesseraAuthorityWire stepBytes:result:). The wire's roles were looked at before (TesseraWireRoles refusalOfStep:by:group:); which caller may order a restoration, which may give a body up and which may decide about lost changes, the authority knows, and so whether it restores at all (TesseraAuthority restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder:, checkRestores).

An operator's steps are keyed requests of the channel's caller (§6.3). A machine is the one that the channel names, never one that a message names.

Two steps write or read files in the authority's data directory, as TesseraTrustSetup does, since the operator carries them to the trust root's machine and back: issuer.l2.req and issuer.l2.cert, by the number of the lineage reserved.

The fence ends the operator's own channel too, and its machine's credential with it. So I provision that machine for the new lineage in the same step, with the roles it had, and say so in the answer; the operator carries the two files to it, and goes on."
Class {
	#name : #TesseraRestorationDesk,
	#superclass : #IdentityObject,
	#instVars : [ 'authority', 'setup', 'provisioner', 'orders' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraRestorationDesk class >> authority: anAuthority setup: aSetupOrNil provisioning: aBlock [
	"aSetupOrNil works on the directories of the authority's process (TesseraTrustSetup), nil in one that writes no files; aBlock provisions a machine, given its identity and roles, and answers what it did, in words."
	^ self new setAuthority: anAuthority setup: aSetupOrNil provisioning: aBlock
]

{ #category : #initialization }
TesseraRestorationDesk >> setAuthority: anAuthority setup: aSetupOrNil provisioning: aBlock [
	authority := anAuthority.
	setup := aSetupOrNil.
	provisioner := aBlock
]

{ #category : #initialization }
TesseraRestorationDesk >> orders: aDictionary [
	"The orders for homes, kept by whoever makes me for each step: { lineage. group. home } -> { the order's digest. its bytes. the home's result, or nil while there is none. how many orders had been handed out when it was handed out last. what its asker told it apart by }. They live as long as this process: an operator asks again."
	orders := aDictionary
]

{ #category : #answering }
TesseraRestorationDesk >> answer: aStep on: aChannel [
	"The answer to aStep, { name. argument. key }, asked on aChannel. TesseraAuthorityRefused with the reason where it is refused, and nothing is changed then."
	| name |
	name := aStep first.
	^ TesseraAuthorityWire
		stepBytes: name
		result: ([ (#(#register #confirm #show #orders) includes: name)
			ifTrue: [ self take: name with: (aStep at: 2) on: aChannel ]
			ifFalse: [ self carryOut: name with: (aStep at: 2) key: (aStep at: 3) by: (aChannel peerRole at: 2) on: aChannel ] ]
				on: TesseraTrustRefused
				do: [ :e | ^ TesseraAuthorityRefused new signal: (e messageText ifNil: [ 'refused' ]) ])
]

{ #category : #private }
TesseraRestorationDesk >> take: aName with: anArgument on: aChannel [
	"A machine's step. A backup that a caller brings needs the right to order a restoration; what it says was signed by a replica of its group either way."
	aName == #register ifTrue: [
		(TesseraWireRoles isCaller: aChannel peerRole) ifTrue: [ authority checkRestorer: (aChannel peerRole at: 2) ].
		^ authority registerBackup: anArgument first statement: (anArgument at: 2) credential: anArgument last ].
	aName == #orders ifTrue: [ ^ self takeResult: anArgument last andOrderFor: anArgument first ].
	aName == #confirm ifTrue: [ ^ authority confirmBackupTo: aChannel peer machineId in: anArgument first storage: anArgument last ].
	^ authority showStorage: anArgument last of: aChannel peer machineId in: anArgument first
]

{ #category : #private }
TesseraRestorationDesk >> carryOut: aName with: anArgument key: aKey by: aCaller on: aChannel [
	aName == #surrender ifTrue: [
		^ anArgument last
			ifTrue: [ authority giveUpUnaskedTheBodyOf: anArgument first caller: aCaller key: aKey ]
			ifFalse: [ authority giveUpBodyOf: anArgument first caller: aCaller key: aKey ] ].
	aName == #settle ifTrue: [ ^ self settle: (anArgument at: 3) as: anArgument last home: (anArgument at: 2) group: anArgument first by: aCaller key: aKey ].
	aName == #standing ifTrue: [
		authority checkLooker: aCaller.
		^ authority standingOfLineages ].
	aName == #decisions ifTrue: [
		authority checkLooker: aCaller.
		^ authority decisionsAbout: anArgument first from: anArgument last ].
	authority checkRestorer: aCaller.
	aName == #reserve ifTrue: [ ^ authority reserveLineageFor: anArgument first groups: anArgument last caller: aCaller key: aKey ].
	aName == #unreserve ifTrue: [ ^ authority withdrawReservationOf: anArgument caller: aCaller key: aKey ].
	aName == #makeIssuer ifTrue: [ ^ (self filesOf: [ :steps | steps makeNextIssuerBy: authority ]) utf8Encoded ].
	aName == #beginIssuer ifTrue: [ ^ (self filesOf: [ :steps | steps beginNextIssuerBy: authority ]) utf8Encoded ].
	aName == #fence ifTrue: [ ^ self fence: anArgument first for: anArgument last caller: aCaller key: aKey on: aChannel ].
	aName == #recover ifTrue: [ ^ authority recoverGroup: anArgument first in: (anArgument at: 2) from: (anArgument at: 3) reading: (anArgument at: 4) as: anArgument last caller: aCaller key: aKey ].
	aName == #declare ifTrue: [ ^ authority declareBaselineOf: anArgument first accepting: anArgument last caller: aCaller key: aKey ].
	aName == #keep ifTrue: [ ^ authority keep: (anArgument at: 3) of: (anArgument at: 2) in: anArgument first as: (anArgument at: 4) digest: anArgument last caller: aCaller key: aKey ].
	aName == #destroyOlder ifTrue: [ ^ authority destroyBackupsReplacedBy: anArgument caller: aCaller key: aKey ].
	^ authority destroyBackup: anArgument caller: aCaller key: aKey
]

{ #category : #private }
TesseraRestorationDesk >> settle: someBytes as: aNonce home: aHome group: aGroup by: aCaller key: aKey [
	"The result of the home for the order that someBytes are, or nil: it waits for the node that leads the group to fetch it. An operator asks for the result under one nonce; the same order under another is ordered anew, so that nobody is told an earlier refusal again. Another order for that home takes the place of the one before. The authority looks at each once, as it comes, and records who gave it (TesseraAuthority take:for:in:caller:key:); while the result is asked for it stands."
	| place digest held asker |
	authority checkLooker: aCaller.
	place := { authority lineage. aGroup. aHome } asReadOnlyCopy.
	digest := TesseraSha384 digestOf: someBytes.
	held := orders at: place ifAbsent: [ nil ].
	asker := { aCaller. aNonce } asReadOnlyCopy.
	(held notNil and: [ held first = digest and: [ held last = asker ] ]) ifTrue: [ ^ held at: 3 ].
	authority take: someBytes for: aHome in: aGroup caller: aCaller key: aKey.
	orders at: place put: { digest. someBytes. nil. 0. asker }.
	^ nil
]

{ #category : #private }
TesseraRestorationDesk >> takeResult: aResultOrNil andOrderFor: aGroup [
	"aResultOrNil, { home. an order's digest. the result's bytes }, comes from a machine of the group, and is kept for the operator where that order still stands. Answers { home. its bytes } of an order that has no result yet, the one that was handed out longest ago, so that a home that cannot answer holds up no other; or nil."
	| var waiting place order |
	aResultOrNil isNil ifFalse: [ | its held |
		"What was done is recorded whatever order stands there now."
		self noteResult: aResultOrNil last of: (aResultOrNil at: 2) by: aResultOrNil first in: aGroup.
		its := { authority lineage. aGroup. aResultOrNil first } asReadOnlyCopy.
		held := orders at: its ifAbsent: [ nil ].
		(held notNil and: [ held first = (aResultOrNil at: 2) ]) ifTrue: [
			orders at: its put: { held first. nil. aResultOrNil last. 0. held last } ] ].
	waiting := orders keys asArray select: [ :each | each first = authority lineage and: [ (each at: 2) = aGroup and: [ ((orders at: each) at: 3) isNil ] ] ].
	waiting isEmpty ifTrue: [ ^ nil ].
	waiting := waiting sorted: [ :a :b | | one other |
		one := (orders at: a) at: 4.
		other := (orders at: b) at: 4.
		one < other or: [ one = other and: [ a last <= b last ] ] ].
	place := waiting first.
	order := orders at: place.
	orders at: place put: { order first. order at: 2. nil. 1 + (orders values inject: 0 into: [ :high :each | high max: (each at: 4) ]). order last }.
	^ { place last. order at: 2 }
]

{ #category : #private }
TesseraRestorationDesk >> noteResult: someBytes of: aDigest by: aHome in: aGroup [
	"someBytes are what aHome says to the order with that digest (TesseraHome carryOut:): where it carried a decision out, that stands from now on. Its list of findings says which decisions it holds, one among them perhaps whose result was never brought, since the node that led died, or since another order had its place here by then. And it says under which sessions of before it does not know everything, with the index of its group's log through which that holds: what is settled is recorded by that (TesseraAuthority isOpen:at:in:through:); a node of 0.11 sends no index. What has another form is passed over: it comes from another process, and mine has to go on."
	| result |
	result := TesseraRecords decoded: someBytes.
	(result isArray and: [ (result size between: 7 and: 8) and: [ result first = 1 ] ]) ifFalse: [ ^ self ].
	authority wasCarriedOut: aDigest by: aHome in: aGroup.
	result size = 8 ifTrue: [ authority isOpen: (result at: 5) at: aHome in: aGroup through: result last ].
	(result at: 4) isArray ifFalse: [ ^ self ].
	(result at: 4) do: [ :each | (self isDecidedFinding: each) ifTrue: [
		authority wasDecided: (TesseraTce encode: ((TesseraTce decode: each first) at: 2)) because: each last last by: aHome ] ]
]

{ #category : #private }
TesseraRestorationDesk >> isDecidedFinding: aStructure [
	"Whether it is a row of a home's list about which somebody has decided, { LATE. nil. nil. #(). nil. { revision. digest of the reason } } (TesseraHome lateList)."
	^ aStructure isArray and: [ aStructure size = 6 and: [
		(TesseraRecords is: (TesseraRecords decoded: aStructure first) tagged: 51 size: 5) and: [
			aStructure last isArray and: [ aStructure last size = 2 and: [ aStructure last last class == ByteArray ] ] ] ] ]
]

{ #category : #private }
TesseraRestorationDesk >> filesOf: aBlock [
	"What aBlock answers, given the steps on this process's directories. A file that cannot be written or read does not end the process: the step is refused with the reason, and may be asked again. What this machine keeps of the next lineage is opened anew then, since a store in which a write failed serves nothing more. A failure of the authority's own journal ends the process as ever."
	| var why answer |
	setup isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'this process writes no files of an issuer' ].
	why := nil.
	answer := [ aBlock value: setup ]
		on: SystemDataError, TesseraTrustUnavailable, TesseraLogFault, TesseraStoreRefused
		do: [ :e |
			why := e messageText ifNil: [ e class name ].
			e return: nil ].
	why isNil ifTrue: [ ^ answer ].
	"A store stops itself as the failure leaves it, so I ask only now."
	authority checkJournal; forgetNextStore.
	^ TesseraAuthorityRefused new signal: 'the files of the next issuer: ' , why
]

{ #category : #private }
TesseraRestorationDesk >> fence: aLineage for: aReservedLineage caller: aCaller key: aKey on: aChannel [
	"Fence aLineage for the one that the operator saw reserved: another reservation since is another decision. Refused to a machine that was excluded, though its credential still stands: nothing more is issued to it (§6.5.3, 'Exclusion'), and its operator could not go on. { the authority's statement of the fences. what became of the operator's own machine, in words }."
	| machine record statement |
	(authority lineage = aLineage and: [ authority lineages reserved ~= aReservedLineage ])
		ifTrue: [ ^ TesseraAuthorityRefused new signal: 'lineage ' , aReservedLineage printString , ' is not the one reserved to take the place of lineage ' , aLineage printString ].
	machine := aChannel peer machineId.
	record := authority issuer enrollmentOf: machine.
	(record isNil or: [ record isEnabled not ]) ifTrue: [ ^ TesseraAuthorityRefused new signal: 'this machine is excluded, and nothing is issued to it in lineage ' , aReservedLineage printString , ' either: order the fence from another' ].
	statement := authority fenceLineage: aLineage caller: aCaller key: aKey.
	^ { statement. (self provision: machine from: record) utf8Encoded }
]

{ #category : #private }
TesseraRestorationDesk >> provision: aMachineId from: anEnrollmentRecord [
	"The fence is made, whatever becomes of this: what fails is said, and is done at the authority's machine then (TesseraTrustSetup expect:roles:). A failure of the authority's own journal ends its process as ever."
	| var why words |
	(authority issuer enrollmentOf: aMachineId) isNil ifFalse: [ ^ 'this machine is provisioned for lineage ' , authority lineage printString , ' already' ].
	why := nil.
	words := [ provisioner value: aMachineId value: anEnrollmentRecord roles ]
		on: Error
		do: [ :e |
			why := e messageText ifNil: [ e class name ].
			e return: nil ].
	why isNil ifTrue: [ ^ words ].
	authority checkJournal.
	^ 'this machine is not provisioned for lineage ' , authority lineage printString , ', which is to be done at the authority''s machine: ' , why
]
