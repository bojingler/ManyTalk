"I tell how a test has ended when the exception that left it stands for the failures of others: a
StructuredFailure of a task scope, a parallel collection or a parallel reduction, and a failure that a
future, a transaction or the result of a fork delivers. A failed assertion says the same thing whether
it runs in the test itself or in a child, so a test that moves a check into a fork: must not end
differently for it (the administrator's decision D245). TestCase >> runCase asks me (TestEnding), and
TestResult asks my class what a description is of. In the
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
CombinedFailureReader class >> of: anException in: aPlace after: earlierOrNil [
	"A reader that has read anException, in the process that handles it, and before it the exception that has
	left the same test already, or nil. aPlace, or nil, says in which part of the test anException arose."
	| reader |
	reader := self new.
	earlierOrNil isNil ifFalse: [ reader readWhole: earlierOrNil in: nil ].
	^ reader readWhole: anException in: aPlace; yourself
]

{ #category : #recognising }
CombinedFailureReader class >> does: aDescription describe: anExceptionClass [
	"Whether aDescription is that of an instance of anExceptionClass: by the schema, which is the protected
	type tag, or by the class name that the runtime has put down where the class has no schema (§19.11.2,
	§19.11.7). The name of a tag proves nothing, since any schema can declare it."
	| class |
	class := self classDescribedBy: aDescription.
	^ (class isKindOf: Behavior) and: [ class includesBehavior: anExceptionClass ]
]

{ #category : #recognising }
CombinedFailureReader class >> classDescribedBy: aDescription [
	"nil where the image has no class of the name, and for a description that was lost (§27.6.4)."
	^ aDescription schema
		ifNil: [ aDescription className isNil ifTrue: [ nil ] ifFalse: [ Smalltalk at: aDescription className ifAbsent: [ nil ] ] ]
		ifNotNil: [ :schema | schema exceptionClass ]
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
CombinedFailureReader >> isError [
	"Whether the test is an error: at least one entry is something else."
	^ others notEmpty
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
CombinedFailureReader >> readWhole: anException in: aPlace [
	"Where something in it cannot be read the test is an error."
	[ self read: anException in: aPlace ]
		on: Error
		do: [ :error | error return: (self noteOther: 'a part of the failure cannot be read (' , error class name asString , ')' in: aPlace) ]
]

{ #category : #reading }
CombinedFailureReader >> read: anException in: aPlace [
	"An exception that the process has as such: the one that left the test, or the failure of a scope's body.
	NoResult is an observation of a child (§10.3): of a failed one it has the description, and of a cancelled
	one nothing that would excuse it."
	(self isNew: anException) ifFalse: [ ^ self ].
	(anException isKindOf: TestFailure) ifTrue: [ ^ self note: anException messageText in: aPlace among: assertions ].
	(anException isKindOf: TestSkipped) ifTrue: [ ^ self note: anException messageText in: aPlace among: skips ].
	(anException isKindOf: StructuredFailure) ifTrue: [ ^ self readStructured: anException in: aPlace ].
	((anException isKindOf: IndependentFailure) or: [ (anException isKindOf: NoResult) and: [ anException isFailed ] ])
		ifTrue: [ ^ self readDescription: anException failureDescription in: aPlace ].
	((anException isKindOf: TransactionFailure) and: [ anException description notNil ])
		ifTrue: [ ^ self readDescription: anException description in: aPlace ].
	self noteOther: (self textOf: anException messageText class: anException class name) in: aPlace
]

{ #category : #reading }
CombinedFailureReader >> readStructured: aFailure in: aPlace [
	"The children before the body: what NoResult tells the body of a failed child is that child's entry. The
	body that asks a cancelled child fails for want of its value. That is no entry where a child of this
	scope has failed and one was cancelled (§10.5); else nothing here explains it, and it is an error."
	| positions before cause isKnown |
	combined := true.
	before := self size.
	isKnown := aFailure cause ~~ aFailure and: [ seen includes: aFailure cause ].
	positions := aFailure positions.
	aFailure failures doWithIndex: [ :each :index |
		self
			readDescription: each
			in: (self
				place: 'in child ' , (positions at: index ifAbsent: [ index ]) printString , (self operationOf: aFailure)
				within: aPlace) ].
	"The failure of a scope's body is the exception itself (§10.8). The test runs the bodies of its own scopes, so
	what it asserts or skips there is told as the test's own."
	cause := aFailure cause.
	(cause isNil or: [
		(cause isKindOf: NoResult) and: [
			cause isCancelled and: [ aFailure failures notEmpty and: [ aFailure cancellation notNil ] ] ] ])
		ifFalse: [
			self
				read: cause
				in: ((aPlace isNil and: [ (cause isKindOf: TestFailure) or: [ cause isKindOf: TestSkipped ] ])
					ifTrue: [ nil ]
					ifFalse: [ self place: 'in the body' within: aPlace ]) ].
	aFailure operationFailures do: [ :each |
		self noteOther: (self textOfLost: each) in: (self place: 'in the operation itself' within: aPlace) ].
	aFailure omitted > 0
		ifTrue: [ self noteOther: aFailure omitted printString , ' further failure(s) that it has not kept' in: aPlace ]
		ifFalse: [ aFailure isTruncated ifTrue: [ self noteOther: 'further failures that it has not kept' in: aPlace ] ].
	isKnown ifFalse: [ self noteNothingSince: before in: aPlace ]
]

{ #category : #reading }
CombinedFailureReader >> readDescription: aDescription in: aPlace [
	"A failure that crossed a boundary as data (§19.11). A TransactionFailure and an IndependentFailure
	carry the description of another failure in a field."
	| carried |
	((aDescription isKindOf: FailureDescription) and: [ aDescription isMinimal not ])
		ifFalse: [ ^ self noteOther: (self textOfLost: aDescription) in: aPlace ].
	(self isNew: aDescription) ifFalse: [ ^ self ].
	(self class does: aDescription describe: TestFailure)
		ifTrue: [ ^ self note: (aDescription messageText ifNil: [ 'TestFailure' ]) in: aPlace among: assertions ].
	(self class does: aDescription describe: TestSkipped)
		ifTrue: [ ^ self note: (aDescription messageText ifNil: [ 'TestSkipped' ]) in: aPlace among: skips ].
	(self class does: aDescription describe: StructuredFailure)
		ifTrue: [ ^ self readCausesOf: aDescription in: (self placeOf: aDescription within: aPlace) ].
	carried := (self class does: aDescription describe: TransactionFailure)
		ifTrue: [ aDescription fieldAt: #description ifAbsent: [ nil ] ]
		ifFalse: [ (self class does: aDescription describe: IndependentFailure)
			ifTrue: [ aDescription fieldAt: #failureDescription ifAbsent: [ nil ] ]
			ifFalse: [ nil ] ].
	carried isNil ifFalse: [ ^ self readDescription: carried in: aPlace ].
	self noteOther: (self textOf: aDescription messageText class: aDescription className) in: aPlace
]

{ #category : #reading }
CombinedFailureReader >> readCausesOf: aDescription in: aPlace [
	"A combined failure that crossed a boundary (FailureDescription >> causes). First come the exceptions that it was
	caused by, described with it and one behind the other: for a scope the failure of its body, and where
	that is a scope's again the failure of the inner body behind it. Then come the failures of its children, which
	each child's process has described. Last may come the cancellation that it retains, which is no failure."
	| kept before var inner |
	combined := true.
	before := self size.
	kept := (aDescription causes ifNil: [ #() ]) reject: [ :each | each className == #CancellationDescription ].
	inner := aPlace.
	kept doWithIndex: [ :each :index | | isCause isBehind |
		isCause := self is: each describedWith: aDescription.
		isBehind := index < kept size and: [ self is: (kept at: index + 1) describedWith: aDescription ].
		(isCause and: [ isBehind and: [ self isScopeWithoutChildren: each ] ]) ifFalse: [
			self readDescription: each in: (isCause ifTrue: [ inner ] ifFalse: [ aPlace ]) ].
		(isCause and: [ self class does: each describe: StructuredFailure ])
			ifTrue: [ inner := self placeOf: each within: inner ] ].
	aDescription isTruncated ifTrue: [ self noteOther: 'further failures that it has not kept' in: aPlace ].
	self noteNothingSince: before in: aPlace
]

{ #category : #private }
CombinedFailureReader >> is: aDescription describedWith: anotherDescription [
	"Whether the process that made the one has made the other: then the one is a cause of the other, and else
	the failure of a child."
	^ aDescription origin = anotherDescription origin
]

{ #category : #private }
CombinedFailureReader >> isScopeWithoutChildren: aDescription [
	"Whether aDescription is that of a scope whose body has failed and none of its children: it has no causes itself,
	and lacks none."
	^ (self class does: aDescription describe: ScopeFailure)
		and: [ aDescription isTruncated not and: [ (aDescription causes ifNil: [ #() ]) isEmpty ] ]
]

{ #category : #private }
CombinedFailureReader >> size [
	^ assertions size + skips size + others size
]

{ #category : #private }
CombinedFailureReader >> noteNothingSince: anInteger in: aPlace [
	"A combined failure that tells of no failure is one itself: a program can signal it."
	self size = anInteger ifTrue: [ self noteOther: 'nothing is kept of what failed there' in: aPlace ]
]

{ #category : #private }
CombinedFailureReader >> isNew: anObject [
	"Whether I read anObject for the first time. A program can make a failure its own cause."
	(seen includes: anObject) ifTrue: [ ^ false ].
	seen add: anObject.
	^ true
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
CombinedFailureReader >> placeOf: aDescription within: aPlace [
	^ self
		place: (aPlace isNil ifTrue: [ 'in a ' ] ifFalse: [ 'in its ' ]) , (self nounOf: (self class classDescribedBy: aDescription))
		within: aPlace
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
CombinedFailureReader >> textOfLost: aDescriptionOrNil [
	"Of a failure that could not be described, and of one of the operation itself, the reason is all there is
	(§27.6.4)."
	^ ((aDescriptionOrNil isKindOf: FailureDescription) and: [ aDescriptionOrNil reason notNil ])
		ifTrue: [ 'a failure without a description (' , aDescriptionOrNil reason asString , ')' ]
		ifFalse: [ 'a failure without a description' ]
]

{ #category : #private }
CombinedFailureReader >> lineOf: anEntry mark: aString [
	^ (anEntry key isNil ifTrue: [ '' ] ifFalse: [ anEntry key , ': ' ]) , aString , anEntry value
]
