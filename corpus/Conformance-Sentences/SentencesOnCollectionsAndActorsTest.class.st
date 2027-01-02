"Sentences of the specification on parallel collections and actors (§11 to §15) that no row of the conformance matrix asks for; see SentenceTest."
Class {
	#name : #SentencesOnCollectionsAndActorsTest,
	#superclass : #SentenceTest,
	#category : 'Conformance-Sentences'
}

{ #category : #tests }
SentencesOnCollectionsAndActorsTest >> testParallelCollections [
	"§11, §12."
	self
		sentence: '§11.5 a return out of a callback is its failure'
		program: [
			[
				SentenceThing run: [ #(1) parallelCollect: [ :i | SentenceThing returner value ] ] ] on: CollectionFailure do: [ :e | e return: (e failures first className) ] ]
		answers: '#CannotReturn'.
	self
		sentence: '§11.6 failures stand in the order of the positions'
		program: [
			| n |
			n := SharedStorage size: 2 initial: 0.
			"Both are in their cleanup before one fails, which a cancellation doesn't interrupt, and the fourth fails first."
			[
				#(1 2 3 4) parallelCollect: [ :i |
					[ i ] ensure: [
						i = 2 ifTrue: [
							n at: 1 put: 1. [ (n at: 2) = 1 ] whileFalse: [ Processor yield ].
							Error signal: 'second' ].
						i = 4 ifTrue: [
							[ (n at: 1) = 1 ] whileFalse: [ Processor yield ].
							[ Error signal: 'fourth' ] ensure: [ n at: 2 put: 1 ] ] ] ] ] on: CollectionFailure do: [ :e |
				e return: { (e failures collect: [ :f | f messageText ]) asArray. e isResumable } ] ]
		answers: '#(#(''second'' ''fourth'') false)'.
	self
		sentence: '§11.9.9 the place of the result is checked for an empty input too'
		program: [
			{
				SentenceTest errorOf: [ SharedRegion create allocateDuring: [ #() parallelCollectTransfer: [ :i | i ] ] ].
				SentenceTest errorOf: [ | r |
					r := OwnedRegion create. TransferUnit define: r.
					r allocateDuring: [ #() parallelCollectTransfer: [ :i | i ] ] ] } ]
		answers: '#(#BoundaryViolation #RegionSealed)'.
	self
		sentence: '§12.6 an intermediate result that may not cross'
		program: [
			[
				#(1 2 3) parallelReduceFixed: [ :a :b | SentenceThing with: 1 ] initial: 0 ] on: Error do: [ :e | e return: { e class name. e failures first className } ] ]
		answers: '#(#ReductionFailure #BoundaryViolation)'
]

{ #category : #tests }
SentencesOnCollectionsAndActorsTest >> testActors [
	"§13 to §15."
	self
		sentence: '§13.2 each turn is a process of its own'
		program: [
			| r a b |
			r := (Actor createWith: [ :l | SentenceActor new setLog: l; yourself ] asSafeCallable arguments: { 0 }) reference.
			a := (r request: #process) value. b := (r request: #process) value.
			{ a == b. (r request: #local) value. (r request: #local) value } ]
		answers: '#(false 1 1)'.
	self
		sentence: '§13.3 a turn has none of its sender''s bindings'
		program: [
			| r |
			r := (Actor createWith: [ :l | SentenceActor new setLog: l; yourself ] asSafeCallable arguments: { 0 }) reference.
			SentenceBindings dyn: 8 during: [ (r request: #dyn) value ] ]
		answers: '0'.
	self
		sentence: '§13.3 and none of its restarts'
		program: [
			| r |
			r := (Actor createWith: [ :l | SentenceActor new setLog: l; yourself ] asSafeCallable arguments: { 0 }) reference.
			[ (r request: #restartNames) value ] withRestart: #a do: [ 1 ] ]
		answers: '0'.
	self
		sentence: '§14.3 a turn''s child doesn''t get the actor''s state'
		program: [
			((Actor createWith: [ :l | SentenceActor new setLog: l; yourself ] asSafeCallable arguments: { 0 }) reference request: #futureOfMe) value ]
		answers: '#refused'.
	self
		sentence: '§14 a turn has regions of its own'
		program: [
			((Actor createWith: [ :l | SentenceActor new setLog: l; yourself ] asSafeCallable arguments: { 0 }) reference request: #region) value ]
		answers: '#OwnedRegion'.
	self
		sentence: '§15.4 what a failed turn did stays, and the actor goes on'
		program: [
			| r a |
			r := (Actor createWith: [ :l | SentenceActor new setLog: l; yourself ] asSafeCallable arguments: { 0 }) reference.
			a := [ (r request: #addAndFail: with: 5) value ] on: Error do: [ :e | e return: e messageText ].
			{ a. (r request: #add: with: 1) value. r isAccepting } ]
		answers: '#(''turn'' 6 true)'.
	self
		sentence: '§15.7 a terminated actor: the turn is cancelled, its cleanup runs, what waits fails'
		program: [
			| c r go a b |
			go := SharedStorage size: 2 initial: 0.
			c := Actor createWith: [ :l | SentenceActor new setLog: l; yourself ] asSafeCallable arguments: { 0 }.
			r := c reference. a := r request: #spin: with: go. b := r request: #add: with: 1.
			[ (go at: 1) = 0 ] whileTrue: [ Processor yield ]. c control terminate.
			[ r isTerminated ] whileFalse: [ Processor yield ].
			{
				a awaitOutcome isCancelled. go at: 2. b awaitOutcome isFailed.
				[ b value ] on: Error do: [ :e | e return: e class name ].
				SentenceTest errorOf: [ r send: #add: with: 1 ] } ]
		answers: '#(true 5 true #ActorTerminated #ActorUnavailable)'.
	self
		sentence: '§15.12.3 an actor whose initialization fails ends'
		program: [
			| c |
			c := Actor createWith: [ :l | Error signal: 'init' ] asSafeCallable arguments: { 0 }.
			{
				[ c initialization value ] on: Error do: [ :e | e return: e messageText ].
				[ c reference isTerminated ] whileFalse: [ Processor yield ]. c reference isTerminated } reject: [ :x | x isNil ] ]
		answers: '#(''init'' true)'
]
