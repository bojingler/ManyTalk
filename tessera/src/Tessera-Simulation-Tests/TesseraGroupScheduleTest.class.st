"Random schedules over a simulated group (TesseraGroupCase): two callers sell and restock, repeat their requests under the same key and look them up at any node, while voters crash and start again, the network parts, loses one way and heals, a machine sleeps, a validation stalls, and voters are rebuilt from their peers, one at a time (§2.1's fault budget). Then everything is up again, and what every caller was ever told has to agree with how it ended: an answer that was final stays so, the stock counts what the committed requests did, each once, and the replicas are equal (§1.4, §2.2, §7.2). After the reviewer's programs of 2026-12-25.

The other cases of the simulated group run their one schedule at one seed. Here each test runs one seed, some 100 million steps, and TesseraGroupScheduleTest runSeeds: 1 to: 500 mode: #rebuild says of any number of seeds which of them break something (docs/testing.md)."
Class {
	#name : #TesseraGroupScheduleTest,
	#superclass : #TesseraGroupCase,
	#instVars : [ 'number', 'dice', 'mode', 'requests', 'away', 'rebuilt', 'problems' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraGroupScheduleTest class >> seed: anInteger mode: aSymbol [
	^ (self selector: #testCrashesAndPartitions) setNumber: anInteger mode: aSymbol
]

{ #category : #running }
TesseraGroupScheduleTest class >> runSeeds: aStart to: anEnd mode: aSymbol [
	"Run the schedule of each seed in aSymbol, #plain, #rebuild or #retire; say on the Transcript what each broke, and answer how many did."
	| var broken var rebuilds |
	broken := 0.
	rebuilds := 0.
	aStart to: anEnd do: [ :seed | | case |
		case := self seed: seed mode: aSymbol.
		case problemsOfRun isEmpty ifFalse: [
			broken := broken + 1.
			Transcript show: 'seed ' , seed printString , ': ' , case problems asArray printString; cr ].
		rebuilds := rebuilds + case rebuilds ].
	Transcript show: aSymbol asString , ', seeds ' , aStart printString , ' to ' , anEnd printString , ': ' , broken printString , ' broken, ' , rebuilds printString , ' rebuilds'; cr.
	^ broken
]

{ #category : #initialization }
TesseraGroupScheduleTest >> setNumber: anInteger mode: aSymbol [
	number := anInteger.
	mode := aSymbol.
	dice := TesseraSeededRandom seed: anInteger.
	requests := OrderedCollection new.
	away := Set new.
	rebuilt := 0.
	problems := OrderedCollection new
]

{ #category : #running }
TesseraGroupScheduleTest >> setUp [
	"The tests make a case for each of their seeds; only those set a group up."
	number isNil ifFalse: [ super setUp ]
]

{ #category : #running }
TesseraGroupScheduleTest >> tearDown [
	number isNil ifFalse: [ super tearDown ]
]

{ #category : #running }
TesseraGroupScheduleTest >> seed [
	^ number
]

{ #category : #running }
TesseraGroupScheduleTest >> configure: aConfiguration [
	mode = #retire ifFalse: [ ^ super configure: aConfiguration ].
	^ (aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000
]

{ #category : #running }
TesseraGroupScheduleTest >> problems [
	^ problems
]

{ #category : #running }
TesseraGroupScheduleTest >> rebuilds [
	^ rebuilt
]

{ #category : #running }
TesseraGroupScheduleTest >> problemsOfRun [
	"Set the group up, run my schedule, and answer what it broke; an error is a problem as well."
	[ self setUp.
	self run ] on: Error, TestFailure do: [ :e | e return: (problems add: e class name asString , ': ' , e messageText printString) ].
	[ self tearDown ] on: Error, TestFailure do: [ :e | e return: (problems add: 'at the end: ' , e messageText printString) ].
	^ problems
]

{ #category : #tests }
TesseraGroupScheduleTest >> testCrashesAndPartitions [
	self runSeed: 1 mode: #plain
]

{ #category : #tests }
TesseraGroupScheduleTest >> testRebuiltVoters [
	self runSeed: 1 mode: #rebuild
]

{ #category : #tests }
TesseraGroupScheduleTest >> testRetirementMeanwhile [
	self runSeed: 1 mode: #retire
]

{ #category : #helpers }
TesseraGroupScheduleTest >> runSeed: anInteger mode: aSymbol [
	| case |
	case := self class seed: anInteger mode: aSymbol.
	self assert: case problemsOfRun isEmpty description: aSymbol asString , ', seed ' , anInteger printString , ': ' , case problems asArray printString
]

{ #category : #schedule }
TesseraGroupScheduleTest >> node [
	^ (dice nextBelow: 3) + 1
]

{ #category : #schedule }
TesseraGroupScheduleTest >> run [
	self runFor: 500.
	60 timesRepeat: [ | what |
		what := dice nextBelow: 100.
		what < 40 ifTrue: [ self request ].
		(what >= 40 and: [ what < 70 and: [ requests notEmpty ] ]) ifTrue: [
			self send: (requests at: (dice nextBelow: requests size) + 1) asLookUp: (dice nextBelow: 3) = 0 ].
		what >= 70 ifTrue: [ self disturb ].
		self runFor: (dice nextBelow: (mode = #retire ifTrue: [ 9000 ] ifFalse: [ 900 ])) + 1 ].
	[ away isEmpty ] whileFalse: [ self restartOne ].
	self fault: { #heal } asReadOnlyCopy.
	1 to: 3 do: [ :each | self fault: { #slowAcks. each. 0 } asReadOnlyCopy ].
	self runFor: 15000.
	self judge
]

{ #category : #schedule }
TesseraGroupScheduleTest >> request [
	"A new request, { token. selector. arguments. the answers' places. session. attempts so far }: one in four restocks, the others sell."
	| token |
	token := 't' , (requests size + 1) printString.
	requests add: ((dice nextBelow: 4) = 0
		ifTrue: [ { token. #replenish:. #(1). OrderedCollection new. self caller. 0 } ]
		ifFalse: [ { token. #sellOneFor:. { token }. OrderedCollection new. self caller. 0 } ]).
	self send: requests last asLookUp: false
]

{ #category : #schedule }
TesseraGroupScheduleTest >> caller [
	^ (dice nextBelow: 2) = 0 ifTrue: [ alice ] ifFalse: [ bob ]
]

{ #category : #schedule }
TesseraGroupScheduleTest >> nextAttemptOf: aRequest [
	aRequest at: 6 put: (aRequest at: 6) + 1.
	^ self attempt: (aRequest at: 2) with: (aRequest at: 3) token: aRequest first session: (aRequest at: 5) attempt: (aRequest at: 6)
]

{ #category : #schedule }
TesseraGroupScheduleTest >> send: aRequest asLookUp: aBoolean [
	(aRequest at: 4) add: (self
		deliver: (self nextAttemptOf: aRequest)
		operation: (aBoolean ifTrue: [ #lookUp: ] ifFalse: [ #submit: ])
		at: self node
		after: (dice nextBelow: 400))
]

{ #category : #schedule }
TesseraGroupScheduleTest >> disturb [
	| kind node |
	kind := dice nextBelow: 12.
	node := self node.
	(mode = #rebuild and: [ (dice nextBelow: 3) = 0 and: [ (away includes: node) not and: [ self isWhole ] ] ]) ifTrue: [
		rebuilt := rebuilt + 1.
		^ self fault: { #rebuild. node } asReadOnlyCopy ].
	kind <= 2 ifTrue: [
		(away includes: node) ifTrue: [ ^ self ].
		away add: node.
		^ self fault: { #crash. node } asReadOnlyCopy ].
	kind <= 5 ifTrue: [ ^ away isEmpty ifFalse: [ self restartOne ] ].
	kind = 6 ifTrue: [ ^ self fault: { #partition. { { node } asReadOnlyCopy. (#(1 2 3) reject: [ :each | each = node ]) asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy ].
	kind = 7 ifTrue: [ ^ self fault: { #heal } asReadOnlyCopy ].
	kind = 8 ifTrue: [ ^ self fault: { #lose. node. (node rem: 3) + 1 } asReadOnlyCopy ].
	kind = 9 ifTrue: [ ^ self fault: { #stallValidation. node. (dice nextBelow: 600) + 1 } asReadOnlyCopy ].
	kind = 10 ifTrue: [ ^ self fault: { #suspend. node. (dice nextBelow: 900) + 1 } asReadOnlyCopy ].
	^ self fault: { #slowAcks. node. dice nextBelow: 300 } asReadOnlyCopy
]

{ #category : #schedule }
TesseraGroupScheduleTest >> isWhole [
	"Whether every voter that was rebuilt holds again what it had: the budget is one voter's storage at a time."
	^ ((self ask: #log) count: [ :each | each includes: #restored ]) = rebuilt
]

{ #category : #schedule }
TesseraGroupScheduleTest >> restartOne [
	| node |
	node := (away asArray sorted: [ :a :b | a <= b ]) first.
	away remove: node.
	self fault: { #restart. node } asReadOnlyCopy
]

{ #category : #judging }
TesseraGroupScheduleTest >> leading [
	"The node that leads in the latest term, or nil."
	| leaders |
	leaders := (self ask: #leaders) asArray sorted: [ :a :b | a last <= b last ].
	^ leaders isEmpty ifTrue: [ nil ] ifFalse: [ leaders last first ]
]

{ #category : #judging }
TesseraGroupScheduleTest >> judge [
	"How each request ended, as a look-up at the leader says, and whether everything agrees with that."
	| var count |
	count := 0.
	requests do: [ :each | | status |
		status := self endOf: each.
		status isNil
			ifTrue: [ problems add: each first , ' has no final status' ]
			ifFalse: [
				(status kind = #committed or: [ status kind = #retiredRequest and: [ status disposition = #WasCommitted ] ]) ifTrue: [
					count := count + ((each at: 2) = #replenish: ifTrue: [ 1 ] ifFalse: [ -1 ]) ].
				self judge: each by: status ] ].
	self judgeCount: count.
	mode = #rebuild ifTrue: [ self isWhole ifFalse: [ problems add: 'a rebuilt voter does not vote again' ] ]
]

{ #category : #judging }
TesseraGroupScheduleTest >> endOf: aRequest [
	"Its final status, asked for five times at most, or nil."
	5 timesRepeat: [ | leader var status |
		leader := self leading.
		leader isNil ifFalse: [
			status := self lookUp: (self nextAttemptOf: aRequest) at: leader.
			(status notNil and: [ #(#committed #rejected #unrecorded #retiredRequest) includes: status kind ]) ifTrue: [ ^ status ] ] ].
	^ nil
]

{ #category : #judging }
TesseraGroupScheduleTest >> judge: aRequest by: aStatus [
	"Every answer it ever got: a final one agrees with aStatus, and the others are ones that promise nothing."
	(aRequest at: 4) do: [ :place | | answer |
		answer := self responseOn: place.
		answer isNil ifFalse: [
			((#(#committed #rejected) includes: answer kind) and: [ (self is: answer in: aStatus) not ]) ifTrue: [
				problems add: aRequest first , ' was answered ' , answer printString , ' and is ' , aStatus printString ].
			(#(#committed #rejected #unrecorded #redirect #notAdmitted #outcomeUnknown #retiredRequest) includes: answer kind) ifFalse: [
				problems add: aRequest first , ' was answered ' , answer printString ] ] ]
]

{ #category : #judging }
TesseraGroupScheduleTest >> is: anAnswer in: aStatus [
	aStatus kind = #retiredRequest ifTrue: [ ^ (anAnswer kind = #committed) = (aStatus disposition = #WasCommitted) ].
	^ anAnswer kind = aStatus kind and: [ anAnswer outcome = aStatus outcome and: [ anAnswer receipt = aStatus receipt ] ]
]

{ #category : #judging }
TesseraGroupScheduleTest >> judgeCount: aCount [
	| answer digests |
	answer := self queryAt: self leading selector: #count with: #().
	(answer notNil and: [ answer kind = #read and: [ answer result = aCount ] ]) ifFalse: [
		problems add: 'the stock is ' , answer printString , ', where the requests make it ' , aCount printString ].
	self runFor: 2000.
	digests := self digests.
	(digests size = 3 and: [ digests asSet size = 1 ]) ifFalse: [ problems add: 'the replicas differ' ]
]
