Extension { #name : #NetSocket }

{ #category : #'*Tessera-Net' }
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

{ #category : #'*Tessera-Net' }
NetSocket >> tesseraWrite: aByteArray within: milliseconds [
	"Send what the connection takes of aByteArray within milliseconds, 0 for what it takes at once, and answer how many bytes it took: the others are the sender's to send again (TesseraChannelLink flushAt:). For a secured connection, on which a byte counts once it is sealed (netWrite); write: waits for all of them, 30 s if need be. NetError where the connection ended."
	open ifFalse: [ ^ NetError signal: 'the connection is closed' ].
	aByteArray size = 0 ifTrue: [ ^ 0 ].
	^ self class primWrite: handle bytes: aByteArray timeout: milliseconds
]
