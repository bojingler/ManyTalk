"I falsify a message, for tests of whoever reads bytes from outside. falsify:do: takes the canonical bytes of a valid one and values its block with the bytes of each falsification and a text that says which it is: every element at every depth, those inside a byte string that is an encoding itself among them (a signed object's tbs), is replaced by each of my strangers, and every array is emptied, shortened and lengthened by one; then the bytes themselves are cut short and changed one by one.

check:refusing:do: judges a reader by them: whatever its block does with a falsification, it either answers — a stranger may be as good as what it replaced — or signals one of the exceptions it may refuse with. Everything else, a doesNotUnderstand: above all, is a message on which the process that reads it would end."
Class {
	#name : #TesseraFalsifier,
	#superclass : #IdentityObject,
	#instVars : [ 'block', 'count' ],
	#category : 'Tessera-Tests'
}

{ #category : #judging }
TesseraFalsifier class >> check: someBytes refusing: someExceptions do: aBlock [
	"The falsifications of someBytes on which aBlock, given their bytes, neither answers nor signals one of someExceptions, each as a text; at most twenty of them. How many were tried comes first."
	| wrong tried |
	wrong := OrderedCollection new.
	tried := self new falsify: someBytes do: [ :bytes :words | | var outcome |
		wrong size < 20 ifTrue: [
			outcome := [ aBlock value: bytes. nil ] on: Error do: [ :e |
				e return: ((someExceptions anySatisfy: [ :each | e isKindOf: each ]) ifTrue: [ nil ] ifFalse: [ e class name , ' ' , (e messageText ifNil: [ '' ]) ]) ].
			outcome isNil ifFalse: [ wrong addLast: words , ': ' , outcome ] ] ].
	^ { tried. wrong asArray }
]

{ #category : #judging }
TesseraFalsifier class >> refutationsOf: someMessages refusing: someExceptions do: aBlock [
	"The words of every falsification of someMessages, { name. bytes } each, that a reader takes ill (check:refusing:do:), as one text; empty where it takes none ill."
	| lines |
	lines := OrderedCollection new.
	someMessages do: [ :each | | found |
		found := self check: (each at: 2) refusing: someExceptions do: aBlock.
		found first > 50 ifFalse: [ lines addLast: (each at: 1) , ': only ' , found first printString , ' falsifications' ].
		(found at: 2) do: [ :words | lines addLast: (each at: 1) , ', ' , words ] ].
	^ lines inject: '' into: [ :all :each | all , each , '; ' ]
]

{ #category : #falsifying }
TesseraFalsifier >> falsify: someBytes do: aBlock [
	"Value aBlock with the bytes of each falsification of someBytes and its description; how many there were."
	block := aBlock.
	count := 0.
	self falsifyStructure: (TesseraTce decode: someBytes) at: 'message' rebuild: [ :structure | TesseraTce encode: structure ].
	self falsifyBytes: someBytes.
	^ count
]

{ #category : #private }
TesseraFalsifier >> falsifyArray: anArray at: aText rebuild: aBlock [
	| most |
	anArray isEmpty ifFalse: [
		self give: #() at: aText , ' emptied' rebuild: aBlock.
		self give: anArray allButLast asArray at: aText , ' without its last' rebuild: aBlock ].
	self give: (anArray , { nil }) asArray at: aText , ' with a further nil' rebuild: aBlock.
	most := anArray size min: 14.
	1 to: most do: [ :i |
		self
			falsifyStructure: (anArray at: i)
			at: aText , ' ' , i printString
			rebuild: [ :element | | copy |
				copy := Array new: anArray size.
				1 to: anArray size do: [ :k | copy at: k put: (k = i ifTrue: [ element ] ifFalse: [ anArray at: k ]) ].
				aBlock value: copy ] ]
]

{ #category : #private }
TesseraFalsifier >> falsifyBytes: someBytes [
	"The first bytes each changed into heads that claim much, and the message cut short."
	| most |
	most := someBytes size min: 24.
	1 to: most do: [ :i |
		#(0 16r1B 16r5B 16r81 16r9B 16rBB 16rC2 16rFB 16rFF) do: [ :byte | | buffer |
			buffer := someBytes asByteBuffer.
			buffer at: i put: byte.
			self giveBytes: buffer asByteArray at: 'byte ' , i printString , ' as ' , byte printString ].
		self giveBytes: (someBytes copyFrom: 1 to: i - 1) at: 'only ' , (i - 1) printString , ' bytes' ].
	self giveBytes: (someBytes copyFrom: 1 to: someBytes size - 1) at: 'without its last byte'
]

{ #category : #private }
TesseraFalsifier >> falsifyStructure: aStructure at: aText rebuild: aBlock [
	| inner |
	self strangers do: [ :each | self give: (each at: 2) at: aText , ' as ' , (each at: 1) rebuild: aBlock ].
	aStructure isArray ifTrue: [ ^ self falsifyArray: aStructure at: aText rebuild: aBlock ].
	(aStructure class == ByteArray and: [ aStructure size > 1 ]) ifFalse: [ ^ self ].
	inner := [ TesseraTce decode: aStructure ] on: TesseraEncodingError do: [ :e | e return: nil ].
	inner isArray ifTrue: [ self falsifyStructure: inner at: aText , ' within' rebuild: [ :structure | aBlock value: (TesseraTce encode: structure) ] ]
]

{ #category : #private }
TesseraFalsifier >> give: aStructure at: aText rebuild: aBlock [
	self giveBytes: (aBlock value: aStructure) at: aText
]

{ #category : #private }
TesseraFalsifier >> giveBytes: someBytes at: aText [
	count := count + 1.
	block value: someBytes value: aText
]

{ #category : #accessing }
TesseraFalsifier >> strangers [
	"What stands in for an element, each with its name: of every kind, empty, negative and as large as an Integer may be."
	^ {
		{ 'nil'. nil }.
		{ 'true'. true }.
		{ '0'. 0 }.
		{ '-1'. -1 }.
		{ '2^64'. 1 bitShift: 64 }.
		{ '2^4096 - 1'. (1 bitShift: 4096) - 1 }.
		{ 'no bytes'. #[] }.
		{ 'three bytes'. #[16r9B 255 255] }.
		{ 'an empty array'. Array new: 0 }.
		{ 'an array of nil'. { nil } }.
		{ 'an array of empty arrays'. { Array new: 0. Array new: 0 } }.
		{ 'a map'. Dictionary new }.
		{ '1.5'. 1.5 } }
]
