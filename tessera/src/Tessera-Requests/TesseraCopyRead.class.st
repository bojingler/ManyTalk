"I am the staged read of a copy (ADR-T01 D.11; TesseraCopier class >> stagedCopyOf:in:): a deep copy that meets a stand-in inside a transaction signals me for the object's #yourself. A TESSERA turn — a request's evaluation or a strict query's — handles me as any TesseraStagedRead (TesseraHome evaluate:in:, perform:on:with:in:): the staged copy of a declared deeply immutable object, or the turn's rejection. Where no turn handles me the transaction is someone else's, an application's Transaction atomic: around a deep copy, in which the object's home cannot be asked (sends to actors are refused before effect): my defaultAction answers #(#outsideTurn), and the copier refuses the copy with #insideTransaction, where a TesseraStagedRead would signal TesseraUndeclaredRead."
Class {
	#name : #TesseraCopyRead,
	#superclass : #TesseraStagedRead,
	#category : 'Tessera-Requests'
}

{ #category : #handling }
TesseraCopyRead >> defaultAction [
	"No turn handles me: the transaction is not a TESSERA turn."
	^ #(#outsideTurn)
]
