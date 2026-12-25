"What a refusal of the issuer's desk costs it (TESSERA §7.10, 'Both halves are needed' and 'A wrong secret'; R9.5 and R9.6, check 4; TM7's slice 7z): TesseraIssuerDeskTest under one TesseraCountingSuite, which every party of a test holds, so that a signature that the desk verified or made is counted."
Class {
	#name : #TesseraDeskCostTest,
	#superclass : #TesseraIssuerDeskTest,
	#instVars : [ 'counting' ],
	#category : 'Tessera-Authority-Tests'
}

{ #category : #accessing }
TesseraDeskCostTest class >> testSelectors [
	"My own cases alone, not those of my superclass."
	^ #(#testAWrongCodeCostsNoSignature #testARequestWithoutTheOldSignatureLeavesNoMark)
]

{ #category : #fixtures }
TesseraDeskCostTest >> suite [
	^ counting ifNil: [ counting := TesseraCountingSuite new ]
]

{ #category : #helpers }
TesseraDeskCostTest >> costOfRefusing: aBody because: aString [
	"{ signatures. verifications } of the desk while it refuses aBody in those words."
	^ counting costOf: [ self assert: (self refusalOf: [ desk answer: aBody exporter: (self exporter: 2) ]) equals: aString ]
]

{ #category : #tests }
TesseraDeskCostTest >> testAWrongCodeCostsNoSignature [
	"A request for a rotation, both of whose signatures verify, and one to enroll, with a wrong code, the code of an earlier provisioning number and that of another machine: refused with no signature verified and none made, and nothing committed or marked. With the right code the desk verifies."
	| trust enrolling order count wrong cost |
	records provision: 'node-1' utf8Encoded roles: { self voter }.
	records exclude: 'node-1' utf8Encoded.
	self assert: (records provision: 'node-1' utf8Encoded roles: { self voter }) equals: 2.
	trust := self provisioned: 'node-1'.
	enrolling := self asking: trust number: 2 secret: (self secretOf: 'node-1' number: 2) on: 1.
	enrolling receive: (self answerTo: (enrolling enroll: 'node-1') on: 1).
	order := records order: 'node-1' utf8Encoded caller: 'ops' utf8Encoded key: #[1].
	count := journal size.
	wrong := { 'another'. self secretOf: 'node-1' number: 1. self secretOf: 'node-2' number: 2 }.
	wrong do: [ :secret |
		{ (self asking: trust number: 2 secret: secret on: 2) rotateFrom: 'node-1' to: 'node-1b' order: order.
		  (self asking: trust number: 2 secret: secret on: 2) enroll: 'node-1' } do: [ :message |
			self assert: (self costOfRefusing: (self bodyOf: message) because: 'a code that does not verify') = #(0 0) asArray ] ].
	self assert: (self costOfRefusing: (self bodyOf: ((self asking: trust number: 1 secret: (self secretOf: 'node-1' number: 1) on: 2) rotateFrom: 'node-1' to: 'node-1b' order: order)) because: 'no enabled record of that machine and number') = #(0 0) asArray.
	self assert: journal size equals: count.
	self assert: records contestedMachines isEmpty.
	self assert: (records ordersOf: 'node-1' utf8Encoded) asArray equals: { order }.
	cost := counting costOf: [ self answerTo: ((self asking: trust number: 2 secret: (self secretOf: 'node-1' number: 2) on: 2) rotateFrom: 'node-1' to: 'node-1b' order: order) on: 2 ].
	self assert: (cost at: 2) >= 2.
	self assert: journal size > count
]

{ #category : #tests }
TesseraDeskCostTest >> testARequestWithoutTheOldSignatureLeavesNoMark [
	"The right code, and an old signature that is missing or made by another key than the certified one: refused, with nothing committed and no mark, and the voter's credential stands."
	| trust order count body signatures |
	trust := self enrolled: 'node-1'.
	order := records order: 'node-1' utf8Encoded caller: 'ops' utf8Encoded key: #[1].
	count := journal size.
	body := self bodyOf: ((self asking: trust on: 2) rotateFrom: 'node-1' to: 'node-1b' order: order).
	signatures := (TesseraTce decode: body) at: 3.
	{ { #[]. signatures at: 2 }. { signatures at: 2. signatures at: 2 }. { signatures at: 2 } } do: [ :each |
		self costOfRefusing: (self with: 3 as: each in: body) because: 'a request not signed by both keys it names' ].
	self assert: journal size equals: count.
	self assert: records contestedMachines isEmpty.
	self deny: (records floor refuses: trust credential).
	self assert: (records ordersOf: 'node-1' utf8Encoded) asArray equals: { order }
]
