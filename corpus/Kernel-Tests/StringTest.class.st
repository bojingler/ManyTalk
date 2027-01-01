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

{ #category : #tests }
StringTest >> testComparingWithWhatIsNoTextNamesIt [
	| textOf |
	textOf := [ :block | block on: InvalidArgument do: [ :e | e return: e messageText ] ].
	self assert: 'a String is compared with a String, not a SmallInteger' equals: (textOf value: [ 'pen' < 3 ]).
	self assert: 'a String is compared with a String, not nil' equals: (textOf value: [ #pen >= nil ]).
	self assert: 'a String is compared with a String, not a SmallInteger' equals: (textOf value: [ #('b' 3) sorted ]).
	self assert: #(-1 1 0 -1 1 0) asArray equals: {
		'pen' compare: 'pencil'. 'pencil' compare: 'pen'. 'pen' compare: #pen. '' compare: 'a'. 'b' compare: 'abc'. 'pen' compare: #($p $e $n) }
]

{ #category : #tests }
StringTest >> testASurrogateIsACharacterThatNoTextHolds [
	"A Character is any code point (§1.11), a surrogate too, and UTF-8, in which a text is kept, has no form
	for one. The text has U+FFFD in its place, as it has for bytes that are no UTF-8."
	#(16rD800 16rDBFF 16rDC00 16rDFFF) do: [ :code | | character |
		character := Character value: code.
		self assert: code equals: character codePoint.
		self assert: 16rFFFD equals: character asString first codePoint.
		self assert: 1 equals: character asString size.
		self assert: '$' , (Character value: 16rFFFD) asString equals: character printString.
		self assert: 3 equals: ('abc' collect: [ :each | character ]) size.
		self assert: 'ab' , character asString equals: (String withAll: { $a. $b. character }) ].
	#(16rD7FF 16rE000 16rFFFD 16r10FFFF) do: [ :code |
		self assert: code equals: (Character value: code) asString first codePoint ].
	self should: [ Character value: 16r110000 ] raise: Error
]

{ #category : #tests }
StringTest >> testComparingWithATextThatForwards [
	| to |
	to := [ :target | ForwardingFixture to: target ].
	self assert: 'pen' < (to value: 'pencil').
	self deny: 'pen' < (to value: #ink).
	self assert: 0 equals: ('pen' compare: (to value: 'pen'))
]
