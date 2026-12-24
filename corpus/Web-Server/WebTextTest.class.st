"The string helpers of WebText."
Class {
	#name : #WebTextTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #tests }
WebTextTest >> testSplitKeepsEmptyPieces [
	self assert: (WebText split: 'a,b,,c' on: (Character value: 44)) equals: #('a' 'b' '' 'c') asArray.
	self assert: (WebText split: '' on: (Character value: 44)) equals: #('') asArray.
	self assert: (WebText split: 'abc' on: (Character value: 44)) equals: #('abc') asArray
]

{ #category : #tests }
WebTextTest >> testLinesDropCarriageReturns [
	| text |
	text := 'GET / HTTP/1.1', #[13 10] utf8Decoded, 'Host: x', #[13 10] utf8Decoded.
	self assert: (WebText lines: text) equals: #('GET / HTTP/1.1' 'Host: x') asArray.
	self assert: (WebText lines: 'a', #[10] utf8Decoded, 'b') equals: #('a' 'b') asArray.
	self assert: (WebText lines: '') equals: #() asArray
]

{ #category : #tests }
WebTextTest >> testTrim [
	self assert: (WebText trim: '  ab c	 ') equals: 'ab c'.
	self assert: (WebText trim: '') equals: ''.
	self assert: (WebText trim: '   ') equals: ''.
	self assert: (WebText trim: 'x') equals: 'x'
]

{ #category : #tests }
WebTextTest >> testSearching [
	self assert: (WebText indexOf: $: in: 'Host: x' startingAt: 1) equals: 5.
	self assert: (WebText indexOf: $: in: 'Host x' startingAt: 1) equals: 0.
	self assert: (WebText indexOf: 'lo' in: 'hello') equals: 4.
	self assert: (WebText indexOf: 'z' in: 'hello') equals: 0.
	self assert: (WebText indexOf: '' in: 'hello') equals: 1.
	self assert: (WebText does: '/web/app.js' startWith: '/web/').
	self deny: (WebText does: '/we' startWith: '/web/')
]

{ #category : #tests }
WebTextTest >> testConnectionTokens [
	self assert: (WebText includesToken: 'upgrade' in: 'keep-alive, Upgrade').
	self assert: (WebText includesToken: 'upgrade' in: 'Upgrade').
	self deny: (WebText includesToken: 'upgrade' in: 'keep-alive').
	self deny: (WebText includesToken: 'upgrade' in: nil)
]

{ #category : #tests }
WebTextTest >> testDecimalAndPercentDecoding [
	self assert: (WebText parseDecimal: '42') equals: 42.
	self assert: (WebText parseDecimal: '0') equals: 0.
	self assert: (WebText parseDecimal: '') isNil.
	self assert: (WebText parseDecimal: '4x') isNil.
	self assert: (WebText percentDecode: 'a%20b%2Fc') equals: 'a b/c'.
	self assert: (WebText percentDecode: '%C3%A9') equals: (Json parse: '"é"').
	self assert: (WebText percentDecode: 'abc%') equals: 'abc%'.
	self assert: (WebText percentDecode: '%zz') equals: '%zz'
]
