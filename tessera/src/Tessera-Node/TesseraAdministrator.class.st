"I ask the identity authority for the acts of a deployment's operator (TESSERA §6.5.3, 'Provisioning' and 'Exclusion'; §6.3; TM7's slice 7g), in the role of a caller whom the authority's process was told to obey (TesseraAuthorityMain runAuthority:obeying:), over a channel of the machine whose directories this process holds.

revoke: ends a machine whose key somebody else may hold: every credential of it that stands is refused wherever the new floor arrives, its channels closed there, and nothing more is issued to it. exclude: is for a departure in good order: its credentials fall below the floor in time. expect:roles: provisions a machine to enroll, for the first time or again after either; the two files that the operator carries to it (TesseraTrustSetup) are written on the authority's machine, since a secret travels on no wire. clearMark: ends the mark of a machine that was contested. stateOf: tells what stands.

rotate: orders that a machine change its key (§6.5.3, 'Key rotation'; slice 7h): the machine hears of it at once where it is at work, otherwise when it next asks or starts, and does the rest by itself. The order stays until the machine used it; stateOf: names it until then, and withdrawOrder: takes it back.

Each answers a line for the operator. Every act may be asked again: a revocation has a key, the credential's identity, rotate: orders nothing where an order for the machine is unused, and the others say the same twice. I ask until the authority answers, for 60 s at most; what it refuses is signalled with its reason (TesseraAuthorityRefused)."
Class {
	#name : #TesseraAdministrator,
	#superclass : #IdentityObject,
	#instVars : [ 'keeper', 'connections', 'machine', 'port', 'role' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraAdministrator class >> at: aPort [
	"An operator at this process's machine, as the first caller for whom it is certified, under the identity authority on aPort."
	^ self keeper: (TesseraCredentialKeeper startOn: SystemData suite: TesseraSignedSuite new at: aPort telling: [ :why | Transcript show: 'the operator: ' , why; cr ]) port: aPort
]

{ #category : #'instance creation' }
TesseraAdministrator class >> over: someConnections authority: aMachineId port: aPort [
	^ self new setConnections: someConnections machine: aMachineId port: aPort
]

{ #category : #bounds }
TesseraAdministrator class >> patienceMillis [
	"For how long I ask again where no answer comes."
	^ 60000
]

{ #category : #private }
TesseraAdministrator >> act: aName argument: anArgument key: aKey [
	"The account of the act, asked for until it comes (asking:). A revocation that raised the floor may have ended my channel before the answer."
	^ self asking: [ :client | client act: aName argument: anArgument key: aKey within: TesseraProfile openingDeadlineMicros // 500 ]
]

{ #category : #private }
TesseraAdministrator >> asking: aBlock [
	"What aBlock, given a client of the authority, answers, asked until an answer comes, patienceMillis at most: my machine's credential is asked for anew before each further attempt (TesseraCredentialKeeper refreshWithin:)."
	| deadline |
	deadline := SystemClock monotonicMillis + self class patienceMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | answer |
		answer := self tryAsking: aBlock.
		answer isNil ifFalse: [ ^ answer first ].
		SystemClock sleepMillis: 100.
		keeper isNil ifFalse: [ keeper refreshWithin: 5000 ] ].
	^ TesseraAuthorityRefused new signal: 'the identity authority did not answer'
]

{ #category : #acts }
TesseraAdministrator >> clearMark: aMachineName [
	^ self lineOf: (self act: #clearMark argument: aMachineName utf8Encoded key: #[])
]

{ #category : #acts }
TesseraAdministrator >> exclude: aMachineName [
	^ self lineOf: (self act: #exclude argument: aMachineName utf8Encoded key: #[])
]

{ #category : #acts }
TesseraAdministrator >> expect: aMachineName roles: someRoles [
	"The roles as TesseraTrustRecords makes them."
	^ self lineOf: (self act: #expect argument: { aMachineName utf8Encoded. someRoles asArray } key: #[])
]

{ #category : #private }
TesseraAdministrator >> lineOf: anAccount [
	"What an account says, in a line (TesseraIssuingAuthority accountOf:words:)."
	| stream |
	stream := WriteStream on: String new.
	stream nextPutAll: (anAccount at: 9) utf8Decoded.
	anAccount first isNil ifFalse: [
		stream
			nextPutAll: ': machine ';
			nextPutAll: anAccount first utf8Decoded;
			nextPutAll: ', number ';
			nextPutAll: (anAccount at: 2) printString;
			nextPutAll: ((anAccount at: 3) ifTrue: [ ', enabled' ] ifFalse: [ ', disabled' ]);
			nextPutAll: ((anAccount at: 4) ifTrue: [ ', contested' ] ifFalse: [ '' ]);
			nextPutAll: ', credentials ';
			nextPutAll: (anAccount at: 5) size printString ].
	stream
		nextPutAll: '; floor ';
		nextPutAll: (anAccount at: 6) printString;
		nextPutAll: ' at epoch ';
		nextPutAll: (anAccount at: 7) printString;
		nextPutAll: ', issuing at epoch ';
		nextPutAll: (anAccount at: 8) printString.
	(anAccount at: 10) do: [ :each |
		stream
			nextPutAll: ', rotation order ';
			nextPutAll: (TesseraTce hexOf: each) ].
	^ stream contents
]

{ #category : #acts }
TesseraAdministrator >> revoke: aMachineName [
	"Revoke every credential of the machine that stands, each by a request of its own under its identity as the key; the account of the last. Nothing stands of a machine whose credentials were all revoked before: then the account says so."
	| var account |
	account := self act: #account argument: aMachineName utf8Encoded key: #[].
	(account at: 5) do: [ :each | account := self act: #revoke argument: each first key: each first ].
	^ self lineOf: account
]

{ #category : #initialization }
TesseraAdministrator >> setConnections: someConnections machine: aMachineId port: aPort [
	connections := someConnections.
	machine := aMachineId.
	port := aPort.
	role := connections trust credential roles
		detect: [ :each | TesseraWireRoles isCaller: each ]
		ifNone: [ TesseraTrustRefused new signal: 'this machine is certified for no caller' ]
]

{ #category : #acts }
TesseraAdministrator >> stateOf: aMachineName [
	^ self lineOf: (self act: #account argument: aMachineName utf8Encoded key: #[])
]

{ #category : #private }
TesseraAdministrator >> tryAsking: aBlock [
	"{ what aBlock answers }, asked once over a channel of its own; nil where none opens, it breaks, or no answer comes in time."
	| client |
	client := [ TesseraAuthorityClient to: machine port: port role: role over: connections ]
		on: TesseraTrustRefused
		do: [ :e | e return: nil ].
	client isNil ifTrue: [ ^ nil ].
	^ [ [ { aBlock value: client } ]
			on: NetError, TesseraFrameError
			do: [ :e | e return: nil ] ]
		ensure: [ client close ]
]

{ #category : #'instance creation' }
TesseraAdministrator class >> keeper: aKeeper port: aPort [
	^ self new setKeeper: aKeeper port: aPort
]

{ #category : #initialization }
TesseraAdministrator >> setKeeper: aKeeper port: aPort [
	keeper := aKeeper.
	connections := aKeeper connections.
	machine := aKeeper store issuerMachine.
	port := aPort.
	role := aKeeper trust credential roles
		detect: [ :each | TesseraWireRoles isCaller: each ]
		ifNone: [ TesseraTrustRefused new signal: 'this machine is certified for no caller' ]
]

{ #category : #acts }
TesseraAdministrator >> rotate: aMachineName [
	"Order that the machine change its key pair, unless an order for it is unused already. The request has a key of its own, under which it is asked until an answer comes, so that a lost one makes no second order (§6.3)."
	| account random key |
	account := self act: #account argument: aMachineName utf8Encoded key: #[].
	(account at: 10) isEmpty ifFalse: [ ^ 'ordered before; ' , (self lineOf: account) ].
	random := Random new.
	key := ByteArray withAll: ((1 to: 16) collect: [ :each | (random nextInt: 256) - 1 ]).
	^ self lineOf: (self act: #order argument: aMachineName utf8Encoded key: key)
]

{ #category : #acts }
TesseraAdministrator >> withdrawOrder: anOrderInHex [
	"Withdraw an unused rotation order, its identifier in hexadecimal as stateOf: gives it. A machine that asks on it later keeps its key."
	| order |
	order := TesseraTce bytesFromHex: anOrderInHex.
	^ self lineOf: (self act: #withdraw argument: order key: order)
]
