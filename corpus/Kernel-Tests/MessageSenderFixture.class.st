"An actor that answers who sent its turn's message (MessageSenderTest)."
Class {
	#name : #MessageSenderFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'noted' ],
	#category : 'Kernel-Tests'
}

{ #category : #'actor behaviour' }
MessageSenderFixture class >> newActorBehaviour: anObject [
	^ self new
]

{ #category : #requests }
MessageSenderFixture >> sender [
	"{ writer. origin } of who sent this message, and the same as a child of the turn sees it."
	| child |
	child := [ { ChangeJournal writerOfSender. ChangeJournal originOfSender } asReadOnlyCopy ] future value.
	^ { ChangeJournal writerOfSender. ChangeJournal originOfSender. child. ChangeJournal isSentByWorkspaceEvaluation } asReadOnlyCopy
]

{ #category : #requests }
MessageSenderFixture >> senderOfRequestTo: anActorReference [
	"What another actor is told of me."
	^ (anActorReference request: #sender) value
]

{ #category : #requests }
MessageSenderFixture >> note [
	"The same of a message that nobody waits for."
	noted := self sender
]

{ #category : #requests }
MessageSenderFixture >> noted [
	^ noted
]
