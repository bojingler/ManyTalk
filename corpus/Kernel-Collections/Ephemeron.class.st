"I am an ephemeron (ADR-023 A.2; Hayes, OOPSLA 1997): a key and a value part, the value held only
while the key is reached from somewhere other than an ephemeron's value part. Once nothing else
reaches my key, a collection may clear me — key and value together, both reading nil from then on,
and isCleared answering true —, so a value that refers back to its own key does not keep it alive.
WeakIdentityKeyDictionary keeps its entries in ephemerons. I am no Association, which is a value
class (ADR-009 P2): I am an identity object that the collector writes.

Entries (A.3; the owner's decision D47). The key is an identity object of any region or kind —
a process's or an actor's object, a region-0 object, a class, a protocol object such as an
ActorReference —; key:value: refuses nil and every value as the key with InvalidArgument before
anything is made: an immediate, true, false, a String, a Symbol or any other value, one that embeds
identity objects included, since a value has no allocation lifetime to end (§1.2). Since slice
WS-W2.2 the store of my key — instVarAt: 1 put:, which setKey:value: uses — refuses a value by the
object's header branch, never by isValue, which a class may redefine, so that neither reflection
nor a disguised value places one; nil is stored, as the collector clears it. The value part takes
any object, a value included, held while the key lives. I am made by key:value: only: new is
refused, an ephemeron without a key being cleared from the start. isCleared answers whether my key
is nil.

The contract (A.4), final whatever the runtime does:
1. While something else reaches my key — a temporary, a field, a frame of any process, a message,
   a queue, an undo log — I keep my key and my value part, which changes only by value:.
2. Once nothing but ephemerons' value parts reaches my key, any collection may clear me, and any
   allocation may start one, without a message: key and value read nil from then on and never
   return, and value: stores nothing into a cleared ephemeron. When, and whether, a given
   collection clears me is not promised. So may a transfer that leaves my key behind in its region
   (§4.17.4; TransferUnit).
3. Nothing is finalized: no message is sent when I am cleared (Companion §1.4), and no mourning
   queue exists (C.7).
4. Effects (§30.1): key, value and isCleared are managed reads of owned storage and value: a managed
   write, never pure or immutable reads, so no restricted Level 0 attempt reads me (ADR-023 C.4).
value and value: hold my key in a temporary while they read or write my value part, so that no
collection clears me between their test and their access.

What the runtime does is no promise, and no code may rely on it. Since slice WS-W2.2 I am of
#type #ephemeron, the heap's format kind 5 (ADR-023 D.1; runtime layout version 10): in a
process's or an actor's region a collection that finds nothing but ephemerons' value parts
reaching my key clears me — key and value part to nil together —, my value part kept until then
only through my key, so that a chain of ephemerons, each value part reaching the next key, lives
exactly as long as its first key is reached from elsewhere. In region 0 and in a shared region, in
lent storage — a region a borrow or a grant lends, a lease's fresh storage — and while my owner is
inside a transaction attempt, M8's runtime holds me strongly for that collection (B.2, C.2, C.3),
so that no validating reader, no borrower and no attempt sees a clear; an image being loaded holds
every ephemeron strongly (D.6). The collector writes me in its round and sends nothing (C.7). In
the first step, W1, I was an ordinary pair of the default normal shape holding both strongly. I am
an ordinary identity object of the region I am allocated in (C.1).

I take no subclass in M8: every reader refuses a class whose superclass is Ephemeron (A.6), whose
shape a subclass declared before my #ephemeron would not have followed."
Class {
	#name : #Ephemeron,
	#superclass : #IdentityObject,
	#type : #ephemeron,
	#instVars : [ 'key', 'value' ],
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
Ephemeron class >> key: anObject value: aValue [
	"An ephemeron whose key is anObject, an identity object, and whose value part is aValue, any
	object. nil and every value are refused as the key with InvalidArgument before anything is made
	(ADR-023 A.3, D47)."
	^ self basicNew setKey: anObject value: aValue
]

{ #category : #'instance creation' }
Ephemeron class >> new [
	"An ephemeron is made by key:value: (ADR-023 A.2): one without a key would be cleared from the
	start."
	^ self shouldNotImplement
]

{ #category : #initialization }
Ephemeron >> setKey: anObject value: aValue [
	"The one store of my key: nil and every value refused before it (ADR-023 A.3, D47) — here by
	isValue, and since slice WS-W2.2 by instVarAt:put:'s primitive too, which decides by the
	object's header branch, so that a class redefining isValue cannot pass."
	anObject isNil ifTrue: [ ^ InvalidArgument signal: 'nil cannot be the key of an Ephemeron' ].
	anObject isValue ifTrue: [ ^ InvalidArgument signal: self class name , ' refuses a value as its key (an instance of ' , anObject class name , '): a value has no lifetime to end' ].
	self instVarAt: 1 put: anObject.
	value := aValue
]

{ #category : #accessing }
Ephemeron >> key [
	"My key, or nil once I am cleared. A managed read."
	^ key
]

{ #category : #accessing }
Ephemeron >> value [
	"My value part while I am not cleared, nil once I am (ADR-023 A.4). The key, held in a
	temporary, keeps me from being cleared between the test and the read. A managed read."
	| current |
	current := key.
	current isNil ifTrue: [ ^ nil ].
	^ value
]

{ #category : #accessing }
Ephemeron >> value: anObject [
	"Replace my value part with anObject, any object, and answer it. A cleared ephemeron stays
	cleared and stores nothing: its entry has vanished and never returns (ADR-023 A.4 item 2). The
	key, held in a temporary, keeps me from being cleared between the test and the store. A managed
	write."
	| current |
	current := key.
	current isNil ifTrue: [ ^ anObject ].
	value := anObject.
	^ anObject
]

{ #category : #testing }
Ephemeron >> isCleared [
	"Whether my key is nil: a collection cleared me once nothing else reached my key (ADR-023
	A.3). A managed read."
	^ key isNil
]
