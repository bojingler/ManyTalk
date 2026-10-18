"I am the superclass of all test classes. A test is an instance-side method whose selector
begins with test and takes no arguments; each test method runs on a fresh instance between
setUp and tearDown. Assertions: assert:, assert:description:, assert:equals:, deny:,
should:raise:, shouldnt:raise:, fail, signalFailure:. A failed assertion signals TestFailure;
any other exception is an error. skip: abandons the test as skipped (TestSkipped, with the
reason as its message): a test that cannot run in this image — a cargo feature the binary lacks,
a facility of a later milestone — says so instead of passing vacuously; TestResult counts skips
apart from passes and failures, and manytalk test reports the status skipped with the reason
(docs/conformance.md). runSchedule:during: runs a scripted interleaving (ADR-011 A.1): it
installs a ScheduleScript for the block, fails unless the script completed and uninstalls it on
every exit. An assertion that fails, or a skip, inside the body of a TaskScope the test opens
leaves the scope as the cause of a ScopeFailure (§10.8); runCase reports it as the failure or
skip it is.

Conformance convention: a test method that covers a requirement of conformance/matrix.toml
carries one pragma per requirement, each a string literal, written as the first lines of the
method body:

	ValueEqualityTest >> testIdenticalFieldsUnequal [
		<conforms: 'F-34.3-047'>
		...

The pragma is data the conformance tools read (tools/conformance_sync.py, manytalk test
--coverage); it has no effect on the test itself. The test is addressed as
Package.Class>>selector, so a selector must be defined once in the corpus."
Class {
	#name : #TestCase,
	#superclass : #IdentityObject,
	#instVars : [ 'testSelector' ],
	#category : 'SUnit'
}

{ #category : #'instance creation' }
TestCase class >> selector: aSymbol [
	^ self new setTestSelector: aSymbol
]

{ #category : #accessing }
TestCase class >> testSelectors [
	"The selectors of the receiver's test methods (own and inherited), as an Array."
	| selectors |
	selectors := Set new.
	self withAllSuperclasses do: [ :each |
		each == TestCase ifFalse: [
			each selectors do: [ :selector |
				((selector beginsWith: 'test') and: [ selector numArgs = 0 ]) ifTrue: [ selectors add: selector ] ] ] ].
	^ selectors asArray
]

{ #category : #accessing }
TestCase class >> buildSuite [
	"One fresh instance per test selector."
	^ self testSelectors collect: [ :each | self selector: each ]
]

{ #category : #testing }
TestCase class >> isAbstract [
	^ self == TestCase
]

{ #category : #running }
TestCase class >> run [
	"Run every test of the receiver on a fresh TestResult, an immutable local (a binding
	block, ADR-004): the result is created once and cannot be reassigned."
	^ [ :result |
		self buildSuite do: [ :each | result runCase: each ].
		result ] value: TestResult new
]

{ #category : #initialization }
TestCase >> setTestSelector: aSymbol [
	testSelector := aSymbol
]

{ #category : #accessing }
TestCase >> selector [
	^ testSelector
]

{ #category : #running }
TestCase >> setUp [
	^ self
]

{ #category : #running }
TestCase >> tearDown [
	^ self
]

{ #category : #running }
TestCase >> runCase [
	"setUp, the test, and tearDown on every exit. A failed assertion or a skip inside the body of
	a TaskScope the test opens reaches the scope's boundary as the body's failure and leaves
	TaskScope run: as the cause of a ScopeFailure (spec §10.8; ADR-018 E.6); such a ScopeFailure
	is reported as the failure or skip it carries (unwrapScopeFailure:), so a test fails or skips
	alike inside and outside a scope."
	[ [ self setUp.
	    self performTest ]
		on: ScopeFailure
		do: [ :failure | self unwrapScopeFailure: failure ] ]
		ensure: [ self tearDown ]
]

{ #category : #running }
TestCase >> unwrapScopeFailure: aScopeFailure [
	"Signal the TestFailure or TestSkipped a ScopeFailure carries as its cause afresh, with its
	message, from the test; any other ScopeFailure passes on unchanged — an error of the test."
	| cause |
	cause := aScopeFailure cause.
	(cause isKindOf: TestSkipped) ifTrue: [ ^ self skip: cause messageText ].
	(cause isKindOf: TestFailure) ifTrue: [ ^ self signalFailure: cause messageText ].
	^ aScopeFailure pass
]

{ #category : #running }
TestCase >> performTest [
	self perform: testSelector
]

{ #category : #scheduling }
TestCase >> runSchedule: aScript during: aBlock [
	"Install aScript (validating it: InvalidSchedule before anything runs), evaluate aBlock,
	fail unless every checkpoint of the script was arrived at, and uninstall the script on every
	exit (ADR-011 A.1; docs/conformance.md 'Scripted-interleaving harness'). One test method per
	scripted order."
	| remaining |
	aScript install.
	remaining := [ aBlock value. aScript remaining ] ensure: [ aScript uninstall ].
	self
		assert: remaining isEmpty
		description: 'schedule ', aScript name printString, ' incomplete: ', remaining printString
]

{ #category : #asserting }
TestCase >> assert: aBoolean [
	self assert: aBoolean description: 'Assertion failed'
]

{ #category : #asserting }
TestCase >> assert: aBoolean description: aString [
	aBoolean ifFalse: [ self signalFailure: aString ]
]

{ #category : #asserting }
TestCase >> assert: expected equals: actual [
	"Fail unless expected = actual, describing both. The description is built only when the
	assertion fails: printing a large operand — WebSocketFrameTest's 64 KB payloads — costs far
	more than comparing it, and a passing assertion never shows the text (ADR-017, owner
	question 2 of the WS-K2 fix notes)."
	expected = actual ifFalse: [
		self signalFailure: 'Expected ', expected printString, ' but was ', actual printString ]
]

{ #category : #asserting }
TestCase >> deny: aBoolean [
	self assert: aBoolean not description: 'Denial failed'
]

{ #category : #asserting }
TestCase >> deny: aBoolean description: aString [
	self assert: aBoolean not description: aString
]

{ #category : #asserting }
TestCase >> should: aBlock [
	self assert: aBlock value
]

{ #category : #asserting }
TestCase >> shouldnt: aBlock [
	self deny: aBlock value
]

{ #category : #asserting }
TestCase >> should: aBlock raise: anExceptionSelector [
	self
		assert: (self executeShould: aBlock inScopeOf: anExceptionSelector)
		description: 'Expected ', anExceptionSelector printString, ' to be signalled'
]

{ #category : #asserting }
TestCase >> shouldnt: aBlock raise: anExceptionSelector [
	self
		deny: (self executeShould: aBlock inScopeOf: anExceptionSelector)
		description: 'Did not expect ', anExceptionSelector printString, ' to be signalled'
]

{ #category : #asserting }
TestCase >> fail [
	self signalFailure: 'Fail'
]

{ #category : #asserting }
TestCase >> fail: aString [
	self signalFailure: aString
]

{ #category : #asserting }
TestCase >> signalFailure: aString [
	TestFailure new signal: aString
]

{ #category : #asserting }
TestCase >> skip: aString [
	"Abandon the running test as skipped, for aString's reason (an image without the cargo
	feature fault-injection, a facility of a later milestone): signals TestSkipped, which
	TestResult records as a skip and manytalk test reports as the status skipped with aString as
	its message (docs/conformance.md 'Results schema'). Never returns; a skipped test is neither
	a pass nor a failure, and tools/conformance_results.py never lets it turn a row passing."
	TestSkipped new signal: aString
]

{ #category : #private }
TestCase >> executeShould: aBlock inScopeOf: anExceptionSelector [
	"Whether evaluating aBlock signals an exception that anExceptionSelector handles."
	^ [ aBlock value. false ] on: anExceptionSelector do: [ :exception | exception return: true ]
]

{ #category : #printing }
TestCase >> printOn: aStream [
	aStream nextPutAll: self class name; nextPutAll: '>>#'; nextPutAll: testSelector
]
