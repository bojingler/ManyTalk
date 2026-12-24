"An object whose printOn: fails inside OwnedRegion allocateDuring: with a region it sealed, for ToolSessionTest (slice WS-RG): the handler of ToolSession >> printStringOf: then runs under a selection that refuses every allocation (section 4.12.2; ADR-018's amendment of the slice), and names the error all the same."
Class {
	#name : #ToolSessionRegionFixture,
	#superclass : #IdentityObject,
	#category : 'Web-Tools'
}

{ #category : #printing }
ToolSessionRegionFixture >> printOn: aStream [
	| region |
	region := OwnedRegion create.
	region allocateDuring: [
		TransferUnit define: region.
		#(1 2) at: 7 ]
]
