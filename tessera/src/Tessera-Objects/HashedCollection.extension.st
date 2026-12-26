Extension { #name : #HashedCollection }

{ #category : #'*Tessera-Objects' }
HashedCollection >> tesseraTake: anArray tally: anInteger [
	"anArray is my table from now on, with anInteger slots, each where scanFor: finds its key or a place that no scan needs (TesseraKeyTable)."
	array := anArray.
	tally := anInteger
]
