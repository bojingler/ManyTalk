"I am the safe description of a failure that crossed a restricted boundary (spec §19.11, §9.5;
ADR-011 C.2, F.2): what the trusted encoder produced from the exception's escape schema with raw
slot reads — no accessor, printer or equality method of the exception ran (§19.11.5,
F-34.3-175). I carry the tag name and the schema object that is the nominal tag identity
(§19.11.2, ExceptionEscapeSchema >> tagIdentity), the exception class name, the delivery mode
(#typed, #descriptive or #minimal), the message text, the encoded fields as (name, value) pairs,
the cause chain bounded by the schema's causalLimit (F-34.3-183) — in the outcome of a process and
where a failure leaves a transaction or a callback in one also the child failures of a structured
failure, whether that is what I describe or one of its causes (§19.11.9), and the cancellation of a process that failed while it was being cancelled
(retainsCancellation, §8.9) —, whether a field was omitted or a text, a sequence or the causes were
truncated (never claimed faithful, §19.8), and the §27.6.4 reason and
origin when I stand for a minimal failure. lapsedOffer describes the restarts that were on offer
where the failure left its process or transaction (OfferDescription, §19.12.11).

The summary of such an offer is one of us as well. It is made for every process, so it shows less: a
field whose value not everybody may have carries what the schema declares instead and is named in
withheld, and where the schema declares nothing the summary has no fields at all (isFallback). It
always knows the exceptionClass (§19.12.3).

My fields hold at most 65536 nodes and 16 MiB (§19.8). Every field and element is a node, and so is
every field of a value among them; the bytes are the contents of texts, byte sequences and numbers,
eight bits of a number to a byte. Each distinct value counts once, however often it occurs and
however it was built, so that values that are == meet a limit alike (§1.4). A value that does not
fit is left out whole, and I am then descriptive, truncated and omitted.

I am a read-only identity object (tag VALUE) admissible for repeated observation (§19.11.10):
every observer may read me and I pass every boundary. reconstruct answers a fresh, non-resumable
exception of the declared class for a typed description (§19.11.8, F-34.3-176, F-34.3-185) and
nil for a descriptive one, which is delivered as IndependentFailure instead (F-34.3-182).
FailureDescription class >> of: runs the encoder on an exception the caller may read, for tests
and for the construction of Outcomes; at a child's settlement the runtime runs it itself
(mt_facilities::failure, AllocationClass Reporting)."
Class {
	#name : #FailureDescription,
	#superclass : #IdentityObject,
	#instVars : [ 'tag', 'schema', 'className', 'delivery', 'messageText', 'fields', 'causes', 'omitted', 'truncated', 'reason', 'origin', 'lapsedOffer', 'exceptionClass', 'withheld' ],
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
FailureDescription class >> new [
	"Descriptions are produced by the trusted encoder at settlement, never created directly."
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
FailureDescription class >> of: anException [
	"The description the trusted encoder produces for anException (ADR-011 F.2), as a child's
	settlement would: through the escape schema of anException's exact class, reading declared
	fields by position, admitting values and surviving references only, bounding texts,
	sequences and the cause chain. Answers a SmallInteger-encoded minimal failure when the
	description cannot be allocated (§27.6.4)."
	<primitive: #failureEncode>
	^ InvalidArgument signal: 'of: takes an Exception the current process may read'
]

{ #category : #accessing }
FailureDescription >> tag [
	"The tag name Symbol: the schema's #tag, or the class name when delivered descriptively."
	^ tag
]

{ #category : #accessing }
FailureDescription >> schema [
	"The ExceptionEscapeSchema that is the nominal tag identity (§19.11.2), or nil for a class without a schema."
	^ schema
]

{ #category : #accessing }
FailureDescription >> className [
	^ className
]

{ #category : #accessing }
FailureDescription >> delivery [
	"#typed, #descriptive or #minimal; #fallback in the summary of an offer that has no fields."
	^ delivery
]

{ #category : #accessing }
FailureDescription >> messageText [
	"The encoded message text, or nil."
	^ messageText
]

{ #category : #accessing }
FailureDescription >> fields [
	"The encoded payload: a read-only Array of (field Symbol, value) pairs in schema order, or
	nil for a class without a schema."
	^ fields
]

{ #category : #accessing }
FailureDescription >> fieldAt: aSymbol ifAbsent: aBlock [
	"The encoded value of the field aSymbol, or the value of aBlock when the field was not
	encoded (omitted, inadmissible or undeclared)."
	fields ifNil: [ ^ aBlock value ].
	fields do: [ :pair | (pair at: 1) == aSymbol ifTrue: [ ^ pair at: 2 ] ].
	^ aBlock value
]

{ #category : #accessing }
FailureDescription >> causes [
	"The encoded cause chain: a read-only Array of FailureDescriptions, nearest cause first. In the
	outcome of a process, and where a failure left a transaction or a callback in one, the failures
	that a structured failure retained of its children follow (StructuredFailure >> failures), with
	their own causes, and last, when I retain a cancellation (retainsCancellation), one that stands
	for it. A cause has no causes itself but the failures of its children, when it is a structured failure: the
	failure of a parallel collection in the body of a scope, for example. All such failures together are at most
	sixteen, those of the outermost exception first (§27.6.6); a description that lacks some isTruncated."
	^ causes
]

{ #category : #accessing }
FailureDescription >> reason [
	"The §27.6.4 reason Symbol of a minimal failure. In the summary of an offer that has no fields the
	first cause: #noSchema, the class of the exception declares none; #withheldField, not everybody may
	have the value of a field and the schema names no alternative; #tooLarge, a value does not fit and
	the schema names no alternative (§19.12.3). Else nil."
	^ reason
]

{ #category : #accessing }
FailureDescription >> origin [
	^ origin
]

{ #category : #accessing }
FailureDescription >> lapsedOffer [
	"The OfferDescription of the restarts that were on offer where the failure left its process or
	transaction (§19.12.11); nil where there was none, and where it could not be described
	(isOfferOmitted)."
	^ lapsedOffer == true ifTrue: [ nil ] ifFalse: [ lapsedOffer ]
]

{ #category : #testing }
FailureDescription >> isOfferOmitted [
	"Whether restarts were on offer and could not be described, as memory for reporting was exhausted
	(§19.12.15, §27.6.4): lapsedOffer is nil then, and does not mean that nothing was offered. A
	minimal failure has this from the flag OFFER_OMITTED of its record, which needs no memory."
	^ lapsedOffer == true
]

{ #category : #accessing }
FailureDescription >> exceptionClass [
	"In the summary of an offer the exact class of the exception (§19.12.3); nil in every other
	description, which names the class (className)."
	^ exceptionClass
]

{ #category : #accessing }
FailureDescription >> withheld [
	"The names of the fields that carry an alternative instead of their value, because I am the summary
	of an offer and not everybody may have the value (§19.12.3)."
	^ withheld ifNil: [ Array new: 0 ]
]

{ #category : #testing }
FailureDescription >> retainsCancellation [
	"Whether I describe the failure of a process whose own cancellation was under way: the failure
	took the place of the cancelled outcome, and the process ended as failed (§8.3, §8.9)."
	^ causes notNil and: [
		causes anySatisfy: [ :each | each className == #CancellationDescription ] ]
]

{ #category : #testing }
FailureDescription >> isTyped [
	^ delivery == #typed
]

{ #category : #testing }
FailureDescription >> isDescriptive [
	^ delivery == #descriptive
]

{ #category : #testing }
FailureDescription >> isMinimal [
	^ delivery == #minimal
]

{ #category : #testing }
FailureDescription >> isFallback [
	"Whether I am the summary of an offer without any field: the exception has no schema, or a field
	that not everybody may have and for which the schema declares no alternative (§19.12.3)."
	^ delivery == #fallback
]

{ #category : #testing }
FailureDescription >> isOmitted [
	"Whether a declared field was not encoded (omitted by the schema or inadmissible), or nothing but the
	class, where the describing execution might no longer read the exception (§19.11.5)."
	^ omitted
]

{ #category : #testing }
FailureDescription >> isTruncated [
	"Whether a text, a sequence or the causes were cut, a value did not fit, the structured failure
	that I describe retained fewer failures than there were (§27.6.6) or had some of its operation itself
	(StructuredFailure >> operationFailures), which are not among the causes, or the describing execution might not
	read a cause or the exception itself (§19.11.5)."
	^ truncated
]

{ #category : #converting }
FailureDescription >> reconstruct [
	"For a typed description: a fresh instance of the declared class with the decoded fields and
	the omission defaults installed by position, signalContext nil, no constructor run, and no
	resumption authority (resume: fails with ProtectedSemanticsError). For a descriptive or
	minimal description: nil."
	<primitive: #failureReconstruct>
	self primitiveFailed
]

{ #category : #printing }
FailureDescription >> printOn: aStream [
	"With the restarts that the program had on offer, which an answer plan could have chosen; not with #resume,
	which a ZeroDivide always offers. One that basicNew made prints as any object (§28.2): nothing it holds is
	looked at."
	self isReadOnly ifFalse: [ ^ super printOn: aStream ].
	aStream nextPutAll: 'a FailureDescription('; nextPutAll: delivery; space; print: tag.
	messageText ifNotNil: [ :text | aStream nextPutAll: ': '; nextPutAll: text ].
	self printOfferOn: aStream.
	aStream nextPut: $)
]

{ #category : #private }
FailureDescription >> printOfferOn: aStream [
	| offered |
	self lapsedOffer isNil ifTrue: [ ^ self ].
	offered := self lapsedOffer restarts reject: [ :each | each isStandard ].
	offered isEmpty ifTrue: [ ^ self ].
	aStream nextPutAll: '; offered: '.
	offered
		do: [ :each |
			aStream print: each name.
			each parameters do: [ :pair | aStream space; nextPutAll: (pair at: 1); space; print: (pair at: 2) ] ]
		separatedBy: [ aStream nextPutAll: ', ' ]
]
