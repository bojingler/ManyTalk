"A sources writer for tests, asked in the process of whoever asks, as by an endpoint or a session of the tools that has no actor for it. What it is given and what it answers has to be able to go to another process, as in the product, where the writer is an actor: if it can't, the error is the actor's. To the requests that silent: names I give no answer, as an actor that fails."
Class {
	#name : #SourcesWriterBeside,
	#superclass : #SourcesWriter,
	#instVars : [ 'silent' ],
	#category : 'Web-Tools'
}

{ #category : #requests }
SourcesWriterBeside >> silent: someSelectors [
	silent := someSelectors
]

{ #category : #requests }
SourcesWriterBeside >> perform: aSelector withArguments: someArguments [
	(silent notNil and: [ silent includes: aSelector ]) ifTrue: [ ^ self error: 'out of order' ].
	someArguments do: [ :each | self cross: each ].
	^ self cross: (super perform: aSelector withArguments: someArguments)
]

{ #category : #requests }
SourcesWriterBeside >> cross: anObject [
	"anObject, which goes to another process and comes back. Inside a transaction, where no actor can be asked, it stays."
	Transaction isActive ifTrue: [ ^ anObject ].
	^ (Task execute: [ anObject ]) value
]
