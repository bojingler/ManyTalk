"Sentences of the specification on exceptions and restarts in one process (§5.5) that no row of the conformance matrix asks for; see SentenceTest."
Class {
	#name : #SentencesOnExceptionsTest,
	#superclass : #SentenceTest,
	#category : 'Conformance-Sentences'
}

{ #category : #tests }
SentencesOnExceptionsTest >> testRestarts [
	"§5.5.2 to §5.5.6."
	self
		sentence: '§5.5.2 a restart''s name is a Symbol, and the block isn''t begun without one'
		program: [
			| ran |
			ran := SharedStorage size: 1 initial: 0.
			{ (SentenceTest errorOf: [ [ ran at: 1 put: 1 ] withRestart: 5 do: [ 2 ] ]). ran at: 1 } ]
		answers: '#(#InvalidArgument 0)'.
	self
		sentence: '§5.5.2 a restart ends with its block'
		program: [
			[
				[ 1 ] withRestart: #skip do: [ 2 ]. SentencePlainException new signal ] on: SentencePlainException do: [ :e | e return: (e hasRestart: #skip) ] ]
		answers: 'false'.
	self
		sentence: '§5.5.3 the standard restart is listed'
		program: [
			[ [ SentenceResumable new signal ] withRestart: #a do: [ 1 ] ] on: SentenceResumable do: [ :e |
				e return: (e restarts collect: [ :r | { r name. r isStandard. r parameterCount } asString ]) asArray size ] ]
		answers: '2'.
	self
		sentence: '§5.5.3 it hides an application''s restart of its name'
		program: [
			[
				[ SentenceResumable new signal ] withRestart: #resume do: [ :x | 1 ] ] on: SentenceResumable do: [ :e | e return: (e restarts collect: [ :r | r isStandard ]) asArray ] ]
		answers: '#(true)'.
	self
		sentence: '§5.5.5 an error in isResumable comes up at the signal'
		program: [
			| e |
			e := SentenceResumable new flag: [ Error signal: 'inside' ]; yourself.
			{ [ e signal ] on: Error do: [ :x | x return: x messageText ] } ]
		answers: '#(''inside'')'.
	self
		sentence: '§5.5.5 a handler resumes an exception whose handler still runs'
		program: [
			| log |
			log := OrderedCollection new.
			[ log add: SentenceResumable new signal. log add: #after ] on: SentenceResumable do: [ :e |
				[
					[ SentencePlainException new signal ] ensure: [ log add: #cleaned ] ] on: SentencePlainException do: [ :f | e resume: 9 ] ].
			log asArray ]
		answers: '#(#cleaned 9 #after)'.
	self
		sentence: '§5.5.5 outer sees a restart around it, pass doesn''t'
		program: [
			| a b |
			a := [
				[ SentenceResumable new signal ] on: SentenceResumable do: [ :e |
					[ e outer ] withRestart: #mine do: [ #mine ] ] ] on: SentenceResumable do: [ :e | e return: (e hasRestart: #mine) ].
			b := [
				[ SentenceResumable new signal ] on: SentenceResumable do: [ :e |
					[ e pass ] withRestart: #mine do: [ #mine ] ] ] on: SentenceResumable do: [ :e | e return: (e hasRestart: #mine) ].
			{ a. b } ]
		answers: '#(true false)'.
	self
		sentence: '§5.5.5 pass without a handler around: the default action answers at the signal'
		program: [
			| log |
			log := OrderedCollection new.
			log add: ([ { SentenceResumable new signal } ] on: SentenceResumable do: [ :e | e pass. log add: #continued ]).
			log asArray ]
		answers: '#(#(#default))'.
	self
		sentence: '§5.5.5 a selector that isn''t one is an error at the signal'
		program: [
			[
				[ SentencePlainException new signal ] on: 5 do: [ :e | e return: #no ] ] on: Error do: [ :e | e return: e class name ] ]
		answers: '#MessageNotUnderstood'.
	self
		sentence: '§5.5.6 an exception can be used while its default action runs'
		program: [ SentenceSignaller new signal ]
		answers: '#(#acted #default)'.
	self
		sentence: '§5.5.6 no restart of its creator is visible to a child'
		program: [
			[
				[
					[
						[ SentencePlainException new signal ] on: SentencePlainException do: [ :e | e return: (e hasRestart: #a) ] ] future value ] withRestart: #a do: [ 1 ] ] value ]
		answers: 'false'
]
