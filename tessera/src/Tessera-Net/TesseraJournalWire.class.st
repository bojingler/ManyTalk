"I am the wire form of what a node and a caller say to the non-production journal's process and what it answers (TesseraJournalLoop; TM6's slice 6k2), class side only: canonical encodings (TCE-1) of the port's own arrays, each a frame's payload (TesseraFrames). A request is [1, home, target, operation, arguments, token] for a call of a home's leader (target 1 the test journal, 2 the test recipient; operation the selector's UTF-8 bytes, one of the six a leader makes: register:, authorize:, report:attempt:outcome:evidence:, acknowledge:, lookup: of the journal, deliver: of the recipient; token the leader's dispatcher's, an Integer), or [2, from] for the journal's notes from the from-th on, for a caller's history. An answer is [1, home, token, answer] for a call, or [2, notes, more] for at most notesPerAnswer notes, each [micros, home, target, operation, arguments, answer], and whether more remain. TCE-1 has no text, so the values of a call are tagged (encoded:, valueOf:): a Symbol is [1, its UTF-8 bytes], an Array [4, its elements]; Integers, ByteArrays, nil, true and false are written as they are, and text is refused. A call's arguments and answer are Arrays. What is decoded is read-only at every level, so that it crosses to an actor; a payload that is none of these is a TesseraFrameError."
Class {
	#name : #TesseraJournalWire,
	#superclass : #IdentityObject,
	#category : 'Tessera-Net'
}

{ #category : #answers }
TesseraJournalWire class >> answerBytes: anAnswer home: aHome token: aToken [
	"The answer to a leader's call of aHome under aToken."
	^ TesseraTce encode: { 1. aHome. aToken. self encoded: anAnswer asArray }
]

{ #category : #answers }
TesseraJournalWire class >> answerFrom: someBytes [
	"{ #answered. home. token. answer } or { #notes. notes. more }, the notes { micros. home. target. operation. arguments. answer } each, read-only at every level."
	| structure |
	structure := self structureOf: someBytes.
	(structure first = 1 and: [ structure size = 4 and: [ (structure at: 2) isInteger and: [ (structure at: 3) isInteger ] ] ]) ifTrue: [
		^ self readOnly: { #answered. structure at: 2. structure at: 3. self arrayOf: (structure at: 4) } ].
	(structure first = 2 and: [ structure size = 3 and: [ (structure at: 2) isArray and: [ (structure at: 3) == true or: [ (structure at: 3) == false ] ] ] ]) ifTrue: [
		^ self readOnly: { #notes. ((structure at: 2) collect: [ :each | self noteFrom: each ]) asArray. structure at: 3 } ].
	^ self refuse: 'no answer of the journal''s wire'
]

{ #category : #values }
TesseraJournalWire class >> arrayOf: aStructure [
	"The Array aStructure's tagged form stands for; a TesseraFrameError where it stands for anything else."
	| value |
	value := self valueOf: aStructure.
	value isArray ifFalse: [ ^ self refuse: 'no tagged Array of the journal''s wire' ].
	^ value
]

{ #category : #requests }
TesseraJournalWire class >> callRequest: aRequest [
	"A leader's call { home. target. operation. arguments. token. attempt } (TesseraHome ask:of:with:ids:attempt:, through its port's wantDispatch:); the attempt, there for a simulated run's history, does not cross."
	^ TesseraTce encode: { 1. aRequest first. self targets indexOf: (aRequest at: 2). (aRequest at: 3) asString utf8Encoded. self encoded: (aRequest at: 4) asArray. aRequest at: 5 }
]

{ #category : #values }
TesseraJournalWire class >> encoded: aValue [
	"aValue in the wire's tagged form: a Symbol [1, its UTF-8 bytes], an Array [4, its elements tagged], text refused, anything else as it is. A Symbol is tested first: it is a String too."
	(aValue isKindOf: Symbol) ifTrue: [ ^ { 1. aValue asString utf8Encoded } ].
	aValue isArray ifTrue: [ ^ { 4. (aValue collect: [ :each | self encoded: each ]) asArray } ].
	(aValue isKindOf: String) ifTrue: [ ^ self refuse: 'text has no form on the journal''s wire' ].
	^ aValue
]

{ #category : #answers }
TesseraJournalWire class >> noteFrom: aStructure [
	"The note { micros. home. target. operation. arguments. answer } of its wire form (noteStructure:), read-only at every level."
	(aStructure isArray and: [ aStructure size = 6 and: [ aStructure first isInteger and: [ (aStructure at: 2) isInteger and: [ (#(1 2) includes: (aStructure at: 3)) and: [ (aStructure at: 4) class == ByteArray ] ] ] ] ]) ifFalse: [ ^ self refuse: 'no note of the journal''s wire' ].
	^ self readOnly: { aStructure first. aStructure at: 2. self targets at: (aStructure at: 3). self operationOf: (aStructure at: 4). self arrayOf: (aStructure at: 5). self arrayOf: (aStructure at: 6) }
]

{ #category : #answers }
TesseraJournalWire class >> noteStructure: aNote [
	"A note { micros. home. target. operation. arguments. answer } in its wire form, [micros, home, target, operation, arguments, answer] (a journal record's too, after its leading 1: TesseraJournalLoop call:)."
	^ { aNote first. aNote at: 2. self targets indexOf: (aNote at: 3). (aNote at: 4) asString utf8Encoded. self encoded: (aNote at: 5) asArray. self encoded: (aNote at: 6) asArray }
]

{ #category : #answers }
TesseraJournalWire class >> notesBytes: someNotes more: aBoolean [
	"An answer of notes, each { micros. home. target. operation. arguments. answer }, and whether more remain."
	^ TesseraTce encode: { 2. (someNotes collect: [ :each | self noteStructure: each ]) asArray. aBoolean }
]

{ #category : #bounds }
TesseraJournalWire class >> notesPerAnswer [
	"The most notes one answer carries."
	^ 64
]

{ #category : #requests }
TesseraJournalWire class >> notesRequest: anIndex [
	"A caller's request for the journal's notes from the anIndex-th on."
	^ TesseraTce encode: { 2. anIndex }
]

{ #category : #values }
TesseraJournalWire class >> operationOf: someBytes [
	"The operation whose UTF-8 bytes someBytes are; a TesseraFrameError for another."
	^ self operations detect: [ :each | each asString utf8Encoded = someBytes ] ifNone: [ self refuse: 'no operation of the journal''s wire' ]
]

{ #category : #values }
TesseraJournalWire class >> operations [
	"The operations a leader's call may name, in the wire's order."
	^ #(#register: #authorize: #report:attempt:outcome:evidence: #acknowledge: #lookup: #deliver:)
]

{ #category : #structures }
TesseraJournalWire class >> readOnly: aStructure [
	"aStructure with every array in it a read-only copy, at every level (asReadOnlyCopy alone is shallow)."
	aStructure isArray ifFalse: [ ^ aStructure ].
	^ (aStructure collect: [ :each | self readOnly: each ]) asArray asReadOnlyCopy
]

{ #category : #structures }
TesseraJournalWire class >> refuse: aString [
	^ TesseraFrameError new signal: aString
]

{ #category : #requests }
TesseraJournalWire class >> requestFrom: someBytes [
	"{ #call. { home. target. operation. arguments. token } } or { #notes. from }, read-only at every level. A call names deliver: of the recipient or another operation of the journal, with the arguments its operation takes (arities)."
	| structure target operation arguments |
	structure := self structureOf: someBytes.
	(structure first = 2 and: [ structure size = 2 and: [ (TesseraTrustRecords isUnsigned: (structure at: 2)) and: [ (structure at: 2) >= 1 ] ] ]) ifTrue: [ ^ self readOnly: { #notes. structure at: 2 } ].
	(structure first = 1 and: [ structure size = 6 and: [ (structure at: 2) isInteger and: [ (#(1 2) includes: (structure at: 3)) and: [ (structure at: 4) class == ByteArray and: [ (structure at: 6) isInteger ] ] ] ] ]) ifFalse: [ ^ self refuse: 'no request of the journal''s wire' ].
	target := self targets at: (structure at: 3).
	operation := self operationOf: (structure at: 4).
	arguments := self arrayOf: (structure at: 5).
	(operation = #deliver:) = (target = #recipient) ifFalse: [ ^ self refuse: 'an operation of the other target' ].
	arguments size = (self arities at: (self operations indexOf: operation)) ifFalse: [ ^ self refuse: 'a call with another number of arguments than its operation takes' ].
	^ self readOnly: { #call. { structure at: 2. target. operation. arguments. structure at: 6 } }
]

{ #category : #structures }
TesseraJournalWire class >> structureOf: someBytes [
	"The decoded array of a payload, not empty and tagged by an integer, or a TesseraFrameError."
	| structure |
	structure := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(structure isArray and: [ structure notEmpty and: [ structure first isInteger ] ]) ifFalse: [ ^ self refuse: 'not a form of the journal''s wire' ].
	^ structure
]

{ #category : #values }
TesseraJournalWire class >> targets [
	"The targets of a leader's call, in the wire's order."
	^ #(#journal #recipient)
]

{ #category : #values }
TesseraJournalWire class >> valueOf: aStructure [
	"The value aStructure's tagged form stands for (encoded:), its Arrays not yet read-only."
	aStructure isArray ifFalse: [ ^ aStructure ].
	(aStructure size = 2 and: [ aStructure first = 1 and: [ (aStructure at: 2) class == ByteArray ] ]) ifTrue: [ ^ (aStructure at: 2) utf8Decoded asSymbol ].
	(aStructure size = 2 and: [ aStructure first = 4 and: [ (aStructure at: 2) isArray ] ]) ifTrue: [ ^ ((aStructure at: 2) collect: [ :each | self valueOf: each ]) asArray ].
	^ self refuse: 'no tagged value of the journal''s wire'
]

{ #category : #values }
TesseraJournalWire class >> arities [
	"How many arguments each of operations takes, in its order: deliver: takes the effect ID, the instruction's bytes and the order [homeId, revision, ordinal] (TesseraHome deliver:attempt:)."
	^ #(1 1 4 1 1 3)
]
