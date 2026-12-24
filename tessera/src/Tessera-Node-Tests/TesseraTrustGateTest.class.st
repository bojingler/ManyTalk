"Cases of TESSERA's machine-trust gate (§7.10) on the connections of machines in one process, each named by the text's case: what TesseraConnectionsTest shows of a channel, here over its rekeys and in every way a floor can reach a machine."
Class {
	#name : #TesseraTrustGateTest,
	#superclass : #TesseraConnectionsTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraTrustGateTest class >> testSelectors [
	"Mine alone: what I inherit runs in its own class."
	^ #(#testAFloorFencesNobodyItDidNotReach #testARekeyedChannelEndsWithARevocation #testARekeyedChannelEndsWithARiseOfTheEpoch #testARekeyedChannelEndsWithAFloorThatAThirdMachineBrings #testARekeyedChannelEndsWithThisMachinesOwnCredential)
]

{ #category : #helpers }
TesseraTrustGateTest >> floorRevoking: someMachines [
	"The floor of sequence 8, the epoch as it was, that refuses the credentials of someMachines."
	^ self floor: 8 epoch: 3 revoked: (someMachines collect: [ :each | self identityOf: each roles: { self voter } ])
]

{ #category : #helpers }
TesseraTrustGateTest >> longLivedChannelEndedBy: aBlock [
	"§7.10, 'A long-lived connection': node-1's channel to node-2, in use over three changes of its keys, a frame on it arrived and unread. aBlock, given the two and node-2's port, lets node-2 meet a floor. The channel is closed there and then; neither that frame nor one sent afterwards has any effect, and node-1 finds its end. Answers the three."
	| one two port link |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	port := self listen: two.
	link := self link: one to: 'node-2' port: port.
	self stepUntil: [ link isOpen and: [ two accepted size = 1 ] ].
	1 to: 3 do: [ :i | | at |
		at := one reading + (i * TesseraProfile rekeyIntervalMicros).
		self assert: (link rekeyIfDueAt: at).
		self assert: (two accepted first rekeyIfDueAt: at).
		one write: (ByteArray with: i) to: link.
		self stepUntil: [ (self framesOf: two) = { ByteArray with: i } ] ].
	one write: #[7] to: link.
	self stepUntil: [ two accepted first hasArrived ].
	aBlock value: one value: two value: port.
	self assert: (two accepted noneSatisfy: [ :each | each channel peer machineId = 'node-1' utf8Encoded ]).
	one write: #[8] to: link.
	self stepUntil: [
		self assert: (self framesOf: two) isEmpty.
		one read: { link } do: [ :its :payload | self fail: 'nothing was sent' ].
		link isClosed ].
	^ { one. two. port }
]

{ #category : #helpers }
TesseraTrustGateTest >> opensAgain: someParts [
	"node-1 reaches node-2 on a new channel, someParts being what longLivedChannelEndedBy: answered."
	| one two link |
	one := someParts first.
	two := someParts at: 2.
	link := self link: one to: 'node-2' port: someParts last.
	self stepUntil: [ link isOpen or: [ link isClosed ] ].
	self assert: link isOpen description: reports asArray printString.
	one write: #[9] to: link.
	self stepUntil: [ (self framesOf: two) = { #[9] } ]
]

{ #category : #tests }
TesseraTrustGateTest >> testAFloorFencesNobodyItDidNotReach [
	"§7.10, 'Not a fence': every credential of the group is revoked, and node-1 and node-2 have not heard of it. They open channels to each other and use them; node-3, which has, refuses both."
	| one two three link refused |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	three := self connectionsUnder: (self trustOf: 'node-3' roles: { self voter } floor: (self floorRevoking: #('node-1' 'node-2'))).
	link := self link: one to: 'node-2' port: (self listen: two).
	refused := self link: one to: 'node-3' port: (self listen: three).
	self stepUntil: [ link isOpen and: [ refused isClosed ] ].
	one write: #[1] to: link.
	self stepUntil: [ (self framesOf: two) = { #[1] } ].
	self assert: three openCount equals: 0
]

{ #category : #tests }
TesseraTrustGateTest >> testARekeyedChannelEndsWithARevocation [
	| parts |
	parts := self longLivedChannelEndedBy: [ :one :two :port | two trust meetFloor: (self floorRevoking: #('node-1')) issuer: two trust issuer ].
	self renew: parts first epoch: 5.
	self opensAgain: parts
]

{ #category : #tests }
TesseraTrustGateTest >> testARekeyedChannelEndsWithARiseOfTheEpoch [
	| parts |
	parts := self longLivedChannelEndedBy: [ :one :two :port |
		self renew: two epoch: 5.
		two trust meetFloor: (self floor: 8 epoch: 5 revoked: #()) issuer: two trust issuer ].
	self renew: parts first epoch: 5.
	self opensAgain: parts
]

{ #category : #tests }
TesseraTrustGateTest >> testARekeyedChannelEndsWithAFloorThatAThirdMachineBrings [
	| parts |
	parts := self longLivedChannelEndedBy: [ :one :two :port | | three |
		three := self connectionsUnder: (self trustOf: 'node-3' roles: { self voter } floor: (self floorRevoking: #('node-1'))).
		self link: three to: 'node-2' port: port.
		self stepUntil: [ two trust floor sequence = 8 ] ].
	self renew: parts first epoch: 5.
	self opensAgain: parts
]

{ #category : #tests }
TesseraTrustGateTest >> testARekeyedChannelEndsWithThisMachinesOwnCredential [
	"The floor refuses node-2's credential and leaves node-1's standing, which has not seen it: node-2 closes on its own credential alone."
	| parts |
	parts := self longLivedChannelEndedBy: [ :one :two :port | two trust meetFloor: (self floorRevoking: #('node-2')) issuer: two trust issuer ].
	self assert: parts first trust floor sequence equals: 7.
	self renew: (parts at: 2) epoch: 5.
	self opensAgain: parts
]
