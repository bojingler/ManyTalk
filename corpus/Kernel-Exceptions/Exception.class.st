"I am the root of the exception hierarchy. Signalling is synchronous within the logical process
(spec §5.1): signal searches the handler frames (on:do: activations) of the current process from
the signal point outward, and the handler block runs above the signal context, so the signalling
activation is still intact when a handler decides. The handler then chooses one control
transfer: return: (unwind to the on:do: and answer a value there), retry / retryUsing: (unwind
and evaluate the protected block, or another block, again), resume: (answer a value from the
signal send, resumable exceptions only), pass / outer (hand the exception to the next enclosing
handler), or invokeRestart: (choose a recovery that code around the signal has established with
withRestart:do:). Falling off the end of a handler block is return: of its value. A signal of a handler
block asks the handlers that the block sets up and then those that enclose the on:do: of its handler; those
between that on:do: and the first signal point have been passed over and are not asked (§5.5.5). Unwinding runs
ensure: and ifCurtailed: blocks (§8.3). A language exception never undoes preceding ordinary
mutations (§5.1).

outer signals a resumable exception again: a handler reached through it resumes the outer
expression and sees the restarts around it. pass signals nothing: the next handler handles the
signal that the passing one handled, which does not go on. outer of an exception that is not
resumable is pass (§5.5.5).

restarts describes the restarts that the signal sees, hasRestart: asks for one by name, and
invokeRestart:, invokeRestart:with: and invokeRestart:withArguments: choose one: the stack unwinds
to the withRestart:do: expression, whose value the restart's block then answers. A resumable
exception has a restart of its own, #resume, which is what resume: does. All of them serve the
process that signals the exception, while the signal lasts; elsewhere they signal CannotReturn
(§5.5.6). An answer plan and a supervising process find #resume on offer where my signal can be
resumed and the escape schema of my very class names the kind of the value, #resumption : #scalar
for instance (§19.12.3; ExceptionEscapeSchema). Of the kernel's classes ZeroDivide alone names one.

A handler that has entered a transaction and sends one of these to its exception inside the block
leaves the transaction, and what the block did is discarded; so does a handler in a transaction that
chooses a restart outside it (§18.5; the class comment of Transaction).

When no handler accepts the exception, defaultAction runs in the signalling context and its
result is the value of signal. For an exception that has left a transaction it runs outside the outermost
one, and its result is lost: the expression of that transaction signals TransactionFailure with the
exception as its cause (§18.2). The control transfers are primitives of the interpreter; the
per-exception handler bookkeeping is runtime-protected state, not an instance variable.
signalContext is the activation that sent signal, or nil where the exception lies in another
owner's storage that the signaller writes under a lease (a settled child's exception, §4.21.9): no
context enters that owner's graph. A copy of a signalled exception is unsignaled and has none
(§28.2). cause is the exception the receiver was
signalled because of (signal:cause:, cause:), nil otherwise; like signalContext it is a
runtime-handled exception-control field (§19.11.1) that escape schemas do not declare, and the
trusted encoder encodes the chain into a FailureDescription under the schema's causalLimit,
cutting cycles by identity (ADR-011 F.2, F-34.3-183). lapsedOffer, the third such field, is the
runtime's: an exception that was reconstructed beyond a boundary answers the offer that lapsed there
(OfferDescription, §19.12.11), and the cause of a ScopeFailure the one with which the scope's body failed,
until it is signalled again (§10.8).

Since slice WS-L1a also ANSI's tag (tag: sets it; else messageText), kept in a table of the current
process's beside the exception rather than in a slot, so that the layout and the escape schemas
stay as they are and a tag never crosses a boundary (an abort undoes a tag: inside the attempt;
TransactionFailure, IndependentFailure and CodeChangeRefused, which answer a tag of their own,
refuse tag:); isNested, whether an enclosing handler would
handle the receiver too, read from the handler frames without running one; and resignalAs:,
which unwinds to the signal environment and signals a replacement there, the active handler
armed again.
description answers the signaller's text, read from the field, else the class's name.

Crossing an abort boundary (§18) converts an exception through its escape schema (§19.11),
declared in the class header as #escapeSchema with a tag, a delivery mode (#typed or
#descriptive), payload fields with representation kinds (§19.11.4), explicit omissions with
reconstruction defaults, and a causal limit. The runtime extracts declared fields directly;
no method of the exception runs (§19.11.5). A reconstructed exception is fresh and
non-resumable. A concrete exception class without a schema remains usable within its domain and
is delivered descriptively across restricted boundaries (§33.3). ExceptionEscapeSchema describes
established schemas."
Class {
	#name : #Exception,
	#superclass : #IdentityObject,
	#instVars : [ 'messageText', 'signalContext', 'cause', 'lapsedOffer' ],
	#classVars : [ 'local Tags := [ WeakIdentityKeyDictionary new ]' ],
	#escapeSchema : { #tag : #Exception, #delivery : #descriptive, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil }, #causalLimit : 16 },
	#category : 'Kernel-Exceptions'
}

{ #category : #signalling }
Exception class >> signal [
	^ self new signal
]

{ #category : #signalling }
Exception class >> signal: aString [
	^ self new signal: aString
]

{ #category : #signalling }
Exception class >> signal: aString cause: anException [
	"Signal a new instance whose cause is anException (ADR-011 F.2): the failure this one is
	reported because of, encoded as its cause chain across a boundary."
	^ self new cause: anException; signal: aString
]

{ #category : #'handler selection' }
Exception class >> handles: anException [
	^ anException isKindOf: self
]

{ #category : #'handler selection' }
Exception class >> , anotherExceptionSelector [
	^ ExceptionSet with: self with: anotherExceptionSelector
]

{ #category : #signalling }
Exception >> signal [
	"Search the handler frames of the current process for one that handles the receiver and
	run its handler block above this activation. The primitive fails when no handler accepts
	the receiver; then defaultAction runs and its result is answered. The primitive answers the
	value a handler resumes with."
	<primitive: #exceptionSignal>
	^ self defaultAction
]

{ #category : #signalling }
Exception >> signal: aString [
	messageText := aString.
	^ self signal
]

{ #category : #'handler control' }
Exception >> return: anObject [
	"Unwind to the on:do: activation whose handler is running (running ensure: blocks on the
	way) and make anObject its value. While no handler of the receiver is running nothing is
	unwound, and the send signals CannotReturn (signalNotActive:, §5.5.6): so in a cleanup of a
	cancellation, or of a transaction's abortive exit, for an exception whose handler was running as
	that exit began (§8.3, §18.4).
	A transaction that the handler has entered and that this leaves is abandoned (§18.5): anObject
	is then older than the transaction or a completed value, or the send signals
	TransactionBoundaryError. So for the other three."
	<primitive: #exceptionReturn>
	^ self signalNotActive: #return:
]

{ #category : #'handler control' }
Exception >> return [
	^ self return: nil
]

{ #category : #'handler control' }
Exception >> retry [
	"Unwind to the on:do: activation and evaluate its protected block again, with the handler
	re-established. Outside an active handler: CannotReturn, as return: says."
	<primitive: #exceptionRetry>
	^ self signalNotActive: #retry
]

{ #category : #'handler control' }
Exception >> retryUsing: aBlock [
	"Unwind to the on:do: activation and evaluate aBlock in place of its protected block, with
	the handler re-established. Outside an active handler: CannotReturn, as return: says. Inside a
	transaction that the handler has entered, the transaction is abandoned, and aBlock, which may be
	a literal there, reads what its variables of the transaction held at the send (§18.5)."
	<primitive: #exceptionRetryUsing>
	^ self signalNotActive: #retryUsing:
]

{ #category : #'handler control' }
Exception >> resume: anObject [
	"Discard the handler activation and answer anObject from the signal send. A reconstruction
	has no signal point to resume, whatever a subclass answers to isResumable, so the runtime refuses it first
	(primRequireSignalToResume): one delivered across a transaction's abort boundary signals
	TransactionBoundaryError (§18.3), one reconstructed from a future's failure description
	ProtectedSemanticsError (F-34.3-185). Any other exception whose signal has ended signals
	CannotReturn, resumable or not, and its class is not asked (§5.5.6). While the signal lasts,
	in a handler as in the default action, one that is not resumable is refused with an Error."
	self primRequireSignalToResume.
	self isSignalResumable ifFalse: [ ^ self error: self class name, ' is not resumable' ].
	^ self primResume: anObject
]

{ #category : #'handler control' }
Exception >> resume [
	^ self resume: nil
]

{ #category : #'handler control' }
Exception >> pass [
	"Hand the receiver to the next enclosing handler, as if the running one had not accepted it: I
	do not return. If that handler resumes, the value is that of the original signal send, and so
	is the value of the default action where there is no such handler (§5.5.5), unless I have left a
	transaction on the way (§18.2; TransactionFailure). Outside an active handler: CannotReturn, as return:
	says."
	<primitive: #exceptionPass>
	^ self primAnswer: self defaultAction
]

{ #category : #'handler control' }
Exception >> outer [
	"Signal the receiver again to the handlers that enclose the running one. If one of them
	resumes, its value is answered here, in the inner handler; if it returns or retries, the inner
	handler is unwound with everything else; if there is none, I answer what the default action
	answers. An exception that is not resumable is passed (§5.5.5). Outside an active handler:
	CannotReturn, as return: says. Inside a transaction that the handler has entered I do not
	return: the transaction is discarded first, and the outer handlers receive a reconstruction
	(§18.5). When none takes it and its default action returns, the transaction's expression signals
	TransactionFailure (§18.2)."
	^ self isSignalResumable ifTrue: [ self primOuter ] ifFalse: [ self pass ]
]

{ #category : #restarts }
Exception >> restarts [
	"The restarts that a handler of the receiver can choose (§5.5.3): an Array of
	RestartDescription, innermost first, one for each name. They are those that the process has
	established around the signal, before or within the handler's protected block; the one of the
	signal itself, #resume, is the first when the receiver is resumable."
	| rows standard found |
	rows := self primRestarts.
	standard := rows first.
	found := OrderedCollection new.
	standard ifTrue: [ found add: RestartDescription standard ].
	2 to: rows size by: 5 do: [ :i |
		(standard and: [ (rows at: i) == #resume ]) ifFalse: [
			found add: (RestartDescription
				name: (rows at: i)
				reportText: (rows at: i + 1)
				parameterCount: (rows at: i + 2)
				parameters: (rows at: i + 3)
				abandonsTransaction: (rows at: i + 4)) ] ].
	^ found asArray
]

{ #category : #restarts }
Exception >> hasRestart: aName [
	"Whether a restart named aName can be chosen. The name alone counts: whether the receiver can be
	resumed is what isResumable answers (§5.5.5)."
	^ self restarts anySatisfy: [ :each | each name == aName ]
]

{ #category : #restarts }
Exception >> invokeRestart: aName [
	"Choose the restart aName, which takes no argument; see invokeRestart:withArguments:."
	^ self transferToRestart: aName arguments: (Array new: 0)
]

{ #category : #restarts }
Exception >> invokeRestart: aName with: anObject [
	"Choose the restart aName, which takes one argument; see invokeRestart:withArguments:."
	^ self transferToRestart: aName arguments: (Array with: anObject)
]

{ #category : #restarts }
Exception >> invokeRestart: aName withArguments: anArray [
	"Choose the innermost restart named aName (§5.5.4): unwind to its withRestart:do: expression,
	running the ensure: blocks on the way, evaluate its block there with the arguments, and make
	that block's value the value of the expression. I do not return. #resume of a resumable
	exception is resume:. When there is no such restart, or it takes another number of arguments,
	nothing is unwound and RestartSelectionError is signalled here, so that a handler may choose
	otherwise. A restart outside a transaction that this point is in abandons that transaction
	(§18.5; RestartDescription >> abandonsTransaction). The arguments must be able to leave it, as
	the class comment of Transaction says, or TransactionBoundaryError is signalled here. So it is for a
	name that only my lapsedOffer has, when I have left the transaction whose restart it was."
	^ self transferToRestart: aName arguments: anArray asArray
]

{ #category : #private }
Exception >> transferToRestart: aName arguments: anArray [
	"The primitive answers only when it found nothing to transfer to. A restart of the transaction that
	I left is no choice, though the offer still names it (§18.3, §18.5)."
	| parameterCount offer |
	parameterCount := self
		primInvokeRestart: aName
		withArguments: anArray
		standard: (aName == #resume and: [ self isSignalResumable ]).
	offer := self lapsedOffer.
	(parameterCount isNil and: [ (offer isMemberOf: OfferDescription) and: [ offer endedWithTransaction: aName ] ])
		ifTrue: [ ^ TransactionBoundaryError signal: 'the restart ' , aName printString
			, ' ended with the transaction that offered it' ].
	^ RestartSelectionError signalFor: aName taking: parameterCount given: anArray size
]

{ #category : #private }
Exception >> primInvokeRestart: aName withArguments: anArray standard: aBoolean [
	"Transfer to the restart, or to the signal itself when aBoolean says that aName means its own.
	Answer nil when no restart has the name, and the number of its parameters when anArray has
	another size."
	<primitive: #restartInvoke>
	^ self signalNotActive: #invokeRestart:
]

{ #category : #private }
Exception >> primRestarts [
	"Whether the signal of the receiver can be resumed, then five elements for each restart around it,
	innermost first: name, report text, number of parameters, offer declaration, and whether it lies
	outside a transaction that contains the signal."
	<primitive: #exceptionRestarts>
	^ self signalNotActive: #restarts
]

{ #category : #private }
Exception >> primOuter [
	"The search of outer for a resumable exception, a signal of its own."
	<primitive: #exceptionOuter>
	^ self primAnswer: self defaultAction
]

{ #category : #private }
Exception >> primAnswer: anObject [
	"Unwind to the receiver's signal and make anObject the value of its expression, whether or not
	the receiver is resumable: the value of a default action after pass or outer."
	<primitive: #exceptionAnswer>
	^ self signalNotActive: #pass
]

{ #category : #'handler control' }
Exception >> resignalAs: replacementException [
	"ANSI's resignalAs: (§5.5.4; the library audit's row), sent in a handler of the receiver:
	unwind to the receiver's signal environment — the handler's activations dropped, the ensure:
	and ifCurtailed: blocks among them run, the active handler armed again — and signal
	replacementException there, in place of the receiver: every handler of that environment sees
	it, the one that was active included, and what its signal answers is the value of the
	receiver's signal (or outer), whether or not the receiver is resumable. While no handler of the
	receiver is running, in its default action too, the send signals CannotReturn
	(signalNotActive:): re-signaling belongs to the handler that performs it (§5.5.5). A reconstruction,
	whose signal point is gone, is refused first, as resume: refuses it. Inside a transaction that
	the handler has entered, which it abandons, replacementException is one made before it, else
	TransactionBoundaryError (§18.5)."
	self primRefuseIfReconstructed.
	^ self primResumeEvaluating: [ replacementException signal ]
]

{ #category : #private }
Exception >> primResumeEvaluating: aBlock [
	"Unwind to the signal environment and evaluate aBlock there, its value the signal's."
	<primitive: #exceptionResumeEvaluating>
	^ self signalNotActive: #resignalAs:
]

{ #category : #'handler control' }
Exception >> isNested [
	"ANSI's isNested (§5.5.4), asked in a handler of the receiver: whether a handler enclosing the
	active one would handle the receiver too — whether outer would find a handler. The search
	stops at an abort boundary (§18.2) and, for an Error, at a task scope's boundary (§10.8). What an
	exception selector signals while it is asked goes to the handlers around its on:do: (§5.5.5)."
	<primitive: #exceptionIsNested>
	^ self signalNotActive: #isNested
]

{ #category : #private }
Exception >> enclosingHandlerSelectors [
	"The exception selectors of the handler frames below the active handler that an outer search
	would ask, innermost first. Nothing here sends it: isNested asked them itself up to 0.11, and an
	image that 0.11 built still does. It goes with the next runtime layout."
	<primitive: #exceptionEnclosingSelectors>
	^ self signalNotActive: #isNested
]

{ #category : #private }
Exception >> signalNotActive: aSelector [
	"The answer to a message that completes or forwards the handling of the receiver while no handler
	of it is running (§5.5.6): the receiver was never signalled, its signal has ended, its default
	action runs, its handler ended with the exit whose cleanup sends the message (§8.3, §18.4), or
	another process signalled it. There is no on:do: activation to complete, so it signals
	CannotReturn where it is sent, as a non-local return to a home that has returned does (§5.4),
	and transfers nothing. The messages that need the signal and no handler — resume: and those
	about restarts — work in the default action, and come here in the other cases."
	^ CannotReturn signal: aSelector , ' found no running handler of the exception'
]

{ #category : #'handler control' }
Exception >> defaultAction [
	"What happens when nobody handles the receiver: a plain Exception resumes with nil."
	^ nil
]

{ #category : #private }
Exception >> primResume: anObject [
	<primitive: #exceptionResume>
	^ self signalNotActive: #resume:
]

{ #category : #private }
Exception >> primRequireSignalToResume [
	"What resume: signals before it goes by isSignalResumable: the refusal of
	primRefuseIfReconstructed, else CannotReturn when the receiver is not signalled in this process.
	Answer nil while it is."
	<primitive: #exceptionResume>
	^ self signalNotActive: #resume:
]

{ #category : #private }
Exception >> primRefuseIfReconstructed [
	"Signal the runtime's refusal when the receiver is a reconstruction without resumption
	authority — TransactionBoundaryError for one reconstructed at an abort boundary,
	ProtectedSemanticsError for one reconstructed from a failure description (ADR-019 L.5) —;
	nil for any other exception, signalled or not."
	<primitive: #exceptionResume>
	^ nil
]

{ #category : #accessing }
Exception >> messageText [
	^ messageText ifNil: [ self description ]
]

{ #category : #accessing }
Exception >> signalerText [
	"The text the signaller gave (signal:, messageText:), nil when it gave none: the field that
	messageText and description read first (slice WS-L1a). Since description answers that text too,
	whether there is one is asked here, not by comparing messageText with description."
	^ messageText
]

{ #category : #accessing }
Exception >> messageText: aString [
	messageText := aString
]

{ #category : #accessing }
Exception >> description [
	"A textual description of the receiver (ANSI §5.5.1): the signaller's text when it gave one —
	read from the field, since messageText answers this description when it is nil (compatibility
	row P5) —, else the class's name. Subclasses with a text of their own answer it in place of
	the class's name (ZeroDivide, KeyNotFound, SubscriptOutOfBounds, MessageNotUnderstood)."
	^ messageText ifNil: [ self class name ]
]

{ #category : #accessing }
Exception >> tag [
	"ANSI's tag (§5.5.1): the object tag: gave the receiver, else its messageText. Subclasses that
	carry a tag of their own answer it (TransactionFailure, IndependentFailure, CodeChangeRefused)."
	^ (AllocationDomain workingDuring: [ Tags at: self ifAbsent: [ nil ] ]) ifNil: [ self messageText ]
]

{ #category : #accessing }
Exception >> tag: anObject [
	"Give the receiver anObject as its tag (Pharo's). The tag is kept beside the exception, in a
	table of the current process's (a local class variable holding a WeakIdentityKeyDictionary,
	ADR-021 F.1, ADR-023), not in a field: it does not change the exception's layout or its escape
	schema, and it does not cross a boundary (§19.11) or reach another process. A store inside a
	transaction attempt is undone with the attempt. An exception whose class answers a tag of its
	own — TransactionFailure, IndependentFailure and CodeChangeRefused, the failure's tag that
	handlers dispatch on — refuses tag: with InvalidArgument, rather than keep a tag it would never
	answer."
	(self class whichClassIncludesSelector: #tag) == Exception ifFalse: [
		^ InvalidArgument signal: self class name , ' answers a tag of its own: tag: cannot set it' ].
	"The table is the process's, and so is what it grows into, whatever is selected."
	AllocationDomain workingDuring: [ Tags at: self put: anObject ]
]

{ #category : #copying }
Exception >> postCopy [
	"A copy of me is an unsignaled exception (§28.2): of my class and with my fields, my cause among
	them, and with nothing of my signal."
	self forgetSignal
]

{ #category : #copying }
Exception >> deepCopyInto: copies [
	"A deep copy is as unsignaled as a copy (§28.2)."
	^ (super deepCopyInto: copies) forgetSignal
]

{ #category : #private }
Exception >> forgetSignal [
	"In a fresh copy: the signaller's activation is the original's signal environment. What else
	belongs to that signal, its handlers and restarts, the runtime finds by the exception's identity."
	signalContext := nil
]

{ #category : #accessing }
Exception >> signalerContext [
	"The activation that sent signal, as a logical Context (§28.1); nil before signalling."
	^ signalContext
]

{ #category : #accessing }
Exception >> signalContext [
	^ signalContext
]

{ #category : #accessing }
Exception >> cause [
	"The exception the receiver was signalled because of, or nil (ADR-011 F.2)."
	^ cause
]

{ #category : #accessing }
Exception >> cause: anException [
	"Record anException as the receiver's cause; usually through signal:cause:."
	cause := anException
]

{ #category : #accessing }
Exception >> lapsedOffer [
	"What the failing code offered when the failure left its process or transaction (§19.12.11), or ended the
	body of a TaskScope, where I am the cause of the ScopeFailure (§10.8): an OfferDescription; nil where it
	offered nothing, in any other exception that crossed no boundary, and where the offer could not be
	described (isOfferOmitted)."
	^ lapsedOffer == true ifTrue: [ nil ] ifFalse: [ lapsedOffer ]
]

{ #category : #testing }
Exception >> isOfferOmitted [
	"Whether the failing code offered restarts that could not be described, as memory for reporting was
	exhausted (§19.12.15, §27.6.4): lapsedOffer is nil then, and does not mean that nothing was offered.
	The failure's description says so, or the flag OFFER_OMITTED of its minimal record."
	^ lapsedOffer == true
]

{ #category : #testing }
Exception >> isResumable [
	"Whether the signal that I am in can be resumed (§5.5.5). A subclass may compute the answer. It is
	asked once, as the signal begins, before any handler is asked to take the exception, and only true is
	a yes. The answer is the signal's and holds until it ends: resume:, restarts, outer and an offer
	(§19.12.3) go by it, and so does whoever sends isResumable meanwhile, because the runtime answers
	that send before the method runs, in every subclass. A handler that needs another answer signals the
	exception again. A reconstruction cannot be resumed, whatever its class says (§18.3). Outside a signal
	the method runs, and it runs at every send if it names a primitive of its own; the messages above go by
	the signal's answer all the same."
	<primitive: #exceptionIsResumable>
	^ true
]

{ #category : #private }
Exception >> isSignalResumable [
	"What isResumable answered as my signal began, whatever a send of it runs now. False while the signal is
	asking, and outside a signal, where nothing can be resumed: the class is not asked for that."
	<primitive: #exceptionIsResumable>
	^ false
]

{ #category : #printing }
Exception >> printOn: aStream [
	aStream nextPutAll: self class name.
	messageText ifNotNil: [ :text | aStream nextPutAll: ': '; nextPutAll: text ]
]
