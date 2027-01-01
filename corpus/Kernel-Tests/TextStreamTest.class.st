"The stream protocol of the library audit's L1c table (slice WS-L1c) and its decision 6 (D174
(6)): text is written on a StringBuilder, so WriteStream on: and with: a String, String new
writeStream and String class >> streamContents: answer or use a builder — seeded with the String
where the form appends — and WriteStream on: a builder answers it emptied, where each of these
failed once written to (section 6, item 7); ReadWriteStream on: and with: a String answer a
TextReadWriteStream, which reads back as Pharo's does and whose writes an aborted attempt rolls
back (§17.4), and refuse a builder, which would not; with: on an identity sequence writes after
its elements (ANSI); nextLine, nextMatchFor:, skipTo:, upToAll:, close, flush, lf, space: and
tab:."
Class {
	#name : #TextStreamTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
TextStreamTest >> testWriteStreamOnAStringIsABuilder [
	| stream |
	stream := WriteStream on: String new.
	self assert: StringBuilder equals: stream class.
	stream nextPutAll: 'abc'; print: 42; space; nextPut: $!.
	self assert: 'abc42 !' equals: stream contents.
	self assert: String equals: stream contents class.
	self assert: StringBuilder equals: (WriteStream on: (String new: 10)) class.
	self assert: '' equals: (WriteStream on: 'old text') contents
]

{ #category : #tests }
TextStreamTest >> testWriteStreamOnABuilderIsTheBuilder [
	| builder stream |
	builder := StringBuilder new.
	builder nextPutAll: 'old'.
	stream := WriteStream on: builder.
	self assert: builder == stream.
	self assert: '' equals: stream contents.
	stream nextPutAll: 'new'.
	self assert: 'new' equals: builder contents
]

{ #category : #tests }
TextStreamTest >> testWithAppendsToTheString [
	| stream builder |
	stream := WriteStream with: 'abc'.
	self assert: StringBuilder equals: stream class.
	stream nextPutAll: 'def'.
	self assert: 'abcdef' equals: stream contents.
	self assert: 'abcx' equals: ((ReadWriteStream with: 'abc') nextPut: $x; contents).
	builder := StringBuilder new.
	builder nextPutAll: 'keep'.
	self assert: builder == (WriteStream with: builder).
	self assert: 'keep' equals: builder contents
]

{ #category : #tests }
TextStreamTest >> testReadWriteStreamOnAStringReadsBack [
	"Pharo's ReadWriteStream on: String new: contents keeps what was written, reset reads it from
	the start, every sequence answered a String."
	| stream |
	stream := ReadWriteStream on: String new.
	self assert: TextReadWriteStream equals: stream class.
	self assert: (stream isKindOf: ReadWriteStream).
	stream nextPutAll: 'abc'; print: 42.
	self assert: 'abc42' equals: stream contents.
	self assert: String equals: stream contents class.
	stream reset.
	self assert: 'abc42' equals: stream contents.
	self assert: $a equals: stream next.
	self assert: 'b' equals: (stream upTo: $c).
	self assert: '42' equals: stream upToEnd.
	self assert: stream atEnd.
	self assert: '' equals: (ReadWriteStream on: 'old text') contents
]

{ #category : #tests }
TextStreamTest >> testReadWriteStreamWithAStringKeepsItsSeed [
	| var stream |
	stream := ReadWriteStream with: 'abc'.
	self assert: 'abc' equals: stream contents.
	stream nextPutAll: 'de'.
	stream reset.
	self assert: 'abcde' equals: stream upToEnd.
	stream := ReadWriteStream with: 'one' , String lf , 'two'.
	stream reset.
	self assert: 'one' equals: stream nextLine.
	self assert: 'tw' equals: (stream next: 2)
]

{ #category : #tests }
TextStreamTest >> testReadWriteTextRefusesWhatWouldLoseData [
	"A builder does not read back: ReadWriteStream refuses one rather than answer an object that
	drops what it is given; a text stream accepts Characters only."
	| stream |
	self should: [ ReadWriteStream on: StringBuilder new ] raise: InvalidArgument.
	self should: [ ReadWriteStream with: StringBuilder new ] raise: InvalidArgument.
	stream := ReadWriteStream on: String new.
	stream nextPut: $a.
	self should: [ stream nextPut: 7 ] raise: InvalidArgument.
	self assert: 'a' equals: stream contents
]

{ #category : #tests }
TextStreamTest >> testAnAbortedAttemptRollsBackATextReadWriteStream [
	"§17.4: a TextReadWriteStream is owned storage, so what an aborted attempt writes on it — the
	characters, the larger Array a long write needs, the moved position and read limit — is undone
	with the attempt's other writes, and the stream goes on from its seed."
	| stream |
	stream := ReadWriteStream with: 'ab'.
	[ Transaction atomic: [
		stream nextPutAll: 'cdefghijklmnopqrstuvwxyz'.
		stream reset.
		stream next.
		1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ].
	self assert: 'ab' equals: stream contents.
	self assert: 2 equals: stream position.
	stream nextPut: $c.
	self assert: 'abc' equals: stream contents.
	stream reset.
	self assert: 'abc' equals: stream upToEnd
]

{ #category : #tests }
TextStreamTest >> testWithOnAnIdentitySequenceWritesAfterItsElements [
	| var stream |
	stream := WriteStream with: (Array with: 1 with: 2).
	self assert: WriteStream equals: stream class.
	self assert: 2 equals: stream position.
	stream nextPut: 3.
	self assert: #(1 2 3) asArray equals: stream contents.
	stream := ReadWriteStream with: (Array with: 1 with: 2).
	stream nextPut: 3; reset.
	self assert: #(1 2 3) asArray equals: stream upToEnd
]

{ #category : #tests }
TextStreamTest >> testWritingProtocol [
	| stream |
	stream := WriteStream on: (Array new: 2).
	stream nextPut: 1; space: 2; tab: 1; lf.
	self assert: (Array with: 1 with: Character space with: Character space with: Character tab with: Character lf) equals: stream contents.
	self assert: stream equals: stream flush.
	self assert: stream equals: stream close.
	self assert: 'a  b' equals: (String streamContents: [ :s | s nextPut: $a; space: 2; nextPut: $b; flush; close ])
]

{ #category : #tests }
TextStreamTest >> testNextLine [
	| stream |
	stream := ReadStream on: 'one' , String crlf , 'two' , String lf , String cr , 'three'.
	self assert: 'one' equals: stream nextLine.
	self assert: 'two' equals: stream nextLine.
	self assert: '' equals: stream nextLine.
	self assert: 'three' equals: stream nextLine.
	self assert: nil equals: stream nextLine.
	self assert: String equals: (ReadStream on: 'x') nextLine class
]

{ #category : #tests }
TextStreamTest >> testNextMatchForAndSkipTo [
	| var stream |
	stream := ReadStream on: #(1 2 3 4 5).
	self assert: (stream nextMatchFor: 1).
	self deny: (stream nextMatchFor: 9).
	self assert: 3 equals: stream next.
	self assert: (stream skipTo: 4).
	self assert: 5 equals: stream next.
	stream := ReadStream on: 'abc'.
	self deny: (stream skipTo: $z).
	self assert: stream atEnd
]

{ #category : #tests }
TextStreamTest >> testUpToAll [
	| var stream |
	stream := ReadStream on: 'key: value; next'.
	self assert: 'key' equals: (stream upToAll: ': ').
	self assert: 'value' equals: (stream upToAll: '; ').
	self assert: 'next' equals: (stream upToAll: 'zz').
	self assert: stream atEnd.
	stream := ReadStream on: 'aab'.
	self assert: 'a' equals: (stream upToAll: 'ab').
	self assert: '' equals: ((ReadStream on: 'abc') upToAll: '').
	self assert: #(1 2) asArray equals: ((ReadStream on: #(1 2 3 4)) upToAll: #(3 4))
]

{ #category : #tests }
TextStreamTest >> testTranscriptEndEntry [
	self assert: Transcript equals: Transcript endEntry
]

{ #category : #tests }
TextStreamTest >> testAByteArrayIsRefusedAtOnce [
	"A ByteArray is a value. The stream was made, and failed when it was written."
	{ [ WriteStream on: ByteArray new ]. [ WriteStream on: #[1 2] ]. [ WriteStream with: #[1 2] ].
	  [ ReadWriteStream on: ByteArray new ]. [ ReadWriteStream with: #[1 2] ] } do: [ :each | | text |
		text := each on: InvalidArgument do: [ :e | e return: e messageText ].
		self assert: (text beginsWith: 'a ByteArray is a value and cannot be written: take ').
		self assert: (text includesSubstring: 'Stream on: (ByteBuffer new: 0)') ].
	self assert: #[1 2 3] equals: ((WriteStream on: (ByteBuffer new: 0)) nextPutAll: #[1 2]; nextPut: 3; contents) asByteArray
]
