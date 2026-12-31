"A group of two homes returns to service while its machines crash and start again, the network parts, loses one way and heals (TESSERA §6.4.3, §6.4.4, §2.1's fault budget; TM9's slice 9d): eight rounds in the old group after its backup, each with a fault and a request, then the old lineage fenced, the leases awaited, and forty rounds of five seconds, each with a fault by chance and a request to a home at a machine by chance; the baseline is declared as soon as the authority lets it be. In the end everything is up. What each caller was ever told has to agree with how it ended: a key of the backup keeps its outcome or is unknown for a while; one that the home cannot know is unknown, or the caller is sent on, and it never runs; in two seeds of three the old voters are read first, all or two of them, and then the keys after the backup are brought back and the others settled; in the third they are read at the end, and a key after the backup is then answered with LATE beside it; a new one runs at most once, and once it was answered as committed it stays so; and the replicas are equal."
Class {
	#name : #TesseraRestorationByChanceTest,
	#superclass : #TesseraRestorationCase,
	#instVars : [ 'number', 'dice', 'away', 'dave', 'counts', 'declared', 'problems', 'lostKinds', 'earlier', 'readers' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraRestorationByChanceTest class >> runSeeds: aStart to: anEnd [
	"Run the schedule of each seed; say on the Transcript what each broke, and answer { how many did. the fences and baselines that were committed more often than once }."
	| var broken var again |
	broken := 0.
	again := 0.
	aStart to: anEnd do: [ :seed | | case |
		case := (self selector: #testSeedsA) setNumber: seed.
		case problemsOfRun isEmpty ifFalse: [
			broken := broken + 1.
			Transcript show: 'seed ' , seed printString , ': ' , case problems asArray printString; cr ].
		again := again + case repeats ].
	^ { broken. again }
]

{ #category : #initialization }
TesseraRestorationByChanceTest >> setNumber: aNumber [
	number := aNumber.
	dice := TesseraSeededRandom seed: aNumber.
	away := Set new.
	counts := Array new: 2 withAll: 5.
	lostKinds := #(#outcomeUnknown).
	declared := false.
	problems := OrderedCollection new
]

{ #category : #running }
TesseraRestorationByChanceTest >> isOutsideTheFormat [
	"A test of mine runs several groups, one for each of its seeds; exportSeeds:to: writes their histories."
	^ true
]

{ #category : #running }
TesseraRestorationByChanceTest class >> exportSeeds: aStart to: anEnd [
	"Run the schedule of each seed and write its history to the Transcript, framed as TesseraGroupTest exportHistoryOf:selector: frames it, for the checker written apart (tessera/docs/checker.md); a run that broke something is named so."
	aStart to: anEnd do: [ :seed | | case lines |
		case := (self selector: #testSeedsA) setNumber: seed.
		lines := case linesOfRun.
		Transcript show: '>>> tessera-history ' , self name asString , '-' , seed printString , (case problems isEmpty ifTrue: [ '' ] ifFalse: [ '-failed' ]); cr.
		lines do: [ :line | Transcript show: line; cr ].
		Transcript show: '<<< tessera-history'; cr ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> linesOfRun [
	| lines |
	[ self setUp.
	self run ] on: Error, TestFailure do: [ :e | e return: (problems add: e class name asString , ': ' , e messageText printString) ].
	lines := self historyLines.
	[ self tearDown ] on: Error, TestFailure do: [ :e | e return: (problems add: 'at the end: ' , e messageText printString) ].
	^ lines
]

{ #category : #running }
TesseraRestorationByChanceTest >> homeCount [
	^ 2
]

{ #category : #running }
TesseraRestorationByChanceTest >> seed [
	^ number
]

{ #category : #running }
TesseraRestorationByChanceTest >> setUp [
	"The tests make a case for each of their seeds; only those set a group up."
	number isNil ifFalse: [ super setUp ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> tearDown [
	number isNil ifFalse: [ super tearDown ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> problems [
	^ problems
]

{ #category : #running }
TesseraRestorationByChanceTest >> repeats [
	"How many fences and baselines the log holds beyond the two of each home."
	^ (self controlKinds count: [ :each | each ~= 107 ]) - 4
]

{ #category : #running }
TesseraRestorationByChanceTest >> problemsOfRun [
	[ self setUp.
	self run ] on: Error, TestFailure do: [ :e | e return: (problems add: e class name asString , ': ' , e messageText printString) ].
	[ self tearDown ] on: Error, TestFailure do: [ :e | e return: (problems add: 'at the end: ' , e messageText printString) ].
	^ problems
]

{ #category : #running }
TesseraRestorationByChanceTest >> run [
	| fresh |
	#(1 2) do: [ :home | self assert: (self deliver: #replenish: with: #(5) token: 'r1' as: alice home: home at: self leader) isCommitted ].
	self backUp.
	#(1 2) do: [ :home | self assert: (self deliver: #replenish: with: #(5) token: 'r2' as: alice home: home at: self leader) isCommitted ].
	readers := self readersOfRun.
	earlier := ((1 to: 8) collect: [ :i | self earlierRound: i ]) asArray.
	number \\ 3 = 0
		ifTrue: [ self restore ]
		ifFalse: [ self restoreReading: readers ].
	away := Set new.
	dave := self sessionOf: 'dave'.
	number \\ 3 = 0
		ifTrue: [ self runFor: (self minutes: 10) ]
		ifFalse: [
			counts := Array new: 2 withAll: 10.
			lostKinds := #(#outcomeUnknown #closedSession) ].
	fresh := (1 to: 40) collect: [ :i | self round: i ].
	self fault: #(#heal) asReadOnlyCopy.
	away copy do: [ :each | self fault: { #restart. each } asReadOnlyCopy ].
	self runFor: (self minutes: 2).
	self declareIfAllowed.
	self runFor: (self minutes: 1).
	declared ifFalse: [ problems add: 'no baseline' ].
	#(1 2) do: [ :home |
		(self ask: 'r1' as: alice home: home at: self leader) = #committed ifFalse: [ problems add: 'r1 at home ' , home printString ] ].
	number \\ 3 = 0 ifFalse: [
		self reconcile.
		#(1 2) do: [ :home |
			((self ask: 'r2' as: alice home: home at: self leader) = #committed or: [ readers size = 1 ]) ifFalse: [ problems add: 'r2 at home ' , home printString ].
			self checkNeverSentAt: home.
			self checkEarlierAt: home ] ].
	fresh do: [ :each | each notNil ifTrue: [ self settle: each ] ].
	number \\ 3 = 0 ifTrue: [ self findLate ].
	#(1 2) do: [ :home | self checkHome: home ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> round: aNumber [
	"A fault, a request, and what it was told; answers { token. home. kind } of a request of dave's, or nil."
	| home node token |
	self faultByChance.
	self declareIfAllowed.
	home := (dice nextBelow: 2) + 1.
	node := (dice nextBelow: 3) + 1.
	(dice nextBelow: 3) = 0 ifTrue: [
		self check: (self ask: 'r1' as: alice home: home at: node) in: #(#committed #outcomeUnknown) of: 'r1' round: aNumber.
		^ nil ].
	(dice nextBelow: 3) = 0 ifTrue: [
		self check: (self ask: 'x' as: alice home: home at: node) in: lostKinds of: 'a key never sent' round: aNumber.
		self check: (self ask: 'r2' as: alice home: home at: node) in: (number \\ 3 = 0 ifTrue: [ #(#outcomeUnknown) ] ifFalse: [ #(#committed #outcomeUnknown) ]) of: 'a key after the backup' round: aNumber.
		number \\ 3 = 0 ifFalse: [ self reconcile ].
		^ nil ].
	token := 'd' , aNumber printString.
	^ { token. home. self ask: token as: dave home: home at: node }
]

{ #category : #running }
TesseraRestorationByChanceTest >> check: aKind in: someKinds of: aText round: aNumber [
	"A caller may also be sent on, or hear nothing."
	(aKind isNil or: [ aKind = #redirect or: [ someKinds includes: aKind ] ]) ifFalse: [
		problems add: 'round ' , aNumber printString , ': ' , aText , ' was answered ' , aKind printString ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> ask: aToken as: aSession home: anIndex at: aNode [
	| response |
	response := self deliver: #replenish: with: #(5) token: aToken as: aSession home: anIndex at: aNode.
	^ response isNil ifTrue: [ nil ] ifFalse: [ response kind ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> findLate [
	"The old voters are found when the group has long gone on: r2 is answered from then on, with LATE beside it, and changes no count; x never ran."
	self readLater: #(1 2 3).
	2 timesRepeat: [ self reconcile ].
	#(1 2) do: [ :home | | found |
		found := self deliver: #replenish: with: #(5) token: 'r2' as: alice home: home at: self leader.
		(found notNil and: [ found isCommitted and: [ found isLate ] ]) ifFalse: [ problems add: 'r2, found late, at home ' , home printString , ': ' , found printString ].
		self checkNeverSentAt: home.
		self checkEarlierAt: home ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> readersOfRun [
	"The old voters that are found: all of them, two, or in every sixth schedule one alone, which settles no session."
	number \\ 3 < 2 ifTrue: [ ^ #(1 2 3) ].
	^ number even ifTrue: [ #(1 3) ] ifFalse: [ { (dice nextBelow: 3) + 1 } ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> earlierRound: aNumber [
	"In the old group, after the backup: a fault, and a request of alice's to a home, which goes from machine to machine until one takes it. A leader that is cut off takes it as well and never answers, so that its entry may stand in one log, and nobody knows. Answers { token. home. the kind that alice was told, or nil }."
	| home first var told token |
	self faultByChance.
	home := (dice nextBelow: 2) + 1.
	first := dice nextBelow: 3.
	token := 'o' , aNumber printString.
	told := #redirect.
	0 to: 2 do: [ :i |
		told = #redirect ifTrue: [ told := self ask: token as: alice home: home at: first + i \\ 3 + 1 ] ].
	^ { token. home. told }
]

{ #category : #running }
TesseraRestorationByChanceTest >> checkNeverSentAt: aHome [
	"A key that was never sent is denied where the reconciliation settles alice's session, and unknown where it does not."
	| settled |
	settled := (TesseraIdRuns fromRuns: ((self reportOn: aHome) at: 2)) includes: ((TesseraTce decode: (self attempt: #replenish: with: #(5) token: 'x' session: alice attempt: 1) key) at: 5).
	(self ask: 'x' as: alice home: aHome at: self leader) = (settled ifTrue: [ #closedSession ] ifFalse: [ #outcomeUnknown ])
		ifFalse: [ problems add: 'x at home ' , aHome printString , ', her session settled: ' , settled printString ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> checkEarlierAt: aHome [
	"What the old group answered to its last requests, and what the new one says of them: one that was told to be committed is never denied, and is known where every voter was read. One that is answered as committed, and not as found late, counts."
	(earlier select: [ :each | (each at: 2) = aHome ]) do: [ :each | | now |
		now := self deliver: #replenish: with: #(5) token: each first as: alice home: aHome at: self leader.
		((each at: 3) = #committed and: [ now isCommitted not and: [ now kind = #closedSession or: [ readers size = 3 ] ] ])
			ifTrue: [ problems add: each printString , ' is answered ' , now kind printString ].
		(now isCommitted and: [ now isLate not ]) ifTrue: [ counts at: aHome put: (counts at: aHome) + 5 ] ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> settle: aRequest [
	"In the end dave's key commits, whatever dave was told before: by its first evaluation or by this one."
	(self ask: aRequest first as: dave home: (aRequest at: 2) at: self leader) = #committed ifFalse: [ problems add: aRequest printString , ' does not commit' ].
	counts at: (aRequest at: 2) put: (counts at: (aRequest at: 2)) + 5
]

{ #category : #running }
TesseraRestorationByChanceTest >> checkHome: anIndex [
	"What the requests added up to, and three equal replicas. A follower hears of the last entries with the leader's next heartbeat, and ticks go on meanwhile, so that they are compared for a minute until they agree."
	| home replies var tries |
	home := (configurations at: anIndex) home.
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: (targets at: anIndex) oid) operation: (TesseraRecords sendOperation: #count) arguments: #() declared: #()). #query:. self leader. home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 20000.
	(self responseOn: replies) result = (counts at: anIndex) ifFalse: [ problems add: 'the count of home ' , anIndex printString ].
	tries := 0.
	[ (self replicasAgreeAt: home) or: [ tries >= 12 ] ] whileFalse: [
		tries := tries + 1.
		self runFor: 5000 ].
	tries >= 12 ifTrue: [ problems add: 'the replicas of home ' , anIndex printString , ' differ' ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> replicasAgreeAt: aHome [
	| digests |
	digests := ((self ask: #roles) collect: [ :each | ((world request: #homeOf:home: withArguments: { each first. aHome } asReadOnlyCopy) observation value request: #stateDigest) observation value ]) asArray.
	^ digests size = 3 and: [ digests allSatisfy: [ :each | each = digests first ] ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> declareIfAllowed [
	"The authority refuses while a lease of the old lineage may be in force, and while a machine has not shown its storage for a minute."
	declared ifTrue: [ ^ self ].
	(self refusalOf: [ self declareBaseline ]) isNil ifTrue: [ declared := true ]
]

{ #category : #running }
TesseraRestorationByChanceTest >> faultByChance [
	"One machine at a time is away or cut off."
	| kind node |
	kind := dice nextBelow: 7.
	node := (dice nextBelow: 3) + 1.
	away notEmpty ifTrue: [
		kind < 4 ifTrue: [
			away copy do: [ :each |
				self fault: { #restart. each } asReadOnlyCopy.
				away remove: each ] ].
		^ self ].
	kind = 0 ifTrue: [ ^ self fault: { #partition. { { node } asReadOnlyCopy. (#(1 2 3) reject: [ :each | each = node ]) asArray asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy ].
	kind = 1 ifTrue: [ ^ self fault: { #lose. node. node \\ 3 + 1 } asReadOnlyCopy ].
	kind < 4 ifTrue: [ ^ self fault: #(#heal) asReadOnlyCopy ].
	kind = 4 ifTrue: [ ^ #(1 2 3) do: [ :each |
		self fault: { #crash. each } asReadOnlyCopy.
		self fault: { #restart. each } asReadOnlyCopy ] ].
	away add: node.
	self fault: { #crash. node } asReadOnlyCopy
]

{ #category : #helpers }
TesseraRestorationByChanceTest >> assertSeeds: someNumbers [
	someNumbers do: [ :each | | found |
		found := (self class selector: #testSeedsA) setNumber: each; problemsOfRun.
		self assert: found isEmpty description: 'seed ' , each printString , ': ' , found asArray printString ]
]

{ #category : #tests }
TesseraRestorationByChanceTest >> testSeedsA [
	self assertSeeds: #(1 2)
]

{ #category : #tests }
TesseraRestorationByChanceTest >> testSeedsB [
	self assertSeeds: #(3 4)
]

{ #category : #tests }
TesseraRestorationByChanceTest >> testSeedsC [
	self assertSeeds: #(5 6)
]

{ #category : #tests }
TesseraRestorationByChanceTest >> testSeedsD [
	self assertSeeds: #(7 8)
]

{ #category : #tests }
TesseraRestorationByChanceTest >> testAnEntryThatNoVoterKnewCommittedStandsInTheHistory [
	"In schedule 128 a majority of the old group accepted entry 35, and the leader stopped before it heard so: the reconciliation proves it committed, and the new group begins with it. The history has the old log through that entry, or its reader could not tell what the new group began with."
	| lines |
	lines := ((self class selector: #testSeedsA) setNumber: 128) linesOfRun.
	self assert: (lines first includesSubstring: '"from":{"group":1,"position":[35,1]}').
	self assert: (lines anySatisfy: [ :each | each includesSubstring: '"group":1,"kind":"entry","index":35,' ])
]
