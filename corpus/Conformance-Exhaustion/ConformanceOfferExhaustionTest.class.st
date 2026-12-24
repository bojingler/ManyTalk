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
	"The exception that a handler outside receives."
	way == #child ifTrue: [ ^ Transaction atomic: [
		[ Transaction atomicNested: aBlock ] on: Error do: [ :e | e return: e ] ] ].
	^ [ way == #future ifTrue: [ aBlock future value ] ifFalse: [ Transaction atomic: aBlock ] ]
		on: Error
		do: [ :e | e return: e ]
]

{ #category : #fixtures }
ConformanceOfferExhaustionTest >> failIn: way offering: name at: pointSymbol class: classSymbol operation: operationSymbol [
	"Fail in way again and again, with another allocation of operationSymbol failing each time, until none
	does. The block offers the restart name: its own #use, or the #resume of its exception. Answer what
	the failures said, in the order of the allocations: #described, #omitted when only the offer is
	missing, #minimal when the whole description is."
	| var fired var nth answers |
	answers := OrderedCollection new.
	fired := true.
	nth := 0.
	[ fired ] whileTrue: [ | var cell var failure offer said |
		nth := nth + 1.
		cell := SharedStorage size: 1 initial: #entry.
		failure := nil.
		fired := RuntimeFaultInjection
			failAt: pointSymbol
			class: classSymbol
			operation: operationSymbol
			nth: nth
			during: [
				failure := self
					run: [
						way == #future ifFalse: [ cell at: 1 put: #tentative ].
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
		self assert: nth -> offer isNil equals: nth -> failure isOfferOmitted.
		said := offer notNil ifTrue: [ #described ] ifFalse: [
			failure messageText = 'no memory' ifTrue: [ #omitted ] ifFalse: [ #minimal ] ].
		said == #described ifTrue: [
			self assert: (offer includes: name).
			self assert: offer summary exceptionClass == failure class ].
		answers add: said ].
	self assert: #described equals: answers last.
	^ answers
]

{ #category : #tests }
ConformanceOfferExhaustionTest >> testAnOfferThatCannotBeDescribedIsNotSilentlyMissing [
	<conforms: 'F-34.3-752'>
	"Whichever allocation fails, the write is rolled back, the handler gets a failure, the next
	transaction commits, and lapsedOffer is nil only where isOfferOmitted is true. The first allocation is
	the record's, without which the failure is complete but for the offer; so it is when the offer's own
	description fails. When the failure cannot be described either, the minimal record says so."
	#(#transaction #child #future) do: [ :way | | answers |
		answers := self failIn: way offering: #use at: #duringFailureEncoding class: #reporting operation: #failureEncode.
		self assert: #omitted equals: answers first.
		self assert: (answers includes: #minimal).
		self assert: (answers count: [ :each | each == #omitted ]) > 3 ].
	#(#transaction #child) do: [ :way |
		self assert: ((self failIn: way offering: #use at: #duringFailureEncoding class: #reporting operation: #failureReconstruct) includes: #minimal) ]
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
