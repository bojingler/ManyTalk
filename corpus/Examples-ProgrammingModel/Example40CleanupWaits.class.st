"Example 40 of spec §33.6: a cleanup block that waits while cancellation is requested for its process
(§8.4).

	[ self work ]
		ensure: [
			receipt := gateway release value.
			log at: 3 put: #cleanupCompleted ].
	self goOn

A request is only recorded while a cleanup block runs. The wait for the receipt is no cancellation
point there: it lasts until the future has settled and answers its value, and the rest of the block
runs. The cancellation is delivered after the block, at the first cancellation point outside every
cleanup block, so goOn is not reached and the process ends as cancelled.

So a cleanup may wait for what it needs in order to give something back. The price is that a wait
which never ends keeps the process from ending: no request reaches it. A cleanup waits only for work
that is certain to settle.

The worker says when it is in its cleanup. The example then requests the cancellation, and only
after the request does the gateway answer. See docs/understand/programming-model/40-cleanup-that-waits.md."
Class {
	#name : #Example40CleanupWaits,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example40CleanupWaits >> testTheWaitAndTheCleanupCompleteBeforeTheCancellation [
	<conforms: 'E-33.6-40'>
	| log worker |
	log := SharedStorage size: 4 initial: nil.
	worker := Task execute: [
		[ log at: 1 put: #worked ] ensure: [
			| release |
			release := [ Checkpoint await: #example40Requested. #released ] future.
			Checkpoint reach: #example40InTheCleanup.
			log at: 2 put: release value.
			log at: 3 put: #cleanupCompleted ].
		Processor checkCancellation.
		log at: 4 put: #wentOn ].
	Checkpoint await: #example40InTheCleanup.
	worker cancel.
	self assert: worker observation isPending.
	Checkpoint reach: #example40Requested.
	self assert: worker observation awaitOutcome isCancelled.
	self assert: { #worked. #released. #cleanupCompleted. nil } equals: (ExampleFault cells: log)
]
