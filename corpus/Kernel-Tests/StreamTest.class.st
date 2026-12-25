"The stream behaviour of ADR-010 Decision 4 beyond the shared contract: collect: and select: on
a stream are lazy (nothing is read until the result is read, and select: reads ahead only to the
next match), pipelines compose without intermediate collections, the read protocol of Stream
(upToEnd, upTo:, next:, skip:, peekFor:, contents) works on the transformation streams and
answers sequences of the source's species, detect: and includes: consume up to the match and
leave the rest readable, and the decided WriteStream question: a put-only stream is not iterable
(isIterable false, do: and next refuse) while ReadWriteStream is."
Class {
	#name : #StreamTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
StreamTest >> testCollectIsLazy [
	| source collected |
	source := ReadStream on: #(1 2 3).
	collected := source collect: [ :each | each * 10 ].
	self assert: collected isStream.
	self assert: 0 equals: source position.
	self assert: 10 equals: collected next.
	self assert: 1 equals: source position.
	self assert: #(20 30) asArray equals: collected upToEnd.
	self assert: collected atEnd.
	self assert: nil equals: collected next
]

{ #category : #tests }
StreamTest >> testSelectReadsAheadOnlyToTheNextMatch [
	| source selected |
	source := ReadStream on: #(1 2 3 4 5 6).
	selected := source select: [ :each | each even ].
	self assert: 0 equals: source position.
	self assert: 2 equals: selected peek.
	self assert: 2 equals: source position.
	self assert: 2 equals: selected next.
	self assert: 2 equals: source position.
	self assert: #(4 6) asArray equals: selected upToEnd.
	self assert: selected atEnd
]

{ #category : #tests }
StreamTest >> testPipelinesCompose [
	| squares |
	squares := ((ReadStream on: (1 to: 10)) select: [ :each | each even ]) collect: [ :each | each * each ].
	self assert: squares isStream.
	self assert: #(4 16 36 64 100) asArray equals: squares upToEnd.
	self assert: #(1 3) asArray equals: ((ReadStream on: #(1 2 3 4)) reject: [ :each | each even ]) upToEnd
]

{ #category : #tests }
StreamTest >> testReadProtocolOnTransformationStreams [
	| stream |
	stream := (ReadStream on: #(1 2 3 4 5 6 7)) collect: [ :each | each ].
	self assert: #(1 2) asArray equals: (stream next: 2).
	self assert: (stream peekFor: 3).
	self deny: (stream peekFor: 3).
	stream skip: 1.
	self assert: #(5) asArray equals: (stream upTo: 6).
	self assert: #(7) asArray equals: stream contents.
	self assert: stream atEnd.
	self assert: #() asArray equals: (stream next: 3).
	self assert: #() asArray equals: stream upToEnd
]

{ #category : #tests }
StreamTest >> testContentsSpeciesFollowsTheSource [
	self assert: 'ea' equals: ((ReadStream on: 'stream') select: [ :each | each isVowel ]) upToEnd.
	self assert: 'str' equals: (((ReadStream on: 'stream') reject: [ :each | each isVowel ]) upTo: $m).
	self
		assert: (Array with: $A with: $B)
		equals: ((ReadStream on: 'ab') collect: [ :each | each asUppercase ]) upToEnd.
	self assert: #(2 4) asArray equals: ((ReadStream on: (1 to: 4)) select: [ :each | each even ]) upToEnd
]

{ #category : #tests }
StreamTest >> testDetectAndIncludesConsumeUpToTheMatch [
	| var stream |
	stream := ReadStream on: #(1 2 3 4 5).
	self assert: 3 equals: (stream detect: [ :each | each > 2 ]).
	self assert: #(4 5) asArray equals: stream upToEnd.
	stream := ReadStream on: #(1 2 3).
	self assert: (stream includes: 2).
	self assert: #(3) asArray equals: stream upToEnd.
	self assert: 0 equals: (stream count: [ :each | true ])
]

{ #category : #tests }
StreamTest >> testWriteStreamIsNotIterable [
	| writer |
	writer := WriteStream on: (Array new: 4).
	writer nextPut: 1; nextPut: 2.
	self assert: writer isStream.
	self deny: writer isIterable.
	self should: [ writer do: [ :each | each ] ] raise: Error.
	self should: [ writer includes: 1 ] raise: Error.
	self should: [ writer next ] raise: Error.
	self should: [ writer collect: [ :each | each ] ] raise: Error.
	self should: [ writer select: [ :each | true ] ] raise: Error.
	self should: [ writer reject: [ :each | true ] ] raise: Error.
	self assert: #(1 2) asArray equals: writer contents
]

{ #category : #tests }
StreamTest >> testReadWriteStreamIsIterable [
	| stream |
	stream := ReadWriteStream on: (Array new: 0).
	stream nextPutAll: #(1 2 3); reset.
	self assert: stream isIterable.
	self assert: 2 equals: (stream detect: [ :each | each even ]).
	self assert: #(3) asArray equals: stream upToEnd
]

{ #category : #tests }
StreamTest >> testKindQueries [
	self assert: #(1) isIterable.
	self assert: #(1) isCollection.
	self deny: #(1) isStream.
	self assert: (1 to: 2) isIterable.
	self assert: 'a' isCollection.
	self assert: (ReadStream on: #()) isIterable.
	self assert: (ReadStream on: #()) isStream.
	self deny: (ReadStream on: #()) isCollection.
	self deny: 3 isIterable.
	self deny: nil isIterable.
	self deny: $a isStream
]
