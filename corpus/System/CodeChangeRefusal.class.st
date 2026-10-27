"I am the reply of PackageManager's turn for a change it did not apply (ADR-021 C.2, D.1, D.2:
every code.* operation validates everything before it applies anything, and a refusal leaves the
image as it was). tag names why, one of CodeChangeRefusal tags — D.1's error tags:

- #compileFailed: the source does not compile; text is the compiler's message, which names the
  line, the column and the problem as 'line:column: message' (CompilationError);
- #stale: the method changed after the epoch the save was checked against (MethodSave epoch) —
  through the manager or the direct path, as SystemChangeNotifier recorded it; epoch is the epoch
  of that later change, with which a second save overwrites deliberately;
- #refused: the change is not permitted — a protected selector of a value class
  (ProtectedSemanticsError, §28.3, §1.10), a package already defined or requiring an unknown one,
  a package with classes removed, a value the boundary refuses, a header edit the classifier
  finds descriptor-changing or refuses, a class with subclasses or of the kernel removed, a
  definition its class-side initialize abandoned —: text says why, reason is the refusing
  exception's class name as a Symbol when an exception refused it (#ProtectedSemanticsError,
  #BoundaryViolation, #InvalidDeclaration, ...; nil for the manager's own rules), and properties
  what it concerns, a read-only Array of Symbols: the method's selector for a refused method
  change, the header properties that decide a refused header edit (the classifier's, ADR-021
  C.4), the subclasses that keep a class, nil otherwise; for a header edit, classification is the
  Classification that refused it — its kind (#descriptorChanging: a new version may apply it;
  #refused), properties, newVersionPossible and subclasses —, nil otherwise;
- #unavailable: the kind of change is not applied (since slice WS-C8.2 the manager applies every
  kind; the tag stays in the vocabulary of D.1's error tags);
- #notFound: no such class, method or package.

D.1's shapes read off me: compileFailed { line, column, text } parses text (the failures of a
class definition or a new version are listed in text, one per method, so it carries no position
of its own), stale { epoch }, refused { reason, properties } (ToolSession >> reply:refusal:) and,
for a header edit, the classification's { kind, properties, newVersionPossible, subclasses }.
PackageManager apply: signals me as CodeChangeRefused in the requester's process; apply:ifRefused:
hands me to the block. isRefusal answers true. I am a value of Symbols, a String, an Integer, a
read-only Array of Symbols or nil and a Classification or nil, so I cross out of the manager's
turn as the request's reply (reference-free, ADR-016 §2, while properties and classification are
nil)."
Class {
	#name : #CodeChangeRefusal,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #tag, #text, #reason, #epoch, #properties, #classification ],
	#category : 'System'
}

{ #category : #constants }
CodeChangeRefusal class >> tags [
	"Every tag a refusal may carry (ADR-021 C.2, D.1)."
	^ #(#compileFailed #stale #refused #unavailable #notFound)
]

{ #category : #'instance creation' }
CodeChangeRefusal class >> tag: aTag text: aString [
	"A refusal with a tag and its text; no reason, epoch or properties."
	^ self tag: aTag text: aString reason: nil epoch: nil properties: nil
]

{ #category : #'instance creation' }
CodeChangeRefusal class >> tag: aTag text: aString reason: aReasonOrNil properties: anArrayOrNil [
	"A refusal with a reason (the refusing exception's class name, or nil) and the Symbols it
	concerns (or nil); no epoch."
	^ self tag: aTag text: aString reason: aReasonOrNil epoch: nil properties: anArrayOrNil
]

{ #category : #'instance creation' }
CodeChangeRefusal class >> tag: aTag text: aString reason: aReasonOrNil epoch: anEpochOrNil properties: anArrayOrNil [
	"The refusal with every field but the classification given. InvalidArgument for a tag outside
	tags."
	^ self tag: aTag text: aString reason: aReasonOrNil epoch: anEpochOrNil properties: anArrayOrNil classification: nil
]

{ #category : #'instance creation' }
CodeChangeRefusal class >> tag: aTag text: aString reason: aReasonOrNil epoch: anEpochOrNil properties: anArrayOrNil classification: aClassificationOrNil [
	"The refusal with every field given. InvalidArgument for a tag outside tags."
	(self tags includes: aTag) ifFalse: [ ^ InvalidArgument signal: 'a refusal tag is one of ', self tags printString ].
	^ self basicNew
		setTag: aTag
			text: aString asString
			reason: (aReasonOrNil isNil ifTrue: [ nil ] ifFalse: [ aReasonOrNil asSymbol ])
			epoch: anEpochOrNil
			properties: (anArrayOrNil isNil ifTrue: [ nil ] ifFalse: [ (anArrayOrNil asArray collect: [ :each | each asSymbol ]) asReadOnlyCopy ])
			classification: aClassificationOrNil;
		complete
]

{ #category : #'instance creation' }
CodeChangeRefusal class >> refusedBy: aClassification [
	"The refusal of a header edit the classifier did not find ordinary (ADR-021 C.4, D.2): #refused
	with the classification's text and properties and the classification itself; no reason (the
	manager's own rule)."
	^ self
		tag: #refused
		text: aClassification text
		reason: nil
		epoch: nil
		properties: aClassification properties
		classification: aClassification
]

{ #category : #'instance creation' }
CodeChangeRefusal class >> stale: aString epoch: anEpoch [
	"The refusal of a stale save: the method changed at anEpoch."
	^ self tag: #stale text: aString reason: nil epoch: anEpoch properties: nil
]

{ #category : #initialization }
CodeChangeRefusal >> setTag: aTag text: aString reason: aReasonOrNil epoch: anEpochOrNil properties: anArrayOrNil classification: aClassificationOrNil [
	tag := aTag.
	text := aString.
	reason := aReasonOrNil.
	epoch := anEpochOrNil.
	properties := anArrayOrNil.
	classification := aClassificationOrNil
]

{ #category : #accessing }
CodeChangeRefusal >> tag [
	"#compileFailed, #stale, #refused, #unavailable or #notFound."
	^ tag
]

{ #category : #accessing }
CodeChangeRefusal >> text [
	"Why, as a String: the compiler's message for #compileFailed, the exception's class and
	message for a #refused an exception caused, a sentence otherwise."
	^ text
]

{ #category : #accessing }
CodeChangeRefusal >> reason [
	"For a #refused an exception caused, that exception's class name as a Symbol
	(#ProtectedSemanticsError, #BoundaryViolation, ...); nil otherwise."
	^ reason
]

{ #category : #accessing }
CodeChangeRefusal >> epoch [
	"For #stale, the epoch of the change that made the save stale; nil otherwise."
	^ epoch
]

{ #category : #accessing }
CodeChangeRefusal >> properties [
	"For #refused, what the refusal concerns as a read-only Array of Symbols — the method's
	selector, the header properties that decide a header edit (ADR-021 C.4), the subclasses that
	keep a class —; nil otherwise."
	^ properties
]

{ #category : #accessing }
CodeChangeRefusal >> classification [
	"For a refused header edit, the Classification that refused it (ADR-021 C.4: its kind, the
	properties, newVersionPossible and subclasses); nil otherwise."
	^ classification
]

{ #category : #testing }
CodeChangeRefusal >> isRefusal [
	^ true
]

{ #category : #printing }
CodeChangeRefusal >> printOn: aStream [
	aStream nextPutAll: 'CodeChangeRefusal('; print: tag; nextPutAll: ': '; nextPutAll: text; nextPut: $)
]
