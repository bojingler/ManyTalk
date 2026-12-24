"An Error whose messageText prints an object of the program's, a CachingPrintFixture, for
SelectedRegionTest and ToolSessionTest (slice WS-RG)."
Class {
	#name : #CachingTextErrorFixture,
	#superclass : #Error,
	#instVars : [ 'printed' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
CachingTextErrorFixture >> printed: anObject [
	printed := anObject
]

{ #category : #accessing }
CachingTextErrorFixture >> messageText [
	^ 'failed with ' , printed printString
]
