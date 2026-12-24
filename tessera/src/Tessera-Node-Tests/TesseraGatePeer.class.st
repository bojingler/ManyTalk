"I am this port's side of the run between two peers that share no code (TESSERA §7.10, 'Two independent peers'; TM7's slice 7f). The other side is tessera/tools/second_peer, and tessera/tools/two_peer_run.py plays the two against each other. Each case starts me in a process of my own, on directories made for the run (manytalk run --data-dir --keys-dir --secrets-dir --eval), and reads the lines I write. Every one begins with 'gate: '.

As the responder (serve:, and serveDesk: on the issuer's machine) I listen on a port that I name first, 'listening <port>'. Of each connection I then say how it ended: 'closed <n>' for a channel on which I sent n frames back, 'granted' for a key that was certified, 'refused <why>' for everything else. 'opened <machine> <epoch>' comes before a 'closed'. As the initiator (openTo:at:role:peerRole:, enrollAt:, rotateAt:order:) I make one connection and say the same of it, 'enrolled <identity> <epoch>' for a credential that I hold now, and 'rotated' or 'kept' in its place where I asked for another key (slice 7h). On the issuer's machine order:, withdraw: and provisionAgain:roles: are the operator's acts, and tally: says what came of them. Between machines (tessera/tools/machines_run.py; slice 7l) I listen at a place that I am given (serve:at:) and read the statements to judge from a file (verifyIn:).

The frames on an open channel are the run's own, since the specification fixes none: a length in four bytes and that many bytes, which the responder sends back as they are. All the rest is what TESSERA's processes use, from the connections down (TesseraConnections); I admit any role that this machine's credential holds."
Class {
	#name : #TesseraGatePeer,
	#superclass : #IdentityObject,
	#instVars : [ 'connections', 'desk', 'lengths', 'echoed', 'ended' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraGatePeer class >> enrollAt: aPort [
	"Ask the issuer's machine at the loopback port aPort, once, to certify this machine's key (§6.5.3, 'Enrollment')."
	| store connections link |
	store := self store.
	connections := TesseraConnections trust: store trust.
	link := connections askAt: aPort millis: 5000 with: [ :exporter | store enrollmentOver: exporter ].
	link isNil ifTrue: [ ^ self say: 'refused nobody listens' ].
	[ link isClosed ] whileFalse: [
		TesseraConnections wait: { connections } millis: 100.
		connections step ].
	link isDone ifFalse: [ ^ self say: 'refused ' , link failure ].
	self say: 'enrolled ' , (TesseraTce hexOf: store trust credential identity) , ' ' , store trust credential epoch printString
]

{ #category : #running }
TesseraGatePeer class >> openTo: aMachineName at: aPort role: aRole peerRole: anotherRole [
	"Open one channel to the machine aMachineName at the loopback port aPort, and send two frames, which must come back as they went."
	| connections link sent |
	connections := TesseraConnections trust: self store trust.
	link := [ connections openTo: aMachineName utf8Encoded port: aPort role: aRole peerRole: anotherRole millis: 5000 ]
		on: NetError, TesseraTrustRefused
		do: [ :e | e return: e class name , ': ' , (e messageText ifNil: [ '' ]) ].
	link isNil ifTrue: [ ^ self say: 'refused nobody listens' ].
	link isString ifTrue: [ ^ self say: 'refused ' , link ].
	self say: 'opened ' , (TesseraTce hexOf: link channel peer machineId) , ' ' , link channel peer epoch printString.
	sent := { 'hello' utf8Encoded. ByteArray new: 20000 }.
	sent do: [ :each |
		link socket write: (TesseraFrames headerOf: each size) , each.
		(TesseraFrames lengthOf: (link socket next: 4 timeout: 5000)) = each size ifFalse: [ ^ self say: 'refused another length came back' ].
		(link socket next: each size timeout: 5000) = each ifFalse: [ ^ self say: 'refused another frame came back' ] ].
	link close.
	self say: 'closed ' , sent size printString
]

{ #category : #running }
TesseraGatePeer class >> say: aString [
	Transcript show: 'gate: ' , aString; cr
]

{ #category : #running }
TesseraGatePeer class >> serve: aCount [
	"Accept channels until aCount connections ended."
	self serve: aCount at: 0
]

{ #category : #running }
TesseraGatePeer class >> serve: aCount at: aPlace [
	"As serve:, listening at aPlace: a port of loopback, or an address with its port as a string."
	self new setConnections: (TesseraConnections trust: self store trust) desk: nil; serve: aCount at: aPlace
]

{ #category : #running }
TesseraGatePeer class >> serveDesk: aCount [
	"On the issuer's machine: answer requests to certify a key, and channels beside them, until aCount connections ended."
	| issuer |
	issuer := TesseraAuthorityMain issuingAuthorityOn: SystemData suite: TesseraSignedSuite new.
	self new setConnections: (TesseraConnections trust: issuer trust) desk: (issuer deskWith: TesseraTrustSuite masterSecretName); serve: aCount at: 0
]

{ #category : #statements }
TesseraGatePeer class >> sign: someParts [
	"Say this machine's signed statement of the type, the subject, the fence and the body that someParts are (§6.5.5; R9.3, STMT), with its credential and its issuer."
	| trust record |
	trust := self store trust.
	record := TesseraTrustRecords
		statementSuite: trust suite suiteNumber
		deployment: trust deployment
		lineage: trust lineage
		type: someParts first
		signer: trust credential identity
		subject: (someParts at: 2)
		fence: (someParts at: 3)
		body: (someParts at: 4).
	self say: 'signed ' , (TesseraTce hexOf: (trust suite signRecord: record key: trust keyName))
		, ' ' , (TesseraTce hexOf: trust credential signed)
		, ' ' , (TesseraTce hexOf: trust issuer signed)
]

{ #category : #running }
TesseraGatePeer class >> store [
	"What this machine was provisioned with, and holds since."
	^ TesseraTrustStore on: (TesseraTrustJournal onDisk: SystemData) suite: TesseraSignedSuite new
]

{ #category : #statements }
TesseraGatePeer class >> verify: aStatement credential: aCredential issuer: anIssuer [
	"Say whether this machine relies on another's statement, all three in hexadecimal: the credential under the issuer that the trust root signed and under this machine's floor, then the statement by a signer whose role may make it (§6.5.5, 'Verification')."
	| trust |
	trust := self store trust.
	[ | statement type kind signer |
		statement := TesseraStatement fromSigned: (TesseraTce bytesFromHex: aStatement).
		type := statement statementType.
		kind := (#(11 14) includes: type) ifTrue: [ 1 ] ifFalse: [ type = 10 ifTrue: [ 6 ] ifFalse: [ 2 ] ].
		signer := trust judge: (TesseraTce bytesFromHex: aCredential) issuer: (trust issuerFrom: (TesseraTce bytesFromHex: anIssuer)).
		statement verifiedWith: trust suite signer: signer floor: trust floor roleKind: kind.
		self say: 'accepted ' , type printString ]
		on: TesseraTrustRefused, TesseraEncodingError
		do: [ :e | self say: 'refused ' , (e messageText ifNil: [ e class name ]) ]
]

{ #category : #statements }
TesseraGatePeer class >> verifyIn: aFileName [
	"Say of each line of the file in this machine's data directory, a statement, its signer's credential and that one's issuer in hexadecimal, whether this machine relies on it (verify:credential:issuer:). For a run between machines, where a command line is too short for them."
	| text |
	text := (SystemData read: aFileName from: 0 count: (SystemData sizeOf: aFileName)) utf8Decoded.
	(text substrings: String lf) do: [ :line | | parts |
		parts := line substrings: ' '.
		self verify: (parts at: 1) credential: (parts at: 2) issuer: (parts at: 3) ]
]

{ #category : #desk }
TesseraGatePeer >> answer: someBytes exporter: aBlock [
	"My desk's answer to a request to certify a key; a refusal passes on to the connection, whose end I then report."
	| answer |
	answer := desk answer: someBytes exporter: aBlock.
	self over: 'granted'.
	^ answer
]

{ #category : #private }
TesseraGatePeer >> echo: aLink [
	"Send back each whole frame that aLink holds; whether the peer has not closed it. The link sends it, and so knows that the peer was answered: the other implementation knows no sign of life (TesseraChannelLink lookAt:)."
	[ true ] whileTrue: [ | size |
		size := lengths at: aLink.
		[ aLink available >= (size ifNil: [ 4 ]) ] whileFalse: [ | more |
			more := aLink tesseraPull: 1.
			more = #data ifFalse: [ ^ more ~= #closed ] ].
		size isNil
			ifTrue: [ lengths at: aLink put: (TesseraFrames lengthOf: (aLink take: 4)) ]
			ifFalse: [ | data |
				data := aLink take: size.
				aLink send: (TesseraFrames headerOf: size) , data.
				lengths at: aLink put: nil.
				echoed := echoed + 1 ] ]
]

{ #category : #desk }
TesseraGatePeer >> isRequest: someBytes [
	^ TesseraIssuerDesk isRequest: someBytes
]

{ #category : #private }
TesseraGatePeer >> opened: aLink [
	self class say: 'opened ' , (TesseraTce hexOf: aLink channel peer machineId) , ' ' , aLink channel peer epoch printString.
	lengths at: aLink put: nil
]

{ #category : #private }
TesseraGatePeer >> over: aString [
	ended := ended + 1.
	self class say: aString
]

{ #category : #running }
TesseraGatePeer >> serve: aCount at: aPlace [
	| port |
	port := connections
		listenOn: aPlace
		admitting: [ :context | true ]
		whenOpen: [ :link | self opened: link ]
		desk: (desk isNil ifTrue: [ nil ] ifFalse: [ self ]).
	self class say: 'listening ' , port printString.
	[ ended < aCount ] whileTrue: [
		TesseraConnections wait: { connections } millis: 100.
		connections step.
		lengths keys asArray do: [ :link |
			([ link isOpen and: [ self echo: link ] ] on: NetError do: [ :e | e return: false ]) ifFalse: [
				lengths removeKey: link.
				link close.
				self over: 'closed ' , echoed printString ] ] ].
	connections close
]

{ #category : #initialization }
TesseraGatePeer >> setConnections: someConnections desk: aDeskOrNil [
	connections := someConnections.
	desk := aDeskOrNil.
	lengths := Dictionary new.
	echoed := 0.
	ended := 0.
	connections reporter: [ :link :text |
		lengths removeKey: link ifAbsent: [ nil ].
		self over: 'refused ' , text ]
]

{ #category : #desk }
TesseraGatePeer class >> issuer [
	"The issuer's machine, as its next process starts."
	^ TesseraAuthorityMain issuingAuthorityOn: SystemData suite: TesseraSignedSuite new
]

{ #category : #desk }
TesseraGatePeer class >> order: aMachineName [
	"Order that the machine change its key pair (§6.5.3, 'Key rotation' 1), and say the order's identifier."
	| issuer |
	issuer := self issuer.
	self say: 'ordered ' , (TesseraTce hexOf: (issuer issuer order: aMachineName utf8Encoded caller: 'operator' utf8Encoded key: issuer journal records size printString utf8Encoded))
]

{ #category : #desk }
TesseraGatePeer class >> provisionAgain: aMachineName roles: someRoles [
	"Revoke what stands of the machine and provision it again, under the next number (§6.5.3, 'Exclusion', 'Provisioning'), and say that number."
	| issuer |
	issuer := self issuer.
	(issuer issuer standingOf: aMachineName utf8Encoded) do: [ :each |
		issuer issuer revoke: each first caller: 'operator' utf8Encoded key: each first ].
	TesseraTrustSetup here expect: aMachineName roles: someRoles by: issuer.
	self say: 'provisioned ' , (issuer issuer enrollmentOf: aMachineName utf8Encoded) provisioning printString
]

{ #category : #running }
TesseraGatePeer class >> rotateAt: aPort order: anOrder [
	"Ask the issuer's machine at the loopback port aPort, once, to certify another key in place of this machine's, on the order of that identifier in hexadecimal; the same request again where one is under way (§6.5.3, 'Key rotation' 3 and 7)."
	| store connections link next |
	store := self store.
	store isRotating ifFalse: [ store beginRotation: (TesseraTce bytesFromHex: anOrder) ].
	next := store rotation at: 3.
	connections := TesseraConnections trust: store trust.
	link := connections askAt: aPort millis: 5000 with: [ :exporter | store rotationOver: exporter ].
	link isNil ifTrue: [ ^ self say: 'refused nobody listens' ].
	[ link isClosed ] whileFalse: [
		TesseraConnections wait: { connections } millis: 100.
		connections step ].
	link isDone ifFalse: [ ^ self say: 'refused ' , link failure ].
	self say: (store trust keyName = next ifTrue: [ 'rotated ' ] ifFalse: [ 'kept ' ])
		, (TesseraTce hexOf: store trust credential identity) , ' ' , store trust credential epoch printString
]

{ #category : #desk }
TesseraGatePeer class >> tally: aMachineName [
	"Say how many key rotations the issuer committed, how many credentials of the machine stand, how many the floor lists, and how many machines are marked."
	| issuer rotations |
	issuer := self issuer.
	rotations := (issuer journal records select: [ :each | each first = 95 ]) size.
	self say: 'tally ' , rotations printString
		, ' ' , (issuer issuer standingOf: aMachineName utf8Encoded) size printString
		, ' ' , issuer issuer floor revoked size printString
		, ' ' , issuer contestedMachines size printString
]

{ #category : #desk }
TesseraGatePeer class >> withdraw: anOrder [
	"Withdraw the rotation order of that identifier, in hexadecimal."
	| order |
	order := TesseraTce bytesFromHex: anOrder.
	self issuer issuer withdraw: order caller: 'operator' utf8Encoded key: order.
	self say: 'withdrawn'
]
