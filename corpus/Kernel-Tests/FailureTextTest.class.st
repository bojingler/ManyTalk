"What the failure of a structured operation says: how many children failed, the class and the text of the first
one's failure, and where the operation was given an answer plan that chose for this exception, why the plan did
not answer. A future's failure is delivered as it is; its description tells what was offered."
Class {
	#name : #FailureTextTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
FailureTextTest >> textOf: aBlock [
	^ [ aBlock value. 'nothing failed' ] on: StructuredFailure do: [ :e | e return: e messageText ]
]

{ #category : #fixture }
FailureTextTest >> textUnder: aPlan [
	"Of a collection whose second element fails, with #useValue on offer, for a number."
	^ self textOf: [
		#(1 nil 3)
			parallelCollect: [ :each |
				[ each ifNil: [ Error signal: 'no number' ] ]
					withRestart: #useValue
					offering: { #value -> #scalar }
					do: [ :value | value ] ]
			answering: aPlan ]
]

{ #category : #tests }
FailureTextTest >> testTheFirstFailedChildIsNamed [
	self
		assert: 'the parallel collection failed: 1 child failure(s), 0 operation failure(s); in child 2: Error: no number'
		equals: (self textOf: [ #(1 nil 3) parallelCollect: [ :each | each ifNil: [ Error signal: 'no number' ] ] ]).
	self
		assert: 'the task scope failed: 2 child failure(s), 0 operation failure(s); the first, in child 1: Error: no ink'
		equals: (self textOf: [
			TaskScope run: [ :scope | | started |
				started := SharedStorage size: 1 initial: false.
				scope fork: [
					[ started at: 1 ] whileFalse: [ Processor yield ].
					Error signal: 'no ink' ].
				scope fork: [
					[
						started at: 1 put: true.
						SystemClock sleepMillis: 60000 ] ensure: [ Error signal: 'no pen' ] ] ] ]).
	self
		assert: 'the task scope failed: 1 child failure(s), 0 operation failure(s); in child 1: ZeroDivide'
		equals: (self textOf: [ TaskScope run: [ :scope | scope fork: [ 1 / 0 ] ] ])
]

{ #category : #tests }
FailureTextTest >> testTheFailureOfTheBodyIsNamed [
	self assert: 'the task scope failed: Error: the body' equals: (self textOf: [ TaskScope run: [ :scope | Error signal: 'the body' ] ])
]

{ #category : #tests }
FailureTextTest >> testALongTextIsCut [
	| text |
	text := self textOf: [ #(1) parallelDo: [ :each | Error signal: (String new: 1000 withAll: $x) ] ].
	self assert: (text endsWith: 'xxx…').
	self assert: text size < 400
]

{ #category : #tests }
FailureTextTest >> testAPlanThatDoesNotFitSaysWhy [
	| before |
	before := 'the parallel collection failed: 1 child failure(s), 0 operation failure(s); in child 2: Error: no number'.
	{ (AnswerPlan on: Error choose: #value with: { 0 }) -> '; the answer plan chooses #value, and offered was #useValue'.
	(AnswerPlan on: Error choose: #useValue with: { 0. 1 }) -> '; the answer plan chooses #useValue with 2 argument(s), and it takes 1'.
	(AnswerPlan on: Error choose: #useValue with: { 'pen' }) -> '; the answer plan chooses #useValue, and its argument 1 is not of the declared kind #scalar'.
	(AnswerPlan on: ZeroDivide choose: #useValue with: { 0 }) -> '' }
		do: [ :each | self assert: before , each value equals: (self textUnder: each key) ].
	self assert: 'nothing failed' equals: (self textUnder: (AnswerPlan on: Error choose: #value with: { 0 }) , (AnswerPlan on: Error choose: #useValue with: { 0 }))
]

{ #category : #tests }
FailureTextTest >> testAPlanWithNothingToChooseOrUsedUpSaysSo [
	self
		assert: 'the parallel collection failed: 1 child failure(s), 0 operation failure(s); in child 1: Error: no; the answer plan chooses #skip, and nothing was offered'
		equals: (self textOf: [
			#(1)
				parallelCollect: [ :each | [ Error signal: 'no' ] withRestart: #skip do: [ nil ] ]
				answering: (AnswerPlan on: Error choose: #skip with: #()) ]).
	self
		assert: 'the parallel collection failed: 1 child failure(s), 0 operation failure(s); in child 1: ZeroDivide; the answer plan''s #resume had served as often as it may'
		equals: (self textOf: [
			#(0) parallelCollect: [ :each | 5 / each + (6 / each) ] answering: (AnswerPlan on: ZeroDivide choose: #resume with: { 0 }) ])
]

{ #category : #tests }
FailureTextTest >> testADescriptionTellsWhatWasOffered [
	"Not the #resume of a ZeroDivide, which is always there."
	| described |
	described := ([ [ Error signal: 'no' ] withRestart: #useValue offering: { #value -> #scalar } do: [ :value | value ] ]
		futureAnswering: (AnswerPlan on: Error choose: #value with: { 0 })) awaitOutcome failureDescription.
	self assert: 'a FailureDescription(typed #Error: no; offered: #useValue value #scalar)' equals: described printString.
	self assert: 'a FailureDescription(typed #ZeroDivide)' equals: [ 1 / 0 ] future awaitOutcome failureDescription printString
]
