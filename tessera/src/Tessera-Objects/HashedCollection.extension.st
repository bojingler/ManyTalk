Extension { #name : #HashedCollection }

{ #category : #'*Tessera-Objects' }
HashedCollection >> tesseraRoomFor: anInteger [
	"Empty me, with room for anInteger entries, so that placing them never makes me grow, which would ask every key for its hash again (fullCheck)."
	| var capacity |
	capacity := 8.
	[ anInteger * 4 > (capacity * 3) ] whileTrue: [ capacity := capacity * 2 ].
	self setCapacity: capacity
]

{ #category : #'*Tessera-Objects' }
HashedCollection >> tesseraPlace: aSlot [
	"Store aSlot — a Set's member, a Dictionary's Association — where its key's hash puts it, and answer true; false, and nothing stored, where I hold an equal key."
	| index |
	index := self scanFor: (self keyOfSlot: aSlot).
	(array at: index) isNil ifFalse: [ ^ false ].
	array at: index put: aSlot.
	tally := tally + 1.
	^ true
]

{ #category : #'*Tessera-Objects' }
HashedCollection >> tesseraKeep: someSlots [
	"Store someSlots in my first free places, whatever their keys' hashes: they are held, counted and enumerated, and not found."
	| var index |
	index := 0.
	someSlots do: [ :each |
		index := index + 1.
		[ (array at: index) isNil ] whileFalse: [ index := index + 1 ].
		array at: index put: each.
		tally := tally + 1 ]
]
