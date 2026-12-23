"Fixture of TestRunnerTest's legs of slice WS-MC2 (ADR-035 E.3: the limit, the hygiene, the hooks, a cancelled run, a served image's skip): tests that pass when the fixture is not armed — which is how manytalk test meets them — and, armed, park far past any limit in a process named parkedName (testParksWhenArmed; testParksWithAScriptWhenArmed after installing a schedule script) or leave a schedule script installed (testLeavesAScriptWhenArmed), uninstall or replace the change journal's recorder (testUninstallsTheJournalWhenArmed, testReplacesTheJournalWhenArmed), or wait in a process named parkedName until a script is installed (testWaitsForAScriptWhenArmed). testRunsASchedule runs an empty script through runSchedule:during: always: it passes, and skips in a served image. Armed is rebound at run time, so it is declared var (ADR-014 §2); its writers are the class-side initialize (the boot phase) and arm and disarm, which TestRunnerTest sends, disarming on every exit."
Class {
	#name : #TestRunnerLimitFixture,
	#superclass : #TestCase,
	#classVars : [ 'var Armed' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
TestRunnerLimitFixture class >> initialize [
	"Boot: disarmed (ADR-009 P1)."
	Armed := false
]

{ #category : #arming }
TestRunnerLimitFixture class >> arm [
	Armed := true
]

{ #category : #arming }
TestRunnerLimitFixture class >> disarm [
	Armed := false
]

{ #category : #arming }
TestRunnerLimitFixture class >> isArmed [
	^ Armed == true
]

{ #category : #constants }
TestRunnerLimitFixture class >> parkedName [
	"The name a parked test gives its process, by which TestRunnerTest finds it among RuntimeDiagnostics processes."
	^ 'TestRunnerLimitFixture parked'
]

{ #category : #constants }
TestRunnerLimitFixture class >> leftScriptName [
	^ #testRunnerLimitFixtureLeft
]

{ #category : #testing }
TestRunnerLimitFixture class >> isParked [
	"Whether a process of a parked test lives. One that runs for a moment — it wakes every
	millisecond in testWaitsForAScriptWhenArmed — may be missed: keep the answer of the look that
	found it rather than look again."
	^ RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = self parkedName ]
]

{ #category : #tests }
TestRunnerLimitFixture >> testPasses [
	self assert: 3 + 4 = 7
]

{ #category : #tests }
TestRunnerLimitFixture >> testParksWhenArmed [
	self class isArmed ifFalse: [ ^ self ].
	Processor activeProcess name: self class parkedName.
	SystemClock sleepMillis: 600000
]

{ #category : #tests }
TestRunnerLimitFixture >> testParksWithAScriptWhenArmed [
	self class isArmed ifFalse: [ ^ self ].
	(ScheduleScript named: self class leftScriptName) checkpoint: #testRunnerLimitFixtureParked; install.
	Processor activeProcess name: self class parkedName.
	SystemClock sleepMillis: 600000
]

{ #category : #tests }
TestRunnerLimitFixture >> testLeavesAScriptWhenArmed [
	self class isArmed ifFalse: [ ^ self ].
	(ScheduleScript named: self class leftScriptName) checkpoint: #testRunnerLimitFixtureLeftPoint; install
]

{ #category : #tests }
TestRunnerLimitFixture >> testRunsASchedule [
	self runSchedule: (ScheduleScript named: #testRunnerLimitFixtureSchedule) during: [ nil ]
]

{ #category : #tests }
TestRunnerLimitFixture >> testUninstallsTheJournalWhenArmed [
	self class isArmed ifFalse: [ ^ self ].
	ChangeJournal uninstall
]

{ #category : #tests }
TestRunnerLimitFixture >> testReplacesTheJournalWhenArmed [
	self class isArmed ifFalse: [ ^ self ].
	ChangeJournal install: (SharedQueue new: 4 producers: #many consumers: #one) reference
]

{ #category : #tests }
TestRunnerLimitFixture >> testWaitsForAScriptWhenArmed [
	"Armed: name the process parkedName and wait, a millisecond at a time and at most ten thousand times, until some script is installed."
	| var tries |
	self class isArmed ifFalse: [ ^ self ].
	Processor activeProcess name: self class parkedName.
	tries := 0.
	[ ScheduleScript isInstalled or: [ tries > 10000 ] ] whileFalse: [
		tries := tries + 1.
		SystemClock sleepMillis: 1 ]
]
