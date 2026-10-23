"Fixture of example 19 (§33.6 item 19): a stand-in for a card processor, as the payment module
sees it. charge:to: answers a receipt Symbol for an amount within the card's limit and otherwise
signals ExamplePaymentDeclined with the decline code 51 and the processor's long response text.
Pure computation — a real processor is external I/O, which a transaction refuses before effect
(§16.6) and which belongs after the commit (Transaction afterCommit:). Class-side methods only."
Class {
	#name : #ExampleCardGateway,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #charging }
ExampleCardGateway class >> limit [
	"The amount every card may be charged, in the money's currency."
	^ 500
]

{ #category : #charging }
ExampleCardGateway class >> charge: aMoney to: aCard [
	"A receipt for charging aMoney to aCard, or ExamplePaymentDeclined (code 51) when aMoney is
	above the limit, with the processor's response as detail."
	aMoney amount > self limit ifTrue: [
		^ (ExamplePaymentDeclined code: 51 detail: (self responseFor: aCard)) signal: 'insufficient credit' ].
	^ #approved
]

{ #category : #charging }
ExampleCardGateway class >> responseFor: aCard [
	"The processor's response to a decline: a long text, longer than an export keeps (4096 bytes
	of immutable text, mt_facilities::failure::Limits)."
	^ StringBuilder new
		nextPutAll: 'declined: card ';
		nextPutAll: aCard;
		nextPutAll: ', code 51, insufficient credit; trace ';
		nextPutAll: '0123456789abcdef' times: 400;
		contents
]
