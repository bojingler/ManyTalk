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
	nothing failed. In a future 22, since the offer is described where it is made, with a description of the
	failure that is its own: 15 #omitted for the two; six #minimal for the description that is delivered;
	#described. In a reconstruction two: #minimal, #described."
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
	scope failure arrives with the failure itself, and that says that an offer was omitted. When the offer is made, the
	scope failure describes the failure once more (testADescriptionThatAScopeFailureCannotHave), and a shortage there
	takes nothing from the cause."
	| answers omitted |
	answers := self failIn: #scope offering: #use at: #duringFailureEncoding class: #reporting operation: #failureEncode.
	self assert: (answers size > 10) description: answers printString.
	omitted := answers count: [ :each | each == #omitted ].
	self assert: omitted > 10 description: answers printString.
	self
		assert: ((answers copyFrom: 1 to: omitted) allSatisfy: [ :each | each == #omitted ])
		description: answers printString.
	self
		assert: ((answers copyFrom: omitted + 1 to: answers size) allSatisfy: [ :each | each == #described ])
		description: answers printString
]

{ #category : #fixtures }
ConformanceOfferExhaustionTest >> failureOfAScope [
	"The failure of a scope whose body offers #use."
	^ [ TaskScope run: [ :scope |
		[ Error signal: 'no memory' ]
			withRestart: #use offering: { #given -> #scalar } report: 'Use another' do: [ :given | given ] ] ]
				on: ScopeFailure
				do: [ :e | e return: e ]
]

{ #category : #fixtures }
ConformanceOfferExhaustionTest >> toldByTheBodyOf: aFailure [
	"#described where the entry of the body has the offer, #omitted where it says that one is missing, #lost where the scope
	failure says that the entry is missing; #silent where nothing says so."
	self assert: 'no memory' equals: aFailure cause messageText.
	aFailure isBodyFailureOmitted ifTrue: [ ^ #lost ].
	aFailure bodyFailure lapsedOffer notNil ifTrue: [ ^ #described ].
	^ aFailure bodyFailure isOfferOmitted ifTrue: [ #omitted ] ifFalse: [ #silent ]
]

{ #category : #tests }
ConformanceOfferExhaustionTest >> testADescriptionThatAScopeFailureCannotHave [
	"§10.8, §27.6.4: the scope failure contains the failure of its body as a description too. Whichever allocation of the
	report fails, the scope failure arrives and says what is missing. The minimal failure that was allocated with the scope
	and stands in for one that cannot be built has the description as well (testTheMinimalScopeFailureDescribesItsBody)."
	| var nth var fired told |
	told := OrderedCollection new.
	nth := 0.
	fired := true.
	[ fired == true ] whileTrue: [ | var failure |
		nth := nth + 1.
		failure := nil.
		fired := RuntimeFaultInjection
			failAt: #duringFailureEncoding
			class: #reporting
			operation: #failureEncode
			nth: nth
			during: [ failure := self failureOfAScope ].
		fired == #notAvailable ifTrue: [ self skip: 'needs feature fault-injection' ].
		told add: (self toldByTheBodyOf: failure) ].
	self assert: #described equals: told last.
	self assert: (told includes: #omitted) description: told printString.
	self assert: (told includes: #lost) description: told printString.
	self deny: (told includes: #silent) description: told printString
]

{ #category : #tests }
ConformanceOfferExhaustionTest >> testADescriptionOfTheBodyThatCannotBeMadeWhenAskedFor [
	"§27.6.4: the body has offered nothing, so its failure is described when bodyFailure is asked for. Where memory is too
	short the answer is nil, never the record that stands for a description."
	| var nth var fired failure told |
	failure := [ TaskScope run: [ :scope | Error signal: 'no memory' ] ] on: ScopeFailure do: [ :e | e return: e ].
	told := OrderedCollection new.
	nth := 0.
	fired := true.
	[ fired == true ] whileTrue: [ | var body |
		nth := nth + 1.
		body := nil.
		fired := RuntimeFaultInjection
			failAt: #duringFailureEncoding
			class: #reporting
			operation: #failureEncode
			nth: nth
			during: [ body := failure bodyFailure ].
		fired == #notAvailable ifTrue: [ self skip: 'needs feature fault-injection' ].
		told add: body ].
	self assert: told size > 1.
	self assert: 'no memory' equals: told last messageText.
	told do: [ :body | self assert: (body isNil or: [ body isKindOf: FailureDescription ]) ].
	self assert: told first isNil.
	self assert: 'no memory' equals: failure bodyFailure messageText
]

{ #category : #tests }
ConformanceOfferExhaustionTest >> testTheMinimalScopeFailureDescribesItsBody [
	"§27.6.10, row 7: the failure that was allocated with the scope is delivered, and has what was described before."
	| var failure fired |
	failure := nil.
	fired := RuntimeFaultInjection
		failAt: #duringAggregateConstruction
		class: #reporting
		operation: #aggregateBuild
		nth: 1
		during: [ failure := self failureOfAScope ].
	fired == #notAvailable ifTrue: [ self skip: 'needs feature fault-injection' ].
	self assert: fired.
	self assert: failure isTruncated.
	self assert: #described equals: (self toldByTheBodyOf: failure)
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
