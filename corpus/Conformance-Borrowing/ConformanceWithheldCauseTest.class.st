"What a failure's description says of a cause that the describing execution may not read (spec §19.11.5: 'Extraction
must respect the source execution's valid access'; ADR-011 F.2). It may read the failure, and holds a reference to
the cause: an exception in storage that is lent, or one of another process. The description ends its causes there and
says that it is truncated, and neither the text nor the class of the cause is in it.

A row is what a description says, with ! where it is truncated: 'Error own<KeyNotFound secret' has one cause."
Class {
	#name : #ConformanceWithheldCauseTest,
	#superclass : #ConformanceBorrowCase,
	#category : 'Conformance-Borrowing'
}

{ #category : #fixtures }
ConformanceWithheldCauseTest class >> secretIn: aRegion [
	"An exception that belongs to aRegion and is lent with it: one that a structured child made there (§4.17.1)."
	^ (aRegion allocateDuring: [
		#(1) parallelCollect: [ :each | KeyNotFound new messageText: 'secret'; yourself ] ]) first
]

{ #category : #fixtures }
ConformanceWithheldCauseTest class >> causedBy: anException [
	^ Error new messageText: 'own'; cause: anException; yourself
]

{ #category : #fixtures }
ConformanceWithheldCauseTest class >> row: aDescription [
	| said |
	said := [ :each | each className asString , ' ' , (each messageText ifNil: [ '-' ]) , (each isTruncated ifTrue: [ '!' ] ifFalse: [ '' ]) ].
	^ aDescription causes inject: (said value: aDescription) into: [ :text :each | text , '<' , (said value: each) ]
]

{ #category : #fixtures }
ConformanceWithheldCauseTest class >> lend: aRegion while: aBlock [
	"The value of aBlock, evaluated by the owner of aRegion while a child holds all of it exclusively."
	| flags |
	flags := SharedStorage size: 2 initial: 0.
	^ TaskScope run: [ :scope | | answer |
		scope
			fork: [ flags at: 1 put: 1. self wait: flags at: 2. nil ]
			under: (BorrowRequest exclusive: aRegion control wholeRegionFootprint).
		self wait: flags at: 1.
		answer := aBlock ensure: [ flags at: 2 put: 1 ].
		scope join.
		answer ]
]

{ #category : #fixtures }
ConformanceWithheldCauseTest class >> wait: flags at: anInteger [
	[ (flags at: anInteger) = 0 ] whileTrue: [ Processor yield ]
]

{ #category : #fixtures }
ConformanceWithheldCauseTest class >> rowsOutside: anException [
	"What leaves a transaction, a closed child of one, and both, by the signal of anException, which has no typed delivery."
	| left |
	left := [ :aBlock | [ aBlock value. 'nothing' ] on: TransactionFailure do: [ :e | e return: (self row: e description) ] ].
	^ {
		left value: [ Transaction atomic: [ anException signal ] ].
		Transaction atomic: [ left value: [ Transaction atomicNested: [ anException signal ] ] ].
		left value: [ Transaction atomic: [ Transaction atomicNested: [ anException signal ] ] ] }
]

{ #category : #tests }
ConformanceWithheldCauseTest >> testALentCauseIsLeftOut [
	"The owner of the storage describes an exception of its own while a child has the cause: the same question that
	FailureDescription of: asks for the exception itself. When the storage has come back the cause is told."
	| region theirs rows own |
	region := self newRegion.
	theirs := ConformanceWithheldCauseTest secretIn: region.
	own := ConformanceWithheldCauseTest causedBy: theirs.
	rows := ConformanceWithheldCauseTest lend: region while: [ {
		ConformanceBorrowCase faultOf: [ theirs messageText ].
		ConformanceBorrowCase faultOf: [ FailureDescription of: theirs ].
		ConformanceWithheldCauseTest row: (FailureDescription of: own).
		ConformanceWithheldCauseTest row: (FailureDescription of: (ConformanceWithheldCauseTest causedBy: own)) } ].
	self assert: { #AccessSuspended. #InvalidArgument. 'Error own!'. 'Error own!<Error own' } equals: rows.
	self assert: 'Error own<KeyNotFound secret' equals: (ConformanceWithheldCauseTest row: (FailureDescription of: own))
]

{ #category : #tests }
ConformanceWithheldCauseTest >> testALentCauseDoesNotLeaveATransaction [
	"The abort boundary asks for every cause as well."
	| region own |
	region := self newRegion.
	own := Exception new messageText: 'own'; cause: (ConformanceWithheldCauseTest secretIn: region); yourself.
	self
		assert: #('Exception own!' 'Exception own!' 'Exception own!') asArray
		equals: (ConformanceWithheldCauseTest lend: region while: [ ConformanceWithheldCauseTest rowsOutside: own ]).
	(ConformanceWithheldCauseTest rowsOutside: own) do: [ :row |
		self assert: 'Exception own<KeyNotFound secret' equals: row ]
]

{ #category : #tests }
ConformanceWithheldCauseTest >> testTheCauseOfAnotherProcess [
	"A child leaves the reference to an exception of its own in a slot that it has borrowed, and runs on. What it made is
	its owner's when it has settled (§4.17.1)."
	| region slots flags rows |
	region := self newRegion.
	slots := self arrayOf: 1 in: region.
	flags := SharedStorage size: 2 initial: 0.
	rows := TaskScope run: [ :scope | | answer theirs |
		scope
			fork: [ :authority |
				slots at: 1 put: (KeyNotFound new messageText: 'secret'; yourself).
				authority leases first return.
				flags at: 1 put: 1.
				ConformanceWithheldCauseTest wait: flags at: 2.
				nil ]
			under: (BorrowRequest exclusive: (region registerRangeOf: slots from: 1 length: 1)) asCapturePlan.
		ConformanceWithheldCauseTest wait: flags at: 1.
		theirs := slots at: 1.
		answer := {
			ConformanceBorrowCase faultOf: [ theirs messageText ].
			ConformanceWithheldCauseTest row: (FailureDescription of: (ConformanceWithheldCauseTest causedBy: theirs)) }.
		flags at: 2 put: 1.
		scope join.
		answer ].
	self assert: { #AccessSuspended. 'Error own!' } equals: rows.
	self
		assert: 'Error own<KeyNotFound secret'
		equals: (ConformanceWithheldCauseTest row: (FailureDescription of: (ConformanceWithheldCauseTest causedBy: (slots at: 1))))
]

{ #category : #fixtures }
ConformanceWithheldCauseTest class >> failWith: anException after: anAuthority returning: aBoolean [
	"Fail with an exception whose cause is anException, which lies in the borrow of anAuthority. The borrow has been
	given back before, if aBoolean."
	| own |
	own := self causedBy: anException.
	aBoolean ifTrue: [ anAuthority leases first return ].
	[ own signal ] withRestart: #skip offering: #() do: [ nil ]
]

{ #category : #tests }
ConformanceWithheldCauseTest >> testASettlementAsksForTheCause [
	"The outcome of a child is described with the child's authority: with the cause that it has borrowed, and without one
	whose borrow it has given back. So is the summary of its offer."
	{ false -> 'Error own<KeyNotFound secret'. true -> 'Error own!' } do: [ :row | | region theirs returning failure |
		region := self newRegion.
		theirs := ConformanceWithheldCauseTest secretIn: region.
		returning := row key.
		failure := [ TaskScope run: [ :scope |
			scope
				fork: [ :authority | ConformanceWithheldCauseTest failWith: theirs after: authority returning: returning ]
				under: (BorrowRequest exclusive: (self wholeOf: region)) asCapturePlan.
			scope join ] ]
				on: ScopeFailure
				do: [ :e | e return: e failures first ].
		self assert: row value equals: (ConformanceWithheldCauseTest row: failure).
		self assert: 'Error own!' equals: (ConformanceWithheldCauseTest row: failure lapsedOffer summary) ]
]

{ #category : #tests }
ConformanceWithheldCauseTest >> testAnActorDescribesACauseOfItsOwn [
	"What an actor made in an earlier turn is its own in a later one (§14.1)."
	| reference |
	reference := (Actor spawn: ConformanceKeepingActor with: (ActorSpec named: 'keeping')) reference.
	(reference request: #keep: with: 'secret') value.
	self
		assert: 'Error own<KeyNotFound secret'
		equals: (ConformanceWithheldCauseTest row: (reference request: #fail) awaitOutcome failureDescription)
]

{ #category : #fixtures }
ConformanceWithheldCauseTest class >> failureOf: anObject [
	"A structured failure with anObject in the place of its children's descriptions."
	^ ScopeFailure new instVarNamed: 'failures' put: anObject; yourself
]

{ #category : #tests }
ConformanceWithheldCauseTest >> testTheListOfChildrenIsAskedForToo [
	"The descriptions of the children that a structured failure retains leave a transaction as its causes. The list lies
	in a field that a program can write: one that is lent is left out as a whole, and so is one that is no Array."
	| region list own |
	region := self newRegion.
	list := region allocateDuring: [
		Array with: (FailureDescription of: (Error new messageText: 'of a child'; yourself)) with: 3 ].
	own := ConformanceWithheldCauseTest failureOf: list.
	self
		assert: #('ScopeFailure -!' 'ScopeFailure -!' 'ScopeFailure -!') asArray
		equals: (ConformanceWithheldCauseTest lend: region while: [ ConformanceWithheldCauseTest rowsOutside: own ]).
	(ConformanceWithheldCauseTest rowsOutside: own) do: [ :row |
		self assert: 'ScopeFailure -!<Error of a child' equals: row ].
	{ 'text'. 3. 1 -> 2. OrderedCollection with: 1. ByteArray new: 2. Error } do: [ :each |
		(ConformanceWithheldCauseTest rowsOutside: (ConformanceWithheldCauseTest failureOf: each)) do: [ :row |
			self assert: 'ScopeFailure -!' equals: row ] ].
	(ConformanceWithheldCauseTest rowsOutside: (ConformanceWithheldCauseTest failureOf: nil)) do: [ :row |
		self assert: 'ScopeFailure -' equals: row ]
]
