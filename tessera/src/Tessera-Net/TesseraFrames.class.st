"I am the framing of TESSERA's connections between processes, class side only: a frame is its payload's length in four bytes, most significant first, the payload, and the payload's checksum C (the first 16 bytes of H, TESSERA's checksum), so that a damaged frame is found on read and refused (§7.3) — TesseraFrameError —, never acted on. A payload is at most maximumPayload bytes, the port's own bound (Appendix A gives none for the wire). frameOf: and payloadOf: build and read a whole frame; write:on: and readFrom:timeout: carry one over a NetSocket."
Class {
	#name : #TesseraFrames,
	#superclass : #IdentityObject,
	#category : 'Tessera-Net'
}

{ #category : #framing }
TesseraFrames class >> checksumOf: someBytes [
	"C, the first 16 bytes of H (SHA-384)."
	^ (TesseraSha384 digestOf: someBytes) copyFrom: 1 to: 16
]

{ #category : #framing }
TesseraFrames class >> frameOf: someBytes [
	"The frame of a payload: its length, itself, its checksum."
	someBytes size > self maximumPayload ifTrue: [ ^ TesseraFrameError new signal: 'a payload of ' , someBytes size printString , ' bytes is beyond the frame bound' ].
	^ (self headerOf: someBytes size) , someBytes , (self checksumOf: someBytes)
]

{ #category : #framing }
TesseraFrames class >> headerOf: aSize [
	"aSize in four bytes, the most significant first."
	^ ByteArray withAll: { (aSize bitShift: -24) bitAnd: 255. (aSize bitShift: -16) bitAnd: 255. (aSize bitShift: -8) bitAnd: 255. aSize bitAnd: 255 }
]

{ #category : #framing }
TesseraFrames class >> lengthOf: aHeader [
	"The payload length four header bytes give."
	^ ((((aHeader at: 1) * 256) + (aHeader at: 2)) * 256 + (aHeader at: 3)) * 256 + (aHeader at: 4)
]

{ #category : #bounds }
TesseraFrames class >> maximumPayload [
	"The largest payload: 16 MiB, room for a batch of entries at the entry bound (1 MiB each)."
	^ 16777216
]

{ #category : #framing }
TesseraFrames class >> payloadOf: aFrame [
	"The payload of a whole frame, its length and checksum verified."
	| size |
	aFrame size < 20 ifTrue: [ ^ TesseraFrameError new signal: 'a frame shorter than its envelope' ].
	size := self lengthOf: (aFrame copyFrom: 1 to: 4).
	aFrame size = (size + 20) ifFalse: [ ^ TesseraFrameError new signal: 'a frame whose length is not its own' ].
	^ self verified: (aFrame copyFrom: 5 to: 4 + size) checksum: (aFrame copyFrom: 5 + size to: aFrame size)
]

{ #category : #connections }
TesseraFrames class >> readFrom: aSocket timeout: milliseconds [
	"The next frame's payload, verified: a TesseraFrameError for a damaged frame or one beyond the bound, a NetError when the connection closes or the time passes first."
	| size payload |
	size := self lengthOf: (aSocket next: 4 timeout: milliseconds).
	size > self maximumPayload ifTrue: [ ^ TesseraFrameError new signal: 'a frame of ' , size printString , ' bytes is beyond the frame bound' ].
	payload := size = 0 ifTrue: [ ByteArray new ] ifFalse: [ aSocket next: size timeout: milliseconds ].
	^ self verified: payload checksum: (aSocket next: 16 timeout: milliseconds)
]

{ #category : #framing }
TesseraFrames class >> verified: aPayload checksum: someBytes [
	"aPayload when someBytes are its checksum; a TesseraFrameError otherwise (§7.3)."
	(self checksumOf: aPayload) = someBytes ifFalse: [ ^ TesseraFrameError new signal: 'a frame whose checksum does not match its payload' ].
	^ aPayload
]

{ #category : #connections }
TesseraFrames class >> write: someBytes on: aSocket [
	"Send someBytes as one frame."
	aSocket write: (self frameOf: someBytes)
]
