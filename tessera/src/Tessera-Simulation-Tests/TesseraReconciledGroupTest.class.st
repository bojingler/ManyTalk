"A restored group that begins with what the old voters still show after the backup, and settles what it can about old requests (TESSERA §6.4.3, step 5; §6.4.4; TM9's slice 9e2)."
Class {
	#name : #TesseraReconciledGroupTest,
	#superclass : #TesseraRestorationCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #tests }
TesseraReconciledGroupTest >> testWhatTheOldVotersShowIsBroughtBack [
	"r2 and carol's request were committed after the backup and are answered with the receipts that they had. One entry stood in its leader's log alone. All three voters are read, so that every old session is settled, and a key that the home does not hold was never admitted."
	| carol dave receipt leader |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	receipt := (self replenish: 5 token: 'r2' as: alice) receipt.
	carol := self sessionOf: 'carol'.
	self assert: (self replenish: 5 token: 'r1' as: carol) isCommitted.
	leader := self leader.
	self fault: { #partition. { { leader } asReadOnlyCopy. (#(1 2 3) reject: [ :each | each = leader ]) asArray asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	self assert: (self replenish: 5 token: 'cut off' as: alice) isNil.
	self restoreReading: #(1 2 3).
	self assert: reconciliation isWhole.
	dave := self sessionOf: 'dave'.
	self runFor: (self minutes: 1).
	self reconcile.
	self declareBaseline.
	self runFor: 20000.
	self assert: self controlKinds equals: #(106 107 108) asArray.
	self assert: (self replenish: 5 token: 'r2' as: alice) receipt equals: receipt.
	self assert: (self replenish: 5 token: 'r1' as: carol) isCommitted.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 15.
	#('cut off' 'never sent') do: [ :each | self assert: (self lookUp: each as: alice) kind equals: #closedSession ].
	self assert: (self replenish: 7 token: 'r1' as: dave) isCommitted.
	self runFor: 20000.
	self assertReplicasAgree
]

{ #category : #tests }
TesseraReconciledGroupTest >> testOneOldVoterBringsBackWhatItKnewCommittedAndSettlesNothing [
	"Two machines of three are gone with their disks. What the third recorded as committed is enough to bring the requests back (§6.4.4, 'Shown committed, by state made from it'); that there was no other nobody can tell."
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self runFor: 30000.
	self restoreReading: #(2).
	self activate.
	self reconcile.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self assert: (self lookUp: 'never sent' as: alice) kind equals: #outcomeUnknown.
	self assert: self controlKinds equals: #(106 108) asArray
]

{ #category : #tests }
TesseraReconciledGroupTest >> testWithNoOldVoterTheGroupBeginsFromTheBackup [
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self restoreReading: #().
	self activate.
	self reconcile.
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self assert: (self replenish: 5 token: 'r2' as: alice) kind equals: #outcomeUnknown
]

{ #category : #tests }
TesseraReconciledGroupTest >> testAnOpenKeyKeepsItsSessionOpen [
	"alice sent two requests more. 'cut off' stands in the log of a leader that was cut off and stopped, and nowhere else: it was never admitted, and the home gets the proof for this one key. 'r2' stalled at the other follower, written and not validated: it is open, and so is every other key of alice's session. bob's is settled."
	| var leader var answer open |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	leader := self leader.
	self fault: { #partition. { { leader } asReadOnlyCopy. (#(1 2 3) reject: [ :each | each = leader ]) asArray asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	self assert: (self replenish: 5 token: 'cut off' as: alice) isNil.
	self fault: { #crash. leader } asReadOnlyCopy.
	self runFor: (self minutes: 2).
	self fenceOld.
	self holdNextRequest: #validation for: (self minutes: 11).
	answer := self replenish: 5 token: 'r2' as: alice.
	self assert: answer isNil.
	self recoverReading: #(1 2 3).
	self assert: ((self reportOn: configuration home) at: 3) size equals: 1.
	self beginNew.
	self activate.
	self reconcile.
	open := TesseraIdRuns fromRuns: ((self order: { 0. #[1]. 1 }) at: 5).
	self assert: { open includes: alice session. open includes: bob session } equals: { true. false }.
	self assert: (self lookUp: 'cut off' as: alice) kind equals: #closedSession.
	#('r2' 'never sent') do: [ :each | self assert: (self lookUp: each as: alice) kind equals: #outcomeUnknown ].
	self assert: (self lookUp: 'never sent' as: bob) kind equals: #closedSession.
	self assert: self controlKinds equals: #(106 108 107 107) asArray.
	self reconcile.
	self assert: self controlKinds size equals: 4
]

{ #category : #tests }
TesseraReconciledGroupTest >> testAHomeCreatedAfterTheBackupIsBroughtBack [
	"No backup holds it; its whole history is in the logs of the old voters."
	| further reference |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	further := self newHomeConfiguration.
	reference := self openHome: further.
	configurations add: further.
	targets add: (RemoteStandIn for: (Smalltalk at: self rootClass) oid: reference oid timeline: 1).
	self assert: (self deliver: #replenish: with: #(3) token: 'n1' as: alice home: 2 at: self leader) isCommitted.
	self restoreReading: #(1 2 3).
	self activate.
	self reconcile.
	self assert: (self deliver: #replenish: with: #(3) token: 'n1' as: alice home: 2 at: self leader) isCommitted.
	self assert: (self deliver: #replenish: with: #(3) token: 'never sent' as: alice home: 2 at: self leader) kind equals: #closedSession.
	self assert: (self deliver: #replenish: with: #(3) token: 'n1' as: (self sessionOf: 'dave') home: 2 at: self leader) result equals: 6
]

{ #category : #tests }
TesseraReconciledGroupTest >> testOldVotersThatCompactedPastTheBackupAreTheImage [
	"The old group took a checkpoint after the backup and dropped its log's prefix, so that the backup and the logs do not meet. The state of an old voter's checkpoint goes further, and the replay begins there."
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self checkpointAt: self leader.
	self runFor: (self minutes: 1).
	self assert: (self replenish: 5 token: 'r3' as: alice) isCommitted.
	self assert: ((self ask: #bases) allSatisfy: [ :each | (each at: 2) > backup description position first ]).
	self restoreReading: #(1 2 3).
	self assert: reconciliation isWhole.
	self activate.
	self reconcile.
	#('r1' 'r2' 'r3') do: [ :each | self assert: (self replenish: 5 token: each as: alice) isCommitted ].
	self assert: (self lookUp: 'never sent' as: alice) kind equals: #closedSession.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 15
]

{ #category : #tests }
TesseraReconciledGroupTest >> testWhatIsFoundLateIsAnsweredAndChangesNothing [
	"T93, T96. The group began from the backup alone and is in service. Then the old voters' directories are found. r2 completed: it is answered with its old receipt, never without LATE beside it, and the count stays. The deployment sees it on its list until somebody has decided."
	| receipt dave var found late key |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	receipt := (self replenish: 5 token: 'r2' as: alice) receipt.
	self restoreReading: #().
	self activate.
	dave := self sessionOf: 'dave'.
	found := self replenish: 7 token: 'd1' as: dave.
	self assert: { found isCommitted. found lineages asArray } equals: { true. { 2. 2 } }.
	self assert: (self queryAt: self leader selector: #count with: #()) lineages asArray equals: { nil. 2 }.
	self assert: (self replenish: 5 token: 'r2' as: alice) kind equals: #outcomeUnknown.
	self readLater: #(1 2 3).
	self assert: ((self reportOn: configuration home) at: 5) size = 1 description: 'r2 alone, and nothing that the backup held'.
	self reconcile.
	found := self replenish: 5 token: 'r2' as: alice.
	self assert: { found isCommitted. found receipt. found isLate. found lineages asArray } equals: { true. receipt. true. { 1. 2 } }.
	late := TesseraTce decode: found late.
	key := TesseraTce decode: (self attempt: #replenish: with: #(5) token: 'r2' session: alice attempt: 1) key.
	self assert: { late first. late at: 2. late at: 3. late at: 4. (late at: 5) first } equals: { 51. key. 1. TesseraSha384 digestOf: receipt. 2 }.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 12.
	found := self replenish: 5 token: 'r1' as: alice.
	self assert: { found isCommitted. found isLate. found lineages asArray } equals: { true. false. { 1. 2 } }.
	found := self replenish: 7 token: 'd1' as: dave.
	self assert: { found isLate. found lineages asArray } equals: { false. { 2. 2 } }.
	self assert: (self lookUp: 'never sent' as: alice) kind equals: #closedSession.
	self assert: ((self homeOf: self leader) request: #lateReport) observation value size equals: 1.
	((self homeOf: self leader) request: #lateReport) observation value do: [ :each | self assert: { (TesseraTce decode: each first) at: 2. each at: 3. (each at: 4) size. each last } equals: { key. receipt. 0. (self attempt: #replenish: with: #(5) token: 'r2' session: alice attempt: 1) binding } ].
	self assert: self lastResult first equals: 1.
	self assert: (self lastResult at: 2) isEmpty.
	self assert: (self lastResult at: 3) isEmpty.
	self assert: (self lastResult at: 4) isEmpty description: 'the findings are told on demand'.
	self assert: (self lastResult copyFrom: 6 to: 7) asArray equals: { 1. 1 }.
	self assert: (self order: { 2. TesseraTce encode: { 10. 1. 1. 'alice' utf8Encoded. 1. #[9] }. TesseraSha384 digestOf: #[1] }) equals: { 2. 'no finding about that key' utf8Encoded }.
	self assert: ((self order: { 0. #[1]. 1 }) at: 4) size equals: 1.
	self assert: ((self order: { 0. #[1]. 2 }) at: 4) isEmpty.
	self assert: ((self order: { 2. TesseraTce encode: key. TesseraSha384 digestOf: 'done again by hand' utf8Encoded }) copyFrom: 6 to: 7) asArray equals: { 0. 1 }.
	self assert: ((self order: { 0. #[1]. 1 }) at: 4) first last last equals: (TesseraSha384 digestOf: 'done again by hand' utf8Encoded).
	self assert: (((self order: { 2. TesseraTce encode: key. TesseraSha384 digestOf: 'by nobody' utf8Encoded }) at: 2) utf8Decoded endsWith: ', for another reason: this decision is recorded nowhere here').
	self assert: ((self homeOf: self leader) request: #lateReport) observation value isEmpty.
	self runFor: 20000.
	self assertReplicasAgree.
	self assertHistoryTells: { '"version":13'. '"from":{"group":1,"position":['. '"kind":"lineage","act":"fenced","lineage":1,'. '"kind":"lineage","act":"inService","lineage":2'. '"control":"fence","lineage":2,'. '"control":"late","issuer":1,'. '"control":"complete","issuer":1,'. '"control":"inService","lineage":2'. '"lineages":[1,2],"late":{"hex":'. '"lineages":[2,2],"late":null'. '"lineages":[null,2],"late":null' }
]

{ #category : #helpers }
TesseraReconciledGroupTest >> assertHistoryTells: someTexts [
	"The run as one history of both lineages (historyLines), which the checker written apart reads."
	| lines |
	lines := self historyLines.
	someTexts do: [ :each | self assert: (lines anySatisfy: [ :line | line includesSubstring: each ]) description: 'the history does not say ' , each ]
]

{ #category : #tests }
TesseraReconciledGroupTest >> testAReportAboutMoreThanTheGroupBeganWithIsNotBelieved [
	"The group began from the plain backup, and the report says what the old voters show beyond it as if the group had begun with that. r2 stays unknown, where it would have been denied."
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self restoreReading: #().
	self activate.
	self readLater: #(1 2 3).
	installed := nil.
	self reconcile.
	self assert: (((self lastResult at: 2) collect: [ :run | run first ]) includes: alice session) description: 'the operator is told whose requests differ'.
	self assert: (self lookUp: 'r2' as: alice) kind equals: #outcomeUnknown
]

{ #category : #helpers }
TesseraReconciledGroupTest >> toldOf: aBlock [
	"What a restorer writes, with spaces for the ends of lines."
	| stream |
	stream := WriteStream on: String new.
	aBlock value: TesseraRestorer new value: stream.
	^ stream contents collect: [ :each | each isSeparator ifTrue: [ Character space ] ifFalse: [ each ] ]
]

{ #category : #tests }
TesseraReconciledGroupTest >> testARefusedRequestIsToldAsOne [
	"r2 was rejected, since nothing was in stock, and is found late with r3, which was carried out: whoever did r2 again would do what was refused."
	| found words |
	self backUp.
	self assert: (self submit: (self attempt: #sellOneFor: with: { 'o1' } token: 'r2' session: alice attempt: 1) at: self leader) isRejected.
	self assert: (self replenish: 5 token: 'r3' as: alice) isCommitted.
	self restoreReading: #().
	self activate.
	self readLater: #(1 2 3).
	self reconcile.
	found := self submit: (self attempt: #sellOneFor: with: { 'o1' } token: 'r2' session: alice attempt: 1) at: self leader.
	self assert: { found isRejected. found isLate } equals: { true. true }.
	self assert: self lastResult last equals: 2.
	words := self toldOf: [ :restorer :stream | restorer putLate: ((self order: { 0. #[1]. 1 }) at: 4) on: stream ].
	self assert: (words includesSubstring: 'refused, and nothing is missing: a request of alice, session ' , alice session printString , ', token r2') description: words.
	self assert: (words includesSubstring: 'CARRIED OUT, AND ITS CHANGE IS MISSING: a request of alice, session ' , alice session printString , ', token r3, in lineage 1     it asked for (1 replenish:) with (5)') description: words
]

{ #category : #tests }
TesseraReconciledGroupTest >> testARefusedFindingHoldsUpNoOther [
	"r2 and r3 are found late; that of r2 fits no entry. r3 is recorded, and why r2 is not is told."
	| report bad result |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self assert: (self replenish: 5 token: 'r3' as: alice) isCommitted.
	self restoreReading: #().
	self activate.
	self readLater: #(1 2 3).
	report := self reportOn: configuration home.
	self assert: (report at: 5) size equals: 2.
	bad := ((report at: 5) first copyFrom: 1 to: 5) asArray copyWith: (TesseraTce encode: { 11. nil. 1. { ByteArray new: TesseraProfile entryBound }. #(). nil }).
	result := self order: { 1. { report first. #(). #(). report at: 4. { bad. (report at: 5) last }. #() } }.
	self assert: result first equals: 1.
	self assert: (result at: 3) size equals: 1.
	self assert: ((result at: 3) first utf8Decoded beginsWith: 'the finding fits no entry').
	self assert: result last equals: 1
]

{ #category : #helpers }
TesseraReconciledGroupTest >> lastResult [
	"What a home answered to the last order (TesseraHome carryOut:)."
	^ TesseraTce decode: (world request: #settled) observation value last last
]

{ #category : #helpers }
TesseraReconciledGroupTest >> order: anOrder [
	"The first home's result of anOrder; its leader alone answers."
	| before |
	before := (world request: #settled) observation value size.
	(world request: #order:by: withArguments: { 1. TesseraTce encode: anOrder }) observation value.
	self runFor: 10000.
	self assert: (world request: #settled) observation value size - before equals: 1.
	self assert: ((world request: #settled) observation value last copyFrom: 1 to: 2) equals: { 1. TesseraSha384 digestOf: (TesseraTce encode: anOrder) }.
	^ self lastResult
]

{ #category : #tests }
TesseraReconciledGroupTest >> testTheFirstLineagesVotersAreFoundInTheThird [
	"§7.6, L2695 to L2700, restoring twice. Lineage 1 commits r2 after its backup; lineage 2 begins from that and never learns of r2; lineage 3 begins from a backup of lineage 2. Then lineage 1's voters are found: r2 is told with LATE, which names lineage 1, and what they do not show is denied."
	| old first firstWorld fences found |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	first := backup.
	old := configurations asArray.
	firstWorld := world.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self restore.
	self activate.
	self backUp.
	self restore.
	self activate.
	self assert: (self lookUp: 'r2' as: alice) kind equals: #outcomeUnknown.
	reconciliation := TesseraReconciliation of: first verdicts: (TesseraVerdicts of: (firstWorld request: #retainedVoters) observation value mechanism: 3) lineage: 1 group: 1 configurations: old.
	fences := (TesseraStatement fromSigned: (self tell: #fenceStatement with: #())) body first.
	(world request: #reconcile:by: withArguments: { 1. self shared: (reconciliation reportOn: 1 issuedIn: 1 from: 1 through: fences first last evidence: (TesseraSha384 digestOf: #[1]) since: first) } asReadOnlyCopy) observation value.
	self runFor: 10000.
	found := self replenish: 5 token: 'r2' as: alice.
	self assert: { found isCommitted. found isLate. found lineages asArray } equals: { true. true. { 1. 3 } }.
	self assert: (self lookUp: 'x' as: alice) kind equals: #closedSession
]

{ #category : #tests }
TesseraReconciledGroupTest >> testRestoredTwiceFromOneBackup [
	"Lineage 2 begins from the backup and serves, and no backup of it is made. Lineage 3 begins from the same one and from what lineage 2's voters show: with a state of lineage 2, in which its position and its revisions count."
	| carol receipt again |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: backup entries notEmpty.
	self restore.
	self activate.
	carol := self sessionOf: 'carol'.
	receipt := (self replenish: 7 token: 'b1' as: carol) receipt.
	self runFor: 20000.
	self restoreReading: #(1 2 3).
	self assert: { reconciliation isWhole. backup description lineage. backup description group } equals: { true. 2. 2 }.
	self activate.
	self reconcile.
	again := self replenish: 7 token: 'b1' as: carol.
	self assert: { again isCommitted. again receipt. again lineages asArray } equals: { true. receipt. { 2. 3 } }.
	self assert: (self lookUp: 'never sent' as: carol) kind equals: #closedSession.
	self assert: (self lookUp: 'never sent' as: alice) kind equals: #outcomeUnknown
]

{ #category : #'review-tm9d' }
TesseraReconciledGroupTest >> secondLineageThatFoundR2Late [
	"Lineage 1 commits r2 after its backup. Lineage 2 begins from that, takes a backup of its own, and then finds lineage 1's voters: it records r2 as found late, and commits carol's c1. Answers c1's receipt and carol."
	| first old firstWorld carol receipt |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	first := backup.
	old := configurations asArray.
	firstWorld := world.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self restore.
	self activate.
	carol := self sessionOf: 'carol'.
	self backUp.
	reconciliation := TesseraReconciliation of: first verdicts: (TesseraVerdicts of: (firstWorld request: #retainedVoters) observation value mechanism: 3) lineage: 1 group: 1 configurations: old.
	installed := first.
	self reconcile.
	self assert: (self replenish: 5 token: 'r2' as: alice) isLate.
	receipt := (self replenish: 7 token: 'c1' as: carol) receipt.
	self runFor: 20000.
	^ { receipt. carol }
]

{ #category : #'review-tm9d' }
TesseraReconciledGroupTest >> testAFindingOfTheLineageBeforeIsNoneOfTheReport [
	"Lineage 2 made its backup, found lineage 1's r2 late, and committed c1. Lineage 3 begins from that backup, and then lineage 2's voters are found: the report about their lineage tells of c1, and not of r2, whose session another lineage issued (§6.4.4, 'Restoring more than once')."
	| found again |
	found := self secondLineageThatFoundR2Late.
	self restoreReading: #().
	self activate.
	self readLater: #(1 2 3).
	self reconcile.
	again := self replenish: 7 token: 'c1' as: found last.
	self assert: { again isCommitted. again isLate } equals: { true. true }
]

{ #category : #tests }
TesseraReconciledGroupTest >> testADecidedRequestStaysDecidedThroughAnotherRestoration [
	"Finding 54: a decided request is marked as decided and is never removed from the list. Lineage 2 found r2 late and made a backup; then a person decided about r2, and the authority recorded it. Lineage 2's voters are lost, and lineage 3 begins from that backup."
	| first old firstWorld key bytes list |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	first := backup.
	old := configurations asArray.
	firstWorld := world.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self restore.
	self activate.
	self tell: #restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder: with: { #('operator'). #(). #('judge'). false }.
	reconciliation := TesseraReconciliation of: first verdicts: (TesseraVerdicts of: (firstWorld request: #retainedVoters) observation value mechanism: 3) lineage: 1 group: 1 configurations: old.
	installed := first.
	self reconcile.
	self assert: (self replenish: 5 token: 'r2' as: alice) isLate.
	self backUp.
	key := (self attempt: #replenish: with: #(5) token: 'r2' session: alice attempt: 1) key.
	bytes := TesseraTce encode: { 2. key. TesseraSha384 digestOf: 'done again by hand' utf8Encoded }.
	self tell: #take:for:in:caller:key: with: { bytes. 1. 2. 'judge' utf8Encoded. #[1] }.
	self assert: ((self order: (TesseraTce decode: bytes)) copyFrom: 6 to: 7) asArray equals: { 0. 1 }.
	self assert: self lastResult size = 7 description: 'by which the desk knows one that was carried out (TesseraRestorationDesk noteResult:of:by:in:)'.
	self tell: #wasCarriedOut:by:in: with: { TesseraSha384 digestOf: bytes. 1. 2 }.
	self restoreReading: #().
	self activate.
	self assert: ((self tell: #standingOfLineages with: #()) at: 13) first last description: 'the authority knows that the decision was carried out'.
	list := [ self toldOf: [ :restorer :stream | restorer putList: ((self order: { 0. #[1]. 1 }) at: 4) decided: (self tell: #decisionsAbout:from: with: { 1. 1 }) first on: stream ] ].
	self deny: (list value includesSubstring: 'MISSING').
	self assert: (list value includesSubstring: '; by judge in lineage 2, for the reason with the digest ') description: list value.
	"Nobody decides anew, and the home is given the decision that stands."
	self assert: ((self tell: #decisionsAbout:from: with: { 1. 1 }) first first at: 4) equals: (TesseraSha384 digestOf: 'done again by hand' utf8Encoded).
	self tell: #take:for:in:caller:key: with: { bytes. 1. 3. 'judge' utf8Encoded. #[2] }.
	self assert: ((self order: (TesseraTce decode: bytes)) copyFrom: 6 to: 7) asArray equals: { 0. 1 }.
	self assert: ((self order: (TesseraTce decode: bytes)) copyFrom: 6 to: 7) asArray = { 0. 1 } description: 'the same decision once more is no other'.
	self assert: ((self order: { 2. key. #[9] }) at: 2) utf8Decoded equals: 'a person decided about that finding already, at revision ' , (((self order: { 0. #[1]. 1 }) at: 4) first last first printString) , ', for another reason: this decision is recorded nowhere here'.
	self assert: (list value includesSubstring: 'decided: a request of alice') description: list value
]

{ #category : #tests }
TesseraReconciledGroupTest >> testAHomeOutlivesAMalformedReport [
	"Settled runs that are no runs. A home that is given them all the same refuses them, gives that as its result, and serves on."
	| bytes before dave |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self restoreReading: #().
	self activate.
	bytes := TesseraTce encode: { 1. { 1. 5. #(). TesseraSha384 digestOf: #[1]. #(). #() } }.
	before := (world request: #settled) observation value size.
	(world request: #order:by: withArguments: { 1. bytes } asReadOnlyCopy) observation value.
	self runFor: 10000.
	self assert: (world request: #settled) observation value size equals: before + 1.
	dave := self sessionOf: 'dave'.
	self assert: (self submit: (self attempt: #replenish: with: #(5) token: 'd1' session: dave attempt: 1) at: self leader) isCommitted
]

{ #category : #tests }
TesseraReconciledGroupTest >> testWhatAHomeRefusedIsNotListedAsDecided [
	"'A decided request is marked as decided.' The judge names a request that no finding is about; the home refuses, and the authority, which the result passes (TesseraRestorationDesk), does not tell it as decided."
	| bytes told |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self restoreReading: #().
	self activate.
	self tell: #restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder: with: { #('operator'). #(). #('judge'). false }.
	bytes := TesseraTce encode: { 2. (self attempt: #replenish: with: #(5) token: 'r9' session: alice attempt: 1) key. TesseraSha384 digestOf: 'done again by hand' utf8Encoded }.
	self tell: #take:for:in:caller:key: with: { bytes. 1. 2. 'judge' utf8Encoded. #[1] }.
	self assert: (self order: (TesseraTce decode: bytes)) equals: { 2. 'no finding about that key' utf8Encoded }.
	told := self toldOf: [ :restorer :stream | | orders |
		orders := (self tell: #standingOfLineages with: #()) at: 13.
		restorer putOrders: orders of: orders size on: stream ].
	self assert: (told includesSubstring: '; NO HOME HAS CONFIRMED IT') description: told.
	self assert: (self tell: #decisionsAbout:from: with: { 1. 1 }) first first last equals: false
]

{ #category : #tests }
TesseraReconciledGroupTest >> testAFindingWithoutAReceiptIsNotTaken [
	"A finding whose outcome is { 20 } and whose receipt is the number 7. Had the home committed it, no reconciliation of its voters could have read it, where TesseraReconciliation latesOf:since:from:through: looks for the KEY in every receipt."
	| key result answer report |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self restoreReading: #().
	self activate.
	self backUp.
	key := (self attempt: #replenish: with: #(5) token: 'bad' session: alice attempt: 1) key.
	result := self order: { 1. { 1. #(). #(). TesseraSha384 digestOf: #[1]. { { key. TesseraSha384 digestOf: #[2]. TesseraTce encode: { 20 }. TesseraTce encode: 7. #(). nil } }. #() } }.
	self assert: result first equals: 2.
	answer := [ (self lookUp: 'bad' as: alice) kind asString ] on: Error do: [ :e | e return: e class name asString ].
	self runFor: 20000.
	self restoreReading: #().
	self activate.
	report := [ self readLater: #(1 2 3). self reportOn: 1. 'a report' ] on: Error do: [ :e | e return: e class name asString , ', ' , (e messageText ifNil: [ '' ]) ].
	self assert: report = 'a report' description: 'the home answered the order with ' , result first printString , ', a caller''s question with ' , answer , '; the reconciliation of its voters ends in ' , report
]
