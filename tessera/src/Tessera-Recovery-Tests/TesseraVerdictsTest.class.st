"TesseraVerdicts against the cases that TESSERA's gate names (§7.6, L2713 to L2721, L2733 to L2743), each as evidence written by hand (TesseraVerdictCase), and over real stores: a voter's store in memory and in files read as it was left, a damaged one, one rebuilt from its peers, several homes whose checkpoints have different cuts."
Class {
	#name : #TesseraVerdictsTest,
	#superclass : #TesseraVerdictCase,
	#category : 'Tessera-Recovery-Tests'
}

{ #category : #tests }
TesseraVerdictsTest >> testTwoHistoriesWithTheSameBytesAreOpen [
	"L2717: a majority stores the entry and no record covers it. Whether the caller was answered or the last voter never validated, the evidence is the same, and it says nothing in either direction."
	self assert: (self judge: 'm3 0.0:1/1a:-:0:- 0.0:1/1a:-:0:- 0.0::-:0:-') equals: 'c0 1.1? | a?'.
	self assert: (self judge: 'm3 0.0:1/1a:-:0:- 0.0:1/1a:-:0:- 0.0:1/1a:-:0:-') equals: 'c0 1.1? | a?'.
	self assert: (self judge: 'm3 0.0:1/1a:1.1:0:- 0.0:1/1a:-:0:- 0.0::-:0:-') equals: 'c0 1.1? | a?'
]

{ #category : #tests }
TesseraVerdictsTest >> testPositiveEvidenceRecoversTheCompletion [
	"L2718: one voter's durable commit position, or records of eligibility at a majority that accepted the entry in its own term; each is enough by itself."
	self assert: (self judge: 'm3 0.0:1/1a:-:1:- 0.0:1/1a:-:0:- 0.0::-:0:-') equals: 'c1 1.1+ | a+'.
	self assert: (self judge: 'm3 0.0:1/1a:1.1:0:- 0.0:1/1a:1.1:0:- 0.0::-:0:-') equals: 'c1 1.1+ | a+'.
	self assert: (self judge: 'm3 0.0:1/1a:-:1:- - -') equals: 'c1 1.1+ | a+'.
	self assert: (self judge: 'm3 1.1::-:0:1a - -') equals: 'c1 | a+'
]

{ #category : #tests }
TesseraVerdictsTest >> testAnEntryOfAnEarlierTermIsNotCommittedByACount [
	"L2719, Figure 8 of the Raft paper: eligible at a majority, accepted there from a later leader, no entry of that leader at a majority. With one the entry is committed through it."
	self assert: (self judge: 'm3 0.0:1/1a:1.1:0:- 0.0:1/2a:1.1:0:- 0.0:1/3a:1.1:0:-') equals: 'c0 1.1? | a?'.
	self assert: (self judge: 'm3 0.0:1/1a,2/2b:2.2:0:- 0.0:1/2a:1.1:0:- 0.0:3/3c:1.3:0:-') equals: 'c0 1.1? 1.3- 2.2- | a? b- c-'.
	self assert: (self judge: 'm3 0.0:1/1a,2/2b:2.2:0:- 0.0:1/2a,2/2b:2.2:0:- 0.0:3/3c:1.3:0:-') equals: 'c2 1.1+ 1.3- 2.2+ | a+ b+ c-'
]

{ #category : #tests }
TesseraVerdictsTest >> testAMinorityOfIntactVotersShowsNotCommitted [
	"L2721: an entry at one voter of three, the others read after the fence and lacking it; with one of them unread, or rebuilt and not whole again, it proves nothing."
	self assert: (self judge: 'm3 0.0:1/1a:1.1:0:- 0.0::-:0:- 0.0::-:0:-') equals: 'c0 1.1- | a-'.
	self assert: (self judge: 'm3 0.0:1/1a:1.1:0:- 0.0::-:0:- -') equals: 'c0 1.1? | a?'.
	self assert: (self judge: 'm3 0.0:1/1a:1.1:0:- 0.0::-:0:- r0.0::-:0:-') equals: 'c0 1.1? | a?'
]

{ #category : #tests }
TesseraVerdictsTest >> testAnEntryBesideACommittedOneWasNeverCommitted [
	"Finding 45: another term is shown committed at the entry's index, or at that of an entry before it in its log. What lies before the first such index stays open. A checkpoint alone does not tell the committed entry's term, so the entry stays open; what it tells of the key is another matter (testACheckpointSpeaksForItsOwnVoter)."
	self assert: (self judge: 'm3 0.0:2/2a:1.2:1:- 0.0:1/1b:1.1:0:- -') equals: 'c1 1.1- 1.2+ | a+ b-'.
	self assert: (self judge: 'm3 1.1:1/1b,1/1c:3.1:1:2a 1.1:2/2a:2.2:2:1 -') equals: 'c2 2.1- 2.2+ 3.1- | a+ b- c-'.
	self assert: (self judge: 'm3 2.2::2.2:0:2a 0.0:1/1b,1/1c:2.1:0:- 2.2::-:0:2a') equals: 'c2 1.1? 2.1- | a+ b- c-'.
	self assert: (self judge: 'm3 1.1:1/1b:2.1:1:2a 1.1:2/2a:2.2:0:1 -') equals: 'c2 2.1? 2.2? | a+ b?'
]

{ #category : #tests }
TesseraVerdictsTest >> testACheckpointSpeaksForItsOwnVoter [
	"Finding 52 (T104). Key b is carried by an entry of one log, and the other voters have compacted theirs past it. What each one's own checkpoint tells decides whether that voter may hold the entry, and a majority has to lack it. So one checkpoint does not outweigh two logs that hold the entry; a checkpoint that ends before it tells nothing of it; nor does that of a voter that does not hold again what it acknowledged, or of one that was not read, and such a voter counts once, whatever its log holds; and a checkpoint that shows the key goes before all."
	self assert: (self judge: 'm3 2.2::2.2:0:2a 0.0:1/1b,1/1c:2.1:0:- 2.2::-:0:2a') equals: 'c2 1.1? 2.1- | a+ b- c-'.
	self assert: (self judge: 'm3 2.2::2.2:0:2a 0.0:1/1b,1/1c:2.1:0:- 2.2::-:0:2ab') equals: 'c2 1.1? 2.1- | a+ b+ c-'.
	self assert: (self judge: 'm3 2.2::2.2:0:2a 0.0:1/1b,1/1c:2.1:0:- -') equals: 'c2 1.1? 2.1- | a+ b? c-'.
	self assert: (self judge: 'm3 2.2::2.2:0:2a 0.0:1/1b,1/1c:2.1:0:- r2.2::-:0:2a') equals: 'c2 1.1? 2.1- | a+ b? c-'.
	self assert: (self judge: 'm3 2.2::2.2:0:2a 0.0:1/1b,1/1c:2.1:0:- 0.0:1/1b,1/1c:2.1:0:- - -') equals: 'c2 1.1? 2.1- | a+ b? c-'.
	self assert: (self judge: 'm3 2.2::2.2:0:2a 0.0:1/1b,1/1c:2.1:0:- 2.2::-:0:2a 2.2::-:0:2a -') equals: 'c2 1.1? 2.1- | a+ b- c-'.
	self assert: (self judge: 'm3 2.2::2.2:0:2a 0.0:1/1b,1/1c:2.1:0:- r0.0:1/1b,1/1c:-:0:- 2.2::-:0:2a 2.2::-:0:2a') equals: 'c2 1.1? 2.1- | a+ b- c-'
]

{ #category : #fixtures }
TesseraVerdictsTest >> voter: aNumber after: aBase copies: someCopies [
	"A voter whose log is empty after aBase, of term 1, with checkpoints of its own or a leader's beyond that."
	^ TesseraRetainedVoter node: aNumber base: aBase term: 1 entries: #() accepted: #() eligibility: nil committed: 0 copies: someCopies restoring: false
]

{ #category : #fixtures }
TesseraVerdictsTest >> checkpointOfAnotherHomeAt: aCut [
	^ { self home + 1. aCut. #[0]. #[0] } asReadOnlyCopy
]

{ #category : #tests }
TesseraVerdictsTest >> testACheckpointOfAnotherHomeTellsNothingOfTheKey [
	"Finding 52 (T104), in a group of two homes. Voter 1 alone has the entry of key b, at index 3. Voter 2's state goes through there by the other home's checkpoint, while the one of b's home ends before; so voter 2 may hold the entry, whatever voter 3's checkpoint of b's home tells. Once its own goes through there too, a majority lacks the entry."
	| one three judged |
	one := self voter: 1 from: '0.0:1/1a,1/1_,1/1b:3.1:0:-'.
	three := self voter: 3 after: 1 copies: { self checkpointAt: 3 term: 1 completing: 'a' }.
	judged := [ :cut | (TesseraVerdicts
		of: { one. self voter: 2 after: 1 copies: { self checkpointAt: cut term: 1 completing: 'a'. self checkpointOfAnotherHomeAt: 3 }. three }
		mechanism: 3) verdictOnKey: (self keyOf: $b) ].
	self assert: (judged value: 1) equals: #open.
	self assert: (judged value: 2) equals: #open.
	self assert: (judged value: 3) equals: #notAdmitted
]

{ #category : #fixtures }
TesseraVerdictsTest >> compacting: aCopy [
	"aCopy, which shows the session of the letters' keys compacted as well."
	| told content bytes |
	told := TesseraTce decode: aCopy last.
	content := ((1 to: 28) collect: [ :i | i = 21 ifTrue: [ { { (self keyOf: $a) at: 5. 1 } } ] ifFalse: [ told at: i ] ]) asArray.
	bytes := TesseraTce encode: content.
	^ { self home. aCopy at: 2. TesseraMemoryStore checksumOf: bytes. bytes } asReadOnlyCopy
]

{ #category : #tests }
TesseraVerdictsTest >> testEachWitnessOfWhatEndedIsHeldAgainstACheckpoint [
	"A checkpoint through entry 2 that tells nothing of key b contradicts each of these by itself: a log that shows b's entry 2 committed, another voter's checkpoint, the backup's checkpoint, and an entry of the backup. None does where the checkpoint shows the key, or its session compacted, or ends before; and where nothing else tells of b there is nothing to contradict."
	| lacks shows log earlier compacted lost refused early late |
	lacks := [ :n | self voter: n from: '2.1::-:0:2a' ].
	shows := [ :n | self voter: n from: '2.1::-:0:2ab' ].
	log := self voter: 1 from: '0.0:1/1a,1/1b:2.1:2:-'.
	earlier := self voter: 2 from: '1.1:1/1b:2.1:1:1a'.
	compacted := self voter: 2 after: 2 copies: { self compacting: (self checkpointAt: 2 term: 1 completing: '') }.
	lost := TesseraRetainedVoter node: 3 unread: #notRetained.
	refused := [ :one :two :copies :entries | [
		(TesseraVerdicts of: { one. two. lost } mechanism: 3) checkCopiesOf: self home with: copies entries: entries.
		false ] on: TesseraEvidenceConflict do: [ :e | e return: (e messageText includesSubstring: 'lacks a request that is shown to have ended by entry 2') ] ].
	early := { { 2. (self checkpointAt: 2 term: 1 completing: 'ab') last } }.
	late := { self entryAt: 2 term: 1 letter: $b }.
	self assert: (refused value: log value: (lacks value: 2) value: #() value: #()).
	self assert: (refused value: (shows value: 1) value: (lacks value: 2) value: #() value: #()).
	self assert: (refused value: (lacks value: 1) value: (shows value: 2) value: #() value: #()).
	self assert: (refused value: (lacks value: 1) value: (lacks value: 2) value: early value: #()).
	self assert: (refused value: (lacks value: 1) value: (lacks value: 2) value: #() value: late).
	self deny: (refused value: (lacks value: 1) value: (lacks value: 2) value: #() value: #()).
	{ shows value: 2. earlier. compacted } do: [ :two |
		{ log. shows value: 1 } do: [ :one | self deny: (refused value: one value: two value: early value: late) description: two printString ] ]
]

{ #category : #tests }
TesseraVerdictsTest >> testAnEntryNeverCommittedIsNoKeyNotAdmitted [
	"§6.4.4, 'From entries to keys', beside finding 45: the entry of key b is shown not committed, and the key stays open where a majority could not be read, and where another entry that carries it is open."
	self assert: (self judge: 'm3 0.0:2/2a:1.2:1:- 0.0:1/1b:1.1:0:- - - -') equals: 'c1 1.1- 1.2+ | a+ b?'.
	self assert: (self judge: 'm3 0.0:2/2a:1.2:1:- 0.0:1/1b:1.1:0:- 0.0:2/2a,3/3b:-:0:- - -') equals: 'c1 1.1- 1.2+ 2.3? | a+ b?'
]

{ #category : #tests }
TesseraVerdictsTest >> testWhatLiesBehindTheEndIsNoneOfTheLog [
	"'Follows' means in the log as its voter would load it. What a disk can keep of a branch that was given up: nothing behind an end that was cut, since the file is shortened before the next entry is written; the segments that a leader's checkpoint replaced, where the process ended before they were deleted. And a cut entry put back by hand behind the new end, which no voter writes: its term falls, and nothing of that voter is read."
	| disk store voter var verdicts replaced segments copy left again |
	disk := TesseraMemoryDisk empty.
	store := self fill: (TesseraFileStore node: 1 disk: disk quota: 1000000).
	store setTerm: 2 vote: 2 by: 1.
	store truncateFrom: 2 by: 1.
	store append: (self entryAt: 2 term: 2 letter: $d) acceptedIn: 2 by: 1.
	voter := TesseraFileStore retainedVoter: 1 storage: store storageId disk: disk prefix: 'raft'.
	self assert: { voter lastIndex. voter termAt: 2 } equals: #(2 2) asArray.
	verdicts := TesseraVerdicts of: { voter. self voter: 2 from: '0.0:1/1a,1/1b,1/1c:-:3:-'. self voter: 3 from: '-' } mechanism: 3.
	self assert: (self textOf: verdicts letters: 'abcd') equals: 'c3 1.1+ 2.1+ 2.2- 3.1+ | a+ b+ c+ d-'.
	disk
		append: 'raft/log/' , (disk list: 'raft/log') last key
		bytes: (TesseraFileStore recordOf: (TesseraFileStore bodyOf: (self entryAt: 3 term: 1 letter: $c) acceptedIn: 1))
		sync: true.
	self assert: (TesseraFileStore retainedVoter: 1 storage: store storageId disk: disk prefix: 'raft') reason equals: #termsFall.

	replaced := TesseraMemoryDisk empty.
	copy := self checkpointAt: 2 term: 2 completing: 'ad'.
	(self fill: (TesseraFileStore node: 1 disk: replaced quota: 1000000)) homes: { self home }.
	segments := self filesOn: replaced under: 'raft/log'.
	again := TesseraFileStore node: 1 disk: replaced quota: 1000000.
	again
		homes: { self home };
		attach: 2;
		installSnapshot: { copy } cut: 2 term: 2 by: 2.
	segments do: [ :each | replaced replace: each first bytes: (each at: 2) ].
	replaced replace: 'raft/base' bytes: (TesseraFileStore recordOf: (TesseraFileStore bodyOfBase: 2 term: 2 replacing: true homes: { self home })).
	left := self filesOn: replaced under: 'raft'.
	verdicts := TesseraVerdicts of: { TesseraFileStore retainedVoter: 1 storage: again storageId disk: replaced prefix: 'raft'. self voter: 2 from: '-'. self voter: 3 from: '0.0:1/1a:-:0:-' } mechanism: 3.
	self assert: { (verdicts voters at: 1) base. (verdicts voters at: 1) lastIndex } equals: #(2 2) asArray.
	self assert: (self textOf: verdicts letters: 'acd') equals: 'c2 1.1? | a+ c- d+'.
	self assert: (self filesOn: replaced under: 'raft') = left description: 'reading wrote into the retained directory'
]

{ #category : #tests }
TesseraVerdictsTest >> testWipedVotersAreNoEmptyLogs [
	"L2739, L2740: with a majority wiped no key is proved not admitted, whatever the other holds, and one that nobody names stays open."
	| verdicts |
	self assert: (self judge: 'm3 - - 0.0:1/1a:1.1:0:-') equals: 'c0 1.1? | a?'.
	verdicts := TesseraVerdicts of: { self voter: 1 from: '-'. self voter: 2 from: '-'. self voter: 3 from: '0.0::-:0:-' } mechanism: 3.
	self assert: (verdicts verdictOnKey: (self keyOf: $z)) equals: #open.
	self deny: verdicts showsAbsence.
	self assert: (verdicts openSessionsOf: self home) isNil.
	self assert: ((TesseraVerdicts of: { self voter: 1 from: '-'. self voter: 2 from: '0.0::-:0:-'. self voter: 3 from: '0.0::-:0:-' } mechanism: 3) verdictOnKey: (self keyOf: $z)) equals: #notAdmitted
]

{ #category : #tests }
TesseraVerdictsTest >> testUnderDecommissioningEveryStoredWriteCounts [
	"§6.4.4: under mechanism 2 every stored write is a valid write, and the rule of the term is the same."
	self assert: (self judge: 'm2 0.0:1/1a:-:0:- 0.0:1/1a:-:0:- 0.0::-:0:-') equals: 'c1 1.1+ | a+'.
	self assert: (self judge: 'm2 0.0:1/1a:-:0:- 0.0:1/2a:-:0:- 0.0::-:0:-') equals: 'c0 1.1? | a?'
]

{ #category : #tests }
TesseraVerdictsTest >> testARecordThatNamesAnotherTermCoversNothing [
	self assert: (self judge: 'm3 0.0:1/1a:1.2:0:- 0.0:1/1a:1.1:0:- 0.0::-:0:-') equals: 'c0 1.1? | a?'
]

{ #category : #tests }
TesseraVerdictsTest >> testWhatOneLogShowsHoldsInEveryLogThatSharesIt [
	"Raft's log matching: voter 1 knows of two commits and has compacted the first; voter 2 holds both entries and voter 3 the first, each committed by what voter 1 shows. The entry that voter 3 holds beside the second was never committed, with voter 2 read or not (finding 45). In the last case voter 1 no longer has the first entry, and its term is known through what voter 2's log shares with it after."
	| verdicts |
	self assert: (self judge: 'm3 1.1:1/1b:-:2:1a 0.0:1/1a,1/1b:-:0:- 0.0:1/1a,2/2c:-:0:-') equals: 'c2 1.1+ 2.1+ 2.2- | a+ b+ c-'.
	self assert: (self judge: 'm3 1.1:1/1b:-:2:1a - 0.0:1/1a,2/2c:-:0:-') equals: 'c2 1.1+ 2.1+ 2.2- | a+ b+ c-'.
	verdicts := TesseraVerdicts of: { self voter: 1 from: '2.1:1/1c:-:3:2ab'. self voter: 2 from: '0.0:1/1a,1/1b,1/1c,1/1d:-:0:-'. self voter: 3 from: '-' } mechanism: 3.
	self assert: (self textOf: verdicts letters: 'abcd') equals: 'c3 1.1+ 2.1+ 3.1+ 4.1? | a+ b+ c+ d?'.
	self assert: ((verdicts committedEntriesAfter: 0) collect: [ :each | each index ]) asArray equals: #(1 2 3) asArray
]

{ #category : #tests }
TesseraVerdictsTest >> testACheckpointShowsItsIndexAndNotItsVotersOwnLog [
	"A checkpoint that came from a leader, its cut past the voter's base, beside entries that the voter still holds from an earlier leader: the index is committed and the key in the table completed, but which entry stands there it does not show."
	self assert: (self judge: 'm3 1.1:1/1b:-:0:2ac - 0.0:1/1a:-:0:-') equals: 'c2 1.1+ 2.1? | a+ b? c+'.
	self assert: (self judge: 'm3 1.1::-:0:3ab 0.0:1/1a:-:0:- 1.1:1/1b,1/1c:3.1:3:1a') equals: 'c3 1.1+ 2.1+ 3.1+ | a+ b+ c+'
]

{ #category : #tests }
TesseraVerdictsTest >> testTheEntriesToReplayStopAtAGap [
	"From a backup at index 1: entries 2 and 3 are committed and held; where the voters that hold them compacted entry 2, there is nothing to replay and the checkpoint alone tells."
	| var verdicts |
	verdicts := TesseraVerdicts of: { self voter: 1 from: '0.0:1/1a,1/1b,1/1c,1/1d:-:3:-'. self voter: 2 from: '-'. self voter: 3 from: '-' } mechanism: 3.
	self assert: ((verdicts committedEntriesAfter: 1) collect: [ :each | each index ]) asArray equals: #(2 3) asArray.
	self assert: (verdicts committedEntriesAfter: 3) isEmpty.
	verdicts := TesseraVerdicts of: { self voter: 1 from: '2.1:1/1c:-:3:2ab'. self voter: 2 from: '-'. self voter: 3 from: '-' } mechanism: 3.
	self assert: verdicts committedThrough equals: 3.
	self assert: (verdicts committedEntriesAfter: 1) isEmpty.
	self assert: ((verdicts committedEntriesAfter: 2) collect: [ :each | each index ]) asArray equals: #(3) asArray
]

{ #category : #tests }
TesseraVerdictsTest >> testEvidenceGivenOutOnAnEntryShowsItCommitted [
	"§6.4.4, 'Shown committed, by evidence given out on it': a registration names the entry; the log that holds it is committed through it. Evidence that names another entry where the log is shown committed contradicts it."
	| voters |
	voters := { self voter: 1 from: '0.0:1/1a,1/1b:-:0:-'. self voter: 2 from: '-'. self voter: 3 from: '-' }.
	self assert: (self textOf: (TesseraVerdicts of: voters mechanism: 3) letters: 'ab') equals: 'c0 1.1? 2.1? | a? b?'.
	self assert: (self textOf: (TesseraVerdicts of: voters mechanism: 3 witnesses: { { 1. 1 } }) letters: 'ab') equals: 'c1 1.1+ 2.1? | a+ b?'.
	self assert: (self textOf: (TesseraVerdicts of: voters mechanism: 3 witnesses: { { 2. 1 } }) letters: 'ab') equals: 'c2 1.1+ 2.1+ | a+ b+'.
	self should: [ TesseraVerdicts of: { self voter: 1 from: '0.0:1/1a:-:1:-'. self voter: 2 from: '-'. self voter: 3 from: '-' } mechanism: 3 witnesses: { { 1. 2 } } ] raise: TesseraEvidenceConflict
]

{ #category : #tests }
TesseraVerdictsTest >> testContradictoryEvidenceIsRefusedWhole [
	"Two logs that show different entries committed at one index, the second one's through an entry that follows it (finding 47), also where the log that holds that one no longer tells what lies before it and its term is the lower one; two different entries of one index and term; and a commit that no majority can have held, beside voters said to be whole (a copy taken too early, L2736): no verdict on any of it."
	self should: [ self judge: 'm3 0.0:1/1a:-:1:- 0.0:2/2b:-:1:- -' ] raise: TesseraEvidenceConflict.
	self should: [ self judge: 'm3 0.0:2/2a:-:1:- 0.0:1/1b,3/3c:-:2:- -' ] raise: TesseraEvidenceConflict.
	self should: [ self judge: 'm3 0.0:2/2a,2/2b:-:1:- 2.1::2.1:0:2c -' ] raise: TesseraEvidenceConflict.
	self should: [ TesseraVerdicts of: { self voter: 1 from: '0.0:2/2a:-:1:-'. self voter: 2 from: '-'. self voter: 3 from: '-' } mechanism: 3 witnesses: { { 4. 1 } } ] raise: TesseraEvidenceConflict.
	self should: [ self judge: 'm3 0.0:1/1a:-:0:- 0.0:1/1b:-:0:- -' ] raise: TesseraEvidenceConflict.
	self should: [ self judge: 'm3 0.0:1/1a:-:1:- 0.0::-:0:- 0.0::-:0:-' ] raise: TesseraEvidenceConflict.
	self should: [ self judge: 'm3 1.1::-:0:1a 0.0::-:0:- 0.0::-:0:-' ] raise: TesseraEvidenceConflict.
	self assert: (self judge: 'm3 0.0:1/1a:-:1:- 0.0::-:0:- -') equals: 'c1 1.1+ | a+'
]

{ #category : #tests }
TesseraVerdictsTest >> testFiveVoters [
	"A majority of five is three; two holders and one unread voter could have been it."
	self assert: (self judge: 'm3 0.0:1/1a:1.1:0:- 0.0:1/1a:1.1:0:- 0.0:1/1a:1.1:0:- - -') equals: 'c1 1.1+ | a+'.
	self assert: (self judge: 'm3 0.0:1/1a:1.1:0:- 0.0:1/1a:1.1:0:- 0.0::-:0:- 0.0::-:0:- -') equals: 'c0 1.1? | a?'.
	self assert: (self judge: 'm3 0.0:1/1a:1.1:0:- 0.0::-:0:- 0.0::-:0:- 0.0::-:0:- -') equals: 'c0 1.1- | a-'
]

{ #category : #tests }
TesseraVerdictsTest >> testTheSessionsThatStayOpen [
	"Of the sessions that the logs name for the home, those with an entry that is open; for another home there is none."
	| var verdicts |
	verdicts := TesseraVerdicts of: { self voter: 1 from: '0.0:1/1a:-:1:-'. self voter: 2 from: '0.0:1/1a,1/1b:-:0:-'. self voter: 3 from: '-' } mechanism: 3.
	self assert: (verdicts openSessionsOf: self home) equals: #(1001) asArray.
	self assert: (verdicts openSessionsOf: 7) equals: #() asArray.
	verdicts := TesseraVerdicts of: { self voter: 1 from: '0.0:1/1a:-:1:-'. self voter: 2 from: '0.0:1/1a,1/1b:-:0:-'. self voter: 3 from: '0.0:1/1a:-:0:-' } mechanism: 3.
	self assert: (verdicts openSessionsOf: self home) equals: #() asArray
]

{ #category : #helpers }
TesseraVerdictsTest >> fill: aStore [
	"Three entries, two of them eligible and one known committed."
	aStore attach: 1.
	aStore setTerm: 1 vote: 1 by: 1.
	#($a $b $c) withIndexDo: [ :letter :i | aStore append: (self entryAt: i term: 1 letter: letter) acceptedIn: 1 by: 1 ].
	aStore recordEligibility: { 2. 1. 1. 1 } committed: 1 by: 1.
	^ aStore
]

{ #category : #tests }
TesseraVerdictsTest >> testAStoreIsReadAsItWasLeft [
	"In memory and in files alike: the entries, the terms of acceptance, the record of eligibility, the commit position and the checkpoints, before and after a compaction."
	{ TesseraMemoryStore node: 1 quota: 1000000. TesseraFileStore node: 1 disk: TesseraMemoryDisk empty quota: 1000000 } do: [ :store | | var voter copy |
		self fill: store.
		voter := TesseraRetainedVoter node: 1 store: store.
		self assert: voter isRead.
		self assert: { voter base. voter lastIndex. voter shownThrough. voter coveredThrough } equals: #(0 3 1 0) asArray.
		self assert: ((1 to: 3) collect: [ :i | voter hasCounted: i mechanism: 3 ]) asArray equals: { true. true. false }.
		copy := self checkpointAt: 1 term: 1 completing: 'a'.
		store homes: { self home }.
		store putCheckpoint: copy last home: self home cut: 1 by: 1.
		store compactThrough: 1 by: 1.
		voter := TesseraRetainedVoter node: 1 store: store.
		self assert: { voter base. voter lastIndex. voter shownThrough. voter coveredThrough } equals: #(1 3 1 1) asArray.
		self assert: (self textOf: (TesseraVerdicts of: { voter. self voter: 2 from: '-'. self voter: 3 from: '0.0:1/1a,1/1b:2.1:0:-' } mechanism: 3) letters: 'abc') equals: 'c2 1.1+ 2.1+ 3.1? | a+ b+ c?' ]
]

{ #category : #tests }
TesseraVerdictsTest >> testADamagedStoreIsAVoterThatWasNotRead [
	"One entry, the term and vote, or the record of eligibility that fails its checksum: nothing of that voter is read, in part neither."
	{ [ :store | store damageEntry: 3 payload: #[0] ]. [ :store | store damageVote ]. [ :store | store damageEligibility ] } do: [ :damage | | store voter |
		store := self fill: (TesseraMemoryStore node: 1 quota: 1000000).
		damage value: store.
		voter := TesseraRetainedVoter node: 1 store: store.
		self deny: voter isRead.
		self assert: voter reason equals: #damaged.
		self assert: ((TesseraVerdicts of: { voter. self voter: 2 from: '0.0::-:0:-'. self voter: 3 from: '-' } mechanism: 3) verdictOnKey: (self keyOf: $a)) equals: #open ]
]

{ #category : #tests }
TesseraVerdictsTest >> testAVoterRebuiltAndNotWholeAgainLacksNothing [
	"A store rebuilt from its peers says so (isRestoring): what it lacks is no evidence until its voter holds again what it had."
	| store var verdicts |
	store := self fill: (TesseraMemoryStore node: 1 quota: 1000000).
	store rebuild.
	verdicts := TesseraVerdicts of: { TesseraRetainedVoter node: 1 store: store. self voter: 2 from: '0.0:1/1a:-:0:-'. self voter: 3 from: '0.0::-:0:-' } mechanism: 3.
	self assert: verdicts unreadCount equals: 1.
	self assert: (verdicts verdictOnKey: (self keyOf: $a)) equals: #open.
	store attach: 2.
	store endRestoring: 2.
	verdicts := TesseraVerdicts of: { TesseraRetainedVoter node: 1 store: store. self voter: 2 from: '0.0:1/1a:-:0:-'. self voter: 3 from: '0.0::-:0:-' } mechanism: 3.
	self assert: (verdicts verdictOnKey: (self keyOf: $a)) equals: #notAdmitted
]

{ #category : #tests }
TesseraVerdictsTest >> testARetiredKeyCompletedAndACompactedSessionHasNoSingleKeys [
	"A checkpoint's retired keys (position 17) completed; the sessions it holds as markers (21) or in a retired range (28) are answered as such, for a key nobody holds any more."
	| content bytes voter verdicts keyOf |
	content := (TesseraTce decode: (self checkpointAt: 4 term: 1 completing: 'a') last) asArray.
	content at: 17 put: { { TesseraRecords digestOf: (self keyOf: $b). 1 } }.
	content at: 21 put: { { 1002. 9 } }.
	content at: 28 put: { { 1005. 1007 } }.
	bytes := TesseraTce encode: content.
	voter := TesseraRetainedVoter node: 1 base: 4 term: 1 entries: #() accepted: #() eligibility: nil committed: 0 copies: { { self home. 4. #[]. bytes } } restoring: false.
	verdicts := TesseraVerdicts of: { voter. self voter: 2 from: '4.1::-:0:-'. self voter: 3 from: '-' } mechanism: 3.
	keyOf := [ :session | TesseraRecords keyTimeline: 1 home: self home caller: 'alice' utf8Encoded session: session token: #[1] ].
	self assert: (verdicts verdictOnKey: (self keyOf: $a)) equals: #completed.
	self assert: (verdicts verdictOnKey: (self keyOf: $b)) equals: #completed.
	self assert: (verdicts verdictOnKey: (keyOf value: 1002)) equals: #sessionRetired.
	self assert: (verdicts verdictOnKey: (keyOf value: 1006)) equals: #sessionRetired.
	self assert: (verdicts verdictOnKey: (keyOf value: 1008)) equals: #notAdmitted
]

{ #category : #helpers }
TesseraVerdictsTest >> filesOn: aDisk under: aDirectory [
	"{ path. bytes } of every file, by path."
	| found |
	found := OrderedCollection new.
	(aDisk list: aDirectory) do: [ :each | | path |
		path := aDirectory , '/' , each key.
		each value
			ifTrue: [ found addAll: (self filesOn: aDisk under: path) ]
			ifFalse: [ found add: { path. aDisk read: path from: 0 count: (aDisk sizeOf: path) } ] ].
	^ found asArray
]

{ #category : #tests }
TesseraVerdictsTest >> testARetainedDirectoryIsReadAndNotWritten [
	"A directory that a stopped process left with a torn tail and without the second copy of its vote, which a voter that starts again would put in order, in memory and in real files: it is read as that voter would find it, and every byte stays."
	(SystemData isGranted ifTrue: [ { TesseraMemoryDisk empty. TesseraScratchDisk fresh } ] ifFalse: [ { TesseraMemoryDisk empty } ]) do: [ :disk | | before voter copy store |
		copy := self checkpointAt: 1 term: 1 completing: 'a'.
		store := self fill: (TesseraFileStore node: 1 disk: disk prefix: 'raft' segmentBytes: 400 quota: 1000000).
		store
			homes: { self home };
			putCheckpoint: copy last home: self home cut: 1 by: 1;
			compactThrough: 1 by: 1.
		disk cut: 'raft/log/' , (disk list: 'raft/log') last key by: 5.
		disk delete: 'raft/vote-2'.
		before := self filesOn: disk under: 'raft'.
		voter := TesseraFileStore retainedVoter: 1 storage: store storageId disk: disk prefix: 'raft'.
		self assert: voter isRead.
		self assert: { voter base. voter lastIndex. voter shownThrough. voter coveredThrough } equals: #(1 2 1 1) asArray.
		self assert: (self filesOn: disk under: 'raft') = before description: 'reading wrote into the retained directory'.
		self assert: (self textOf: (TesseraVerdicts of: { voter. self voter: 2 from: '-'. self voter: 3 from: '0.0:1/1a,1/1b:2.1:0:-' } mechanism: 3) letters: 'ab') equals: 'c2 1.1+ 2.1+ | a+ b+'.
		TesseraFileStore node: 1 disk: disk prefix: 'raft' segmentBytes: 400 quota: 1000000.
		self deny: (self filesOn: disk under: 'raft') = before description: 'a voter that starts there writes' ]
]

{ #category : #tests }
TesseraVerdictsTest >> testNoVoterRunsOverARetainedDirectory [
	| disk store |
	disk := TesseraMemoryDisk empty.
	self fill: (TesseraFileStore node: 1 disk: disk quota: 1000000).
	store := TesseraFileStore node: 1 disk: (TesseraRetainedDisk on: disk) quota: 1000000.
	store attach: 2.
	self should: [ store append: (self entryAt: 4 term: 1 letter: $d) acceptedIn: 1 by: 2 ] raise: Error
]

{ #category : #tests }
TesseraVerdictsTest >> testAWipedDirectoryIsAVoterThatWasNotRead [
	"L2740, 'Wiped is not empty': a directory that was emptied, or never held a voter, opens as an empty store where a node starts there; for reconciliation it is a voter that could not be read. So is one with a flipped byte, whatever else it holds."
	| disk its |
	disk := TesseraMemoryDisk empty.
	self assert: (TesseraFileStore retainedVoter: 1 storage: #[1] disk: disk prefix: 'raft') reason equals: #wiped.
	its := (self fill: (TesseraFileStore node: 1 disk: disk quota: 1000000)) storageId.
	self assert: (TesseraFileStore retainedVoter: 1 storage: its disk: disk prefix: 'raft') isRead.
	disk damage: 'raft/log/' , (disk list: 'raft/log') first key at: 40.
	self assert: (TesseraFileStore retainedVoter: 1 storage: its disk: disk prefix: 'raft') reason equals: #damaged
]

{ #category : #tests }
TesseraVerdictsTest >> testADiskStartedOverIsAVoterThatWasNotRead [
	"L2740: voters 1 and 2 committed the entry that carries key a, and its caller was answered. Machine 1 is lost. The disk of voter 2 was wiped, and its process started again before anybody saw it: it has a vote and an identity, but no lease, since the authority knows its voter on another storage, so it took part in nothing. An empty log there says nothing of what voter 2 held. Voter 3 never had the entry."
	| disk its judge |
	disk := TesseraMemoryDisk empty.
	its := (TesseraFileStore node: 2 disk: disk quota: 1000000) storageId.
	judge := [ :storage | (TesseraVerdicts
		of: { self voter: 1 from: '-'. TesseraFileStore retainedVoter: 2 storage: storage disk: disk prefix: 'raft'. self voter: 3 from: '0.0::-:0:-' }
		mechanism: 3) verdictOnKey: (self keyOf: $a) ].
	self assert: (judge value: #[1 2 3]) equals: #open.
	self assert: (judge value: nil) equals: #open.
	self assert: (TesseraFileStore retainedVoter: 2 storage: #[1 2 3] disk: disk prefix: 'raft') reason equals: #anotherStorage.
	self assert: (judge value: its) = #notAdmitted description: 'the storage on which it had its leases, and nothing ever written there'
]

{ #category : #tests }
TesseraVerdictsTest >> testACheckpointThatIsGoneIsNoEvidence [
	"Two homes, the log compacted through the entry in which home 2's key a completed, and the file of home 2's checkpoint gone: the voter is damaged, and what it does not show proves nothing. So does one of an earlier version, whose base does not say which checkpoints belong to it."
	| disk var store copy judge |
	disk := TesseraMemoryDisk empty.
	store := TesseraFileStore node: 1 disk: disk quota: 1000000.
	store homes: { self home. self home + 1 }.
	store attach: #w.
	store append: (self entryAt: 1 term: 1 letter: $a) by: #w.
	store append: (self entryAt: 2 term: 1 letter: $_) by: #w.
	copy := self checkpointAt: 2 term: 1 completing: 'a'.
	store putCheckpoint: copy last home: self home cut: 2 by: #w.
	store putCheckpoint: #[1 2 3] home: self home + 1 cut: 2 by: #w.
	store compactThrough: 2 by: #w.
	store recordEligibility: { 2. 1. 1. nil } committed: 2 by: #w.
	judge := [ | voter |
		voter := TesseraFileStore retainedVoter: 1 storage: store storageId disk: disk prefix: 'raft'.
		{ voter reason. (TesseraVerdicts of: { voter. self voter: 2 from: '0.0::-:0:-'. self voter: 3 from: '-' } mechanism: 3) verdictOnKey: (self keyOf: $a) } ].
	self assert: judge value equals: { nil. #completed }.
	disk delete: 'raft/checkpoints/' , (store checkpointNameOf: self home).
	self assert: judge value equals: { #damaged. #open }.
	disk replace: 'raft/base' bytes: (TesseraFileStore recordOf: (TesseraTce encode: { 2. 1 })).
	self assert: judge value equals: { #homesUnknown. #open }
]

{ #category : #tests }
TesseraVerdictsTest >> testAVoterGivenTwiceIsRefused [
	"Of a voter that was moved two directories are left, and only one is what it left: given as two of three they would make a majority."
	| one |
	one := self voter: 1 from: '0.0:1/1a:1.1:0:-'.
	self should: [ TesseraVerdicts of: { one. one. self voter: 3 from: '0.0::-:0:-' } mechanism: 3 ] raise: TesseraEvidenceConflict
]

{ #category : #tests }
TesseraVerdictsTest >> testAWitnessedEntryThatAMajorityLacks [
	"The journal shows an entry committed, and of three voters two were read whole and have no such entry: they are not what they are taken for. With one of them unread it may have been that one and the third."
	| voters |
	voters := { self voter: 1 from: '0.0:1/1a:-:1:-'. self voter: 2 from: '0.0:1/1a:-:1:-'. self voter: 3 from: '-' }.
	self should: [ TesseraVerdicts of: voters mechanism: 3 witnesses: { { 2. 1 } } ] raise: TesseraEvidenceConflict.
	voters at: 2 put: (self voter: 2 from: '-').
	self assert: (TesseraVerdicts of: voters mechanism: 3 witnesses: { { 2. 1 } }) committedThrough equals: 2
]
