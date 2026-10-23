"I am a cascade receiver m1; m2; m3 (mt_syntax::ast::Expression::Cascade): the receiver of the
first message and every message — at least two — as SendNodes without a receiver, each sent to the
same receiver. Transcript show: 'a'; cr has the receiver Transcript and two messages. My span runs
from the receiver to the end of the last message. The receiver may be super (super foo; bar), never a
literal or a variable alone (the Parser rejects 3; foo)."
Class {
	#name : #CascadeNode,
	#superclass : #ProgramNode,
	#instVars : [ 'receiver', 'messages' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
CascadeNode class >> receiver: aNode messages: anArray start: aStart end: anEnd [
	^ self new setReceiver: aNode messages: anArray; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
CascadeNode >> setReceiver: aNode messages: anArray [
	receiver := aNode.
	messages := anArray
]

{ #category : #accessing }
CascadeNode >> receiver [
	"The receiver of every message."
	^ receiver
]

{ #category : #accessing }
CascadeNode >> messages [
	"The messages as SendNodes without a receiver, an Array of at least two."
	^ messages
]

{ #category : #testing }
CascadeNode >> isCascadeNode [
	^ true
]

{ #category : #testing }
CascadeNode >> isSuperSend [
	^ receiver isVariableNamed: #super
]

{ #category : #printing }
CascadeNode >> printOn: aStream [
	aStream nextPut: $(; print: receiver.
	messages do: [ :each | aStream nextPutAll: '; '; print: each ].
	aStream nextPut: $)
]
