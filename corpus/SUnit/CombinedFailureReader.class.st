"I tell how a test has ended when the exception that left it stands for the failures of others: a
StructuredFailure of a task scope, a parallel collection or a parallel reduction, and a failure that a
future, a transaction or the result of a fork delivers. A failed assertion says the same thing whether
it runs in the test itself or in a child, so a test that moves a check into a fork: must not end
differently for it (the administrator's decision D245). TestCase >> runCase asks me, and nobody else: in the
program the exception stays what it is (§8.9, §10.5), and neither on: TestFailure do: nor
should:raise: takes it for an assertion.

What I find, however deep the combined failures are nested, is an entry of one of three kinds:

- assertions: a TestFailure;
- skips: a TestSkipped;
- others: any other failure, one of a cleanup block or of the operation itself among them, and
  whatever a combined failure says it has not kept (omitted, isTruncated): that cannot be shown to be an
  assertion.

With one of the others the test is an error, since an assertion beside it must not hide it. Else, with
an assertion, it is a failure, and with skips alone it is skipped. A child that was cancelled is no
entry: it was usually stopped because the assertion of a sibling had failed.

An exception is known by its class, and a description by the schema that is its protected type tag
(§19.11.2, §19.11.7), or by the class name that the runtime gives it where the class has no schema;
never by its text. Each is read once: the assertion of a scope's body that has left the test already is the
cause of the scope's failure too, and the owner of a scope that asks a failed fork for its value gets
NoResult with the description that the scope's failure has as well.

text names the child in which each entry arose. A child's number is its position in the failure
(StructuredFailure >> positions): the n-th fork of the scope, element n of the receiver, node n of the
tree. A description keeps no positions, so a failure below a child is told by the operation alone, 'in
child 2, in its task scope: ...'."
Class {
	#name : #CombinedFailureReader,
	#superclass : #IdentityObject,
	#instVars : [ 'assertions', 'skips', 'others', 'combined', 'seen' ],
	#classVars : [ 'Exceptions' ],
	#category : 'SUnit'
}

{ #category : #'class initialization' }
CombinedFailureReader class >> initialize [
	"Boot phase (ADR-009 P1): one ExceptionSet for all, since a test may run where nothing can be
	allocated (§4.12.2)."
	Exceptions := TestFailure , TestSkipped , StructuredFailure , IndependentFailure , TransactionFailure , NoResult
]

{ #category : #constants }
CombinedFailureReader class >> exceptions [
	"What I read: a test's own failed assertion and skip, and the exceptions that stand for the failures
	of others."
	^ Exceptions
]

{ #category : #constants }
CombinedFailureReader class >> mostEntriesTold [
	"The entries that text tells of, the others being counted."
	^ 16
]

{ #category : #'instance creation' }
CombinedFailureReader class >> of: anException after: earlierExceptions [
	"A reader that has read anException, in the process that handles it, and before it the assertions and
	skips that have left the same test."
	^ self new readAll: earlierExceptions , { anException }
]

{ #category : #initialization }
CombinedFailureReader >> initialize [
	assertions := OrderedCollection new.
	skips := OrderedCollection new.
	others := OrderedCollection new.
	combined := false.
	seen := IdentitySet new
]

{ #category : #testing }
CombinedFailureReader >> isFailure [
	"Whether the test has failed: every entry is a failed assertion, or a skip beside one."
	^ others isEmpty and: [ assertions notEmpty ]
]

{ #category : #testing }
CombinedFailureReader >> isSkip [
	"Whether the test is skipped: every entry is a skip."
	^ others isEmpty and: [ assertions isEmpty and: [ skips notEmpty ] ]
]

{ #category : #testing }
CombinedFailureReader >> isCombined [
	"Whether a combined failure was among what I read, so that text says more than the exception does."
	^ combined
]

{ #category : #accessing }
CombinedFailureReader >> text [
	"What failed, and in which child: the other failures first, then the assertions, then the skips."
	| lines most |
	lines := OrderedCollection new.
	others do: [ :each | lines add: (self lineOf: each mark: '') ].
	assertions do: [ :each | lines add: (self lineOf: each mark: (others isEmpty ifTrue: [ '' ] ifFalse: [ 'failed assertion: ' ])) ].
	skips do: [ :each | lines add: (self lineOf: each mark: (self isSkip ifTrue: [ '' ] ifFalse: [ 'skipped: ' ])) ].
	most := self class mostEntriesTold.
	lines size > most ifFalse: [ ^ '; ' join: lines ].
	^ ('; ' join: (lines copyFrom: 1 to: most)) , '; and ' , (lines size - most) printString , ' more'
]

{ #category : #reading }
CombinedFailureReader >> readAll: someExceptions [
	"Where something in them cannot be read, or nothing is left of what failed, the test is an error."
	[ someExceptions do: [ :each | self read: each in: nil ] ]
		on: Error
		do: [ :error | error return: (self noteOther: 'a part of the failure cannot be read (' , error class name asString , ')' in: nil) ].
	(assertions isEmpty and: [ skips isEmpty and: [ others isEmpty ] ])
		ifTrue: [ self noteOther: 'nothing is kept of what failed' in: nil ]
]

{ #category : #reading }
CombinedFailureReader >> read: anException in: aPlace [
	"An exception that the process has as such: the one that left the test, or the failure of a scope's body.
	The result of a cancelled fork is no entry, as the fork is none."
	(self isNew: anException) ifFalse: [ ^ self ].
	(anException isKindOf: TestFailure) ifTrue: [ ^ self note: anException messageText in: aPlace among: assertions ].
	(anException isKindOf: TestSkipped) ifTrue: [ ^ self note: anException messageText in: aPlace among: skips ].
	(anException isKindOf: StructuredFailure) ifTrue: [ ^ self readStructured: anException in: aPlace ].
	((anException isKindOf: NoResult) and: [ anException isCancelled ]) ifTrue: [ ^ self ].
	((anException isKindOf: NoResult) or: [ anException isKindOf: IndependentFailure ])
		ifTrue: [ ^ self readDescription: anException failureDescription in: aPlace ].
	((anException isKindOf: TransactionFailure) and: [ anException description notNil ])
		ifTrue: [ ^ self readDescription: anException description in: aPlace ].
	self noteOther: (self textOf: anException messageText class: anException class name) in: aPlace
]

{ #category : #reading }
CombinedFailureReader >> readStructured: aFailure in: aPlace [
	"The children before the body: what NoResult tells the body of a child is that child's entry."
	| positions |
	combined := true.
	positions := aFailure positions.
	aFailure failures doWithIndex: [ :each :index |
		self
			readDescription: each
			in: (self
				place: 'in child ' , (positions at: index ifAbsent: [ index ]) printString , (self operationOf: aFailure)
				within: aPlace) ].
	"The failure of a scope's body is the exception itself (§10.8)."
	aFailure cause isNil ifFalse: [ self read: aFailure cause in: (self place: 'in the body' within: aPlace) ].
	aFailure operationFailures do: [ :each |
		self noteOther: (self textOfOperationFailure: each) in: (self place: 'in the operation itself' within: aPlace) ].
	aFailure omitted > 0
		ifTrue: [ self noteOther: aFailure omitted printString , ' further failure(s) that it has not kept' in: aPlace ]
		ifFalse: [ aFailure isTruncated ifTrue: [ self noteOther: 'further failures that it has not kept' in: aPlace ] ]
]

{ #category : #reading }
CombinedFailureReader >> readDescription: aDescription in: aPlace [
	"A failure that crossed a boundary as data (§19.11). A TransactionFailure and an IndependentFailure
	carry the description of another failure in a field."
	| class carried |
	(aDescription isKindOf: FailureDescription) ifFalse: [ ^ self noteOther: 'a failure without a description' in: aPlace ].
	(self isNew: aDescription) ifFalse: [ ^ self ].
	class := self classDescribedBy: aDescription.
	(self is: class a: TestFailure) ifTrue: [ ^ self note: (aDescription messageText ifNil: [ 'TestFailure' ]) in: aPlace among: assertions ].
	(self is: class a: TestSkipped) ifTrue: [ ^ self note: (aDescription messageText ifNil: [ 'TestSkipped' ]) in: aPlace among: skips ].
	(self is: class a: StructuredFailure) ifTrue: [
		^ self
			readCausesOf: aDescription
			in: (self place: (aPlace isNil ifTrue: [ 'in a ' ] ifFalse: [ 'in its ' ]) , (self nounOf: class) within: aPlace) ].
	carried := (self is: class a: TransactionFailure)
		ifTrue: [ aDescription fieldAt: #description ifAbsent: [ nil ] ]
		ifFalse: [ (self is: class a: IndependentFailure)
			ifTrue: [ aDescription fieldAt: #failureDescription ifAbsent: [ nil ] ]
			ifFalse: [ nil ] ].
	carried isNil ifFalse: [ ^ self readDescription: carried in: aPlace ].
	self noteOther: (self textOf: aDescription messageText class: aDescription className) in: aPlace
]

{ #category : #reading }
CombinedFailureReader >> readCausesOf: aDescription in: aPlace [
	"A combined failure that crossed a boundary. Its causes are the failure of its body, with that one's own
	causes, and those of its children, and last the cancellation that it retains, which is no failure
	(FailureDescription >> causes)."
	| kept |
	combined := true.
	kept := (aDescription causes ifNil: [ #() ]) reject: [ :each | each className == #CancellationDescription ].
	kept do: [ :each | self readDescription: each in: aPlace ].
	aDescription isTruncated ifTrue: [ ^ self noteOther: 'further failures that it has not kept' in: aPlace ].
	kept isEmpty ifTrue: [ self noteOther: 'nothing is kept of what failed there' in: aPlace ]
]

{ #category : #private }
CombinedFailureReader >> isNew: anObject [
	"Whether I read anObject for the first time. A program can make a failure its own cause."
	(seen includes: anObject) ifTrue: [ ^ false ].
	seen add: anObject.
	^ true
]

{ #category : #private }
CombinedFailureReader >> classDescribedBy: aDescription [
	"The class whose instance aDescription describes, or nil where the image has none of that name."
	^ aDescription schema
		ifNil: [ aDescription className isNil ifTrue: [ nil ] ifFalse: [ Smalltalk at: aDescription className ifAbsent: [ nil ] ] ]
		ifNotNil: [ :schema | schema exceptionClass ]
]

{ #category : #private }
CombinedFailureReader >> is: aClassOrNil a: anExceptionClass [
	^ (aClassOrNil isKindOf: Behavior) and: [ aClassOrNil includesBehavior: anExceptionClass ]
]

{ #category : #private }
CombinedFailureReader >> note: anObject in: aPlace among: entries [
	"The text a program gives an exception can be any object."
	entries add: aPlace -> (anObject isString ifTrue: [ anObject ] ifFalse: [ anObject printString ])
]

{ #category : #private }
CombinedFailureReader >> noteOther: aString in: aPlace [
	self note: aString in: aPlace among: others
]

{ #category : #private }
CombinedFailureReader >> place: aString within: aPlace [
	^ aPlace isNil ifTrue: [ aString ] ifFalse: [ aPlace , ', ' , aString ]
]

{ #category : #private }
CombinedFailureReader >> operationOf: aFailure [
	"What a child of aFailure is numbered in; the fork of a scope needs no word more."
	^ (aFailure isKindOf: ScopeFailure) ifTrue: [ '' ] ifFalse: [ ' of the ' , (self nounOf: aFailure class) ]
]

{ #category : #private }
CombinedFailureReader >> nounOf: aFailureClass [
	(aFailureClass includesBehavior: ScopeFailure) ifTrue: [ ^ 'task scope' ].
	(aFailureClass includesBehavior: CollectionFailure) ifTrue: [ ^ 'parallel collection' ].
	(aFailureClass includesBehavior: ReductionFailure) ifTrue: [ ^ 'parallel reduction' ].
	^ 'structured operation'
]

{ #category : #private }
CombinedFailureReader >> textOf: aTextOrNil class: aSymbol [
	"The class of a failure and its text, where it has one of its own."
	(aTextOrNil isNil or: [ aTextOrNil = aSymbol ]) ifTrue: [ ^ aSymbol asString ].
	^ aSymbol asString , ': ' , (aTextOrNil isString ifTrue: [ aTextOrNil ] ifFalse: [ aTextOrNil printString ])
]

{ #category : #private }
CombinedFailureReader >> textOfOperationFailure: aDescription [
	"The runtime describes a failure of the operation by its reason alone (§27.6.4)."
	^ ((aDescription isKindOf: FailureDescription) and: [ aDescription reason notNil ])
		ifTrue: [ aDescription reason asString ]
		ifFalse: [ 'a failure without a description' ]
]

{ #category : #private }
CombinedFailureReader >> lineOf: anEntry mark: aString [
	^ (anEntry key isNil ifTrue: [ '' ] ifFalse: [ anEntry key , ': ' ]) , aString , anEntry value
]
