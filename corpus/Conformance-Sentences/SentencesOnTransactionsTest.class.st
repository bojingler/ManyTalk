"Sentences of the specification on transactions, what leaves them, and reflection (§16 to §20, §28) that no row of the conformance matrix asks for; see SentenceTest."
Class {
	#name : #SentencesOnTransactionsTest,
	#superclass : #SentenceTest,
	#category : 'Conformance-Sentences'
}

{ #category : #tests }
SentencesOnTransactionsTest >> testBoundaries [
	"§16 to §20."
	self
		sentence: '§16.6 no message is sent in a transaction'
		program: [
			| a |
			a := (Actor createWith: [ SentenceActor new ] asSafeCallable arguments: #()) reference.
			{
				[ Transaction atomic: [ a send: #n. #done ] ] on: TransactionEffectError do: [ :e | e return: #refused ].
				[ Transaction atomic: [ a request: #n. #done ] ] on: TransactionEffectError do: [ :e | e return: #refused ] } ]
		answers: '#(#refused #refused)'.
	self
		sentence: '§18.2 a handler outside sees the state before'
		program: [
			| s |
			s := SharedStorage size: 1 initial: 0.
			[ Transaction atomic: [ s at: 1 put: 1. Error signal: 'x' ] ] on: Error do: [ :e | e return: (s at: 1) ] ]
		answers: '0'.
	self
		sentence: '§18.4 an exception completed in a cleanup block discards the transaction'
		program: [
			| s |
			s := SharedStorage size: 1 initial: 0.
			{
				[ SentencePlainException new signal ] on: SentencePlainException do: [ :f |
					Transaction atomic: [ s at: 1 put: 1. [ Error signal: 'step' ] ensure: [ f return: 7 ] ] ].
				s at: 1 } ]
		answers: '#(7 0)'.
	self
		sentence: '§18.5 resume: in a transaction that the handler has begun discards it'
		program: [
			| s r |
			s := SharedStorage size: 1 initial: 0.
			r := [ SentenceResumable new signal ] on: SentenceResumable do: [ :f |
				Transaction atomic: [ s at: 1 put: 42. f resume: 7 ] ].
			{ r. s at: 1 } ]
		answers: '#(7 0)'.
	self
		sentence: '§18.5 an argument that can''t leave is told where the restart is chosen'
		program: [
			[
				[
					Transaction atomic: [
						[ SentencePlainException new signal ] on: SentencePlainException do: [ :f |
							{
								SentenceTest errorOf: [ f invokeRestart: #a with: (SentenceThing with: 1) ].
								Transaction isActive } ] ] ] withRestart: #a do: [ :x | #chosen ] ] value ]
		answers: '#(#TransactionBoundaryError true)'.
	self
		sentence: '§20.14 no exception that has left a child transaction is resumed'
		program: [
			Transaction atomic: [
				[ Transaction atomicNested: [ SentenceResumable new signal ] ] on: Exception do: [ :e |
					{ e class name. e isResumable. (SentenceTest errorOf: [ e resume: 3 ]) } ] ] ]
		answers: '#(#TransactionFailure false #TransactionBoundaryError)'
]

{ #category : #tests }
SentencesOnTransactionsTest >> testWhatAFailureBrings [
	"§19."
	self
		sentence: '§19.11.8 a typed failure is a new exception with what its schema declares'
		program: [
			| r o |
			o := SentenceTypedError new code: #(1 (2)); hidden: 5; yourself.
			r := [ Transaction atomic: [ o signal: 'x' ] ] on: SentenceTypedError do: [ :e | e return: e ].
			{ r == o. r code == #(1 (2)). r hidden. r messageText. r class name } ]
		answers: '#(false true nil ''x'' #SentenceTypedError)'.
	self
		sentence: '§19.5 no object of the scope leaves inside a value'
		program: [
			[
				Transaction atomic: [
					SentenceTypedError new code: (SentencePoint x: (SentenceThing with: 1) y: 1 note: 1); signal: 'x' ] ] on: Error do: [ :e | e return: e class name ] ]
		answers: '#TransactionFailure'.
	self
		sentence: '§19.11.2 a schema is its class''s, and no subclass''s'
		program: [
			[ Transaction atomic: [ SentenceTypedErrorBelow new signal: 'x' ] ] on: Error do: [ :e | e return: e class name ] ]
		answers: '#TransactionFailure'.
	self
		sentence: '§19.12.2 a declaration is checked before the block begins'
		program: [
			| s |
			s := SharedStorage size: 1 initial: 0.
			{
				SentenceTest errorOf: [ [ s at: 1 put: 1 ] withRestart: #a offering: { #x -> #nonsense } do: [ :x | x ] ].
				SentenceTest errorOf: [ [ s at: 1 put: 1 ] withRestart: #a offering: { #x -> #completedValue } do: [ 1 ] ].
				s at: 1 } ]
		answers: '#(#InvalidArgument #InvalidArgument 0)'.
	self
		sentence: '§19.12.6 what no plan is made of'
		program: [
			{
				SentenceTest errorOf: [ AnswerPlan on: SentenceTypedError choose: #use with: { 1 } times: 0 ].
				SentenceTest errorOf: [ AnswerPlan on: SentenceTypedError choose: #use with: { 1 } times: 2.0 ].
				SentenceTest errorOf: [ AnswerPlan on: SentenceTypedError choose: #use with: { 1 } times: -1 ].
				SentenceTest errorOf: [ AnswerPlan onTagOf: SentencePlainException choose: #use with: { 1 } ] } ]
		answers: '#(#InvalidArgument #InvalidArgument #InvalidArgument #InvalidArgument)'.
	self
		sentence: '§19.12.11 a plan from a lapsed offer takes its names and arguments'
		program: [
			[ Transaction atomic: [ [ SentenceTypedError new signal ] withRestart: #use offering: { #x -> #completedValue } do: [ :x | x ] ] ] on: SentenceTypedError do: [ :e |
				e return: {
					SentenceTest errorOf: [ e lapsedOffer planChoosing: #zz with: { 8 } ].
					SentenceTest errorOf: [ e lapsedOffer planChoosing: #use with: { } ].
					SentenceTest errorOf: [ e invokeRestart: #use with: 1 ] } ] ]
		answers: '#(#InvalidArgument #InvalidArgument #TransactionBoundaryError)'
]

{ #category : #tests }
SentencesOnTransactionsTest >> testReflection [
	"§28."
	self
		sentence: '§28.2 a raw instance runs no initialize'
		program: [
			| o |
			o := SentenceActor basicNew. { o n. o class name. (Array basicNew: 2) first. (ByteArray new: 2) size } ]
		answers: '#(nil #SentenceActor nil 2)'.
	self
		sentence: '§28.2 a copy asks for its place first'
		program: [
			| r |
			r := OwnedRegion create. TransferUnit define: r.
			SentenceTest errorOf: [ r allocateDuring: [ (SentenceThing with: 1) copy ] ] ]
		answers: '#RegionSealed'.
	self
		sentence: '§28.2 the copy of an exception is not signalled'
		program: [
			[ SentenceResumable new signal ] on: SentenceResumable do: [ :e | | c |
				c := e copy.
				e return: {
					SentenceTest errorOf: [ c resume: 1 ]. SentenceTest errorOf: [ c return: 1 ].
					SentenceTest errorOf: [ c hasRestart: #resume ]. e hasRestart: #resume.
					[ c signal ] on: SentenceResumable do: [ :f | f return: #signalled ] } ] ]
		answers: '#(#CannotReturn #CannotReturn #CannotReturn true #signalled)'.
	self
		sentence: '§28.1 a child''s chain ends at its body, whose home is told by name'
		program: [
			| s |
			s := [ :b | b value ].
			(#(1) parallelCollect: [ :i | { thisContext sender isNil. thisContext home class name } asLiteralArray ]) first ]
		answers: '#(true #HomeDescriptor)'
]
