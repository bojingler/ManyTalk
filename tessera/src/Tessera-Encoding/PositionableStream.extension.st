Extension { #name : #PositionableStream }

{ #category : #'*Tessera-Encoding' }
PositionableStream >> tesseraLeft [
	"How many elements I hold behind my position (TesseraTce, which believes no count beyond it)."
	^ readLimit - position
]

{ #category : #'*Tessera-Encoding' }
PositionableStream >> tesseraTake: aCount [
	"Whether a decoder may take aCount elements more from me: any number, but from a TesseraBoundedReader."
	^ true
]
