"The exhaustion row of restart offers (F-34.3-752; spec §19.12.15, §27.6.4; ADR-041 H.3): when what a
failing block offers cannot be described, the failure says that an offer is missing, and the rollback or
the settlement completes. The test lets the first, the second and every further allocation of the report
fail in turn: the runtime's record of the restarts, the failure's description, the rows, the summary, the
offer, and the reconstruction. It runs under RuntimeFaultInjection failAt:class:operation:nth:during: and
skips without the cargo feature fault-injection."
Class {
	#name : #ConformanceOfferExhaustionTest,
	#superclass : #TestCase,
	#category : 'Conformance-Exhaustion'
}

{ #category : #fixtures }
ConformanceOfferExhaustionTest >> run: aBlock in: way [
	"The exception that a handler outside receives; for a task scope its cause, which made the offer."
	way == #scope ifTrue: [
		^ [ TaskScope run: [ :scope | aBlock value ] ] on: ScopeFailure do: [ :e | e return: e cause ] ].
	way == #child ifTrue: [ ^ Transaction atomic: [
		[ Transaction atomicNested: aBlock ] on: Error do: [ :e | e return: e ] ] ].
	^ [ way == #future ifTrue: [ aBlock future value ] ifFalse: [ Transaction atomic: aBlock ] ]
		on: Error
		do: [ :e | e return: e ]
]

{ #category : #fixtures }
ConformanceOfferExhaustionTest >> failIn: way offering: name at: pointSymbol class: classSymbol operation: operationSymbol [
	"Fail in way again and again, with another allocation of operationSymbol failing each time, until none
	does. Answer what the failures said, in the order of the allocations."
	| var said var nth answers |
	answers := OrderedCollection new.
	nth := 0.
	[ nth := nth + 1.
	said := self failIn: way offering: name at: pointSymbol class: classSymbol operation: operationSymbol nth: nth.
	answers add: said value.
	said key ] whileTrue.
	self assert: #described equals: answers last.
	^ answers
]

{ #category : #fixtures }
ConformanceOfferExhaustionTest >> failIn: way offering: name at: pointSymbol class: classSymbol operation: operationSymbol nth: anInteger [
	"Fail in way, the allocation with the number anInteger failing. The block offers the restart name: its
	own #use, or the #resume of its exception. Answer whether there was such an allocation, and what the
	failure said: #described, #omitted when only the offer is missing, #minimal when the whole description
	is."
	| cell var failure fired offer said |
	cell := SharedStorage size: 1 initial: #entry.
	failure := nil.
	fired := RuntimeFaultInjection
		failAt: pointSymbol
		class: classSymbol
		operation: operationSymbol
		nth: anInteger
		during: [
			failure := self
				run: [
					(way == #future or: [ way == #scope ]) ifFalse: [ cell at: 1 put: #tentative ].
					name == #resume
						ifTrue: [ ConformanceOfferedCondition signal: 'no memory' ]
						ifFalse: [
							[ Error signal: 'no memory' ]
								withRestart: #use offering: { #given -> #scalar } report: 'Use another' do: [ :given | given ] ] ]
				in: way ].
	fired == #notAvailable ifTrue: [ self skip: 'needs feature fault-injection' ].
	self assert: #entry equals: (cell at: 1).
	self assert: 3 equals: (Transaction atomic: [ 3 ]).
	offer := failure lapsedOffer.
	self assert: anInteger -> offer isNil equals: anInteger -> failure isOfferOmitted.
	said := offer notNil ifTrue: [ #described ] ifFalse: [
		failure messageText = 'no memory' ifTrue: [ #omitted ] ifFalse: [ #minimal ] ].
	said == #described ifTrue: [
		self assert: { name } equals: (offer restarts collect: [ :each | each name ]) asArray.
		self assert: failure class equals: offer summary exceptionClass ].
	^ fired -> said
]

{ #category : #tests }
ConformanceOfferExhaustionTest >> testAnOfferThatCannotBeDescribedIsNotSilentlyMissing [
	<conforms: 'F-34.3-752'>
	"Whichever allocation fails, the write is rolled back, the handler gets a failure, the next
	transaction commits, and lapsedOffer is nil only where isOfferOmitted is true. The first allocation is
	the record's, without which the failure is complete but for the offer; so it is when the offer's own
	description fails. When the failure cannot be described either, the minimal record says so.
	The answers in the order of the allocations, as of 0.10.0. In a transaction and in a child 18:
	#omitted for the record; #minimal at the encoder's entry; four #omitted, two for the declaration,
	which the block made and which is copied out, and two for the rows; three #minimal for the failure's
	description; six #omitted for the summary and the offer; two #minimal for the causes; #described when
	nothing failed. In a future 16, for the declaration is not copied there. In a reconstruction two:
	#minimal, #described."
	#(#transaction #child #future) do: [ :way | | answers |
		answers := self failIn: way offering: #use at: #duringFailureEncoding class: #reporting operation: #failureEncode.
		self assert: #omitted equals: answers first.
		self assert: (answers includes: #minimal) description: way , ': ' , answers printString.
		self assert: (answers count: [ :each | each == #omitted ]) > 3 description: way , ': ' , answers printString ].
	#(#transaction #child) do: [ :way | | answers |
		answers := self failIn: way offering: #use at: #duringFailureEncoding class: #reporting operation: #failureReconstruct.
		self assert: (answers includes: #minimal) description: way , ': ' , answers printString ]
]

{ #category : #tests }
ConformanceOfferExhaustionTest >> testAnOfferThatTheCauseOfAScopeFailureCannotHave [
	"§10.8, §27.6.4: the failure of a scope's body keeps its lapsed offer. Whichever allocation of the report fails, the
	scope failure arrives with the failure itself, and that says that an offer was omitted."
	| answers |
	answers := self failIn: #scope offering: #use at: #duringFailureEncoding class: #reporting operation: #failureEncode.
	self assert: (answers size > 10) description: answers printString.
	self
		assert: (answers allButLast allSatisfy: [ :each | each == #omitted ])
		description: answers printString
]

{ #category : #tests }
ConformanceOfferExhaustionTest >> testAResumeWhoseDeclarationCannotBeMade [
	"§19.12.2: the declaration of #resume, one parameter of the kind that the escape schema names, is made
	when the failure is described. A shortage there omits the offer and nothing else: the declaration is
	two allocations."
	#(#transaction #child #future) do: [ :way |
		self assert: #(#omitted #omitted #described) asArray equals: (self
			failIn: way
			offering: #resume
			at: #beforeCompoundAcceptance
			class: #application
			operation: #restartDeclare) asArray ]
]
