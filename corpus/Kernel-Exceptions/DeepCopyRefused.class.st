"I am signalled when a deep copy that reaches a remote object cannot be made as deepCopy promises
(branch TESSERA, ADR-T01 D.11; the decisions T53 to T57): a deep copy keeps nothing remote, and a
remote object's state is read from one snapshot at its home at one revision. Where that cannot
hold, the copy is refused rather than made otherwise. A graph without stand-ins is never refused.

My reason, a Symbol, says why; the extension that routes the remote object's class names its
reasons. TESSERA's: mutableRemoteInLocalGraph (a local deep copy met a stand-in of a mutable
remote object, whose state it cannot read at one revision with the rest), mutableRemoteOfOtherHome
(a snapshot reached a mutable object of another home), tooLarge, classMissing and shapeDiffers (a
class this image lacks or defines with other instance variables), and unreachable (the home did
not answer). My subject, a value, is what the reason concerns: a reference, a class name, a size.
isTransient tells whether a retry may succeed (the home unreachable, the attempt not admitted) or
the same graph is refused again (everything else).

deepCopyIfRefused: answers its block's value in place of the copy. An application that needs a
consistent copy of several mutable remote objects writes its own deep copy (ADR-T01 D.11 and
TESSERA's guide say how). An Error with a typed escape schema, like my neighbours', so that I
cross a transaction's boundary as myself."
Class {
	#name : #DeepCopyRefused,
	#superclass : #Error,
	#instVars : [ 'reason', 'subject', 'transient' ],
	#escapeSchema : { #tag : #DeepCopyRefused, #delivery : #typed, #fields : { #messageText : #immutableText, #reason : #completedValue, #subject : #completedValue, #transient : #scalar }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #signalling }
DeepCopyRefused class >> signalReason: aSymbol subject: aValue transient: aBoolean text: aString [
	"Refuse a deep copy for aSymbol, concerning aValue (a value: a reference, a class name, a
	size), transient when a retry may succeed; aString explains it to a reader."
	^ self new
		setReason: aSymbol subject: aValue transient: aBoolean;
		signal: aString
]

{ #category : #initialization }
DeepCopyRefused >> setReason: aSymbol subject: aValue transient: aBoolean [
	reason := aSymbol.
	subject := aValue.
	transient := aBoolean == true
]

{ #category : #accessing }
DeepCopyRefused >> reason [
	"Why the copy was refused, a Symbol the routing extension names."
	^ reason
]

{ #category : #accessing }
DeepCopyRefused >> subject [
	"What the reason concerns, a value: a reference, a class name, a size."
	^ subject
]

{ #category : #testing }
DeepCopyRefused >> isTransient [
	"Whether a retry may succeed; false when the same graph would be refused again."
	^ transient == true
]
