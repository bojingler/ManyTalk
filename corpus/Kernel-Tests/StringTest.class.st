"String beyond the Iterable contract (StringIterableTest): the substring search. indexOfSubstring: answers the first occurrence of the argument's characters, comparing them in place; it used to copy the candidate at every position, and String >> at: copied and decoded the whole string at every call, so a search through the Transcript service's 16384 characters of recent output took over a second (WS-K2). The cases include multi-byte characters, before and after which at: still answers characters, not bytes."
Class {
	#name : #StringTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
StringTest >> testIndexOfSubstringAnswersTheFirstOccurrence [
	self assert: 4 equals: ('abcabd' indexOfSubstring: 'abd').
	self assert: 2 equals: ('aaab' indexOfSubstring: 'aab').
	self assert: 1 equals: ('abcabc' indexOfSubstring: 'abc').
	self assert: 3 equals: ('abc' indexOfSubstring: 'c').
	self assert: 1 equals: ('abc' indexOfSubstring: 'abc').
	self assert: 1 equals: ('abc' indexOfSubstring: '').
	self assert: 0 equals: ('abc' indexOfSubstring: 'abcd').
	self assert: 0 equals: ('abc' indexOfSubstring: 'x').
	self assert: 0 equals: ('' indexOfSubstring: 'a').
	self assert: 0 equals: ('abab' indexOfSubstring: 'ba ').
	self assert: ('a marker for contents' includesSubstring: 'for').
	self deny: ('a marker for contents' includesSubstring: 'four')
]

{ #category : #tests }
StringTest >> testIndexOfSubstringCountsCharactersNotBytes [
	| text |
	text := 'pr' , (String with: (Character value: 233)) , 'cis ' , (String with: (Character value: 8594)) , ' end'.
	self assert: 12 equals: text size.
	self assert: (Character value: 8594) equals: (text at: 8).
	self assert: 9 equals: (text indexOfSubstring: ' end').
	self assert: 3 equals: (text indexOfSubstring: (String with: (Character value: 233))).
	self assert: 7 equals: (text indexOfSubstring: ' ' , (String with: (Character value: 8594)))
]

{ #category : #tests }
StringTest >> testSearchingALongStringFindsAMarkerAtItsEnd [
	"The shape of TranscriptServiceTest >> testContentsKeepsTheRecentOutput: a marker after 16384 characters."
	| builder text |
	builder := StringBuilder new.
	1 to: 1638 do: [ :i | builder nextPutAll: 'keptmissed' ].
	builder nextPutAll: 'abcda marker'.
	text := builder contents.
	self assert: 16392 equals: text size.
	self assert: $a equals: (text at: 16381).
	self assert: 16381 equals: (text indexOfSubstring: 'abcd').
	self assert: 16385 equals: (text indexOfSubstring: 'a marker').
	self assert: 0 equals: (text indexOfSubstring: 'a markers')
]
