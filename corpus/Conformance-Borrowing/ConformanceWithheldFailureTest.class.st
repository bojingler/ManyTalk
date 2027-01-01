"What is said of a failure whose exception the execution may no longer read (spec §19.11.5: 'Access is judged when the
failure is described'). An execution's own exceptions never lie in a region that can be lent (§4.14.5). So a settled
child leaves one in an explicitly created region (§4.17.1), and the owner lends it to a second child, which signals it.
When a cleanup block of that child returns the borrow, the child fails all the same, and its outcome says so: the class,
and that everything else is missing.

A row is what a description says, as in ConformanceWithheldCauseTest, with ! where it is truncated."
Class {
	#name : #ConformanceWithheldFailureTest,
	#superclass : #ConformanceBorrowCase,
	#category : 'Conformance-Borrowing'
}

{ #category : #fixtures }
ConformanceWithheldFailureTest class >> exceptionOf: aClass [
	"An exception of aClass with a text and a cause; for ScopeFailure, that of a scope whose child has failed."
	aClass == ScopeFailure ifTrue: [
		^ [ TaskScope run: [ :scope | scope fork: [ Error signal: 'of a child' ]. scope join ] ]
			on: ScopeFailure
			do: [ :e | e return: e ] ].
	^ aClass new messageText: 'secret'; cause: (KeyNotFound new messageText: 'its cause'; yourself); yourself
]

{ #category : #fixtures }
ConformanceWithheldFailureTest class >> leftIn: aRegion of: aClass [
	"An exception of aClass that a child makes and leaves in aRegion."
	^ (aRegion allocateDuring: [ #(1) parallelCollect: [ :each | self exceptionOf: aClass ] ]) first
]

{ #category : #fixtures }
ConformanceWithheldFailureTest class >> signal: anException under: anAuthority returning: aBoolean [
	"Fail with anException, with a restart on offer. A cleanup block returns the borrow of anAuthority, if aBoolean."
	[ [ anException signal ] withRestart: #skip offering: #() do: [ nil ] ]
		ensure: [ aBoolean ifTrue: [ anAuthority leases first return ] ]
]

{ #category : #fixtures }
ConformanceWithheldFailureTest class >> row: aDescription [
	^ ConformanceWithheldCauseTest row: aDescription
]

{ #category : #fixtures }
ConformanceWithheldFailureTest >> failureOfAChildUnder: aPlan doing: aBlock [
	"The description of the failure of a scope's child, which evaluates aBlock with its authority. The owner declines what
	the child offers."
	^ [ TaskScope run: [ :scope |
		scope fork: aBlock under: aPlan.
		[ scope join ] on: RestartOffered do: [ :offer | offer decline ] ].
		nil ]
			on: ScopeFailure
			do: [ :e |
				self assert: 1 equals: e failures size.
				e return: e failures first ]
]

{ #category : #fixtures }
ConformanceWithheldFailureTest >> borrowOf: aRegion [
	^ (BorrowRequest exclusive: (self wholeOf: aRegion)) asCapturePlan
]

{ #category : #tests }
ConformanceWithheldFailureTest >> testAnExceptionInStorageThatACleanupReturns [
	<conforms: 'F-34.3-865'>
	"§19.11.5: 'the failure remains established. Its description is a descriptive delivery that contains the protected type
	tag [...] and no text, payload, or cause of the exception. It is explicitly marked as incomplete (§19.11.7). A lapsed
	offer that the signal made before keeps its failure summary.' Where the borrow is not returned, the child describes
	the exception before its leases go back."
	#(true false) do: [ :returning | | region theirs failure summary |
		region := self newRegion.
		theirs := ConformanceWithheldFailureTest leftIn: region of: ConformanceToldFailure.
		failure := self
			failureOfAChildUnder: (self borrowOf: region) , CapturePlan supervised
			doing: [ :authority | ConformanceWithheldFailureTest signal: theirs under: authority returning: returning ].
		self assert: #ConformanceToldFailure equals: failure className.
		self assert: #Told equals: failure tag.
		self deny: failure schema isNil.
		returning
			ifTrue: [
				self assert: #descriptive equals: failure delivery.
				self assert: 'ConformanceToldFailure -!' equals: (ConformanceWithheldFailureTest row: failure).
				self assert: #absent equals: (failure fieldAt: #messageText ifAbsent: [ #absent ]).
				self assert: failure isOmitted ]
			ifFalse: [
				self assert: #typed equals: failure delivery.
				self
					assert: 'ConformanceToldFailure secret<KeyNotFound its cause'
					equals: (ConformanceWithheldFailureTest row: failure).
				self assert: 'secret' equals: (failure fieldAt: #messageText ifAbsent: [ #absent ]).
				self deny: failure isOmitted ].
		self assert: #declined equals: failure lapsedOffer disposition.
		summary := failure lapsedOffer summary.
		self assert: 'secret' equals: summary messageText.
		self assert: 'secret' equals: (summary fieldAt: #messageText ifAbsent: [ #absent ]).
		self assert: ConformanceToldFailure equals: summary exceptionClass ]
]

{ #category : #tests }
ConformanceWithheldFailureTest >> testACauseInStorageThatACleanupReturns [
	<conforms: 'F-34.3-866'>
	"§19.11.5: 'Where only a part that the exception refers to can no longer be read, that part alone is treated as
	unsupported (§19.11.6).' The delivery stays typed, and the description says that the causes were cut."
	#(true false) do: [ :returning | | region theirs failure again |
		region := self newRegion.
		theirs := ConformanceWithheldCauseTest secretIn: region.
		failure := self
			failureOfAChildUnder: (self borrowOf: region)
			doing: [ :authority |
				ConformanceWithheldFailureTest
					signal: (ConformanceToldFailure text: 'own' cause: theirs)
					under: authority
					returning: returning ].
		self assert: #typed equals: failure delivery.
		self deny: failure isOmitted.
		self
			assert: (returning ifTrue: [ 'ConformanceToldFailure own!' ] ifFalse: [ 'ConformanceToldFailure own<KeyNotFound secret' ])
			equals: (ConformanceWithheldFailureTest row: failure).
		again := failure reconstruct.
		self assert: ConformanceToldFailure equals: again class.
		self assert: 'own' equals: again messageText ]
]

{ #category : #tests }
ConformanceWithheldFailureTest >> testATextThatIsNone [
	"A program can put any object where the text belongs. Nothing is said of one that is no text. Where it may not be read
	either, the description says that something is missing."
	#(true false) do: [ :returning | | region slots failure |
		region := self newRegion.
		slots := self arrayOf: 1 in: region.
		failure := self
			failureOfAChildUnder: (self borrowOf: region)
			doing: [ :authority |
				ConformanceWithheldFailureTest
					signal: (ScopeFailure new messageText: slots; yourself)
					under: authority
					returning: returning ].
		self
			assert: { 'ScopeFailure -'. returning }
			equals: { ConformanceWithheldFailureTest row: failure. failure isOmitted } ]
]

{ #category : #tests }
ConformanceWithheldFailureTest >> testTheFailureOfAScope [
	"§19.11.5: 'otherwise the safe type name (§19.8)', since the class has no schema. The exception retains descriptions of
	the scope's children, which are told beside its causes. Nobody asks for them where it may not be read."
	#(true false) with: #('ScopeFailure -!' 'ScopeFailure the task scope failed: 1 child failure(s), 0 operation failure(s); in child 1: Error: of a child<Error of a child') do: [ :returning :row | | region theirs failure |
		region := self newRegion.
		theirs := ConformanceWithheldFailureTest leftIn: region of: ScopeFailure.
		failure := self
			failureOfAChildUnder: (self borrowOf: region)
			doing: [ :authority | ConformanceWithheldFailureTest signal: theirs under: authority returning: returning ].
		self assert: row equals: (ConformanceWithheldFailureTest row: failure).
		self assert: nil equals: failure schema.
		self assert: #ScopeFailure equals: failure tag.
		self assert: returning equals: failure isOmitted ]
]

{ #category : #tests }
ConformanceWithheldFailureTest >> testTheCallbackOfACollection [
	"The same for a callback of a parallel collection, which borrows by the collection's plan."
	#(true false) with: #('ConformanceToldFailure -!' 'ConformanceToldFailure secret<KeyNotFound its cause') do: [ :returning :row |
		| region theirs failure |
		region := self newRegion.
		theirs := ConformanceWithheldFailureTest leftIn: region of: ConformanceToldFailure.
		failure := [
			#(1)
				parallelCollect: [ :each :authority |
					ConformanceWithheldFailureTest signal: theirs under: authority returning: returning ]
				under: (self borrowOf: region).
			nil ]
				on: CollectionFailure
				do: [ :e | e return: e failures first ].
		self assert: row equals: (ConformanceWithheldFailureTest row: failure).
		self assert: 'secret' equals: failure lapsedOffer summary messageText ]
]

{ #category : #fixtures }
ConformanceWithheldFailureTest class >> signal: anException changedAfterwardsTo: aString [
	[ [ anException signal ] withRestart: #skip offering: #() do: [ nil ] ] ensure: [ anException messageText: aString ]
]

{ #category : #tests }
ConformanceWithheldFailureTest >> testAnOfferIsDescribedWhereItIsMade [
	"§19.12.11: a lapsed offer 'lists recoveries that existed at a signal point'. Its summary says what the exception was
	there, also where nobody is asked, and not what a cleanup block has made of it since. The description of the failure
	says that. In a scope's body the exception itself keeps the offer (§10.8)."
	| own told |
	{ #() asCapturePlan. CapturePlan supervised } with: #(#unanswered #declined) do: [ :plan :disposition | | failure |
		failure := self failureOfAChildUnder: plan doing: [ :authority |
			ConformanceWithheldFailureTest
				signal: (Error new messageText: 'as signaled'; yourself)
				changedAfterwardsTo: 'as it ended' ].
		self assert: 'as it ended' equals: failure messageText.
		self assert: disposition equals: failure lapsedOffer disposition.
		self assert: 'as signaled' equals: failure lapsedOffer summary messageText ].
	own := Error new messageText: 'as signaled'; yourself.
	told := [ TaskScope run: [ :scope | ConformanceWithheldFailureTest signal: own changedAfterwardsTo: 'as it ended' ] ]
		on: ScopeFailure
		do: [ :e | e return: e cause ].
	self assert: own == told.
	self assert: 'as it ended' equals: told messageText.
	self assert: #unanswered equals: told lapsedOffer disposition.
	self assert: 'as signaled' equals: told lapsedOffer summary messageText
]

{ #category : #fixtures }
ConformanceWithheldFailureTest class >> grownUnder: anAuthority [
	"An exception that a child of a child leaves in the domain of the allocation lease that the latter holds."
	^ ((anAuthority allocationNamed: #growth) allocateDuring: [
		#(1) parallelCollect: [ :each | KeyNotFound new messageText: 'grown'; yourself ] ]) first
]

{ #category : #tests }
ConformanceWithheldFailureTest >> testWhatEndsWithTheScopeIsStillTold [
	"No lease is returned in a transaction before its boundary (§4.16.1). What a child in it has left is its own by then,
	and a grant that ends with a scope ends when the failure that leaves it has been described: a borrow, and an allocation
	lease, inside a transaction and outside."
	| region |
	region := self newRegion.
	self
		assert: 'KeyNotFound of a child'
		equals: (ConformanceWithheldFailureTest leaving: [
			Transaction atomic: [
				(#(1) parallelCollect: [ :each | KeyNotFound new messageText: 'of a child'; yourself ]) first signal ] ]).
	self
		assert: 'CollectionFailure the parallel collection failed: 1 child failure(s), 0 operation failure(s); in child 1: KeyNotFound: grown<KeyNotFound grown'
		equals: (ConformanceWithheldFailureTest leaving: [
			Transaction atomic: [
				#(1)
					parallelCollect: [ :each :authority | (ConformanceWithheldFailureTest grownUnder: authority) signal ]
					under: (AllocationRequest into: region named: #growth) ] ]).
	self
		assert: 'KeyNotFound grown'
		equals: (ConformanceWithheldFailureTest leaving: [
			TaskScope run: [ :scope |
				scope
					fork: [ :authority | (ConformanceWithheldFailureTest grownUnder: authority) signal ]
					under: (AllocationRequest into: region named: #growth).
				scope join ] ])
]

{ #category : #fixtures }
ConformanceWithheldFailureTest class >> leaving: aBlock [
	"What is told of the failure that leaves aBlock: the first of its children, or the exception itself."
	^ [ aBlock value. 'nothing' ]
		on: Error
		do: [ :e | e return: ((e isKindOf: TransactionFailure)
			ifTrue: [ self row: e description ]
			ifFalse: [ (e isKindOf: StructuredFailure)
				ifTrue: [ self row: e failures first ]
				ifFalse: [ e class name asString , ' ' , e messageText ] ]) ]
]

{ #category : #fixtures }
ConformanceWithheldFailureTest class >> failScopeWith: anException under: anAuthority returning: aSymbol [
	"The failure of a scope whose body signals anException. The borrow of anAuthority is returned by a cleanup block of the
	body, #inside; after the scope has ended, #after; or not at all, #kept."
	| failure |
	failure := [ TaskScope run: [ :scope |
		self signal: anException under: anAuthority returning: aSymbol == #inside ] ]
			on: ScopeFailure
			do: [ :e | e return: e ].
	aSymbol == #after ifTrue: [ anAuthority leases first return ].
	^ failure
]

{ #category : #fixtures }
ConformanceWithheldFailureTest class >> tell: aFailure [
	"What the process that has aFailure can say of its body: may it read the exception, what is its description, what was
	on offer, and what do its causes say where it is described itself."
	| body again |
	body := aFailure bodyFailure.
	again := FailureDescription of: aFailure.
	^ {
		ConformanceBorrowCase faultOf: [ aFailure cause messageText ].
		self row: body.
		body lapsedOffer summary messageText.
		(body lapsedOffer planChoosing: #skip) isNil.
		self row: again.
		again causes first lapsedOffer summary messageText } asReadOnlyCopy
]

{ #category : #tests }
ConformanceWithheldFailureTest >> testTheFailureOfAScopesBody [
	"§10.8: 'The scope failure contains the failure of the body, with its lapsed offer where it made one (§19.12.11).' The
	exception is its cause, and once the borrow is returned nobody may read it. What was described at the scope's exit
	stays: the class alone where it could not be read by then."
	{ #inside -> { #OwnershipError. 'ConformanceToldFailure -!'. 'secret'. false.
			'ScopeFailure the task scope failed: ConformanceToldFailure<ConformanceToldFailure -!'. 'secret' }.
		#after -> { #OwnershipError. 'ConformanceToldFailure secret<KeyNotFound its cause'. 'secret'. false.
			'ScopeFailure the task scope failed: ConformanceToldFailure: secret<ConformanceToldFailure secret'. 'secret' }.
		#kept -> { #ok. 'ConformanceToldFailure secret<KeyNotFound its cause'. 'secret'. false.
			'ScopeFailure the task scope failed: ConformanceToldFailure: secret<ConformanceToldFailure secret<KeyNotFound its cause'.
			'secret' } } do: [ :row | | region theirs way |
				region := self newRegion.
				theirs := ConformanceWithheldFailureTest leftIn: region of: ConformanceToldFailure.
				way := row key.
				self
					assert: row value
					equals: (TaskScope run: [ :scope |
						(scope
							fork: [ :authority |
								ConformanceWithheldFailureTest tell: (ConformanceWithheldFailureTest
									failScopeWith: theirs
									under: authority
									returning: way) ]
							under: (self borrowOf: region)) value ]) asArray ]
]

{ #category : #tests }
ConformanceWithheldFailureTest >> testTheFailureOfAScopesBodyWithoutAnOffer [
	"An exception in borrowed storage is described at the scope's exit, also where nothing was on offer: nobody can do it
	when the borrow is gone."
	| region theirs |
	region := self newRegion.
	theirs := ConformanceWithheldFailureTest leftIn: region of: ConformanceToldFailure.
	self
		assert: #('ConformanceToldFailure secret<KeyNotFound its cause' true false #OwnershipError) asArray
		equals: (TaskScope run: [ :scope |
			(scope
				fork: [ :authority | | failure |
					failure := [ TaskScope run: [ :inner | theirs signal ] ] on: ScopeFailure do: [ :e | e return: e ].
					authority leases first return.
					{ ConformanceWithheldFailureTest row: failure bodyFailure. failure bodyFailure lapsedOffer isNil.
						failure isBodyFailureOmitted. ConformanceBorrowCase faultOf: [ failure cause lapsedOffer ] } asReadOnlyCopy ]
				under: (self borrowOf: region)) value ]) asArray
]

{ #category : #tests }
ConformanceWithheldFailureTest >> testTheFailureOfAScopesBodyLeavesTheProcess [
	"The same where the child ends with the scope failure, and where that leaves a transaction first."
	{ #inside -> 'ConformanceToldFailure -!'. #after -> 'ConformanceToldFailure secret'.
		#kept -> 'ConformanceToldFailure secret' } do: [ :row |
			#(false true) do: [ :transactional | | region theirs way failure body |
				region := self newRegion.
				theirs := ConformanceWithheldFailureTest leftIn: region of: ConformanceToldFailure.
				way := row key.
				failure := self
					failureOfAChildUnder: (self borrowOf: region)
					doing: [ :authority | | own |
						own := ConformanceWithheldFailureTest failScopeWith: theirs under: authority returning: way.
						transactional ifTrue: [ Transaction atomic: [ own signal ] ] ifFalse: [ own signal ] ].
				body := (transactional ifTrue: [ failure fieldAt: #description ifAbsent: [ nil ] ] ifFalse: [ failure ]) causes first.
				self assert: row value equals: (ConformanceWithheldFailureTest say: body).
				self assert: 'secret' equals: body lapsedOffer summary messageText ] ]
]

{ #category : #fixtures }
ConformanceWithheldFailureTest class >> say: aDescription [
	"A row without the causes."
	^ aDescription className asString , ' ' , (aDescription messageText ifNil: [ '-' ])
		, (aDescription isTruncated ifTrue: [ '!' ] ifFalse: [ '' ])
]
