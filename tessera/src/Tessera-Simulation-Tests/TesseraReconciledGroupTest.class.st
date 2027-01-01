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
	self assert: (self lastResult at: 7) equals: 2.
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
	self assert: (result at: 7) equals: 1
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
	self assert: self lastResult size = 8 description: 'by which the desk knows one that was carried out (TesseraRestorationDesk noteResult:of:by:in:)'.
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

{ #category : #tests }
TesseraReconciledGroupTest >> testTheAuthorityKnowsWhichBackupHoldsWhatWasSettled [
	"Finding 53 (T109), with a real home and real backups. Lineage 2 began from the backup alone. It makes one before the old voters' directories are found, and one after it settled what they show. By the index that came with the home's word the authority tells them apart, and the state that a group would begin with from each says the same: under the sessions of lineage 1 something is open in the first two and nothing in the last. The index is exact: in the home's state one entry before it something is open still. So the old data are kept until the first two are said to be destroyed."
	| first early log open give word var content |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	first := backup.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self restoreReading: #().
	self activate.
	self readLater: #(1 2 3).
	self tell: #restoredBy:bodiesGivenUpBy: with: { #('operator'). #('operator') }.
	self backUp.
	early := backup.
	give := [ self refusalOf: [ self tell: #giveUpBodyOf:caller:key: with: { 1. 'operator' utf8Encoded. #[90] } ] ].
	word := [ self tell: #isOpen:at:in:through: with: { self lastResult at: 5. 1. 2. self lastResult last } ].
	open := [ :each |
		content := TesseraTce decode: (each copiesAtMyEndFor: configurations asArray) first last.
		(TesseraRecovery fromTce: (content at: 29)) incompleteRuns notEmpty ].
	self order: { 0. #[]. 1 }.
	word value.
	self assert: (give value includesSubstring: '(missing: home 1)') description: give value.
	self reconcile.
	self assert: self lastResult last > early description position first.
	word value.
	log := (world request: #backupFrom: with: self leader) observation value.
	self assert: (#(1 0) collect: [ :before | | home |
		home := TesseraHome newActorBehaviour: { configuration inGroup: (TesseraBackup entryFrom: log entries first) group. TesseraBackupLog of: log }.
		home applyThrough: self lastResult last - before.
		(TesseraRecovery fromTce: ((TesseraTce decode: home checkpointBytes) at: 29)) incompleteRuns notEmpty ]) asArray equals: { true. false }.
	self assert: (give value includesSubstring: 'not known to be in 2 of the backups') description: give value.
	self backUp.
	self assert: backup description position first >= self lastResult last.
	self assert: (give value includesSubstring: 'not known to be in 2 of the backups') description: give value.
	{ first. early } do: [ :each | self assert: (give value includesSubstring: (TesseraTce hexOf: each description digest)) ].
	self deny: (give value includesSubstring: (TesseraTce hexOf: backup description digest)).
	self assert: { open value: early. open value: backup } equals: { true. false }.
	{ first. early } do: [ :each | self tell: #destroyBackup:caller:key: with: { each description digest. 'operator' utf8Encoded. ByteArray with: 91 with: each description lineage } ].
	self assert: give value isNil
]

{ #category : #tests }
TesseraReconciledGroupTest >> testTheBodyOfALineageOfWhichNobodySpoke [
	"Lineage 2 began from the earlier of two backups of lineage 1 and served: carol was told that c1 is committed. It is lost, and lineage 3 begins from the later backup of lineage 1. Nobody has to say what became of lineage 2's voters, whose log does not go on from there. c1 is unknown in lineage 3, whose home says that carol's session is open, and lineage 2's voters still show it committed. giveUpBodyOf: 2 has to be refused."
	| early late carol word verdict |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	early := backup.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self backUp.
	late := backup.
	self tell: #restoredBy:bodiesGivenUpBy: with: { #('operator'). #('operator') }.
	backup := early.
	self restore.
	self activate.
	carol := self sessionOf: 'carol'.
	self assert: (self replenish: 7 token: 'c1' as: carol) isCommitted.
	self runFor: 20000.
	backup := late.
	self fenceOld.
	self beginNew.
	self activate.
	self assert: (self lookUp: 'c1' as: carol) kind equals: #outcomeUnknown.
	verdict := self verdictOn: 'c1' as: carol.
	self order: { 0. #[]. 1 }.
	self assert: ((TesseraIdRuns fromRuns: (self lastResult at: 5)) includes: carol session).
	word := self refusalOf: [ self tell: #isOpen:at:in:through: with: { self lastResult at: 5. 1. 3. self lastResult last }. self tell: #giveUpBodyOf:caller:key: with: { 2. 'operator' utf8Encoded. #[90] } ].
	self assert: word notNil description: 'given up, though lineage 2''s voters show of c1: ' , verdict printString
]

{ #category : #tests }
TesseraReconciledGroupTest >> testAGroupThatBeganWithWhatWasSettled [
	"Lineage 2 settled all of lineage 1's requests and made a backup, from which lineage 3 began. The home of lineage 3 knows all of them from its first entry on, and so does every backup of it. The operator gives up lineage 1's body unasked, and has to be told that nothing is left open by it."
	| answer |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self tell: #restoredBy:bodiesGivenUpBy: with: { #('operator'). #('operator') }.
	self restoreReading: #(1 2 3).
	self activate.
	self reconcile.
	self tell: #isOpen:at:in:through: with: { self lastResult at: 5. 1. 2. self lastResult last }.
	self backUp.
	self restoreReading: #().
	self activate.
	self backUp.
	self assert: (self replenish: 5 token: 'd1' as: (self sessionOf: 'dave')) isCommitted description: 'd1'.
	self order: { 0. #[]. 1 }.
	self deny: ((TesseraIdRuns fromRuns: (self lastResult at: 5)) includes: alice session) description: 'the home knows everything of lineage 1'.
	self assert: backup description position first < self lastResult last description: 'the word comes after the backup'.
	answer := self tell: #giveUpUnaskedTheBodyOf:caller:key: with: { 1. 'operator' utf8Encoded. #[90] }.
	self assert: (answer at: 2) asArray = #() asArray description: 'homes said not to know it: ' , (answer at: 2) printString , ', backups said to lack it: ' , ((answer at: 3) collect: [ :each | each copyFrom: 2 to: 4 ]) printString
]

{ #category : #tests }
TesseraReconciledGroupTest >> testABodyThatAloneShowsARequestOfTheLineageBefore [
	"Alice was told that r2 is committed, after lineage 1's backup. Lineage 2 began with what lineage 1's voters showed, r2 among it, and was lost before it served. Lineage 1's disks are lost then too, and so is the file of the recovered state. Lineage 3 begins from the backup and serves, and r2 is unknown there. Then a disk of lineage 2 is found and kept: nothing else shows r2. standing calls it not needed any more, and giveUpBodyOf: 2 goes ahead."
	| first recovered verdict need word |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	first := backup.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self tell: #restoredBy:bodiesGivenUpBy: with: { #('operator'). #('operator') }.
	self restoreReading: #(1 2 3).
	recovered := backup.
	self runFor: (self minutes: 12).
	backup := first.
	self fenceOld.
	1 to: 3 do: [ :each | self tell: #keep:of:in:as:digest:caller:key: with: { ('node-' , each printString) utf8Encoded. 1. 1. 0. nil. 'operator' utf8Encoded. { 9. each } } ].
	self sayKept: #().
	self beginNew.
	self activate.
	self assert: (self lookUp: 'r2' as: alice) kind equals: #outcomeUnknown.
	"The file of the recovered state was on those machines alone."
	self tell: #destroyBackup:caller:key: with: { recovered description digest. 'operator' utf8Encoded. #[92] }.
	self sayKept: #(1 2 3).
	verdict := self verdictOn: 'r2' as: alice.
	self order: { 0. #[]. 1 }.
	self assert: ((TesseraIdRuns fromRuns: (self lastResult at: 5)) includes: alice session) description: 'the home says that it does not know everything under her session'.
	need := (((self tell: #standingOfLineages with: #()) at: 17) detect: [ :each | each first = 2 ]) last.
	word := self refusalOf: [ self tell: #isOpen:at:in:through: with: { self lastResult at: 5. 1. 3. self lastResult last }. self tell: #giveUpBodyOf:caller:key: with: { 2. 'operator' utf8Encoded. #[90] } ].
	self assert: verdict equals: #completed.
	self assert: (need notNil and: [ word notNil ]) description: 'standing says why it is needed: ' , need printString , ', the refusal: ' , word printString , ', and lineage 2''s voters show of r2: ' , verdict printString
]

{ #category : #tests }
TesseraReconciledGroupTest >> testABackupThatAloneShowsARequestIsLeft [
	"Lineage 2 began from the earlier of two backups of lineage 1; alice was told that r2 is committed, and only the later one holds it. All old voters are lost. The operator follows the guide: a new backup, and destroyedAllThatIsReplacedBy: with it. The later one of lineage 1 counts as replaced, and can never be restored again."
	| early late mine counted |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	early := backup.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self backUp.
	late := backup.
	self tell: #restoredBy:bodiesGivenUpBy: with: { #('operator'). #('operator') }.
	backup := early.
	self restore.
	self activate.
	self assert: (self lookUp: 'r2' as: alice) kind equals: #outcomeUnknown.
	self backUp.
	mine := backup.
	counted := self tell: #destroyBackupsReplacedBy:caller:key: with: { mine description digest. 'operator' utf8Encoded. #[91] }.
	self assert: (((self tell: #standingOfLineages with: #()) at: 4) collect: [ :each | each at: 5 ]) asArray = { mine description position first. late description position first }
		description: 'counted as destroyed: ' , counted printString , ', left: ' , (((self tell: #standingOfLineages with: #()) at: 4) collect: [ :each | { each at: 3. each at: 5 } ]) printString
]

{ #category : #tests }
TesseraReconciledGroupTest >> testALostHomeThatTheNextLineageServesAllTheSame [
	"Home 2 was created in lineage 1 after the backup, and is lost: lineage 2's group began without it. Its nodes are told the deployment's two homes, as the deployment has two, so home 2 begins empty there, and serves. Carol, of lineage 2, is told that c1 at home 2 is committed. Lineage 2 made a backup with both homes before that, and lineage 3 begins from it. Then lineage 2's disks are found. c1 is unknown at home 2, which says that carol's session is open, and lineage 2's voters show c1 completed. Home 1 is taken to have settled everything. giveUpBodyOf: 2 has to be refused for home 2."
	| further second carol var key standing word var verdict result |
	self tell: #restoredBy:bodiesGivenUpBy: with: { #('operator'). #('operator') }.
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	further := self newHomeConfiguration.
	self assert: (self openHome: further) notNil.
	self restore.
	self activate.
	self tell: #ensureGenesisHomes: with: { 2 }.
	second := self configurationOf: 2.
	self assert: second lowSerial > 1 description: 'it is none that begins in this lineage'.
	targets add: (RemoteStandIn for: (Smalltalk at: self rootClass) oid: (self openHome: second) oid timeline: 1).
	configurations := configurations asOrderedCollection add: second; yourself.
	self runFor: 20000.
	carol := self sessionOf: 'carol'.
	self backUp.
	self assert: ((backup description homes collect: [ :each | each first ]) asArray = #(1 2) asArray).
	self assert: (self deliver: #replenish: with: #(3) token: 'c1' as: carol home: 2 at: self leader) isCommitted description: 'c1'.
	self runFor: 20000.
	self restoreReading: #().
	self activate.
	self sayKept: #(1 2 3).
	self assert: (self deliver: #replenish: with: #(3) token: 'c1' as: carol home: 2 at: self leader) kind equals: #outcomeUnknown.
	self inOld: [
		key := (Tessera attemptOn: (targets at: 2) requestId: (carol requestId: 'c1') send: #replenish: withArguments: #(3) attempt: 1) key.
		verdict := (TesseraVerdicts of: (self ask: #retainedVoters) mechanism: 3) verdictOnKey: (TesseraTce decode: key) ].
	(world request: #order:by: withArguments: { 2. TesseraTce encode: { 0. #[]. 1 } }) observation value.
	self runFor: 10000.
	result := self lastResult.
	self assert: ((TesseraIdRuns fromRuns: (result at: 5)) includes: carol session) description: 'home 2 says so itself'.
	self tell: #isOpen:at:in:through: with: { result at: 5. 2. 3. result last }.
	self tell: #isOpen:at:in:through: with: { #(). 1. 3. result last }.
	"The policy is the default. A new backup, and all that it stands in for is destroyed, as the guide says."
	self backUp.
	self tell: #destroyBackupsReplacedBy:caller:key: with: { backup description digest. 'operator' utf8Encoded. #[91] }.
	standing := ((self tell: #standingOfLineages with: #()) at: 17) detect: [ :each | each first = 2 ].
	word := self refusalOf: [ self tell: #giveUpBodyOf:caller:key: with: { 2. 'operator' utf8Encoded. #[90] } ].
	self assert: word notNil description: 'given up; homes to ask, as standing said: ' , (standing at: 2) printString , ', why needed: ' , (standing at: 3) printString , '; lineage 2''s voters show of c1: ' , verdict printString
]

{ #category : #tests }
TesseraReconciledGroupTest >> testStepTenDoesNotTellWhatAnotherRestorationCan [
	"As in testABodyThatAloneShowsARequestOfTheLineageBefore: lineage 2's disks alone show r2, a request of lineage 1. The operator does step 10 with them. Their report is about lineage 2's own sessions, so r2 stays unknown, and the authority says that only another restoration brings it back. Lineage 4, begun from the first backup with the same disks, has r2 again with its receipt."
	| first recovered receipt fences rows |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	first := backup.
	receipt := (self replenish: 5 token: 'r2' as: alice) receipt.
	self restoreReading: #(1 2 3).
	recovered := backup.
	self runFor: (self minutes: 12).
	backup := first.
	self fenceOld.
	1 to: 3 do: [ :each | self tell: #keep:of:in:as:digest:caller:key: with: { ('node-' , each printString) utf8Encoded. 1. 1. 0. nil. 'operator' utf8Encoded. { 9. each } } ].
	self sayKept: #().
	self beginNew.
	self activate.
	self sayKept: #(1 2 3).
	"Step 10, with lineage 2's voters, from the first backup, which both histories have in common."
	fences := (TesseraStatement fromSigned: (self tell: #fenceStatement with: #())) body first.
	reconciliation := TesseraReconciliation of: first verdicts: (TesseraVerdicts of: ((worlds at: 2) request: #retainedVoters) observation value mechanism: 3 beganAt: recovered description position first) lineage: 2 group: 2 configurations: configurations.
	(world request: #reconcile:by: withArguments: { 1. self shared: (reconciliation reportOn: 1 issuedIn: 2 from: fences first last + 1 through: fences last last evidence: (TesseraSha384 digestOf: #[1]) since: first) } asReadOnlyCopy) observation value.
	self runFor: 10000.
	self assert: (self lookUp: 'r2' as: alice) kind equals: #outcomeUnknown.
	self assert: (((((self tell: #standingOfLineages with: #()) at: 17) detect: [ :each | each first = 2 ]) at: 3) utf8Decoded includesSubstring: 'the requests made before lineage 2 began, that step does not tell: only another restoration brings it back')
		description: ((self tell: #standingOfLineages with: #()) at: 17) printString.
	"Another restoration, from the same backup, reading the same disks."
	backup := first.
	self fenceOld.
	self sayKept: #().
	self runFor: (self minutes: 12).
	self tell: #advanceTo: with: { self now * 1000 }.
	reconciliation := TesseraReconciliation of: first verdicts: (TesseraVerdicts of: ((worlds at: 2) request: #retainedVoters) observation value mechanism: 3 beganAt: recovered description position first) lineage: 2 group: 2 configurations: configurations.
	backup := reconciliation recovered.
	rows := (((self tell: #standingOfLineages with: #()) at: 10) detect: [ :each | each first = 2 ]) at: 2.
	self tell: #recoverGroup:in:from:reading:as:caller:key: with: { 4. 4. backup description bytes. 2. TesseraLineages digestOfRows: rows. 'operator' utf8Encoded. #[94] }.
	self beginNew.
	self activate.
	self assert: (self replenish: 5 token: 'r2' as: alice) receipt = receipt description: 'another restoration brings r2 back'
]

{ #category : #tests }
TesseraReconciledGroupTest >> testWhatALostHomeHadIsNotGivenUpUnsaid [
	"Home 2 of lineage 1 was created after the backup, and n1 was committed in it: its counter is 3. Lineage 2 began without it, and serves it, begun empty. Lineage 1's disks are found; both homes are told what they show, so that every outcome is known, and n1's change is missing. In lineage 2 the plain step is refused, since those disks may be all that shows what home 2 had. Lineage 2 is lost, and lineage 3 begins from its backup, which names home 2. Nothing that home 2 had has come back, and the step is refused for the same reason."
	| further var second reference before word var result |
	self tell: #restoredBy:bodiesGivenUpBy: with: { #('operator'). #('operator') }.
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	further := self newHomeConfiguration.
	reference := self openHome: further.
	targets add: (RemoteStandIn for: (Smalltalk at: self rootClass) oid: reference oid timeline: 1).
	configurations add: further.
	self assert: (self deliver: #replenish: with: #(3) token: 'n1' as: alice home: 2 at: self leader) isCommitted.
	configurations removeLast.
	self restore.
	self activate.
	self tell: #ensureGenesisHomes: with: { 2 }.
	second := self configurationOf: 2.
	targets removeLast.
	targets add: (RemoteStandIn for: (Smalltalk at: self rootClass) oid: (self openHome: second) oid timeline: 1).
	configurations := configurations asOrderedCollection add: second; yourself.
	self runFor: 20000.
	self readLater: #(1 2 3).
	self reconcile.
	"The very request of before, to the root that it was sent to."
	second := targets at: 2.
	targets at: 2 put: (RemoteStandIn for: (Smalltalk at: self rootClass) oid: reference oid timeline: 1).
	result := self deliver: #replenish: with: #(3) token: 'n1' as: alice home: 2 at: self leader.
	targets at: 2 put: second.
	self assert: { result kind. result isLate } equals: { #committed. true }.
	self sayOpenIn: 2.
	self backUp.
	self tell: #destroyBackupsReplacedBy:caller:key: with: { backup description digest. 'operator' utf8Encoded. #[91] }.
	before := self refusalOf: [ self tell: #giveUpBodyOf:caller:key: with: { 1. 'operator' utf8Encoded. #[90] } ].
	self assert: (before beginsWith: 'a later lineage began without home 2') description: before printString.
	self restoreReading: #().
	self activate.
	self sayOpenIn: 3.
	result := (self deliver: #replenish: with: #(3) token: 'd1' as: (self sessionOf: 'dave') home: 2 at: self leader) result.
	word := self refusalOf: [ self tell: #giveUpBodyOf:caller:key: with: { 1. 'operator' utf8Encoded. #[90] } ].
	self assert: word equals: before.
	self assert: result = 3 description: 'it had 3 before it was lost, and began again at 0'
]

{ #category : #fixtures }
TesseraReconciledGroupTest >> sayOpenIn: aGroup [
	"Each home is asked, and its own word brought to the authority."
	configurations do: [ :each | | word |
		(world request: #order:by: withArguments: { each home. TesseraTce encode: { 0. #[]. 1 } }) observation value.
		self runFor: 10000.
		word := self lastResult.
		self tell: #isOpen:at:in:through: with: { word at: 5. each home. aGroup. word last } ]
]
