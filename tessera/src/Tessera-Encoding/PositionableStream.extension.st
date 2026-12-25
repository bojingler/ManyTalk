Extension { #name : #PositionableStream }

{ #category : #'*Tessera-Encoding' }
PositionableStream >> tesseraLeft [
	"How many elements I hold behind my position (TesseraTce, which believes no count beyond it)."
	^ readLimit - position
]
