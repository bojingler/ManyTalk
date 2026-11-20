"The test class McpEndpointTest's run_tests legs run in a workspace (slice WS-MC2; ADR-035 E.3, E.4): every test passes when the fixture is not armed — which is how manytalk test meets it —, and armed one fails its assertion (testFailsWhenArmed), one parks far past any limit in a process named parkedName (testParksWhenArmed), and one changes the image (testChangesTheImageWhenArmed: it installs mcpRunTestsChange on McpEndpointFixture by the direct path, writes to the Transcript and leaves a schedule script installed), for the hygiene to undo what it undoes and the image to keep what it keeps. testRunsASchedule runs an empty script through runSchedule:during: always: it passes, and skips in a served image.

Armed is rebound at run time, so it is declared var (ADR-014 §2); its writers are the class-side initialize (the boot phase) and arm and disarm, which McpEndpointTest sends, disarming on every exit; a Boolean, an immediate, every process — the workspace's test runs — sees it."
Class {
	#name : #McpRunTestsFixture,
	#superclass : #TestCase,
	#classVars : [ 'var Armed' ],
	#category : 'Mcp-Server'
}

{ #category : #'class initialization' }
McpRunTestsFixture class >> initialize [
	"Boot: disarmed."
	Armed := false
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
