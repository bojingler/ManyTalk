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

A served image (ADR-035 E.3; slice WS-MC2). A script installs for the whole runtime (ADR-011
A.1), so in an image served by manytalk serve or manytalk mcp it would steer the listener, every
browser session and every agent's workspaces: there runSchedule:during: signals TestSkipped
instead, with servedScheduleReason, and the test's runner is manytalk test, which runs each test
in a fresh process. Served is a var class variable (ADR-014 §2), a Boolean every process reads;
its writers are my class-side initialize (false at boot), beServed — sent by the serving entry
points, WebTools spawnListenerOn:... for serve and McpStdio >> serve for manytalk mcp — and
served:, which the tests use to set and restore it. qualifiedName is a test's name as manytalk test and
the tools report it, Package.Class>>selector.

Conformance convention: a test method that covers a requirement of conformance/matrix.toml
carries one pragma per requirement, each a string literal, written as the first lines of the
method body:

	ValueEqualityTest >> testIdenticalFieldsUnequal [
		<conforms: 'F-34.3-047'>
		...

The pragma is data the conformance tools read (tools/conformance_sync.py, manytalk test
--coverage); it has no effect on the test itself. The test is addressed as
Package.Class>>selector, so a selector must be defined once in the corpus.

Running alone (slice WS-K86): a test that times itself by the wall clock, or that runs under a
limit in real time a loaded machine could reach, declares <runsAlone> as the first line of its
body. manytalk test --jobs N runs such tests first, one at a time in its own session, with no
other session beside them, and the other tests in N sessions side by side; with one job, the
default, every test runs alone anyway. Like <conforms:>, the pragma is data for the runner and
has no effect on the test itself."
Class {
	#name : #TestCase,
	#superclass : #IdentityObject,
	#instVars : [ 'testSelector' ],
	#classVars : [ 'var Served' ],
	#category : 'SUnit'
}

{ #category : #'class initialization' }
TestCase class >> initialize [
	"Boot phase (ADR-009 P1): no image is served while it is built."
	Served := false
]

{ #category : #'served images' }
TestCase class >> beServed [
	"The image is served from now on (manytalk serve, manytalk mcp; ADR-035 E.3): runSchedule:during: skips. The serving entry points send me before they serve."
	Served := true
]

{ #category : #'served images' }
TestCase class >> isServed [
	"Whether the image is served by manytalk serve or manytalk mcp, where a schedule script would steer every process (ADR-035 E.3)."
	^ Served == true
]

{ #category : #'served images' }
TestCase class >> served: aBoolean [
	"Set whether the image is served and answer what it was: for the tests, which set it and restore it on every exit."
	| previous |
	previous := Served == true.
	Served := aBoolean == true.
	^ previous
]

{ #category : #'served images' }
TestCase class >> servedScheduleReason [
	"Why runSchedule:during: skips in a served image (ADR-035 E.3)."
	^ 'schedule scripts steer every process of a served image: run this test with manytalk test --project'
]

{ #category : #'instance creation' }
TestCase class >> selector: aSymbol [
	^ self new setTestSelector: aSymbol
]

{ #category : #accessing }
TestCase class >> testSelectors [
	"The selectors of the receiver's test methods (own and inherited), as an Array in their order:
	the order a suite of the receiver runs and reports them in."
	| selectors |
	selectors := Set new.
	self withAllSuperclasses do: [ :each |
		each == TestCase ifFalse: [
			each selectors do: [ :selector |
				((selector beginsWith: 'test') and: [ selector numArgs = 0 ]) ifTrue: [ selectors add: selector ] ] ] ].
	^ selectors sorted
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

{ #category : #accessing }
TestCase >> qualifiedName [
	"Package.Class>>selector, the name manytalk test and the tools give the test (ADR-035 E.3): the package of the class, '' for a class of none."
	^ (self class package ifNil: [ '' ]) asString, '.', self class name asString, '>>', testSelector asString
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
	alike inside and outside a scope. The process's default generator is made at the test's first
	use of it from the run's seed, this method on the process's stack (Random class >> newDefault;
	decision D174 (4)), so that atRandom and shuffled draw the same in every run of the test with
	the seed; a process the test forks seeds its own default from entropy at its first use, which a
	transaction refuses (Random's comment). What fails in tearDown, or is skipped there, hides neither an error of
	the test nor, a skip, its failed assertion (TestEnding)."
	| ending |
	ending := AllocationDomain reporting: [ TestEnding new ].
	[ [ self setUp.
	    self performTest ]
		on: ending
		do: [ :failure | self unwrapScopeFailure: failure ].
	  ending finish ]
		ensure: [ ending tearDown: [ self tearDown ] ]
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
	scripted order. In a served image the test is skipped before anything is installed (ADR-035
	E.3): a script would steer every process of the image."
	| remaining |
	TestCase isServed ifTrue: [ ^ self skip: TestCase servedScheduleReason ].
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
	question 2 of the WS-K2 fix notes). An array literal equals no Array (ADR-042): expect
	#(1 2) asArray, or { 1. 2 }, where the answer is an Array."
	expected = actual ifFalse: [
		self signalFailure: (AllocationDomain reporting: [ self textExpecting: expected notAnswering: actual ]) ]
]

{ #category : #private }
TestCase >> textExpecting: expected notAnswering: actual [
	"What a failed assert:equals: says. Two objects that print alike are told apart by their
	classes: an array literal and an Array with its elements, which are never equal (spec §1.11;
	ADR-042), a String and a number's text. Where the two are arrays of one class, the first element
	that tells them apart is named (elementTelling:from:)."
	| wanted found |
	wanted := expected printString.
	found := actual printString.
	wanted = found ifFalse: [ ^ 'Expected ', wanted, ' but was ', found ].
	expected class == actual class ifFalse: [ ^ 'Expected ', (self textWithClass: expected), ' but was ', (self textWithClass: actual) ].
	^ 'Expected ', wanted, ' but was ', found, ((self elementTelling: expected from: actual) ifNil: [ '' ] ifNotNil: [ :text | ': ', text ])
]

{ #category : #private }
TestCase >> elementTelling: expected from: actual [
	"The first element that differs between two arrays of one size, with its class on either side,
	'element 2 is a, not b', however deep; nil when no class tells the two apart."
	(expected isArray and: [ actual isArray and: [ expected size = actual size ] ]) ifFalse: [ ^ nil ].
	1 to: expected size do: [ :index |
		| wanted found |
		wanted := expected at: index.
		found := actual at: index.
		wanted = found ifFalse: [
			wanted class == found class ifFalse: [
				^ 'element ', index printString, ' is ', (self textWithClass: found), ', not ', (self textWithClass: wanted) ].
			^ (self elementTelling: wanted from: found) ifNotNil: [ :text | 'in element ', index printString, ', ', text ] ] ].
	^ nil
]

{ #category : #private }
TestCase >> textWithClass: anObject [
	^ anObject printString, ' (', anObject class printString, ')'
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
		description: (AllocationDomain reporting: [ 'Expected ', anExceptionSelector printString, ' to be signalled' ])
]

{ #category : #asserting }
TestCase >> shouldnt: aBlock raise: anExceptionSelector [
	self
		deny: (self executeShould: aBlock inScopeOf: anExceptionSelector)
		description: (AllocationDomain reporting: [ 'Did not expect ', anExceptionSelector printString, ' to be signalled' ])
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
