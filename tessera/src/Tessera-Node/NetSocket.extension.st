Extension { #name : #NetSocket }

{ #category : #'*Tessera-Node' }
NetSocket >> tesseraPull: milliseconds [
	"Read one more chunk behind the bytes buffered, waiting at most milliseconds (at least 1: the read primitive answers a time limit of 0 as passed before it reads): #data when bytes arrived, #none when none did in time, #closed at the end of the input or when the connection failed. Unlike poll:, it reads while bytes are buffered, which is how TesseraFrameReader completes a frame without waiting for it (the TESSERA session's TM3 design, slice 3c)."
	| chunk |
	open ifFalse: [ ^ #closed ].
	chunk := [ self class primRead: handle max: self class readChunkSize timeout: (milliseconds max: 1) ] on: NetError do: [ :e | e return: #[] ].
	chunk isNil ifTrue: [ ^ #none ].
	chunk size = 0 ifTrue: [ ^ #closed ].
	self append: chunk.
	^ #data
]
