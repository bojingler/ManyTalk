"I judge what the recovered log of a fenced lineage shows (TESSERA §6.4.4, 'What a recovered log shows'; TM9's slice 9e1), from what each voter of one group left behind (TesseraRetainedVoter), every voter of the configuration in force among them, those that could not be read too. of:mechanism: takes them with the fencing mechanism that the lineage declared: under 1 and 3 a stored write counts toward a majority only where it is shown eligible, under 2 every stored write is a valid one. What shows an entry committed:

- by state made from it: at or below a voter's base or durable commit position, in that voter's own log; and at or below the cut of a voter's checkpoint, which tells of the index alone, since a checkpoint can have come from a leader (TesseraRetainedVoter copies);
- by evidence given out on it (witnesses:, { index. term } each: a registration at the durable journal for an effect of it, §6.5.5; the end of a backup, withWitness:);
- by Raft's own rule: a majority accepted it from the leader of its own term, each with a write that counts. An entry of an earlier term is never shown so by a count;
- and every entry before one that is shown, in every log that holds that one, since two logs that hold an entry of the same index and term are the same through it.

What shows an entry not committed is a count, the voters that hold it, in their logs or possibly in their applied state, together with those that could not be read, being fewer than a majority; or another entry, one of another term, that is shown committed at the same index, or at the index of an entry before it in a log that holds it (finding 45): had it been committed, every entry before it in that log would be too. The second needs the committed entry's term: a checkpoint alone tells that its index is committed, and not with which entry, so it proves nothing here. Everything else is open, and stays unknown: neither the number of voters that store an entry's bytes nor a missing record of eligibility says anything.

committedThrough is the highest index shown committed, verdictAt:term: an entry's verdict (#committed, #notCommitted, #open), committedEntriesAfter: the entries that a restoration from a backup replays, in order and without a gap. verdictOnKey: is a key's: #completed where a committed entry or a retained checkpoint shows its completion, #sessionRetired where one shows its session compacted, #notAdmitted where every entry that carries it is shown not committed, for which a voter's own checkpoint of the home tells whether it holds the entry in its applied state (verdictOnCarrierAt:term:of:session:in:), the voters that could not be read are too few to have committed another, and none is known to be committed that nobody shows (hasGapFor:), #open otherwise. openSessionsOf: names the sessions for which that is not yet so for every key.

I read nothing from a store and write nothing; the same voters give the same answers. A contradiction among them is signalled as I am made (TesseraEvidenceConflict), one between the checkpoints of a home and what shows its keys completed when I am asked (checkCopiesOf:with:entries:), and so is a voter that lacks what another shows committed where no majority can have held it (checkHeld). The port changes no membership, so the configuration in force is one and never joint."
Class {
	#name : #TesseraVerdicts,
	#superclass : #IdentityObject,
	#instVars : [ 'voters', 'mechanism', 'witnesses', 'own', 'stale', 'keysOfHomes', 'gaps', 'lineage', 'timelines' ],
	#category : 'Tessera-Recovery'
}

{ #category : #'instance creation' }
TesseraVerdicts class >> of: someVoters mechanism: aMechanism [
	^ self of: someVoters mechanism: aMechanism witnesses: #()
]

{ #category : #'instance creation' }
TesseraVerdicts class >> of: someVoters mechanism: aMechanism witnesses: someTransitions [
	"someVoters are all the voters of the configuration, a TesseraRetainedVoter each, one that could not be read too; aMechanism is 1, 2 or 3 (§6.4.3); someTransitions, { index. term } each, are shown committed by evidence given out on them."
	^ self new setVoters: someVoters asArray mechanism: aMechanism witnesses: someTransitions asArray
]

{ #category : #'instance creation' }
TesseraVerdicts class >> of: someVoters mechanism: aMechanism beganAt: anIndex [
	"someVoters of a group that began from a backup which ends at anIndex, 0 for a group that began with nothing. A machine whose log begins before that never installed the backup, and took part in nothing: its empty store is no evidence of what the group lacks (§6.4.3: wiped is not empty), and counts as a voter that was not read."
	^ self
		of: (someVoters collect: [ :each | (each isRead and: [ each base < anIndex ]) ifTrue: [ TesseraRetainedVoter node: each node unread: #notInstalled ] ifFalse: [ each ] ])
		mechanism: aMechanism
]

{ #category : #'instance creation' }
TesseraVerdicts >> withWitness: aPosition [
	"I, with one more entry shown committed, { index. term }: where a backup ends (TesseraReconciliation), whose maker knew that entry to be committed."
	^ (self class of: voters mechanism: mechanism witnesses: (witnesses copyWith: aPosition)) inLineage: lineage timelines: timelines
]

{ #category : #'instance creation' }
TesseraVerdicts >> inLineage: aNumberOrNil timelines: aDictionary [
	"The recovery lineage of which my voters are, nil where it is not known, and each home's timeline by its ID, the first one where nothing is said: a checkpoint shows what a voter does not hold only where it is of the key's home and timeline, in the entry's lineage (§6.4.4; finding 52, T106). The group is that of the directory that a voter is read from, which the identity authority knows by its storage."
	lineage := aNumberOrNil.
	timelines := aDictionary.
	keysOfHomes := Dictionary new.
	gaps := Dictionary new
]

{ #category : #accessing }
TesseraVerdicts >> timelineOf: aHome [
	^ timelines at: aHome ifAbsent: [ 1 ]
]

{ #category : #entries }
TesseraVerdicts >> committedEntriesAfter: anIndex [
	"The entries from anIndex + 1 on that are shown committed, in order, as far as some voter's log holds each: what is applied to a backup whose position is anIndex, before the baseline. They may end before committedThrough where the voters that could be read compacted what is between; what those entries did is then in their checkpoints alone."
	| found |
	found := OrderedCollection new.
	[ | next |
		next := self committedEntryAt: anIndex + found size + 1.
		next notNil ifTrue: [ found add: next ].
		next notNil ] whileTrue.
	^ found asArray
]

{ #category : #entries }
TesseraVerdicts >> committedEntryAt: anIndex [
	"The entry shown committed at anIndex, or nil where nothing shows one or no log that is shown so holds it any more."
	1 to: voters size do: [ :i |
		(anIndex <= (own at: i) and: [ (voters at: i) hasEntryAt: anIndex ]) ifTrue: [ ^ (voters at: i) entryAt: anIndex ] ].
	^ nil
]

{ #category : #entries }
TesseraVerdicts >> committedTermAt: anIndex [
	"The term of the entry shown committed at anIndex, or nil where no log that is shown committed through it, and no witness, tells it."
	1 to: voters size do: [ :i |
		(anIndex <= (own at: i) and: [ (voters at: i) hasTermAt: anIndex ]) ifTrue: [ ^ (voters at: i) termAt: anIndex ] ].
	witnesses do: [ :each | each first = anIndex ifTrue: [ ^ each last ] ].
	^ nil
]

{ #category : #entries }
TesseraVerdicts >> committedThrough [
	"The highest index shown committed, 0 where none is."
	| through |
	through := witnesses inject: 0 into: [ :high :each | high max: each first ].
	^ (1 to: voters size) inject: through into: [ :high :i | (high max: (own at: i)) max: (voters at: i) coveredThrough ]
]

{ #category : #entries }
TesseraVerdicts >> verdictAt: anIndex term: aTerm [
	"#committed, #notCommitted or #open for the entry of aTerm at anIndex: not committed where the entry shown committed there, or beside an entry before it in its log, is of another term, whatever the count (§6.4.4; finding 45), and else by the count."
	| known |
	known := self committedTermAt: anIndex.
	known = aTerm ifTrue: [ ^ #committed ].
	(known notNil or: [ self isStaleAt: anIndex term: aTerm ]) ifTrue: [ ^ #notCommitted ].
	^ (self possibleHoldersAt: anIndex term: aTerm) + self unreadCount < self majority ifTrue: [ #notCommitted ] ifFalse: [ #open ]
]

{ #category : #entries }
TesseraVerdicts >> isStaleAt: anIndex term: aTerm [
	"Whether a log that holds the entry of aTerm at anIndex leaves the committed one at that index or before it (staleFrom:)."
	1 to: voters size do: [ :i | | first voter |
		first := stale at: i.
		voter := voters at: i.
		(first notNil and: [ anIndex >= first and: [ (voter hasEntryAt: anIndex) and: [ (voter termAt: anIndex) = aTerm ] ] ]) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #entries }
TesseraVerdicts >> possibleHoldersAt: anIndex term: aTerm [
	"How many of the voters whose lack is evidence hold the entry of aTerm at anIndex or may hold it: in the log; or in an applied state that covers the index, unless the entry committed there is shown to be another."
	| known applied |
	known := self committedTermAt: anIndex.
	applied := known isNil or: [ known = aTerm ].
	^ voters inject: 0 into: [ :count :voter | | holds |
		holds := voter mayLack and: [
			((voter hasTermAt: anIndex) and: [ (voter termAt: anIndex) = aTerm ])
				or: [ applied and: [ voter coveredThrough >= anIndex ] ] ].
		holds ifTrue: [ count + 1 ] ifFalse: [ count ] ]
]

{ #category : #accessing }
TesseraVerdicts >> majority [
	^ voters size // 2 + 1
]

{ #category : #accessing }
TesseraVerdicts >> unreadCount [
	"The voters that could not be read, and those whose lack of an entry shows nothing (TesseraRetainedVoter mayLack)."
	^ voters inject: 0 into: [ :count :voter | voter mayLack ifTrue: [ count ] ifFalse: [ count + 1 ] ]
]

{ #category : #accessing }
TesseraVerdicts >> showsAbsence [
	"Whether the logs that were read leave no room for a committed entry that none of them shows: the voters that could not be read are fewer than a majority (§6.4.4, 'From entries to keys'). Without it no key is proved not admitted, whatever the others hold."
	^ self unreadCount < self majority
]

{ #category : #accessing }
TesseraVerdicts >> voters [
	^ voters
]

{ #category : #keys }
TesseraVerdicts >> keysOf: aHome [
	"What the voters hold of aHome's keys (TesseraRetainedKeys), read from their logs and checkpoints once."
	^ keysOfHomes at: aHome ifAbsentPut: [ TesseraRetainedKeys home: aHome timeline: (self timelineOf: aHome) lineage: lineage voters: voters ]
]

{ #category : #keys }
TesseraVerdicts >> verdictOnKey: aKey [
	"#completed, #sessionRetired, #notAdmitted or #open for aKey, a KEY record's structure (edition 18, R6), at the home it names (§6.4.4, 'From entries to keys'); nothing is known here of a key of another timeline than the home's."
	| keys |
	(aKey at: 2) = (self timelineOf: (aKey at: 3)) ifFalse: [ ^ #open ].
	keys := self keysOf: (aKey at: 3).
	^ self verdictOnDigest: (TesseraRecords digestOf: aKey) session: (aKey at: 5) in: keys
]

{ #category : #keys }
TesseraVerdicts >> verdictOnDigest: aKeyDigest session: aSession in: someKeys [
	| verdicts |
	(someKeys hasCompleted: aKeyDigest) ifTrue: [ ^ #completed ].
	verdicts := (someKeys positionsOf: aKeyDigest) collect: [ :each | self verdictOnCarrierAt: each first term: each last of: aKeyDigest session: aSession in: someKeys ].
	(verdicts includes: #committed) ifTrue: [ ^ #completed ].
	(someKeys hasRetired: aSession) ifTrue: [ ^ #sessionRetired ].
	^ (self showsAbsence and: [ (self hasGapFor: someKeys home) not and: [ verdicts allSatisfy: [ :each | each = #notCommitted ] ] ]) ifTrue: [ #notAdmitted ] ifFalse: [ #open ]
]

{ #category : #keys }
TesseraVerdicts >> verdictOnCarrierAt: anIndex term: aTerm of: aKeyDigest session: aSession in: someKeys [
	"verdictAt:term: for an entry that carries that key. Where it is open, the voters are counted once more: one whose log does not show the index any more may hold the entry in its applied state, unless its own checkpoint of the key's home goes through there and tells nothing of the key (finding 52, T104). Each checkpoint speaks for its voter alone, and a majority has to lack the entry as ever: a disk has no signature, and one must not outweigh two that hold it."
	| verdict holders |
	verdict := self verdictAt: anIndex term: aTerm.
	verdict = #open ifFalse: [ ^ verdict ].
	holders := voters inject: 0 into: [ :count :voter | | holds |
		holds := voter mayLack and: [
			((voter hasTermAt: anIndex) and: [ (voter termAt: anIndex) = aTerm ])
				or: [ voter coveredThrough >= anIndex and: [ (someKeys showsAbsence: aKeyDigest session: aSession at: anIndex of: voter node) not ] ] ].
		holds ifTrue: [ count + 1 ] ifFalse: [ count ] ].
	^ holders + self unreadCount < self majority ifTrue: [ #notCommitted ] ifFalse: [ #open ]
]

{ #category : #keys }
TesseraVerdicts >> checkCopiesOf: aHome with: someCopies entries: someEntries [
	"The checkpoints of aHome, the voters' and someCopies, { its cut. its content } each, those of a backup that was registered while the lineage served, are states of one history: each voter's tells of every key that completed by an entry up to its cut, as a committed entry, one of the backup's entries or another checkpoint shows, or shows the key's session compacted. Where one does not, a disk is not what the deployment's record says, and nobody can say here which one: all is refused (TesseraEvidenceConflict), or what such a checkpoint lacks would be taken for what never ran."
	| keys told conflicts tellings backup |
	keys := self keysOf: aHome.
	conflicts := OrderedCollection new.
	tellings := someCopies collect: [ :copy | { copy first. (keys tellingsOf: copy last) ifNil: [ #() ] ifNotNil: [ :its | its first ] } ].
	backup := Set new.
	tellings do: [ :each | backup addAll: each last ].
	someEntries do: [ :entry | (keys keyIn: entry) ifNotNil: [ :key | backup add: (TesseraRecords digestOf: key) ] ].
	told := [ :digest :session :through | | lacking |
		lacking := keys lackingCopiesOf: digest session: session before: through.
		lacking isEmpty ifFalse: [ | shown |
			shown := (self witnessesOf: digest in: keys lackedBy: lacking) , ((backup includes: digest) ifTrue: [ { 'the backup' } ] ifFalse: [ #() ]).
			(conflicts anySatisfy: [ :each | each first = lacking and: [ (each at: 2) = shown ] ]) ifFalse: [ conflicts add: { lacking. shown. through } ] ] ].
	keys carried do: [ :each |
		(keys positionsOf: each first) do: [ :position |
			(self verdictAt: position first term: position last) = #committed ifTrue: [ told value: each first value: each last value: position first ] ] ].
	keys copies do: [ :copy | (copy at: 3) do: [ :digest | told value: digest value: (keys knownSessionOf: digest) value: (copy at: 2) ] ].
	tellings do: [ :each | each last do: [ :digest | told value: digest value: (keys knownSessionOf: digest) value: each first ] ].
	someEntries do: [ :entry | (keys keyIn: entry) ifNotNil: [ :key | told value: (TesseraRecords digestOf: key) value: (key at: 5) value: entry index ] ].
	conflicts isEmpty ifFalse: [
		^ TesseraEvidenceConflict new signal: (self listOf: (conflicts collect: [ :each |
			'the checkpoint of ' , (self listOf: (each first collect: [ :node | 'voter ' , node printString ])) , ' of home ' , aHome printString , ' lacks a request that is shown to have ended by entry ' , each last printString , ', before that checkpoint, by ' , (self listOf: (each at: 2)) ])) , ': these do not fit together, and one of them is not what it was at the fence of this lineage' ]
]

{ #category : #private }
TesseraVerdicts >> witnessesOf: aKeyDigest in: someKeys lackedBy: someNodes [
	"Who of my voters shows the key completed, by its checkpoint or by an entry of its log that is shown committed; of one whose own checkpoint lacks it, the log."
	| found |
	found := OrderedCollection new.
	voters do: [ :voter |
		(someKeys doesCopyOf: voter node show: aKeyDigest)
			ifTrue: [ found add: 'voter ' , voter node printString ]
			ifFalse: [
				((someKeys positionsOf: aKeyDigest) anySatisfy: [ :each |
					(voter hasEntryAt: each first) and: [ (voter termAt: each first) = each last and: [ (self verdictAt: each first term: each last) = #committed ] ] ])
						ifTrue: [ found add: ((someNodes includes: voter node) ifTrue: [ 'the log of voter ' ] ifFalse: [ 'voter ' ]) , voter node printString ] ] ].
	^ found asArray
]

{ #category : #private }
TesseraVerdicts >> listOf: someNames [
	| stream |
	stream := WriteStream on: String new.
	someNames asArray withIndexDo: [ :each :i |
		i > 1 ifTrue: [ stream nextPutAll: (i = someNames size ifTrue: [ ' and ' ] ifFalse: [ ', ' ]) ].
		stream nextPutAll: each ].
	^ stream contents
]

{ #category : #keys }
TesseraVerdicts >> openSessionsOf: aHome [
	"The sessions under which some entry that the logs carry for aHome is open, ascending: for every other session the logs settle every key. nil where the logs settle none, too few voters having been read (showsAbsence), or an entry committed that none of them shows (hasGapFor:)."
	| keys |
	(self showsAbsence and: [ (self hasGapFor: aHome) not ]) ifFalse: [ ^ nil ].
	keys := self keysOf: aHome.
	^ ((keys carried select: [ :each | (self verdictOnDigest: each first session: each last in: keys) = #open ])
		collect: [ :each | each last ]) asSet asArray sorted: [ :a :b | a <= b ]
]

{ #category : #keys }
TesseraVerdicts >> hasGapFor: aHome [
	"Whether an entry may be committed that no log shows and no checkpoint of aHome contains: at an index known to be committed, a majority may have held one that they have now only in another home's checkpoint, or that those could tell of who were not read. Such an entry may carry any key of aHome. A voter without a checkpoint of aHome has all of the home's entries after its base; one that has a checkpoint of another timeline of it says nothing of what is before its log."
	^ gaps at: aHome ifAbsentPut: [ | from keys theirs |
		keys := self keysOf: aHome.
		theirs := keys copies.
		from := voters inject: 0 into: [ :high :voter |
			(voter isRead and: [ (keys isForeignAt: voter node) not ])
				ifTrue: [ high max: ((theirs detect: [ :copy | copy first = voter node ] ifNone: [ nil ]) ifNil: [ voter base ] ifNotNil: [ :copy | copy at: 2 ]) ]
				ifFalse: [ high ] ].
		(from + 1 to: self committedThrough) anySatisfy: [ :index |
			(voters inject: self unreadCount into: [ :count :voter |
				(voter mayLack and: [ (voter hasEntryAt: index) not and: [ voter coveredThrough >= index ] ]) ifTrue: [ count + 1 ] ifFalse: [ count ] ]) >= self majority ] ]
]

{ #category : #initialization }
TesseraVerdicts >> setVoters: someVoters mechanism: aMechanism witnesses: someTransitions [
	voters := someVoters.
	(voters collect: [ :each | each node ]) asSet size = voters size ifFalse: [
		^ TesseraEvidenceConflict new signal: 'a voter is given twice: of its directories one alone is what it left' ].
	mechanism := aMechanism.
	witnesses := someTransitions.
	keysOfHomes := Dictionary new.
	gaps := Dictionary new.
	timelines := Dictionary new.
	own := (voters collect: [ :each | each shownThrough ]) asArray.
	self noteWitnesses.
	self noteMajority.
	[ self spread ] whileTrue.
	self checkAgreement.
	self checkWitnesses.
	self checkRising.
	self checkHeld.
	stale := ((1 to: voters size) collect: [ :i | self staleFrom: i ]) asArray
]

{ #category : #initialization }
TesseraVerdicts >> staleFrom: aPosition [
	"The first index at which the log of the voter at aPosition holds an entry of another term than the one shown committed there, nil where none is known. No entry from there on was ever committed: index and term together fix all that lies before an entry (Raft's log matching), and with an entry every one before it is committed. The log is the one that the voter itself would load (TesseraRetainedVoter)."
	| voter |
	voter := voters at: aPosition.
	(own at: aPosition) + 1 to: (voter lastIndex min: self committedThrough) do: [ :index | | known |
		known := self committedTermAt: index.
		(known notNil and: [ known ~= (voter termAt: index) ]) ifTrue: [ ^ index ] ].
	^ nil
]

{ #category : #initialization }
TesseraVerdicts >> noteWitnesses [
	"A log that holds the entry a witness names is shown committed through it."
	witnesses do: [ :each | self noteAt: each first term: each last ]
]

{ #category : #initialization }
TesseraVerdicts >> noteAt: anIndex term: aTerm [
	"The entry of aTerm at anIndex is committed: so is every log that holds it, through it."
	1 to: voters size do: [ :i | | voter |
		voter := voters at: i.
		((voter hasTermAt: anIndex) and: [ (voter termAt: anIndex) = aTerm ]) ifTrue: [ own at: i put: ((own at: i) max: anIndex) ] ]
]

{ #category : #initialization }
TesseraVerdicts >> noteMajority [
	"The highest entry that a majority is shown to have accepted from the leader of its own term, each with a write that counts (§6.4.4, 'Shown committed, by Raft's own rule'). The highest suffices: of two such majorities one voter is in both, and its log holds both entries."
	| high |
	high := voters inject: 0 into: [ :last :each | last max: each lastIndex ].
	high to: 1 by: -1 do: [ :index |
		voters do: [ :voter |
			(voter hasEntryAt: index) ifTrue: [ | term counted |
				term := voter termAt: index.
				counted := voters inject: 0 into: [ :count :each |
					((each hasEntryAt: index) and: [ (each termAt: index) = term and: [ each hasCounted: index mechanism: mechanism ] ])
						ifTrue: [ count + 1 ]
						ifFalse: [ count ] ].
				counted >= self majority ifTrue: [ ^ self noteAt: index term: term ] ] ] ]
]

{ #category : #initialization }
TesseraVerdicts >> spread [
	"Carry what one log shows to the others that share it (Raft's log matching): each is shown committed through the last entry it has in common with what another is shown to have committed. Answers whether that showed more of any."
	| var more |
	more := false.
	1 to: voters size do: [ :from |
		1 to: voters size do: [ :to | | shared |
			shared := from = to ifTrue: [ 0 ] ifFalse: [ self sharedFrom: from to: to ].
			shared > (own at: to) ifTrue: [
				own at: to put: shared.
				more := true ] ] ].
	^ more
]

{ #category : #initialization }
TesseraVerdicts >> sharedFrom: from to: to [
	"The last index through which the log of the voter at position from is shown committed and that of the one at to holds the same, 0 where none is known."
	| one other |
	one := voters at: from.
	other := voters at: to.
	((own at: from) min: other lastIndex) to: (one base max: other base) by: -1 do: [ :index |
		(one termAt: index) = (other termAt: index) ifTrue: [ ^ index ] ].
	^ 0
]

{ #category : #initialization }
TesseraVerdicts >> checkAgreement [
	"Two logs shown committed through an index, by an entry there or by one that follows it, hold the same entries as far as both go (Raft's state machine safety; finding 47), and two entries of one index and term are the same: refused where they are not (TesseraEvidenceConflict)."
	1 to: voters size do: [ :i |
		i + 1 to: voters size do: [ :j | | one other var low |
			one := voters at: i.
			other := voters at: j.
			(one isRead and: [ other isRead ]) ifTrue: [
				low := one base max: other base.
				low to: (one lastIndex min: other lastIndex) do: [ :index | | same |
					same := (one termAt: index) = (other termAt: index).
					(same not and: [ index <= ((own at: i) min: (own at: j)) ]) ifTrue: [ ^ self refuse: index of: one and: other ].
					(same and: [ index > low and: [ (one entryAt: index) checksum ~= (other entryAt: index) checksum ] ]) ifTrue: [ ^ self refuse: index of: one and: other ] ] ] ] ]
]

{ #category : #initialization }
TesseraVerdicts >> checkHeld [
	"What a voter shows committed, a majority held, and no voter drops such an entry but into its checkpoint, or by a rebuild (mayLack). So the voters that hold it and those that could not be read are a majority, or one that lacks it is not what the deployment's record says: a copy taken too early, a disk set back. What such a voter lacks shows nothing, and nobody can say here which one it is, so all is refused."
	1 to: voters size do: [ :i | | voter through covered reaching |
		voter := voters at: i.
		through := own at: i.
		covered := voter coveredThrough.
		reaching := voters inject: 0 into: [ :count :each | (each mayLack and: [ (each lastIndex max: each coveredThrough) >= covered ]) ifTrue: [ count + 1 ] ifFalse: [ count ] ].
		((through = 0 or: [ (self possibleHoldersAt: through term: (voter termAt: through)) + self unreadCount >= self majority ])
			and: [ reaching + self unreadCount >= self majority ]) ifFalse: [
				^ TesseraEvidenceConflict new signal: 'voter ' , voter node printString , ' shows the log committed through ' , (through max: covered) printString , ', which too few of the others hold: one of them is not a voter of this lineage as it stood at its fence' ] ]
]

{ #category : #initialization }
TesseraVerdicts >> checkRising [
	"The terms along one log never fall. So an entry shown committed after another one, in a lower term, contradicts it although no log tells what it holds at the first one's index: with it an entry of no higher term is committed there (finding 47). Each voter shows a stretch of the committed log, from its base to what it is shown to have committed, and a witness shows one entry; where two stretches meet they agree (checkAgreement, checkWitnesses), so a stretch is compared with the furthest one that ends before it."
	| stretches var furthest |
	stretches := OrderedCollection new.
	1 to: voters size do: [ :i | | voter from |
		voter := voters at: i.
		from := voter base max: 1.
		(own at: i) >= from ifTrue: [ stretches add: { from. voter termAt: from. own at: i. voter termAt: (own at: i) } ] ].
	witnesses do: [ :each | stretches add: { each first. each last. each first. each last } ].
	furthest := { 0. 0. 0. 0 }.
	(stretches asArray sorted: [ :a :b | a first <= b first ]) do: [ :each |
		((furthest at: 3) < each first and: [ (furthest at: 4) > (each at: 2) ]) ifTrue: [
			^ TesseraEvidenceConflict new signal: 'the log is shown committed at index ' , (furthest at: 3) printString , ' in term ' , (furthest at: 4) printString , ' and at index ' , each first printString , ' in the earlier term ' , (each at: 2) printString , ': one of the voters is not a voter of this lineage as it stood at its fence' ].
		(each at: 3) > (furthest at: 3) ifTrue: [ furthest := each ] ]
]

{ #category : #initialization }
TesseraVerdicts >> checkWitnesses [
	"What a witness shows committed is the entry that the voters show there, and a majority held it (checkHeld)."
	witnesses do: [ :each |
		(self committedTermAt: each first) = each last ifFalse: [
			^ TesseraEvidenceConflict new signal: 'evidence of the committed entry ' , each first printString , ' in term ' , each last printString , ' contradicts the voters, who show another there' ].
		(self possibleHoldersAt: each first term: each last) + self unreadCount >= self majority ifFalse: [
			^ TesseraEvidenceConflict new signal: 'evidence shows entry ' , each first printString , ' of term ' , each last printString , ' committed, and a majority of the voters lacks it: one of them is not a voter of this lineage as it stood at its fence' ] ]
]

{ #category : #initialization }
TesseraVerdicts >> refuse: anIndex of: aVoter and: anotherVoter [
	^ TesseraEvidenceConflict new signal: 'voters ' , aVoter node printString , ' and ' , anotherVoter node printString , ' contradict each other at index ' , anIndex printString , ': one of them is not a voter of this lineage as it stood at its fence'
]
