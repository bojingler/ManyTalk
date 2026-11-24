Extension { #name : #TesseraObject }

{ #category : #'*Tessera-Requests' }
TesseraObject class >> remoteForward: aSelector arguments: anArray to: aStandIn [
	"A stand-in's message that the stand-ins' protocol does not answer (ADR-T01 D.2, D.5): to its home, through the router."
	^ TesseraRouter forward: aSelector arguments: anArray to: aStandIn
]
