"I am the wire form of what a caller and a node send each other (milestone TM3), class side only: canonical encodings (TCE-1) of the port's own arrays, each a frame's payload (TesseraFrames). A delivery is [1, operation, argument]: 1 submit and 2 lookUp with an attempt [key, binding, statement or null, attemptId, references, code], 3 query with [queryBytes, references], 4 hello with null, 6 entries with a log index (a harness's question: the group's committed log from there, the checker's evidence, T27). An answer is [2, kind, outcome, receipt, revision, text, references] for a home's response (TesseraResponse; text null, [0, a Symbol's bytes], [1, a String's bytes], [2, an Array] or [3, an Integer]: a redirect's leader, a node id), [3, timeline, homeId, rootOid] for hello, [5, message] for a delivery the node could not read, [6, entries] for entries, each entry its seven fields (TesseraLogEntry fields), verified as it is rebuilt. A reference is [oid, className]; a code locator [identity, className, isMeta, selector, blockIndex]; names travel as UTF-8 bytes, since TCE-1 has no text. What is decoded is read-only at every level, so that it crosses to a home's actor. A payload that is none of these is a TesseraFrameError."
Class {
	#name : #TesseraWire,
	#superclass : #IdentityObject,
	#category : 'Tessera-Net'
}

{ #category : #answers }
TesseraWire class >> answerFrom: someBytes [
	"What an answer says: a TesseraResponse; { timeline. homeId. rootOid } for hello; the committed entries for entriesFrom:; a node's refusal of a delivery signals TesseraFrameError."
	| structure |
	structure := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(structure isArray and: [ structure notEmpty ]) ifFalse: [ ^ self refuse: 'an answer that is not an array' ].
	(structure first = 2 and: [ structure size = 7 or: [ structure size = 9 ] ]) ifTrue: [ ^ self responseFrom: structure ].
	(structure first = 3 and: [ structure size = 4 ]) ifTrue: [ ^ structure allButFirst asReadOnlyCopy ].
	(structure first = 5 and: [ structure size = 2 ]) ifTrue: [ ^ self refuse: 'the node refused the delivery: ' , (self textOf: (structure at: 2)) ].
	(structure first = 6 and: [ structure size = 2 and: [ (structure at: 2) isArray ] ]) ifTrue: [ ^ self entriesOf: (structure at: 2) ].
	^ self refuse: 'no answer of the wire'
]

{ #category : #structures }
TesseraWire class >> isLocator: aField [
	"Whether aField is a code locator: the code's identity, a class's name, whether its class side is meant, a selector and a block's index."
	^ aField isArray and: [
		aField size = 5 and: [
			(aField first class == ByteArray and: [ (aField at: 2) class == ByteArray and: [ (aField at: 4) class == ByteArray ] ])
				and: [ ((aField at: 3) == true or: [ (aField at: 3) == false ]) and: [ (aField at: 5) isInteger ] ] ] ]
]

{ #category : #structures }
TesseraWire class >> textOf: aField [
	"The text whose UTF-8 bytes aField is."
	aField class == ByteArray ifFalse: [ ^ self refuse: 'a text that is no byte string' ].
	^ aField utf8Decoded
]

{ #category : #structures }
TesseraWire class >> attemptFrom: aStructure [
	(aStructure isArray and: [ aStructure size = 6 ]) ifFalse: [ ^ self refuse: 'an attempt that is not six fields' ].
	(aStructure first class == ByteArray and: [ (aStructure at: 2) class == ByteArray and: [ ((aStructure at: 3) isNil or: [ (aStructure at: 3) class == ByteArray ]) and: [ (aStructure at: 4) isInteger ] ] ])
		ifFalse: [ ^ self refuse: 'an attempt without its key, its binding or its number' ].
	((aStructure at: 6) isArray and: [ (aStructure at: 6) allSatisfy: [ :each | self isLocator: each ] ]) ifFalse: [ ^ self refuse: 'code locators that are not five fields each' ].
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
	"{ selector. its arguments } of a delivery, read-only: #submit:, #lookUp: (a TesseraAttempt), #query:references:, #hello, #entriesFrom: (a log index, from 1); with a third element, the ID of the home it names, where it names one ([1, operation, argument, home]; delivery:toHome:; TM5's slice 5i1)."
	| structure delivery |
	structure := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(structure isArray and: [ (structure size = 3 or: [ structure size = 4 and: [ (structure at: 4) isInteger ] ]) and: [ structure first = 1 ] ]) ifFalse: [ ^ self refuse: 'not a form of the wire' ].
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
	(aStructure isArray and: [ aStructure allSatisfy: [ :each | each isArray and: [ each size = 2 and: [ each first class == ByteArray and: [ (each at: 2) class == ByteArray ] ] ] ] ]) ifFalse: [ ^ self refuse: 'references that are not [oid, className] pairs' ].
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
	"Two elements more from a home that was restored: its lineages, and LATE or nil."
	| structure |
	structure := { 2. aResponse kind asString utf8Encoded. aResponse outcome. aResponse receipt. aResponse revision. self textStructure: aResponse text. self referencesStructure: (aResponse references ifNil: [ #() ]) }.
	^ TesseraTce encode: (aResponse lineages isNil ifTrue: [ structure ] ifFalse: [ structure , { aResponse lineages asArray. aResponse late } ])
]

{ #category : #answers }
TesseraWire class >> responseFrom: aStructure [
	| response |
	response := TesseraResponse
		kind: (self textOf: (aStructure at: 2)) asSymbol
		outcome: (aStructure at: 3)
		receipt: (aStructure at: 4)
		revision: (aStructure at: 5)
		text: (self textFrom: (aStructure at: 6))
		references: (self referencesFrom: (aStructure at: 7)).
	aStructure size = 7 ifTrue: [ ^ response ].
	(self isLineages: (aStructure at: 8) late: (aStructure at: 9)) ifFalse: [ ^ self refuse: 'an answer whose lineages are not two numbers, or whose LATE is not bytes' ].
	^ response withLineages: (aStructure at: 8) asReadOnlyCopy late: (aStructure at: 9)
]

{ #category : #structures }
TesseraWire class >> isLineages: aPair late: lateBytes [
	^ (aPair isArray and: [ aPair size = 2 and: [ (aPair first isNil or: [ aPair first isInteger ]) and: [ (aPair at: 2) isInteger ] ] ])
		and: [ lateBytes isNil or: [ lateBytes class == ByteArray ] ]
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
	aStructure first = 0 ifTrue: [ ^ (self textOf: (aStructure at: 2)) asSymbol ].
	aStructure first = 1 ifTrue: [ ^ self textOf: (aStructure at: 2) ].
	(aStructure first = 2 and: [ (aStructure at: 2) isArray ]) ifTrue: [ ^ (aStructure at: 2) asReadOnlyCopy ].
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
	"A harness's delivery: the group's committed entries from anIndex on, as the node's voter has them — the checker's evidence (TESSERA's decision T27; tessera/docs/history-format.md). A node gives it where its server was told to (TesseraNodeServer givesEvidence:)."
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
	(anOperation = 6 and: [ (TesseraTrustRecords isUnsigned: anArgument) and: [ anArgument > 0 ] ]) ifTrue: [ ^ { #entriesFrom:. { anArgument } asReadOnlyCopy } asReadOnlyCopy ].
	^ self refuse: 'no delivery of the wire'
]

{ #category : #deliveries }
TesseraWire class >> delivery: someBytes toHome: aHome [
	"The delivery someBytes ([1, operation, argument]) naming the home aHome as its fourth element, for a node that runs replicas of several homes of its group (TM5's slice 5i1); a delivery that names a home already names aHome in its place."
	| structure |
	structure := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(structure isArray and: [ (structure size = 3 or: [ structure size = 4 ]) and: [ structure first = 1 ] ]) ifFalse: [ ^ self refuse: 'not a delivery of the wire' ].
	^ TesseraTce encode: { 1. structure at: 2. structure at: 3. aHome }
]
