"The test class McpEndpointTest's run_tests legs run in a workspace (slice WS-MC2; ADR-035 E.3, E.4): every test passes when the fixture is not armed — which is how manytalk test meets it —, and armed one fails its assertion (testFailsWhenArmed), one parks far past any limit in a process named parkedName (testParksWhenArmed), and one changes the image (testChangesTheImageWhenArmed: it installs mcpRunTestsChange on McpEndpointFixture by the direct path, writes to the Transcript and leaves a schedule script installed), for the hygiene to undo what it undoes and the image to keep what it keeps. testRunsASchedule runs an empty script through runSchedule:during: always: it passes, and skips in a served image. With slowNames: (slice WS-K31) every case's qualifiedName first sleeps the milliseconds given, a delay of the evaluator wherever a run names a test — between one test's end and the next one's start among them —, for McpEndpointTest's leg on the progress the endpoint reports.

Armed and SlowNameMillis are rebound at run time, so they are declared var (ADR-014 §2); their writers are the class-side initialize (the boot phase), arm and disarm, and slowNames:, which McpEndpointTest sends, disarming and setting nil on every exit; a Boolean and a SmallInteger or nil, immediates, every process — the workspace's test runs — sees them."
Class {
	#name : #McpRunTestsFixture,
	#superclass : #TestCase,
	#classVars : [ 'var Armed', 'var SlowNameMillis' ],
	#category : 'Mcp-Server'
}

{ #category : #'class initialization' }
McpRunTestsFixture class >> initialize [
	"Boot: disarmed, names at once."
	Armed := false.
	SlowNameMillis := nil
]

{ #category : #arming }
McpRunTestsFixture class >> arm [
	Armed := true
]

{ #category : #arming }
McpRunTestsFixture class >> disarm [
	Armed := false
]

{ #category : #arming }
McpRunTestsFixture class >> slowNames: aMillisOrNil [
	"From now on every case's qualifiedName sleeps aMillisOrNil milliseconds first; nil: none (slice WS-K31)."
	SlowNameMillis := aMillisOrNil
]

{ #category : #arming }
McpRunTestsFixture class >> isArmed [
	^ Armed == true
]

{ #category : #constants }
McpRunTestsFixture class >> parkedName [
	"The name the parked test gives its process."
	^ 'McpRunTestsFixture parked'
]

{ #category : #constants }
McpRunTestsFixture class >> leftScriptName [
	^ #mcpRunTestsLeft
]

{ #category : #constants }
McpRunTestsFixture class >> transcriptMark [
	"What testChangesTheImageWhenArmed writes to the Transcript."
	^ 'mcp run_tests wrote this'
]

{ #category : #testing }
McpRunTestsFixture class >> isParked [
	"Whether the parked test's process lives."
	^ RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = self parkedName ]
]

{ #category : #accessing }
McpRunTestsFixture >> qualifiedName [
	"TestCase's, after SlowNameMillis milliseconds on the system's clock when slowNames: set them: real time under the parallel executor, virtual under the reference executor, where the other processes run meanwhile."
	SlowNameMillis isNil ifFalse: [ SystemClock sleepMillis: SlowNameMillis ].
	^ super qualifiedName
]

{ #category : #tests }
McpRunTestsFixture >> testPasses [
	self assert: 6 * 7 = 42
]

{ #category : #tests }
McpRunTestsFixture >> testFailsWhenArmed [
	self deny: self class isArmed description: 'armed: the fixture fails on purpose'
]

{ #category : #tests }
McpRunTestsFixture >> testParksWhenArmed [
	self class isArmed ifFalse: [ ^ self ].
	Processor activeProcess name: self class parkedName.
	SystemClock sleepMillis: 600000
]

{ #category : #tests }
McpRunTestsFixture >> testChangesTheImageWhenArmed [
	self class isArmed ifFalse: [ ^ self ].
	McpEndpointFixture addSelector: #mcpRunTestsChange withMethod: (Compiler compile: 'mcpRunTestsChange ^ 1' in: McpEndpointFixture classified: nil).
	Transcript show: self class transcriptMark; cr.
	(ScheduleScript named: self class leftScriptName) checkpoint: #mcpRunTestsLeftPoint; install
]

{ #category : #tests }
McpRunTestsFixture >> testRunsASchedule [
	self runSchedule: (ScheduleScript named: #mcpRunTestsSchedule) during: [ nil ]
]
