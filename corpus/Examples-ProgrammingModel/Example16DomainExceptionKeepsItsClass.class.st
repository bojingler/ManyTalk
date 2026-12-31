"Example 16 of spec §33.6: a domain-specific exception retaining its class and supported payload
through typed reconstruction (§18.2, §19.3–19.4, §19.9, §19.11.1–19.11.8; ADR-019 L.3–L.5).

ExampleAccount class >> transfer:from:to: moves money as one transaction: it deposits into the
destination first and then withdraws from the source. When the source cannot pay, withdraw:
signals ExampleInsufficientFunds — after the deposit, so the transaction holds a half-done
transfer. No handler inside the transaction accepts the exception, so it crosses the abort
boundary (§18.1–18.2): the runtime intercepts it before any outside handler runs, extracts the
fields its escape schema declares by trusted reads — no accessor, printer or constructor of the
exception runs (§19.11.5) —, discards the attempt, which undoes the deposit (§16.2), and only
then reconstructs the failure in the receiving domain and signals it at the atomic: send (§18.2
steps 5–8).

The reconstruction is typed (§19.11.8): a fresh instance of ExampleInsufficientFunds, which the
ordinary class-based handler on: ExampleInsufficientFunds do: selects, carrying what the schema
declares and nothing else —
- the message text (#immutableText);
- the requested and available amounts (#completedValue): ExampleMoney values, copied out of the
  discarded attempt with their complete representation (§19.3), since a value has no identity to
  lose;
- the account (#survivingReference): the same ExampleAccount, which existed before the
  transaction and belongs to the receiving domain (§19.4); its identity survives, and its
  contents are the restored ones, not a snapshot of what the attempt saw.
Its methods are ordinary behaviour over that payload (shortfall). It is not resumable: there is
no signal point to return to, and resume: signals TransactionBoundaryError (§18.3). Its signal
context is the atomic: send in the receiving domain, never the discarded signal point. A handler
can recover from the payload: the second test retries the transfer with the available amount,
from the account the failure names. See
docs/understand/programming-model/16-domain-exception-typed-reconstruction.md."
Class {
	#name : #Example16DomainExceptionKeepsItsClass,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #fixtures }
Example16DomainExceptionKeepsItsClass >> chf: anInteger [
	^ ExampleMoney amount: anInteger currency: 'CHF'
]

{ #category : #examples }
Example16DomainExceptionKeepsItsClass >> testADomainExceptionKeepsItsClassAndPayloadAcrossTheAbort [
	<conforms: 'E-33.6-16'>
	| checking savings var resumption caught |
	checking := ExampleAccount holder: 'ada' balance: (self chf: 100).
	savings := ExampleAccount holder: 'ada' balance: (self chf: 0).
	caught := [ ExampleAccount transfer: (self chf: 150) from: checking to: savings ]
		on: ExampleInsufficientFunds
		do: [ :e |
			resumption := [ e resume: 0. #resumed ] on: TransactionBoundaryError do: [ :b | b return: #refused ].
			e return: e ].
	"Its class: the ordinary handler of the domain class selected the reconstruction."
	self assert: ExampleInsufficientFunds equals: caught class.
	"Its supported payload: the text, the two values, the surviving account — and its behaviour."
	self assert: 'insufficient funds' equals: caught messageText.
	self assert: (self chf: 150) equals: caught requested.
	self assert: (self chf: 100) equals: caught available.
	self assert: (self chf: 50) equals: caught shortfall.
	self assert: caught account == checking.
	"The abort left nothing behind: the deposit is undone, the account the failure names restored."
	self assert: (self chf: 0) equals: savings balance.
	self assert: (self chf: 100) equals: checking balance.
	self assert: (self chf: 100) equals: caught account balance.
	"A reconstruction has no signal point to resume."
	self assert: #refused equals: resumption
]

{ #category : #examples }
Example16DomainExceptionKeepsItsClass >> testAHandlerRecoversFromThePayload [
	<conforms: 'E-33.6-16'>
	| checking savings moved |
	checking := ExampleAccount holder: 'ada' balance: (self chf: 100).
	savings := ExampleAccount holder: 'ada' balance: (self chf: 0).
	moved := [ ExampleAccount transfer: (self chf: 150) from: checking to: savings ]
		on: ExampleInsufficientFunds
		do: [ :e | e retryUsing: [ ExampleAccount transfer: e available from: e account to: savings ] ].
	self assert: (self chf: 100) equals: moved.
	self assert: (self chf: 0) equals: checking balance.
	self assert: (self chf: 100) equals: savings balance
]
