"Session tokens: their shape, the comparison, and that printing never reveals them."
Class {
	#name : #SessionTokenTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #tests }
SessionTokenTest >> testGeneratedTokensAreHexAndDiffer [
	| first second |
	first := SessionToken generate.
	second := SessionToken generate.
	self assert: first text size equals: 32.
	1 to: 32 do: [:index | self assert: ((WebText indexOf: (first text at: index) in: '0123456789abcdef' startingAt: 1) > 0)].
	self deny: first text = second text
]

{ #category : #tests }
SessionTokenTest >> testMatching [
	| token |
	token := SessionToken withText: 'abc123'.
	self assert: (token matches: 'abc123').
	self deny: (token matches: 'abc124').
	self deny: (token matches: 'abc12').
	self deny: (token matches: 'abc1234').
	self deny: (token matches: nil).
	self deny: (token matches: 42).
	self deny: (token matches: '')
]

{ #category : #tests }
SessionTokenTest >> testPrintingHidesTheText [
	| token |
	token := SessionToken withText: 'secret-token-text'.
	self assert: (WebText indexOf: 'secret' in: token printString) equals: 0.
	self assert: (token urlForPort: 8765) equals: 'http://127.0.0.1:8765/?token=secret-token-text'.
	self assert: (token announcement: 8765) equals: 'ManyTalk web tools: http://127.0.0.1:8765/?token=secret-token-text'
]

{ #category : #tests }
SessionTokenTest >> testTokensAreValuesComparedByText [
	"A token is a value (spec §1.2, §1.7; ADR-021 F.7, slice C8.0): two tokens with the same text
	are equal, identical in representation and hash alike, answered from the descriptor; a
	completed token is reference-free and crosses a boundary as data."
	| token twin other |
	token := SessionToken withText: 'abc123'.
	twin := SessionToken withText: 'abc123'.
	other := SessionToken withText: 'abc124'.
	self assert: token isValue.
	self assert: token isCompleted.
	self assert: token equals: twin.
	self assert: token == twin.
	self assert: token hash equals: twin hash.
	self deny: token = other.
	self assert: (RuntimeDiagnostics isReferenceFree: token).
	self assert: ([ token matches: 'abc123' ] future value).
	self assert: ([ token ] future value) equals: token
]
