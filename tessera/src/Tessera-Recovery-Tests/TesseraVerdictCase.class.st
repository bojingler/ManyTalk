"The ground for tests of TesseraVerdicts, abstract: judge: takes one line of evidence in the form that the model of crates/mt-conformance (tessera_verdict_model.rs) shares, and answers the verdicts in that form. A line is a mechanism and every voter of the group, as in

	m3 0.0:1/1a,1/2b:2.1:1:- r1.1:2/2_:-:0:1a -

m3 stands for mechanisms 1 and 3, m2 for 2. A voter is - where it could not be read, or [r]BASE.BASETERM:ENTRIES:ELIGIBLE:COMMIT:COPY: r where it was rebuilt and does not hold yet again all it once acknowledged; the entries after the base, TERM/ACCEPTED and a letter for the key that the entry carries, _ for none; the record of eligibility INDEX.TERM or -; the commit position, 0 where none is recorded; and - or the cut of a checkpoint with the letters of the keys whose completions it holds. The answer is, for the line above,

	c1 1.1+ 2.1? 2.2? | a+ b?

cN how far the log is shown committed, then every entry of a voter that was read, by index and term, and every key named, by letter: + committed (completed), - not committed (not admitted), ? open. Each entry is a real one (TesseraLogEntry with a transition record, TRN), each checkpoint a content as a home writes it."
Class {
	#name : #TesseraVerdictCase,
	#superclass : #TestCase,
	#kind : #abstract,
	#category : 'Tessera-Recovery-Tests'
}

{ #category : #testing }
TesseraVerdictCase class >> isAbstract [
	^ self == TesseraVerdictCase
]

{ #category : #helpers }
TesseraVerdictCase >> checkpointAt: aCut term: aTerm completing: someLetters [
	"{ home. cut. C. content } of a checkpoint whose table holds the keys of someLetters."
	| content bytes |
	content := (Array new: 28) collect: [ :each | #() ].
	content at: 1 put: 71.
	content at: 2 put: self home.
	content at: 3 put: aCut.
	content at: 4 put: aTerm.
	content at: 11 put: (someLetters asArray collect: [ :each | { TesseraRecords digestOf: (self keyOf: each). #[]. #[]. 1. #[] } ]) asArray.
	bytes := TesseraTce encode: content.
	^ { self home. aCut. TesseraMemoryStore checksumOf: bytes. bytes } asReadOnlyCopy
]

{ #category : #helpers }
TesseraVerdictCase >> entryAt: anIndex term: aTerm letter: aLetter [
	"An entry with a transition record for the key of aLetter, or for _ one that carries no key."
	| record |
	record := aLetter = $_
		ifTrue: [ TesseraHomeEntries noOp ]
		ifFalse: [ TesseraHomeEntries transitionKey: (self keyOf: aLetter) binding: #() outcome: { 20. anIndex } versions: #() effects: #() nextSerial: 1 nextEffect: 1 expected: #() ].
	^ TesseraLogEntry
		group: self group
		term: aTerm
		index: anIndex
		home: self home
		type: (aLetter = $_ ifTrue: [ #noOp ] ifFalse: [ #mutationCompletion ])
		payload: (TesseraTce encode: record)
]

{ #category : #helpers }
TesseraVerdictCase >> group [
	^ 'group-1' utf8Encoded
]

{ #category : #helpers }
TesseraVerdictCase >> home [
	^ 2
]

{ #category : #helpers }
TesseraVerdictCase >> judge: aLine [
	"The verdicts on a line of evidence, as my comment shows both."
	| fields voters |
	fields := self split: aLine at: Character space.
	voters := ((2 to: fields size) collect: [ :i | self voter: i - 1 from: (fields at: i) ]) asArray.
	^ self textOf: (TesseraVerdicts of: voters mechanism: (fields first = 'm2' ifTrue: [ 2 ] ifFalse: [ 3 ])) letters: (self lettersOf: aLine)
]

{ #category : #helpers }
TesseraVerdictCase >> keyOf: aLetter [
	"The KEY of a letter; every letter's session is 1001."
	^ TesseraRecords keyTimeline: 1 home: self home caller: 'alice' utf8Encoded session: 1001 token: aLetter asString utf8Encoded
]

{ #category : #helpers }
TesseraVerdictCase >> lettersOf: aLine [
	"The key letters that a line names, each once, ascending: every lower-case one but the first letter, m, and a voter's r before a base."
	| found |
	found := Set new.
	(self split: aLine at: Character space) withIndexDo: [ :field :i |
		(i > 1 and: [ field ~= '-' ]) ifTrue: [
			(self split: field at: $:) withIndexDo: [ :part :j |
				(j = 2 or: [ j = 5 ]) ifTrue: [ part do: [ :each | (each between: $a and: $z) ifTrue: [ found add: each ] ] ] ] ] ].
	^ found asArray sorted: [ :a :b | a <= b ]
]

{ #category : #helpers }
TesseraVerdictCase >> signOf: aVerdict [
	aVerdict = #open ifTrue: [ ^ '?' ].
	^ (#(#committed #completed) includes: aVerdict) ifTrue: [ '+' ] ifFalse: [ '-' ]
]

{ #category : #helpers }
TesseraVerdictCase >> split: aString at: aCharacter [
	"The parts of aString between aCharacter, the empty ones too."
	| parts var from |
	parts := OrderedCollection new.
	from := 1.
	1 to: aString size do: [ :i |
		(aString at: i) = aCharacter ifTrue: [
			parts add: (aString copyFrom: from to: i - 1).
			from := i + 1 ] ].
	parts add: (aString copyFrom: from to: aString size).
	^ parts asArray
]

{ #category : #helpers }
TesseraVerdictCase >> textOf: aVerdicts letters: someLetters [
	| entries keys text |
	entries := Dictionary new.
	aVerdicts voters do: [ :voter |
		voter base + 1 to: voter lastIndex do: [ :i | entries at: i * 1000 + (voter termAt: i) put: { i. voter termAt: i } ] ].
	keys := entries keys asArray sorted: [ :a :b | a <= b ].
	text := WriteStream on: String new.
	text nextPutAll: 'c'; print: aVerdicts committedThrough.
	keys do: [ :each | | entry |
		entry := entries at: each.
		text space; print: entry first; nextPut: $.; print: entry last; nextPutAll: (self signOf: (aVerdicts verdictAt: entry first term: entry last)) ].
	text nextPutAll: ' |'.
	someLetters do: [ :each | text space; nextPut: each; nextPutAll: (self signOf: (aVerdicts verdictOnKey: (self keyOf: each))) ].
	^ text contents
]

{ #category : #helpers }
TesseraVerdictCase >> voter: aNumber from: aField [
	"The voter that one field of a line describes."
	| restoring parts position entries accepted record copy |
	aField = '-' ifTrue: [ ^ TesseraRetainedVoter node: aNumber unread: #notRetained ].
	restoring := aField first = $r.
	parts := self split: (restoring ifTrue: [ aField copyFrom: 2 to: aField size ] ifFalse: [ aField ]) at: $:.
	position := (self split: (parts at: 1) at: $.) collect: [ :each | each asInteger ].
	entries := OrderedCollection new.
	accepted := OrderedCollection new.
	(parts at: 2) isEmpty ifFalse: [
		(self split: (parts at: 2) at: $,) do: [ :each | | terms |
			terms := self split: (each copyFrom: 1 to: each size - 1) at: $/.
			entries add: (self entryAt: position first + entries size + 1 term: terms first asInteger letter: each last).
			accepted add: terms last asInteger ] ].
	record := (parts at: 3) = '-' ifFalse: [ | named |
		named := (self split: (parts at: 3) at: $.) collect: [ :each | each asInteger ].
		{ named first. named last. named last. nil } asReadOnlyCopy ].
	copy := (parts at: 5) = '-'
		ifTrue: [ #() ]
		ifFalse: [ | digits |
			digits := (parts at: 5) select: [ :each | each isDigit ].
			{ self checkpointAt: digits asInteger term: position last completing: ((parts at: 5) copyFrom: digits size + 1 to: (parts at: 5) size) } ].
	^ TesseraRetainedVoter
		node: aNumber
		base: position first
		term: position last
		entries: entries
		accepted: accepted
		eligibility: record
		committed: (parts at: 4) asInteger
		copies: copy
		restoring: restoring
]
