"I describe the restarts that a failing process or transaction offers to the outside (spec §19.12.3,
§19.12.11): summary says what failed, restarts what may be chosen, innermost first. When the failure
leaves without an answer the offer has lapsed; its description stays with the failure (Exception >>
lapsedOffer, FailureDescription >> lapsedOffer), and disposition says how it ended: #unanswered,
#declined or #abandoned, nil while the offer is pending. origin is the id of the offering process,
position the place of its invocation in a parallel operation, or nil.

I am information and nothing else (§19.12.14). I pass every boundary, and whoever holds me can answer
nothing, change nothing and reach nothing that the failure mentions: my summary leaves out what gives
access. The pending offer and the lapsed one have a description each; isSameOfferAs: tells that they
belong together. isTruncated says that there were more restarts than I list, or that a report was cut.

What an exception may do is part of what it offers: a signal that can be resumed offers #resume, first
of all, when the escape schema of its class names the kind of the value (#resumption). Whether it can,
its class has answered as the signal began (Exception >> isResumable): nothing of the program runs while
I am made. I hold the 32 innermost restarts at most, with reports of the length that a failure's texts
may have. Whoever chooses from me chooses among these; an AnswerPlan that governs the block finds the
others too.

Only the runtime makes me. I am a read-only identity object. An object of my class that basicNew
made describes no offer, whatever it holds: it prints as any object, and whoever answers it or asks it
for restarts gets OfferStateError."
Class {
	#name : #OfferDescription,
	#superclass : #IdentityObject,
	#instVars : [ 'identity', 'summary', 'rows', 'origin', 'position', 'disposition', 'atAbortBoundary', 'truncated' ],
	#category : 'Kernel-Exceptions'
}

{ #category : #'instance creation' }
OfferDescription class >> new [
	"Offers are described by the runtime, where a failure leaves its process or transaction."
	^ self shouldNotImplement
]

{ #category : #accessing }
OfferDescription >> summary [
	"The FailureDescription of the exception, made for every reader (§19.12.3)."
	^ summary
]

{ #category : #accessing }
OfferDescription >> restarts [
	"A RestartDescription for each restart on offer, innermost first."
	^ (self offeredRows collect: [ :each | self describe: each ]) asArray
]

{ #category : #accessing }
OfferDescription >> origin [
	"The id of the offering process."
	^ origin
]

{ #category : #accessing }
OfferDescription >> position [
	"The logical position of the offering invocation in its parallel operation, or nil."
	^ position
]

{ #category : #accessing }
OfferDescription >> disposition [
	"How the offer ended: #unanswered, #declined or #abandoned (§19.12.11); nil while it is pending."
	^ disposition
]

{ #category : #'answered re-execution' }
OfferDescription >> planChoosing: aName [
	"planChoosing:with: for a restart that takes no arguments."
	^ self planChoosing: aName with: #()
]

{ #category : #'answered re-execution' }
OfferDescription >> planChoosing: aName with: anArray [
	"An AnswerPlan for executing the operation again (§19.12.11): it answers a failure of the class that
	mine was of, and of no subclass, with the restart aName and the arguments anArray, once.

		[ Transaction atomic: transfer ]
			on: InsufficientFunds
			do: [ :failure |
				Transaction
					atomic: transfer
					answering: (failure lapsedOffer planChoosing: #useOverdraft) ]

	The restart I list has ended with its execution. The plan names the one that the new execution
	establishes, if it comes to the same failure. InvalidArgument when I list no restart aName, or when
	it declares other arguments."
	| names index |
	names := self restarts collect: [ :each | each name ].
	index := names indexOf: aName.
	index = 0 ifTrue: [
		^ InvalidArgument signal: (String streamContents: [ :stream |
			stream nextPutAll: 'the offer lists no restart '; print: aName; nextPutAll: ', but '.
			names do: [ :each | stream print: each ] separatedBy: [ stream nextPutAll: ', ' ] ]) ].
	^ self primPlanChoosing: index with: anArray
]

{ #category : #private }
OfferDescription >> primPlanChoosing: anInteger with: anArray [
	<primitive: #answerPlanMake>
	^ self primitiveFailed
]

{ #category : #testing }
OfferDescription >> includes: aName [
	"Whether a restart named aName is on offer."
	^ self offeredRows anySatisfy: [ :each | (each at: 1) == aName ]
]

{ #category : #testing }
OfferDescription >> isSameOfferAs: anOfferDescription [
	"Whether both describe one offer, the one perhaps while it was pending."
	^ (anOfferDescription isKindOf: OfferDescription) and: [ anOfferDescription hasIdentity: identity ]
]

{ #category : #testing }
OfferDescription >> isTruncated [
	"Whether there were more restarts than I list, or a report text was cut."
	^ truncated
]

{ #category : #answering }
OfferDescription >> answer: aName [
	"I am no offer but the description of one: see refuseAnswer."
	^ self refuseAnswer
]

{ #category : #answering }
OfferDescription >> answer: aName with: anObject [
	^ self refuseAnswer
]

{ #category : #answering }
OfferDescription >> answer: aName withArguments: anArray [
	^ self refuseAnswer
]

{ #category : #answering }
OfferDescription >> decline [
	^ self refuseAnswer
]

{ #category : #private }
OfferDescription >> refuseAnswer [
	"TransactionBoundaryError for the offer of a transaction, which has been discarded (§18.3), else
	OfferStateError (§19.12.11)."
	self lapsedWithTransaction ifTrue: [ ^ TransactionBoundaryError signal: 'the offer lapsed with its transaction' ].
	^ OfferStateError signal: 'the description of an offer cannot be answered; a pending one is answered through its LiveOffer'
]

{ #category : #private }
OfferDescription >> endedWithTransaction: aName [
	"Whether aName is a restart of a transaction that has been discarded."
	^ self lapsedWithTransaction and: [ self includes: aName ]
]

{ #category : #private }
OfferDescription >> hasIdentity: anObject [
	^ identity == anObject and: [ identity notNil ]
]

{ #category : #private }
OfferDescription >> lapsedWithTransaction [
	"Whether the runtime made me, for an offer that a transaction took with it."
	^ self isReadOnly and: [ atAbortBoundary ]
]

{ #category : #private }
OfferDescription >> offeredRows [
	"The rows of my restarts. An object of my class that a program made is the description of no offer
	(§28.2), and nothing it holds is looked at."
	self isReadOnly ifTrue: [ ^ rows ].
	^ OfferStateError signal: 'this OfferDescription was not made by the runtime and describes no offer'
]

{ #category : #private }
OfferDescription >> describe: aRow [
	"The RestartDescription for a row { name. report. declaration. whether standard }."
	(aRow at: 4) ifTrue: [ ^ RestartDescription standardTaking: (aRow at: 3) ].
	^ RestartDescription
		name: (aRow at: 1)
		reportText: (aRow at: 2)
		parameterCount: (aRow at: 3) size
		parameters: (aRow at: 3)
		abandonsTransaction: false
]

{ #category : #printing }
OfferDescription >> printOn: aStream [
	self isReadOnly ifFalse: [ ^ super printOn: aStream ].
	aStream nextPutAll: 'an OfferDescription('.
	rows do: [ :each | aStream print: (each at: 1) ] separatedBy: [ aStream space ].
	disposition isNil ifFalse: [ aStream nextPutAll: ', '; nextPutAll: disposition ].
	aStream nextPut: $)
]
