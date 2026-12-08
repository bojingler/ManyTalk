Extension { #name : #TesseraObject }

{ #category : #'*Tessera-Requests' }
TesseraObject class >> remoteForward: aSelector arguments: anArray to: aStandIn [
	"A stand-in's message that the stand-ins' protocol does not answer (ADR-T01 D.2, D.5): to its home, through the router."
	^ TesseraRouter forward: aSelector arguments: anArray to: aStandIn
]

{ #category : #'*Tessera-Requests' }
TesseraObject class >> remoteCopyOf: aStandIn mode: aSymbol in: copies [
	"A stand-in's copy (ADR-T01 D.11; the decisions T53 to T57): deepCopy (#deep), level1Copy (#level1), or a local deep copy meeting it (#inGraph), made by TesseraCopier from one snapshot at the home and the closures of deeply immutable objects, or refused with DeepCopyRefused."
	^ TesseraCopier copyOf: aStandIn mode: aSymbol in: copies
]
