"I am a leader's memory of its dispatch of the home's outbox items (TESSERA §6.4.1 L1602–L1634, §6.4.2, §6.4.5; Appendix A L3336; TM6's slice 6h): not applied state, kept by the replica that leads and begun afresh at each term it leads (beginTerm), as TesseraCertificationAsker is, since what a leader asked of the journal and the recipient, and what it was answered, is its own; a new leader learns where each item stands from the applied state — the outbox's items and their states, which OutboxControl entries change (TesseraHome applyOutboxControl:) — and from the journal.

calls are the requests outstanding to the journal or the recipient, by token: { operation. effect IDs. attempt } (call:ids:attempt:, answered:), and busy the effect IDs they name, so that no item has two at once. retries hold, for an effect ID, the count of its consecutive failures and the reading of the leader's clock before which it is not asked again (backOff:at:): Appendix A's backoff of a retry, from 50 ms doubling to 5 s, without the jitter a caller adds — a leader retries its own items, deterministically under a world's seed (L3336) —; an item's progress settles it (settle:). pollLater:at: holds an unresolved item for the poll interval, 5 s, at which the leader looks it up at the journal again until reconciliation leaves it. reports hold what an attempt came to, { attempt. outcome. evidence }, until the journal has taken the report; dispatched are the items this term dispatched, retryable those the journal allows another attempt of. wakeAt is the reading of the wake the leader asked for its next due retry ({ #dispatch. term }), so that it asks for no second one before it. asks counts the requests made, for a run's report."
Class {
	#name : #TesseraDispatcher,
	#superclass : #IdentityObject,
	#instVars : [ 'nextToken', 'asks', 'calls', 'busy', 'retries', 'reports', 'dispatched', 'retryable', 'wakeAt' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraDispatcher class >> new [
	"A memory with no request made."
	^ self basicNew setUp
]

{ #category : #calls }
TesseraDispatcher >> answered: aToken [
	"The request aToken answers, { operation. effect IDs. attempt }, outstanding no more; nil for a token of an earlier term or one answered already."
	| call |
	call := calls removeKey: aToken ifAbsent: [ ^ nil ].
	(call at: 2) do: [ :each | busy remove: each ifAbsent: [ nil ] ].
	^ call
]

{ #category : #accessing }
TesseraDispatcher >> asks [
	^ asks
]

{ #category : #retries }
TesseraDispatcher >> backOff: someEffectIds at: aReading [
	"A request for these items failed (an unavailable journal, a lost or ambiguous answer, no room for the entry): each is asked again no sooner than its backoff, 50 ms after its first failure, doubling to 5 s (Appendix A L3336), and never sooner than a hold it is under already — an unresolved item's poll keeps its 5 s however its lookup fails."
	someEffectIds do: [ :each | | held count |
		held := retries at: each ifAbsent: [ #(0 0) ].
		count := held first + 1.
		retries at: each put: { count. (aReading + ((50000 * (2 raisedTo: (count - 1 min: 7))) min: 5000000)) max: held last } ]
]

{ #category : #attempts }
TesseraDispatcher >> beRetryable: anEffectId [
	"The journal allows another attempt of the item (an idempotent recipient's unknown outcome, or the operator's reconciliation)."
	retryable add: anEffectId
]

{ #category : #initialization }
TesseraDispatcher >> beginTerm [
	"A term this replica leads begins: nothing outstanding, nothing held back or remembered of an earlier term's dispatch. The token count goes on, so that an answer to an earlier term's request is never taken for one of this term's."
	calls := Dictionary new.
	busy := Set new.
	retries := Dictionary new.
	reports := Dictionary new.
	dispatched := Set new.
	retryable := Set new.
	wakeAt := nil
]

{ #category : #calls }
TesseraDispatcher >> call: anOperation ids: someEffectIds attempt: anInteger [
	"A request made: its token, under which its answer is taken (answered:)."
	nextToken := nextToken + 1.
	asks := asks + 1.
	calls at: nextToken put: { anOperation. someEffectIds asArray asReadOnlyCopy. anInteger } asReadOnlyCopy.
	busy addAll: someEffectIds.
	^ nextToken
]

{ #category : #attempts }
TesseraDispatcher >> forgetReport: anEffectId [
	reports removeKey: anEffectId ifAbsent: [ nil ]
]

{ #category : #calls }
TesseraDispatcher >> isBusy: anEffectId [
	^ busy includes: anEffectId
]

{ #category : #retries }
TesseraDispatcher >> isDue: anEffectId at: aReading [
	"Whether the item may be asked about at aReading: no backoff, or its backoff passed."
	^ aReading >= (retries at: anEffectId ifAbsent: [ ^ true ]) last
]

{ #category : #attempts }
TesseraDispatcher >> isRetryable: anEffectId [
	^ retryable includes: anEffectId
]

{ #category : #attempts }
TesseraDispatcher >> noteDispatched: anEffectId [
	dispatched add: anEffectId.
	retryable remove: anEffectId ifAbsent: [ nil ]
]

{ #category : #attempts }
TesseraDispatcher >> noteReport: anEffectId attempt: anInteger outcome: aSymbol evidence: someBytes [
	"What attempt anInteger came to, held until the journal has taken the report."
	reports at: anEffectId put: { anInteger. aSymbol. someBytes } asReadOnlyCopy
]

{ #category : #accessing }
TesseraDispatcher >> outstanding [
	"The requests outstanding, for a run's report."
	^ calls size
]

{ #category : #retries }
TesseraDispatcher >> pollLater: anEffectId at: aReading [
	"An unresolved item is looked up at the journal again in 5 s (UnresolvedDelivery, left only by reconciliation, which the leader polls; §6.4.2, §6.4.5 L1793)."
	retries at: anEffectId put: { 0. aReading + 5000000 }
]

{ #category : #attempts }
TesseraDispatcher >> reportOf: anEffectId [
	"{ attempt. outcome. evidence } not yet taken by the journal, or nil."
	^ reports at: anEffectId ifAbsent: [ nil ]
]

{ #category : #initialization }
TesseraDispatcher >> setUp [
	nextToken := 0.
	asks := 0.
	self beginTerm
]

{ #category : #retries }
TesseraDispatcher >> settle: anEffectId [
	"The item made progress: its failures are forgotten."
	retries removeKey: anEffectId ifAbsent: [ nil ]
]

{ #category : #retries }
TesseraDispatcher >> wakeAt [
	^ wakeAt
]

{ #category : #retries }
TesseraDispatcher >> wakeAt: aReading [
	"The wake asked for, at aReading, or nil once it has come."
	wakeAt := aReading
]

{ #category : #attempts }
TesseraDispatcher >> wasDispatched: anEffectId [
	"Whether this term dispatched the item: a new leader knows nothing of an earlier term's attempt, whose outcome it reports unknown."
	^ dispatched includes: anEffectId
]

{ #category : #retries }
TesseraDispatcher >> nextDueAfter: aReading [
	"The earliest reading after aReading at which a held-back item falls due, or nil: one due already is taken up by the leader's next pass, or waits for its answer."
	^ retries inject: nil into: [ :earliest :each |
		each last <= aReading
			ifTrue: [ earliest ]
			ifFalse: [ earliest isNil ifTrue: [ each last ] ifFalse: [ earliest min: each last ] ] ]
]
