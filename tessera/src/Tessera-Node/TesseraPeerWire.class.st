"I am the wire form of what TESSERA's voters say to each other (TesseraRaftNode's messages; the TESSERA session's TM3 design, slice 3c), class side only: a payload is the canonical encoding (TCE-1) of the message with its name as a code — 1 requestVote, 2 vote, 3 append, 4 appended, 5 snapshot — an append's entries as their seven fields each (TesseraLogEntry fields), an append's answer with the sender's verified checkpoints as its last field, { home. cut. C } for each home of its group whose copy it holds, none or several (TM4's slice 4b; a copy per home since TM5's slice 5a1), and a snapshot — a leader's checkpoints sent in place of entries its log no longer holds — with its cut, the cut's term and its copies, one or more, { home. cut. C. content } each with C 16 bytes and the content's bytes (TM4's slice 4b2, TM5's slice 5a1; one frame carries it, so that a group's copies together are at most TesseraFrames maximumPayload). messageOf: takes a payload back and answers nil for anything that is not a message of its shape, an entry that fails its checksum included, so that nothing damaged is acted on (§2.1, §7.3); a snapshot's contents are checked against their C by the store that takes them. The first frame on a connection between two nodes is a hello, code 0 with the group and the sender's node id (helloBytes:node:, helloOf:), so that a node takes messages only from a peer of its own group. The frames around the payloads are TesseraFrames'."
Class {
	#name : #TesseraPeerWire,
	#superclass : #IdentityObject,
	#category : 'Tessera-Node'
}

{ #category : #messages }
TesseraPeerWire class >> bytesOf: aMessage [
	"The payload of a voter's message: its canonical encoding, its name as its code, an append's entries as their fields."
	| code fields |
	code := self names indexOf: aMessage first.
	code = 0 ifTrue: [ ^ TesseraFrameError new signal: 'a message the wire does not know: ' , aMessage first printString ].
	fields := Array new: aMessage size.
	fields at: 1 put: code.
	2 to: aMessage size do: [ :i | fields at: i put: (aMessage at: i) ].
	code = 3 ifTrue: [ fields at: 6 put: ((aMessage at: 6) collect: [ :each | each fields ]) asArray ].
	^ TesseraTce encode: fields
]

{ #category : #hello }
TesseraPeerWire class >> helloBytes: aGroup node: anId [
	"The first payload on a connection between two nodes: code 0, the group, the sender's node id."
	^ TesseraTce encode: { 0. aGroup. anId }
]

{ #category : #hello }
TesseraPeerWire class >> helloOf: someBytes [
	"{ group. node id } of a hello, or nil when someBytes are not one."
	| fields |
	fields := [ TesseraTce decode: someBytes ] on: Error do: [ :e | e return: nil ].
	((fields isKindOf: Array) and: [ fields size = 3 and: [ fields first = 0 ] ]) ifFalse: [ ^ nil ].
	((fields at: 2) isKindOf: ByteArray) ifFalse: [ ^ nil ].
	((fields at: 3) isInteger and: [ (fields at: 3) >= 1 ]) ifFalse: [ ^ nil ].
	^ { fields at: 2. fields at: 3 }
]

{ #category : #codes }
TesseraPeerWire class >> is: aField a: aKind [
	"Whether aField is of aKind, a word of shapes."
	aKind = #count ifTrue: [ ^ aField isInteger and: [ aField >= 0 ] ].
	aKind = #flag ifTrue: [ ^ aField == true or: [ aField == false ] ].
	aKind = #entries ifTrue: [ ^ aField isKindOf: Array ].
	aKind = #copies ifTrue: [ ^ (aField isKindOf: Array) and: [ aField inject: true into: [ :ok :each | ok and: [ self isCopy: each size: 3 ] ] ] ].
	aKind = #snapshotCopies ifTrue: [ ^ (aField isKindOf: Array) and: [ aField notEmpty and: [ aField inject: true into: [ :ok :each | ok and: [ (self isCopy: each size: 4) and: [ each last isKindOf: ByteArray ] ] ] ] ] ].
	^ true
]

{ #category : #messages }
TesseraPeerWire class >> messageOf: someBytes [
	"The voter's message a payload carries, or nil when it carries none: bytes that do not decode, a code or a shape no message has, an entry that fails its checksum (§7.3). An answer's copies (a voter's verified checkpoints, { home. cut. C } each) and a snapshot's are read-only, each and the list, as the voter's own are, so that the leader's list of holders crosses to the home's actor (TM4's slice 4g)."
	| fields code shape message |
	fields := [ TesseraTce decode: someBytes ] on: Error do: [ :e | e return: nil ].
	((fields isKindOf: Array) and: [ fields notEmpty ]) ifFalse: [ ^ nil ].
	code := fields first.
	(code isInteger and: [ code between: 1 and: self names size ]) ifFalse: [ ^ nil ].
	shape := self shapes at: code.
	fields size = shape size ifFalse: [ ^ nil ].
	2 to: shape size do: [ :i | (self is: (fields at: i) a: (shape at: i)) ifFalse: [ ^ nil ] ].
	message := Array new: fields size.
	message at: 1 put: (self names at: code).
	2 to: fields size do: [ :i |
		message at: i put: (((shape at: i) = #copies or: [ (shape at: i) = #snapshotCopies ])
			ifTrue: [ ((fields at: i) collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy ]
			ifFalse: [ fields at: i ]) ].
	code = 3 ifTrue: [ | entries |
		entries := ((fields at: 6) collect: [ :each | TesseraLogEntry fromFields: each ]) asArray.
		(entries includes: nil) ifTrue: [ ^ nil ].
		message at: 6 put: entries ].
	^ message
]

{ #category : #codes }
TesseraPeerWire class >> names [
	"The messages' names, their codes their positions."
	^ #(#requestVote #vote #append #appended #snapshot)
]

{ #category : #codes }
TesseraPeerWire class >> shapes [
	"What each message's fields are, by code: #code first, then counts (unsigned Integers), flags (Booleans), an append's entries, an answer's copies (the voter's verified checkpoints, { home. cut. C } each, none or several; TM4's slice 4b, TM5's slice 5a1), and a snapshot's copies (one or more, { home. cut. C. content } each, C 16 bytes and the content bytes; TM4's slice 4b2, TM5's slice 5a1)."
	^ #(#(#code #count #count #count #count) #(#code #count #count #flag) #(#code #count #count #count #count #entries #count) #(#code #count #count #flag #count #copies) #(#code #count #count #count #count #snapshotCopies))
]

{ #category : #codes }
TesseraPeerWire class >> isCopy: aField size: aCount [
	"Whether aField is a checkpoint's copy of aCount fields, { home. cut. C } or { home. cut. C. content } (TM5's slice 5a1): its cut an unsigned Integer, its C 16 bytes, its home any value."
	^ (aField isKindOf: Array) and: [
		aField size = aCount and: [
			((aField at: 2) isInteger and: [ (aField at: 2) >= 0 ]) and: [
				((aField at: 3) isKindOf: ByteArray) and: [ (aField at: 3) size = 16 ] ] ] ]
]
