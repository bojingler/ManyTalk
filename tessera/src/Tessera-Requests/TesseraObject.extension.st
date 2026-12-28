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

{ #category : #'*Tessera-Requests' }
TesseraObject class >> objectOfStandIn: aStandIn [
	"What a reference to a remote object is where it is made (RemoteStandIn class >> for:oid:timeline:; ADR-T01 D.4): in the code of a turn, or of a query, at the object's home, the object itself, as a reference among the arguments is; anywhere else aStandIn. So a reference that a turn makes to its own object is == to self (TESSERA §1.1.1)."
	^ TesseraTurn ask: (TesseraNamedObject of: aStandIn)
]

{ #category : #'*Tessera-Requests' }
TesseraObject class >> basicNew [
	"A new instance; in a turn one that has an OID of the home from the start, under which the turn publishes it if it reaches it (TESSERA §1.1.1; TesseraNewObject): its identityHash, and what a turn makes of it, is the object's for ever. One that the turn drops uses up its OID, which is burned."
	^ (TesseraTurn ask: (TesseraNewObject of: self)) ifNil: [ super basicNew ]
]

{ #category : #'*Tessera-Requests' }
TesseraObject >> shallowCopy [
	"A new object of my class that holds what I hold, with an identity of its own: in a turn an OID of the home (TesseraObject class >> basicNew)."
	| copy |
	copy := self class basicNew.
	1 to: (Behavior allInstanceVariableNamesOf: (Behavior classOf: self)) size do: [ :i | copy instVarAt: i put: (self instVarAt: i) ].
	^ copy
]
