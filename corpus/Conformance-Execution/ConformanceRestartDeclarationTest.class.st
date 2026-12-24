"The row of §34.3 on what a restart declares that may be offered outside its process or transaction
(spec §5.5.2, §19.12.2; ADR-041 D): an unsupported kind of a parameter is refused before the
protected block runs (F-34.3-697). Beside it: the declarations that are supported, what a description
tells of one, and that a handler in the process chooses such a restart as it does a local one. The
offers themselves are not tested here.

establish: evaluates a declaration for a block of as many arguments as it has elements; log then
holds #ran if the protected block did."
Class {
	#name : #ConformanceRestartDeclarationTest,
	#superclass : #TestCase,
	#instVars : [ 'log' ],
	#category : 'Conformance-Execution'
}

{ #category : #fixtures }
ConformanceRestartDeclarationTest >> setUp [
	log := OrderedCollection new
]

{ #category : #fixtures }
ConformanceRestartDeclarationTest >> establish: aDeclaration do: restartBlock [
	"What the restart holds as its declaration, or #refused."
	^ [ [ log add: #ran. Warning signal ] withRestart: #use offering: aDeclaration do: restartBlock ]
		on: Warning, InvalidArgument
		do: [ :e | e return: ((e isKindOf: Warning)
			ifTrue: [ (e restarts at: 2) parameters ]
			ifFalse: [ #refused ]) ]
]

{ #category : #fixtures }
ConformanceRestartDeclarationTest >> establishKind: aKind [
	"The kind that the restart holds for its one parameter, or #refused."
	| declaration |
	declaration := self establish: { #given -> aKind } do: [ :given | given ].
	^ declaration == #refused ifTrue: [ declaration ] ifFalse: [ (declaration at: 1) at: 2 ]
]

{ #category : #fixtures }
ConformanceRestartDeclarationTest >> nested: anInteger [
	"A kind of so many levels."
	| var kind |
	kind := #scalar.
	anInteger timesRepeat: [ kind := { #optional. kind } ].
	^ kind
]

{ #category : #tests }
ConformanceRestartDeclarationTest >> testAnUnsupportedKindIsRefusedBeforeTheBlockRuns [
	<conforms: 'F-34.3-697'>
	"§5.5.2, §19.12.2: InvalidArgument at the establishment, and the protected block has not run. The
	kinds of an escape schema that have no answering direction are among them, and an Array that
	contains itself."
	| endless |
	endless := { #optional. nil }.
	endless at: 2 put: endless.
	{ #number. #Scalar. #survivingReference. #projection. #described.
		'scalar'. nil. 5. Object. [ :x | x ]. #scalar -> #scalar.
		#(). { }. #(scalar). { #optional }. { #optional. #number }. #(optional number).
		{ #optional. #scalar. 3 }. { #scalar. #scalar }.
		{ #boundedSequence. #scalar }. { #boundedSequence. #number. 3 }.
		{ #boundedSequence. #scalar. -1 }. { #boundedSequence. #scalar. 2.0 }.
		{ #boundedSequence. #scalar. nil }. { #boundedSequence. #scalar. { 3 } }.
		{ #boundedSequence. #scalar. 1 bitShift: 80 }.
		{ #boundedSequence. { #optional. #survivingReference }. 3 }.
		self nested: 9. endless }
			doWithIndex: [ :kind :index |
				self assert: index -> #refused equals: index -> (self establishKind: kind) ].
	self assert: log isEmpty.
	"One such parameter among others is enough."
	self assert: #refused equals: (self
		establish: { #first -> #scalar. #second -> #number }
		do: [ :first :second | first ]).
	self assert: log isEmpty.
	self assert: #scalar equals: (self establishKind: #scalar).
	self assert: #(ran) asArray equals: log asArray
]

{ #category : #tests }
ConformanceRestartDeclarationTest >> testTheSupportedKinds [
	"§19.12.2's table. The restart holds a kind as it was written, one made of others as an array
	literal."
	#(scalar immutableText immutableBytes completedValue admissibleReference optional boundedSequence)
		do: [ :kind | self assert: kind equals: (self establishKind: kind) ].
	{ { #optional. #admissibleReference }.
		{ #boundedSequence. #scalar. 10 }. { #boundedSequence. #immutableText. 0 }.
		{ #optional. { #boundedSequence. { #optional. #immutableBytes }. 3 } } }
			with: #(#(optional admissibleReference)
				#(boundedSequence scalar 10) #(boundedSequence immutableText 0)
				#(optional #(boundedSequence #(optional immutableBytes) 3)))
			do: [ :written :held |
				self assert: held equals: (self establishKind: written).
				self assert: held equals: (self establishKind: held) ].
	self deny: (self establishKind: (self nested: 8)) == #refused
]

{ #category : #tests }
ConformanceRestartDeclarationTest >> testWhatIsNoDeclarationIsRefused [
	"§5.5.2: a declaration is an Array of Associations with the names of the parameters, Symbols each
	of its own, and as many as the block has arguments."
	| one |
	one := [ :given | given ].
	{ nil. #scalar. #given -> #scalar. { #scalar }. #(given). { #(given scalar) }. #(#(given scalar)).
		{ 'given' -> #scalar }. { nil -> #scalar }. #(). { #a -> #scalar. #b -> #scalar }.
		OrderedCollection with: #given -> #scalar }
			doWithIndex: [ :declaration :index |
				self assert: index -> #refused equals: index -> (self establish: declaration do: one) ].
	self assert: #refused equals: (self establish: { #given -> #scalar } do: [ 1 ]).
	self assert: #refused equals: (self
		establish: { #same -> #scalar. #same -> #immutableText }
		do: [ :a :b | a ]).
	self should: [ [ log add: #ran ] withRestart: 'use' offering: #() do: [ 1 ] ] raise: InvalidArgument.
	self should: [ [ log add: #ran ] withRestart: #use offering: #() do: 1 ] raise: InvalidArgument.
	self should: [ [ log add: #ran ] withRestart: #use offering: #() report: 5 do: [ 1 ] ] raise: InvalidArgument.
	self assert: log isEmpty
]

{ #category : #tests }
ConformanceRestartDeclarationTest >> testADescriptionTellsWhatIsDeclared [
	"§5.5.3: the parameters in the order of the block's arguments, and that the restart is offerable.
	The restart holds a copy, a completed value: a store into the Array changes nothing."
	| kind declaration descriptions offerable |
	kind := { #optional. #scalar }.
	declaration := { #count -> kind. #text -> #immutableText }.
	descriptions := [ [ [
			kind at: 2 put: #immutableBytes.
			declaration at: 2 put: nil.
			Error signal ]
				withRestart: #replace offering: declaration report: 'use these' do: [ :count :text | text ] ]
				withRestart: #skip offering: #() do: [ nil ] ]
		on: Error do: [ :e | e return: e restarts ].
	offerable := descriptions at: 1.
	self assert: #replace equals: offerable name.
	self assert: 'use these' equals: offerable reportText.
	self assert: 2 equals: offerable parameterCount.
	self assert: offerable isOfferable.
	self deny: offerable isStandard.
	self assert: offerable parameters == #(#(count #(optional scalar)) #(text immutableText)).
	self assert: offerable isCompleted.
	self assert: (descriptions at: 2) isOfferable.
	self assert: (descriptions at: 2) parameters == #().
	self assert: (descriptions at: 2) reportText isNil
]

{ #category : #tests }
ConformanceRestartDeclarationTest >> testAHandlerChoosesAnOfferableRestartAsALocalOne [
	"§5.5.2, §5.5.4: whether a restart is declared plays no part in the choice by name, and a handler's
	arguments are compared with the block's arity alone; the kinds are for answers from outside."
	| mutable choose |
	mutable := OrderedCollection with: 3.
	choose := [ :aBlock | aBlock on: Error do: [ :e | e invokeRestart: #use with: mutable ] ].
	self assert: (choose value: [
		[ Error signal ] withRestart: #use offering: { #given -> #scalar } do: [ :given | given ] ]) == mutable.
	self assert: #inner equals: (choose value: [
		[ [ Error signal ] withRestart: #use do: [ :given | #inner ] ]
			withRestart: #use offering: { #given -> #scalar } do: [ :given | #outer ] ]).
	self assert: #inner equals: (choose value: [
		[ [ Error signal ] withRestart: #use offering: { #given -> #scalar } do: [ :given | #inner ] ]
			withRestart: #use do: [ :given | #outer ] ])
]

{ #category : #tests }
ConformanceRestartDeclarationTest >> testADeclarationInATransaction [
	"The Array is read as the transaction sees it, and the restart of a transaction describes itself as
	any other. What leaves with the transaction's value is the literal."
	| declaration var parameters |
	declaration := { #given -> #scalar }.
	parameters := Transaction atomic: [
		declaration at: 1 put: #given -> { #optional. #scalar }.
		self establish: declaration do: [ :given | given ] ].
	self assert: parameters == #(#(given #(optional scalar))).
	parameters := Transaction atomic: [
		Transaction atomicNested: [ self establish: declaration do: [ :given | given ] ] ].
	self assert: parameters == #(#(given #(optional scalar)))
]
