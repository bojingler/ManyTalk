"Example 50 of spec §33.6: an enclosing handler that resumes an exception forwarded with outer,
beside one forwarded with pass (§5.5.5).

	[ [ stock := Warning signal: 'stock is low'. self order: stock ]
		on: Warning
		do: [ :low | low outer. ""or: low pass."" self note: low ] ]
			on: Warning
			do: [ :low | low resume: 12 ]

Both forward the exception to the enclosing handler, which here resumes it with 12. They differ in
where the 12 arrives:

- outer waits for the answer. The outer expression returns 12, the forwarding handler continues with
  it, and what that handler answers is the value of its on:do:. The signal expression does not
  return, unless the forwarding handler resumes it in turn;
- pass hands the exception over. The signal expression returns 12 and the protected block goes on.
  Nothing of the forwarding handler after the pass runs.

So a handler that only adds something on the way, a note or a tag, does it before a pass. A handler
that needs the enclosing decision asks with outer. See docs/understand/programming-model/50-outer-and-pass.md."
Class {
	#name : #Example50OuterAndPass,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example50OuterAndPass >> testTheResumptionArrivesInTheForwardingHandlerOrAtTheSignal [
	<conforms: 'E-33.6-50'>
	| log var answer |
	log := OrderedCollection new.
	"outer: the forwarding handler continues with the value."
	answer := [
		[ | stock |
		  stock := Warning signal: 'stock is low'.
		  log add: #signalReturned.
		  stock + 1 ]
			on: Warning
			do: [ :low | | decided |
				decided := low outer.
				log add: #forwarderWentOn.
				decided * 10 ] ]
					on: Warning
					do: [ :low | low resume: 12 ].
	self assert: 120 equals: answer.
	self assert: #(#forwarderWentOn) asArray equals: log asArray.
	"pass: the signal expression returns the value."
	log removeAll: log copy.
	answer := [
		[ | stock |
		  stock := Warning signal: 'stock is low'.
		  log add: #signalReturned.
		  stock + 1 ]
			on: Warning
			do: [ :low |
				low pass.
				log add: #forwarderWentOn.
				0 ] ]
					on: Warning
					do: [ :low | low resume: 12 ].
	self assert: 13 equals: answer.
	self assert: #(#signalReturned) asArray equals: log asArray
]
