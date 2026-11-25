"I make the shipment instruction of TESSERA §1.2's example, class side only: for: anOrderId answers the instruction [#shipOrder, anOrderId], a tuple of values as an outbox instruction must be (edition 16 R8: kinds nil to 5 and 7; a declared value class has no form in edition 16 yet, decision T6)."
Class {
	#name : #TesseraShipOrder,
	#superclass : #IdentityObject,
	#category : 'Tessera-Examples'
}

{ #category : #instructions }
TesseraShipOrder class >> for: anOrderId [
	^ { #shipOrder. anOrderId }
]
