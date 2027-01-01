"I am signalled by Object>>doesNotUnderstand: when message lookup fails. I carry the Message and
the receiver; both are working objects and are omitted from my escape schema, with the
reconstruction default nil (§19.11.6). The selector, a Symbol, is a field of my own that message:
sets and the schema declares, so a reconstruction beyond an abort boundary or from a future's
failure description (§19.11.8), which has no message, still names it: my description reads the
selector, never the message (slice WS-K39). I am resumable: the value a handler resumes with
becomes the value of the failed send. Where a number asked an operand that is no number to take part in
its arithmetic (3 + 'a' sends the operand adaptToInteger:andSend:), my messageText says that, in place of
a message that the program never wrote. sendAgain gives that value by sending the message once more,
for a handler that has seen to the missing method meanwhile."
Class {
	#name : #MessageNotUnderstood,
	#superclass : #Error,
	#instVars : [ 'message', 'receiver', 'selector' ],
	#escapeSchema : { #tag : #MessageNotUnderstood, #delivery : #typed, #fields : { #messageText : #immutableText, #selector : #immutableText }, #omitting : { #signalContext : nil, #message : nil, #receiver : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #accessing }
MessageNotUnderstood >> message [
	"The Message that was not understood; nil in a reconstruction, which omits it."
	^ message
]

{ #category : #accessing }
MessageNotUnderstood >> message: aMessage [
	"Keep aMessage and its selector, the part of it that crosses a boundary."
	message := aMessage.
	selector := aMessage ifNotNil: [ :m | m selector ]
]

{ #category : #accessing }
MessageNotUnderstood >> receiver [
	"The object that did not understand the message; nil in a reconstruction, which omits it."
	^ receiver
]

{ #category : #accessing }
MessageNotUnderstood >> receiver: anObject [
	receiver := anObject.
	self textOfArithmetic ifNotNil: [ :text | messageText := text ]
]

{ #category : #private }
MessageNotUnderstood >> textOfArithmetic [
	"What to say where a number asked my receiver, an operand that is no number, to take part in its
	arithmetic (Number, double dispatch), else nil. An operand that understands that of some kind of number
	gets nil as well: it has to be told the selector that it lacks. A Fraction and a ScaledDecimal ask an
	operand first whether it is one. Asked for every message that is not understood, so the selectors are
	compared one by one."
	| class |
	(selector == #adaptToInteger:andSend: or: [ selector == #adaptToFloat:andSend: or: [
		selector == #adaptToFraction:andSend: or: [ selector == #adaptToScaledDecimal:andSend: ] ] ]) ifFalse: [
			^ (selector == #isFraction or: [ selector == #isScaledDecimal ]) ifTrue: [
				selector , ' is a question for a number, not ' , (InvalidArgument kindOf: receiver) ] ].
	(message numArgs = 2 and: [ message arguments last isSymbol ]) ifFalse: [ ^ nil ].
	class := Behavior classOf: receiver.
	(#(#adaptToInteger:andSend: #adaptToFloat:andSend: #adaptToFraction:andSend: #adaptToScaledDecimal:andSend:)
		anySatisfy: [ :each | (Behavior lookupSelector: each in: class) notNil ]) ifTrue: [ ^ nil ].
	^ message arguments last , ' takes a number, not ' , (InvalidArgument kindOf: receiver)
]

{ #category : #accessing }
MessageNotUnderstood >> selector [
	"The selector of the message that was not understood, also in a reconstruction; nil for an
	instance never given a message."
	^ selector
]

{ #category : #accessing }
MessageNotUnderstood >> description [
	"Computed from the selector, which a reconstruction keeps: computed from the message, which
	it omits, messageText failed there with a MessageNotUnderstood of its own (slice WS-K39)."
	messageText ifNotNil: [ :text | ^ text ].
	^ selector isNil
		ifTrue: [ 'Message not understood' ]
		ifFalse: [ 'Message not understood: ' , selector ]
]

{ #category : #'handler control' }
MessageNotUnderstood >> sendAgain [
	"Unwind to the failed send, as resume: does, send its message to its receiver once more there, and
	make the answer the value of the send. The message is looked up from the receiver's class, so what a
	send to super did not find is looked for elsewhere now. If the receiver still does not understand
	it, a new exception is signalled there, and the handlers of the old one, the running one included,
	are asked again. That signal lies within the old one, whose send still waits for its value: a handler
	that repeats this without end nests one signal deeper each time, until the stack is used up. Sent in a handler of mine; elsewhere CannotReturn, as Exception >> resignalAs:
	says, and a reconstruction, whose send is gone, is refused as resume: refuses it (§18.3)."
	self primRefuseIfReconstructed.
	message isNil ifTrue: [ ^ self error: 'there is no message to send again' ].
	^ self primSendAgain: [ message sendTo: receiver ]
]

{ #category : #private }
MessageNotUnderstood >> primSendAgain: aBlock [
	"primResumeEvaluating:, with my own word for the refusal."
	<primitive: #exceptionResumeEvaluating>
	^ self signalNotActive: #sendAgain
]

{ #category : #testing }
MessageNotUnderstood >> isResumable [
	"A handler may answer the message with resume:."
	^ true
]
