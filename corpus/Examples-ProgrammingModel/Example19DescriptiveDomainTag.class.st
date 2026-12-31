"Example 19 of spec §33.6: descriptive conversion retaining a domain tag without pretending to
preserve the original exception (§19.7–19.8, §19.11.2, §19.11.7, §18.3; ADR-019 L.3, L.6).

A checkout inside Transaction atomic: records the order and charges the card through
ExampleCardGateway, which declines with ExamplePaymentDeclined: the payment module's own class,
carrying a decline code and the processor's long response. Its escape schema asks for
descriptive delivery under the domain tag #PaymentDeclined, so the module's class does not travel
beyond the abort boundary. The handlers outside receive a TransactionFailure, the standardized
failure of §19.8 — not an instance of ExamplePaymentDeclined, so no on: ExamplePaymentDeclined do:
runs (§19.11.7: descriptive delivery 'does not masquerade as an instance of the original
application exception class') — which keeps:
- the domain tag: tag answers #PaymentDeclined, and the description carries the schema object,
  the protected tag identity (§19.11.2), which ExamplePaymentDeclined isDeclined: compares;
- the converted payloads, each marked for what it is (§19.11.7: 'Truncation, omission, or
  conversion must be represented explicitly'): the decline code as a scalar, the message text,
  and the response as a bounded prefix of immutable text, 4096 bytes, with isTruncated set;
- reason #descriptive and origin #error: it is an Error, so on: Error do: around atomic: sees
  the abort, and unhandled it ends the process as the original would have; its messageText is the
  tag's name, the original message being the description's; it cannot be resumed (§18.3).
The abort also removed the order the checkout recorded.

The tag identity is not its name: ExampleLegacyDeclined, another module's failure, declares the
tag name #PaymentDeclined too, and its TransactionFailure answers the same tag Symbol, but its
description carries its own schema, so isDeclined: tells the two apart (§19.11.2: 'Two
independently established schemas do not acquire the same tag merely because their declared names
match'). See docs/understand/programming-model/19-descriptive-domain-tag.md."
Class {
	#name : #Example19DescriptiveDomainTag,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example19DescriptiveDomainTag >> testADeclineCrossesAsATaggedDescription [
	<conforms: 'E-33.6-19'>
	| orders var typed var resumption failure description detail |
	orders := OrderedCollection new.
	typed := false.
	failure := [ [ Transaction atomic: [
			orders add: #order42.
			ExampleCardGateway charge: (ExampleMoney amount: 900 currency: 'CHF') to: #card7 ] ]
		on: ExamplePaymentDeclined
		do: [ :e | typed := true. e return: nil ] ]
			on: TransactionFailure
			do: [ :e |
				resumption := [ e resume: 0. #resumed ] on: TransactionBoundaryError do: [ :b | b return: #refused ].
				e return: e ].
	"Not the original class, and not pretending to be."
	self deny: typed.
	self assert: TransactionFailure equals: failure class.
	self deny: (failure isKindOf: ExamplePaymentDeclined).
	self assert: failure isDescriptive.
	self assert: #descriptive equals: failure reason.
	self assert: #error equals: failure origin.
	self assert: #refused equals: resumption.
	"The domain tag, by name and by identity."
	self assert: #PaymentDeclined equals: failure tag.
	self assert: #PaymentDeclined equals: failure messageText.
	self assert: (ExamplePaymentDeclined isDeclined: failure).
	"The converted payloads, marked for what they are."
	description := failure description.
	self assert: description isDescriptive.
	self assert: 'insufficient credit' equals: description messageText.
	self assert: 51 equals: (description fieldAt: #code ifAbsent: [ nil ]).
	detail := description fieldAt: #detail ifAbsent: [ nil ].
	self assert: description isTruncated.
	self assert: 4096 equals: detail size.
	self assert: ((ExampleCardGateway responseFor: #card7) copyFrom: 1 to: 4096) equals: detail.
	"The abort removed the order."
	self assert: orders isEmpty
]

{ #category : #examples }
Example19DescriptiveDomainTag >> testTheTagIsTheSchemaNotTheName [
	<conforms: 'E-33.6-19'>
	| ours theirs |
	ours := [ Transaction atomic: [ (ExamplePaymentDeclined code: 5 detail: 'do not honour') signal: 'ours' ] ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	theirs := [ Transaction atomic: [ ExampleLegacyDeclined new signal: 'theirs' ] ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	self assert: ours tag equals: theirs tag.
	self assert: (ExamplePaymentDeclined isDeclined: ours).
	self deny: (ExamplePaymentDeclined isDeclined: theirs).
	self assert: (ExceptionEscapeSchema for: ExampleLegacyDeclined) equals: theirs description schema.
	self deny: ours description isTruncated
]
