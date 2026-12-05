"I am the wire form of what a caller and a node send each other (milestone TM3), class side only: canonical encodings (TCE-1) of the port's own arrays, each a frame's payload (TesseraFrames). A delivery is [1, operation, argument]: 1 submit and 2 lookUp with an attempt [key, binding, statement or null, attemptId, references, code], 3 query with [queryBytes, references], 4 hello with null, 5 session with a caller's name, 6 entries with a log index (a harness's question: the group's committed log from there, the checker's evidence, T27). An answer is [2, kind, outcome, receipt, revision, text, references] for a home's response (TesseraResponse; text null, [0, a Symbol's bytes], [1, a String's bytes], [2, an Array] or [3, an Integer]: a redirect's leader, a node id), [3, timeline, homeId, rootOid] for hello, [4, statement] for a session, [5, message] for a delivery the node could not read, [6, entries] for entries, each entry its seven fields (TesseraLogEntry fields), verified as it is rebuilt. A reference is [oid, className]; a code locator [identity, className, isMeta, selector, blockIndex]; names travel as UTF-8 bytes, since TCE-1 has no text. What is decoded is read-only at every level, so that it crosses to a home's actor. A payload that is none of these is a TesseraFrameError."
Class {
	#name : #TesseraWire,
	#superclass : #IdentityObject,
	#category : 'Tessera-Net'
}

{ #category : #answers }
TesseraWire class >> answerFrom: someBytes [
	"What an answer says: a TesseraResponse; { timeline. homeId. rootOid } for hello; a statement's bytes for a session; the committed entries for entriesFrom:; a node's refusal of a delivery signals TesseraFrameError."
	| structure |
	structure := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(structure isArray and: [ structure notEmpty ]) ifFalse: [ ^ self refuse: 'an answer that is not an array' ].
	(structure first = 2 and: [ structure size = 7 ]) ifTrue: [ ^ self responseFrom: structure ].
	(structure first = 3 and: [ structure size = 4 ]) ifTrue: [ ^ structure allButFirst asReadOnlyCopy ].
	(structure first = 4 and: [ structure size = 2 ]) ifTrue: [ ^ structure at: 2 ].
	(structure first = 5 and: [ structure size = 2 ]) ifTrue: [ ^ self refuse: 'the node refused the delivery: ' , (structure at: 2) utf8Decoded ].
	(structure first = 6 and: [ structure size = 2 and: [ (structure at: 2) isArray ] ]) ifTrue: [ ^ self entriesOf: (structure at: 2) ].
	^ self refuse: 'no answer of the wire'
]

{ #category : #structures }
TesseraWire class >> attemptFrom: aStructure [
	(aStructure isArray and: [ aStructure size = 6 ]) ifFalse: [ ^ self refuse: 'an attempt that is not six fields' ].
	((aStructure at: 6) isArray and: [ (aStructure at: 6) allSatisfy: [ :each | each isArray and: [ each size = 5 ] ] ]) ifFalse: [ ^ self refuse: 'code locators that are not five fields each' ].
	^ TesseraAttempt
		key: aStructure first
		binding: (aStructure at: 2)
		statement: (aStructure at: 3)
		attempt: (aStructure at: 4)
		references: (self referencesFrom: (aStructure at: 5))
		code: ((aStructure at: 6) collect: [ :each | { each first. (each at: 2) utf8Decoded asSymbol. each at: 3. (each at: 4) utf8Decoded asSymbol. each at: 5 } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #structures }
TesseraWire class >> attemptStructure: anAttempt [
	^ { anAttempt key. anAttempt binding. anAttempt statement. anAttempt attemptId. self referencesStructure: (anAttempt references ifNil: [ #() ]). ((anAttempt code ifNil: [ #() ]) collect: [ :each | { each first. (each at: 2) asString utf8Encoded. each at: 3. (each at: 4) asString utf8Encoded. each at: 5 } ]) asArray }
]

{ #category : #deliveries }
TesseraWire class >> deliveryFrom: someBytes [
	"{ selector. its arguments } of a delivery, read-only: #submit:, #lookUp: (a TesseraAttempt), #query:references:, #hello, #session: (a caller's name as bytes), #entriesFrom: (a log index, from 1); with a third element, the ID of the home it names, where it names one ([1, operation, argument, home]; delivery:toHome:; TM5's slice 5i1)."
	| structure delivery |
	structure := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(structure isArray and: [ structure first = 1 and: [ structure size = 3 or: [ structure size = 4 and: [ (structure at: 4) isInteger ] ] ] ]) ifFalse: [ ^ self refuse: 'not a form of the wire' ].
	delivery := self deliveryOf: (structure at: 2) argument: (structure at: 3).
	structure size = 3 ifTrue: [ ^ delivery ].
	^ (delivery , { structure at: 4 }) asReadOnlyCopy
]

{ #category : #answers }
TesseraWire class >> errorBytes: aMessage [
	^ TesseraTce encode: { 5. aMessage utf8Encoded }
]

{ #category : #deliveries }
TesseraWire class >> hello [
	^ TesseraTce encode: { 1. 4. nil }
]

{ #category : #answers }
TesseraWire class >> helloBytes: someFacts [
	"someFacts are { timeline. homeId. rootOid }."
	^ TesseraTce encode: { 3. someFacts first. someFacts at: 2. someFacts at: 3 }
]

{ #category : #deliveries }
TesseraWire class >> lookUp: anAttempt [
	^ TesseraTce encode: { 1. 2. self attemptStructure: anAttempt }
]

{ #category : #deliveries }
TesseraWire class >> query: someBytes references: somePairs [
	^ TesseraTce encode: { 1. 3. { someBytes. self referencesStructure: somePairs } }
]

{ #category : #structures }
TesseraWire class >> referencesFrom: aStructure [
	(aStructure isArray and: [ aStructure allSatisfy: [ :each | each isArray and: [ each size = 2 and: [ (each at: 2) class == ByteArray ] ] ] ]) ifFalse: [ ^ self refuse: 'references that are not [oid, className] pairs' ].
	^ (aStructure collect: [ :each | { each first. (each at: 2) utf8Decoded asSymbol } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #structures }
TesseraWire class >> referencesStructure: somePairs [
	^ (somePairs collect: [ :each | { each first. (each at: 2) asString utf8Encoded } ]) asArray
]

{ #category : #structures }
TesseraWire class >> refuse: aString [
	^ TesseraFrameError new signal: aString
]

{ #category : #answers }
TesseraWire class >> responseBytes: aResponse [
	^ TesseraTce encode: { 2. aResponse kind asString utf8Encoded. aResponse outcome. aResponse receipt. aResponse revision. self textStructure: aResponse text. self referencesStructure: (aResponse references ifNil: [ #() ]) }
]

{ #category : #answers }
TesseraWire class >> responseFrom: aStructure [
	^ TesseraResponse
		kind: (aStructure at: 2) utf8Decoded asSymbol
		outcome: (aStructure at: 3)
		receipt: (aStructure at: 4)
		revision: (aStructure at: 5)
		text: (self textFrom: (aStructure at: 6))
		references: (self referencesFrom: (aStructure at: 7))
]

{ #category : #deliveries }
TesseraWire class >> session: aCallerName [
	^ TesseraTce encode: { 1. 5. aCallerName utf8Encoded }
]

{ #category : #answers }
TesseraWire class >> sessionBytes: aStatement [
	^ TesseraTce encode: { 4. aStatement }
]

{ #category : #structures }
TesseraWire class >> structureOf: someBytes tag: aTag size: aSize [
	| structure |
	structure := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(structure isArray and: [ structure size = aSize and: [ structure first = aTag ] ]) ifFalse: [ ^ self refuse: 'not a form of the wire' ].
	^ structure
]

{ #category : #deliveries }
TesseraWire class >> submit: anAttempt [
	^ TesseraTce encode: { 1. 1. self attemptStructure: anAttempt }
]

{ #category : #structures }
TesseraWire class >> textFrom: aStructure [
	aStructure isNil ifTrue: [ ^ nil ].
	(aStructure isArray and: [ aStructure size = 2 ]) ifFalse: [ ^ self refuse: 'a response text that is not [form, content]' ].
	aStructure first = 0 ifTrue: [ ^ (aStructure at: 2) utf8Decoded asSymbol ].
	aStructure first = 1 ifTrue: [ ^ (aStructure at: 2) utf8Decoded ].
	aStructure first = 2 ifTrue: [ ^ (aStructure at: 2) asReadOnlyCopy ].
	(aStructure first = 3 and: [ (aStructure at: 2) isInteger ]) ifTrue: [ ^ aStructure at: 2 ].
	^ self refuse: 'a response text of no form'
]

{ #category : #structures }
TesseraWire class >> textStructure: aText [
	aText isNil ifTrue: [ ^ nil ].
	aText isSymbol ifTrue: [ ^ { 0. aText asString utf8Encoded } ].
	aText isString ifTrue: [ ^ { 1. aText utf8Encoded } ].
	aText isArray ifTrue: [ ^ { 2. aText } ].
	aText isInteger ifTrue: [ ^ { 3. aText } ].
	^ self refuse: 'a response text the wire has no form for'
]

{ #category : #deliveries }
TesseraWire class >> entriesFrom: anIndex [
	"A harness's delivery: the group's committed entries from anIndex on, as the node's voter has them — the checker's evidence (the branch's decision T27; tessera/docs/history-format.md). Until the security layer (TM7) any caller may ask."
	^ TesseraTce encode: { 1. 6. anIndex }
]

{ #category : #answers }
TesseraWire class >> entriesBytes: someEntries [
	"The answer to entriesFrom:: [6, the entries], each entry as its seven fields (TesseraLogEntry fields), its checksum among them."
	^ TesseraTce encode: { 6. (someEntries collect: [ :each | each fields ]) asArray }
]

{ #category : #answers }
TesseraWire class >> entriesOf: someFields [
	"The entries an answer [6, …] carries, each verified as it is rebuilt (TesseraLogEntry fromFields:); one that is not intact makes the answer a TesseraFrameError."
	^ (someFields collect: [ :each |
		| entry |
		entry := each isArray ifTrue: [ TesseraLogEntry fromFields: each ] ifFalse: [ nil ].
		entry ifNil: [ ^ self refuse: 'an entry that is not intact' ].
		entry ]) asArray asReadOnlyCopy
]

{ #category : #deliveries }
TesseraWire class >> deliveryOf: anOperation argument: anArgument [
	"{ selector. its arguments } of a delivery's operation and argument (deliveryFrom:)."
	anOperation = 1 ifTrue: [ ^ { #submit:. { self attemptFrom: anArgument } asReadOnlyCopy } asReadOnlyCopy ].
	anOperation = 2 ifTrue: [ ^ { #lookUp:. { self attemptFrom: anArgument } asReadOnlyCopy } asReadOnlyCopy ].
	anOperation = 3 ifTrue: [
		(anArgument isArray and: [ anArgument size = 2 and: [ anArgument first class == ByteArray ] ]) ifFalse: [ ^ self refuse: 'a query that is not [bytes, references]' ].
		^ { #query:references:. { anArgument first. self referencesFrom: (anArgument at: 2) } asReadOnlyCopy } asReadOnlyCopy ].
	anOperation = 4 ifTrue: [ ^ { #hello. #() } asReadOnlyCopy ].
	(anOperation = 5 and: [ anArgument class == ByteArray ]) ifTrue: [ ^ { #session:. { anArgument } asReadOnlyCopy } asReadOnlyCopy ].
	(anOperation = 6 and: [ anArgument isInteger and: [ anArgument > 0 ] ]) ifTrue: [ ^ { #entriesFrom:. { anArgument } asReadOnlyCopy } asReadOnlyCopy ].
	^ self refuse: 'no delivery of the wire'
]

{ #category : #deliveries }
TesseraWire class >> delivery: someBytes toHome: aHome [
	"The delivery someBytes ([1, operation, argument]) naming the home aHome as its fourth element, for a node that runs replicas of several homes of its group (TM5's slice 5i1); a delivery that names a home already names aHome in its place."
	| structure |
	structure := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(structure isArray and: [ structure first = 1 and: [ structure size = 3 or: [ structure size = 4 ] ] ]) ifFalse: [ ^ self refuse: 'not a delivery of the wire' ].
	^ TesseraTce encode: { 1. structure at: 2. structure at: 3. aHome }
]
