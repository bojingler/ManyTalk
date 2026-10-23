"I am the reply of PackageManager's turn for a change it did not apply (ADR-021 C.2, D.1, D.2:
every code.* operation validates everything before it applies anything, and a refusal leaves the
image as it was). tag names why, one of CodeChangeRefusal tags:

- #compileFailed: the source does not compile; text is the compiler's message, which names the
  line, the column and the problem (CompilationError);
- #stale: the manager itself changed the method after the epoch the save was checked against
  (MethodSave epoch); epoch is the epoch of that later change, so the requester can re-read;
- #refused: the change is not permitted — a protected selector of a value class
  (ProtectedSemanticsError, §28.3, §1.10), a package already defined or requiring an unknown one,
  a package with classes removed, a value the boundary refuses — with text the reason and, from
  WS-C8.2's classifier, properties the header properties that decide it (a read-only Array of
  Symbols; nil until then);
- #unavailable: the kind of change is not applied by this slice (ClassDefinition, ClassUpdate and
  ClassRemoval until WS-C8.2);
- #notFound: no such class, method or package.

PackageManager apply: signals me as CodeChangeRefused in the requester's process;
apply:ifRefused: hands me to the block. isRefusal answers true. I am a value of Symbols, a
String, an Integer and a read-only Array of Symbols or nil, so I cross out of the manager's turn
as the request's reply (reference-free, ADR-016 §2, while properties is nil)."
Class {
	#name : #CodeChangeRefusal,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #tag, #text, #epoch, #properties ],
	#category : 'System'
}

{ #category : #constants }
CodeChangeRefusal class >> tags [
	"Every tag a refusal may carry (ADR-021 C.2, D.1)."
	^ #(#compileFailed #stale #refused #unavailable #notFound)
]

{ #category : #'instance creation' }
CodeChangeRefusal class >> tag: aTag text: aString [
	"A refusal with a tag and its text; no epoch, no properties."
	^ self tag: aTag text: aString epoch: nil properties: nil
]

{ #category : #'instance creation' }
CodeChangeRefusal class >> tag: aTag text: aString epoch: anEpochOrNil properties: anArrayOrNil [
	"The refusal with every field given. InvalidArgument for a tag outside tags."
	(self tags includes: aTag) ifFalse: [ ^ InvalidArgument signal: 'a refusal tag is one of ', self tags printString ].
	^ self basicNew
		setTag: aTag text: aString asString epoch: anEpochOrNil
			properties: (anArrayOrNil isNil ifTrue: [ nil ] ifFalse: [ anArrayOrNil asArray asReadOnlyCopy ]);
		complete
]

{ #category : #'instance creation' }
CodeChangeRefusal class >> stale: aString epoch: anEpoch [
	"The refusal of a stale save: the method changed at anEpoch."
	^ self tag: #stale text: aString epoch: anEpoch properties: nil
]

{ #category : #initialization }
CodeChangeRefusal >> setTag: aTag text: aString epoch: anEpochOrNil properties: anArrayOrNil [
	tag := aTag.
	text := aString.
	epoch := anEpochOrNil.
	properties := anArrayOrNil
]

{ #category : #accessing }
CodeChangeRefusal >> tag [
	"#compileFailed, #stale, #refused, #unavailable or #notFound."
	^ tag
]

{ #category : #accessing }
CodeChangeRefusal >> text [
	"The reason, as a String: the compiler's message for #compileFailed, the exception's text
	for #refused, a sentence otherwise."
	^ text
]

{ #category : #accessing }
CodeChangeRefusal >> epoch [
	"For #stale, the epoch of the change that made the save stale; nil otherwise."
	^ epoch
]

{ #category : #accessing }
CodeChangeRefusal >> properties [
	"For a #refused header edit, the header properties that decide it (WS-C8.2); nil otherwise."
	^ properties
]

{ #category : #testing }
CodeChangeRefusal >> isRefusal [
	^ true
]

{ #category : #printing }
CodeChangeRefusal >> printOn: aStream [
	aStream nextPutAll: 'CodeChangeRefusal('; print: tag; nextPutAll: ': '; nextPutAll: text; nextPut: $)
]
