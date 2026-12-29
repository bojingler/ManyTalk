"I am a home whose machine has met the credential of the identity authority that a test tells me, and no other (TesseraSendAgainTest). A node's loop tells a home so by trustIs:, over a port to a loop, which the test's log has not."
Class {
	#name : #TesseraToldHomeFixture,
	#superclass : #TesseraHome,
	#category : 'Tessera-Requests-Tests'
}

{ #category : #requests }
TesseraToldHomeFixture >> meet: aSignedCredential [
	"From now on I verify the authority's statements under aSignedCredential alone."
	signers := { TesseraCredential fromSigned: aSignedCredential }.
	^ nil
]
