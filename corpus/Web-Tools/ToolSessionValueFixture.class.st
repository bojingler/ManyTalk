"Fixture of ToolSessionTest (ADR-021 D.2; section 28.3, section 1.10): a value class of one field, so that a code.save of a protected semantic operation — =, ==, hash or identityHash — is refused before effect by behaviorInstallMethod (ProtectedSemanticsError) on a class nothing else uses. Built by x: over basicNew and complete; no =, hash or new of its own (section 1.7.4)."
Class {
	#name : #ToolSessionValueFixture,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #x ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
ToolSessionValueFixture class >> x: anInteger [
	^ self basicNew setX: anInteger; complete
]

{ #category : #initialization }
ToolSessionValueFixture >> setX: anInteger [
	x := anInteger
]

{ #category : #accessing }
ToolSessionValueFixture >> x [
	^ x
]
