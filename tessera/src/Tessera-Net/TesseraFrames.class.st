"I am the framing of TESSERA's connections between processes, class side only: a frame is its payload's length in four bytes, most significant first, the payload, and the payload's checksum C (the first 16 bytes of H, TESSERA's checksum), so that a damaged frame is found on read and refused (§7.3) — TesseraFrameError —, never acted on. A payload is at most maximumPayload bytes, the port's own bound (Appendix A gives none for the wire). frameOf: and payloadOf: build and read a whole frame; TesseraChannelLink sends one, and TesseraFrameReader takes one from what arrived.

In a frame's place may stand a sign of life (sign; TM7's slice 7n): four bytes that give a length no frame has, and nothing behind them. It says that its sender lives and reads, and no more. The reader passes over it, so that nobody above the framing ever sees one; an empty payload is a frame like any other."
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
	"The frame of a payload: its length, itself, its checksum, put together in one buffer (a comma copies byte by byte, which a large payload feels)."
	| size frame |
	size := someBytes size.
	size > self maximumPayload ifTrue: [ ^ TesseraFrameError new signal: 'a payload of ' , size printString , ' bytes is beyond the frame bound' ].
	frame := ByteBuffer new: size + 20.
	frame replaceFrom: 1 to: 4 with: (self headerOf: size) startingAt: 1.
	frame replaceFrom: 5 to: size + 4 with: someBytes startingAt: 1.
	frame replaceFrom: size + 5 to: size + 20 with: (self checksumOf: someBytes) startingAt: 1.
	^ frame asByteArray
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

{ #category : #framing }
TesseraFrames class >> sign [
	"A sign of life, as it stands in a frame's place (my class comment)."
	^ #[255 255 255 255]
]

{ #category : #framing }
TesseraFrames class >> signLength [
	"What lengthOf: gives for a sign: far beyond maximumPayload."
	^ 4294967295
]

{ #category : #framing }
TesseraFrames class >> verified: aPayload checksum: someBytes [
	"aPayload when someBytes are its checksum; a TesseraFrameError otherwise (§7.3)."
	(self checksumOf: aPayload) = someBytes ifFalse: [ ^ TesseraFrameError new signal: 'a frame whose checksum does not match its payload' ].
	^ aPayload
]
