"I find out for an operator how much more than its backup a group of the new lineage can begin with (TESSERA §6.4.3, step 5; §6.4.4; TM9's slice 9g5): from the backup's file and the directories of the old voters that were kept, all of them in this process's data directory, and from what the identity authority says stands (TesseraAuthority standingOfLineages). I read the voters that the authority's record says are kept, and none else (TesseraKeptDirectory voterRecordedAs:), have TesseraReconciliation bring the state as far as they show it committed, and write that state into a file, from which the group's machines begin in the backup's place. The authority hears of it after that (TesseraRestorer recover:from:reading:like:), so that it never names a state that nobody has.

I conclude nothing where something is left open that the operator can settle: a lease of the old lineage that may be in force, a voter of which nobody said what became of it, one that is recorded as kept and cannot be read as it was recorded, or whose directory I was not given. Nor where the voters contradict each other."
Class {
	#name : #TesseraGroupRecovery,
	#superclass : #IdentityObject,
	#instVars : [ 'group', 'standing', 'disk', 'backup', 'old', 'voters', 'reconciliation', 'path', 'issuer', 'base', 'wasLost' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraGroupRecovery class >> of: aGroup standing: aStructure disk: aDisk [
	"aGroup is the number of a group of the present lineage; aStructure is what the authority says stands."
	^ self new setGroup: aGroup standing: aStructure disk: aDisk
]

{ #category : #paths }
TesseraGroupRecovery class >> pathIn: aDirectory lineage: aLineage [
	"The store of a voter of aLineage in the directory of its node, or the copy of one: a name directly under the data directory, since the store's own files stand three deep in it, and a path there has four names at most."
	(aDirectory isEmpty or: [ aDirectory includes: $/ ]) ifTrue: [ ^ TesseraStoreRefused new signal: 'a node''s directory is named by one name, directly under this process''s data directory' ].
	^ aDirectory , '/' , (TesseraNodeMain storePathIn: aLineage)
]

{ #category : #'what I am told' }
TesseraGroupRecovery >> issuedIn: aLineage [
	"The fenced lineage whose voters are read, and about whose sessions I report; without me the one that was in service last. A voter of an earlier one may be found after its successor has ended too (§6.4.4, 'Restoring more than once')."
	issuer := aLineage
]

{ #category : #recovering }
TesseraGroupRecovery >> from: aFileName reading: someDirectories homes: someConfigurations [
	"aFileName is the file of base, the last state that the present group and the old one have in common: what the group began from, where that is a state of the old one, and otherwise the state from which the old one, too, had gone on. An earlier file of the same history will do where base was itself brought back from old voters and these ones show it: it is made again then, and written. someDirectories are { the old machine's name -> its node's directory } of each voter that is kept; someConfigurations are the homes', in the present lineage. write puts what I bring back into a file."
	| given |
	self checkWait.
	given := (TesseraBackupFile on: disk at: aFileName) backup.
	old := { self issuer. self oldGroup }.
	base := self origins partingOf: old from: self present.
	base isNil ifTrue: [ ^ self refuse: 'nothing of lineage ' , old first printString , ' went into group ' , group printString ].
	voters := self votersIn: someDirectories.
	wasLost := given description digest ~= base last.
	backup := wasLost ifTrue: [ self baseFrom: given in: aFileName homes: someConfigurations ] ifFalse: [ given ].
	reconciliation := self reconcile: backup homes: someConfigurations through: nil
]

{ #category : #private }
TesseraGroupRecovery >> reconcile: aBackup homes: someConfigurations through: anIndexOrNil [
	"Where the voters contradict each other, or the backup, one of them is not what was recorded, and nobody can say here which: the operator is told who is who, and records the wrong one as lost."
	| names |
	names := (1 to: voters size) inject: '' into: [ :words :i | words , (i = 1 ifTrue: [ '' ] ifFalse: [ ', ' ]) , 'voter ' , i printString , ' is ' , (self machineAt: i) ].
	^ [ TesseraReconciliation
			of: aBackup
			verdicts: (TesseraVerdicts of: voters mechanism: 3 beganAt: self beganAt)
			lineage: old first
			group: old last
			configurations: someConfigurations
			through: anIndexOrNil ]
		on: TesseraEvidenceConflict
		do: [ :e | self refuse: e messageText , ' (' , names , '). Find out which of them was started again, or is an older copy, and say of that one: lost:of:lineage:' ]
]

{ #category : #private }
TesseraGroupRecovery >> baseFrom: aBackup in: aFileName homes: someConfigurations [
	"base, made again from an earlier state of its history and what the voters show. The digest tells whether it is the very same."
	| var again its |
	its := { aBackup description lineage. aBackup description group. aBackup description position first. aBackup description digest }.
	((self isOfOld: base) and: [ self origins doesState: base goOnFrom: its ]) ifTrue: [
		again := (self reconcile: aBackup homes: someConfigurations through: (base at: 3)) recovered.
		again description digest = base last ifTrue: [ ^ again ] ].
	^ self refuse: 'the file that is needed holds ' , (TesseraTce hexOf: base last) , ', the state of lineage ' , base first printString , ' after entry ' , (base at: 3) printString
		, ': it is what group ' , group printString , ' and lineage ' , old first printString , ' have in common. ' , aFileName , ' holds the one after entry ' , (its at: 3) printString , ' of lineage ' , its first printString , ', and these voters do not lead from there to it'
]

{ #category : #private }
TesseraGroupRecovery >> isOfOld: aState [
	^ aState first = old first and: [ (aState at: 2) = old last ]
]

{ #category : #private }
TesseraGroupRecovery >> origins [
	"How the logs of the deployment's groups come out of each other, as the authority tells it."
	| rows |
	rows := OrderedCollection new.
	(standing at: 10) do: [ :lineage | (lineage at: 3) do: [ :each | rows add: { lineage first. each first. each last ifNotNil: [ :origin | { origin first. origin at: 2. each at: 2. origin last } ] } ] ].
	(standing at: 11) do: [ :each | rows add: { standing first. each first. (each at: 2) ifNotNil: [ :origin | { origin first. origin at: 2. each at: 5. origin last } ] } ].
	^ TesseraOrigins of: rows
]

{ #category : #private }
TesseraGroupRecovery >> present [
	"The state that my group begins from (TesseraOrigins)."
	| its origin |
	its := (standing at: 11) detect: [ :each | each first = group ] ifNone: [ ^ self refuse: 'lineage ' , standing first printString , ' has no group ' , group printString ].
	origin := (its at: 2) ifNil: [ ^ self refuse: 'group ' , group printString , ' begins from no backup' ].
	^ { origin first. origin at: 2. its at: 5. origin last }
]

{ #category : #private }
TesseraGroupRecovery >> oldGroup [
	"The number of the group of the old lineage that has a history in common with mine."
	^ (((self fenced: self issuer) at: 3) detect: [ :each | (self origins partingOf: { self issuer. each first } from: self present) notNil ] ifNone: [
		^ self refuse: 'no group of lineage ' , self issuer printString , ' has anything in common with group ' , group printString ]) first
]

{ #category : #accessing }
TesseraGroupRecovery >> state [
	"What the group begins from: what I brought back, or the backup where that is all. The authority hears of either, since no machine begins before somebody has looked (TesseraLineages obstacleFor:)."
	^ self goesFurther ifTrue: [ self recovered ] ifFalse: [ backup ]
]

{ #category : #accessing }
TesseraGroupRecovery >> goesFurther [
	"Whether the old voters show anything committed beyond the file that I was given."
	^ self gain > 0
]

{ #category : #accessing }
TesseraGroupRecovery >> gain [
	"The number of entries."
	^ reconciliation recovered description position first - backup description position first
]

{ #category : #accessing }
TesseraGroupRecovery >> recovered [
	"The state that the group can begin with, a TesseraBackup of the old group."
	^ reconciliation recovered
]

{ #category : #accessing }
TesseraGroupRecovery >> path [
	"The file that I wrote, or nil."
	^ path
]

{ #category : #private }
TesseraGroupRecovery >> unjudged [
	"The last entry of a log that I read of which these voters do not show whether it was committed, or 0."
	| verdicts |
	verdicts := reconciliation verdicts.
	^ voters inject: 0 into: [ :high :each |
		each isRead
			ifTrue: [ | var at |
				at := each lastIndex.
				[ at > (high max: each base) and: [ (verdicts verdictAt: at term: (each termAt: at)) ~= #open ] ] whileTrue: [ at := at - 1 ].
				at > (high max: each base) ifTrue: [ at ] ifFalse: [ high ] ]
			ifFalse: [ high ] ]
]

{ #category : #settling }
TesseraGroupRecovery >> endedAt: aHome [
	"What ended at aHome after the state that the present group rests on, and cannot be told to it any more (TesseraReconciliation endedOf:since:from:through:); nothing where the group began with what the voters show."
	^ self since isNil ifTrue: [ { #() asArray. #() asArray } ] ifFalse: [ reconciliation endedOf: aHome since: self since from: self firstSession through: self lastSession ]
]

{ #category : #private }
TesseraGroupRecovery >> since [
	"The state that the present group has of the old one, where these voters show more than that; nil where it has all that they show."
	^ self goesFurther ifTrue: [ backup ] ifFalse: [ nil ]
]

{ #category : #settling }
TesseraGroupRecovery >> discardedAt: aHome [
	"The sessions of endedAt:, as runs: the old group had closed them, or thrown a result of theirs away, so that nobody can settle them though a voter shows that something ran."
	| ended |
	ended := self endedAt: aHome.
	^ ended first inject: (TesseraIdRuns fromRuns: ended last) into: [ :runs :each | runs union: (TesseraIdRuns from: each first to: each first) ]
]

{ #category : #private }
TesseraGroupRecovery >> reportFor: aHome [
	^ reconciliation
		reportOn: aHome
		issuedIn: old first
		from: self firstSession
		through: self lastSession
		evidence: self evidence
		since: self since
]

{ #category : #settling }
TesseraGroupRecovery >> ordersFor: aHome [
	"The orders by which aHome commits what the old voters show about the sessions of their lineage (TesseraHome carryOut:; TesseraReconciliation reportOn:issuedIn:from:through:evidence:since:), in bytes: a report cut into parts that each fit a frame and stand by themselves. The completions that the home lacks come first, since only with them the tables are complete."
	| whole parts |
	whole := self reportFor: aHome.
	parts := OrderedCollection new.
	(self cut: (whole at: 5)) do: [ :some | parts add: { whole first. #(). #(). whole at: 4. some. #() } ].
	parts add: { whole first. whole at: 2. #(). whole at: 4. #(). whole at: 6 }.
	(self cut: (whole at: 3)) do: [ :some | parts add: { whole first. #(). some. whole at: 4. #(). #() } ].
	^ (parts collect: [ :each | TesseraTce encode: { 1. each } ]) asArray
]

{ #category : #private }
TesseraGroupRecovery >> cut: someItems [
	"someItems in parts whose encodings stay below partBytes, unless a single one is larger."
	| parts var part var size |
	parts := OrderedCollection new.
	part := OrderedCollection new.
	size := 0.
	someItems do: [ :each | | bytes |
		bytes := (TesseraTce encode: each) size.
		(part notEmpty and: [ size + bytes > self class partBytes ]) ifTrue: [
			parts add: part asArray.
			part := OrderedCollection new.
			size := 0 ].
		part add: each.
		size := size + bytes ].
	part isEmpty ifFalse: [ parts add: part asArray ].
	^ parts asArray
]

{ #category : #bounds }
TesseraGroupRecovery class >> partBytes [
	"What a part of a report holds at most: a frame takes 16 MiB."
	^ 4194304
]

{ #category : #settling }
TesseraGroupRecovery >> sessions [
	"Every session that the old lineage issued, as runs."
	^ TesseraIdRuns from: self firstSession to: self lastSession
]

{ #category : #private }
TesseraGroupRecovery >> lastSession [
	"S_fence of the old lineage."
	^ (self rowOf: old first) at: 3
]

{ #category : #private }
TesseraGroupRecovery >> firstSession [
	"The one after S_fence of the lineage that ended before the old one: a session belongs to the lineage that issued it (§6.4.4)."
	^ ((standing at: 3) inject: 0 into: [ :high :each | (each first < old first and: [ (each at: 3) notNil ]) ifTrue: [ high max: (each at: 3) ] ifFalse: [ high ] ]) + 1
]

{ #category : #private }
TesseraGroupRecovery >> evidence [
	"What stands for all that I read: the digest of { the backup's digest. of each old voter, in order, that of its directory as recorded, or nil }."
	^ TesseraSha384 digestOf: (TesseraTce encode: { backup description digest. self rows collect: [ :each | each at: 5 ] })
]

{ #category : #printing }
TesseraGroupRecovery >> account [
	"What I did, in lines for the operator."
	| stream through |
	stream := WriteStream on: String new.
	through := self recovered description position first.
	self goesFurther
		ifTrue: [
			stream
				nextPutAll: 'group '; print: group;
				nextPutAll: ' begins from '; nextPutAll: path;
				nextPutAll: ', the state after entry '; print: through;
				nextPutAll: ' of lineage '; print: old first;
				nextPutAll: ', '; print: self gain;
				nextPutAll: ' entries beyond the backup. Take that file to each of its machines (beginningFrom:)' ]
		ifFalse: [
			wasLost ifTrue: [ stream nextPutAll: path; nextPutAll: ' was made again. ' ].
			stream nextPutAll: 'the old voters read show nothing committed beyond the file given, which goes through entry '; print: through; nextPutAll: ': group '; print: group; nextPutAll: ' begins from it' ].
	stream cr.
	self unjudged > through ifTrue: [
		stream
			nextPutAll: 'ENTRIES THROUGH '; print: self unjudged;
			nextPutAll: ' STAND IN A LOG THAT WAS READ, AND NOBODY CAN SAY WHETHER THEY WERE COMMITTED';
			nextPutAll: ((voters allSatisfy: [ :each | each mayLack ])
				ifTrue: [ ', though every old voter was read: they stopped before one of them had recorded it' ]
				ifFalse: [ ': another of the old voters could, or a later copy of one. Look for it before a machine begins' ]);
			cr ].
	reconciliation isWhole ifFalse: [
		stream
			nextPutAll: 'ENTRIES THROUGH '; print: reconciliation verdicts committedThrough;
			nextPutAll: ' ARE SHOWN COMMITTED, AND THOSE AFTER '; print: through;
			nextPutAll: ' STAND IN NO LOG THAT WAS READ: what they changed is missing'; cr ].
	1 to: voters size do: [ :i | | voter |
		voter := voters at: i.
		stream nextPutAll: '  '; nextPutAll: (self machineAt: i); nextPutAll: ': '.
		voter isRead
			ifTrue: [ stream nextPutAll: 'its log from entry '; print: voter base + 1; nextPutAll: ' to '; print: voter lastIndex ]
			ifFalse: [ stream nextPutAll: 'not kept' ].
		(voter isRead and: [ voter mayLack not ]) ifTrue: [ stream nextPutAll: ', copied early or not whole again: what it lacks shows nothing' ].
		stream cr ].
	^ stream contents
]

{ #category : #private }
TesseraGroupRecovery >> checkWait [
	(standing at: 8) > 0 ifTrue: [ ^ self refuse: 'a lease of a fenced lineage may last another ' , ((standing at: 8) + 999999 // 1000000) printString , ' s, and its voters may still commit until then' ]
]

{ #category : #private }
TesseraGroupRecovery >> rowOf: aLineage [
	^ (standing at: 3) detect: [ :each | each first = aLineage ]
]

{ #category : #private }
TesseraGroupRecovery >> issuer [
	(standing at: 10) isEmpty ifTrue: [ ^ self refuse: 'no lineage is fenced' ].
	^ issuer ifNil: [ ((standing at: 3) select: [ :each | (each at: 3) notNil and: [ each at: 4 ] ]) last first ]
]

{ #category : #private }
TesseraGroupRecovery >> fenced: aLineage [
	"What the authority says of a fenced lineage: { its number. what is kept of its voters. of each of its groups { number. where its log began. { lineage. group. digest } of what it began from, or nil } }."
	^ (standing at: 10) detect: [ :each | each first = aLineage ] ifNone: [ self refuse: 'lineage ' , aLineage printString , ' is not fenced' ]
]

{ #category : #private }
TesseraGroupRecovery >> rows [
	"What the deployment said of each voter of the old group (TesseraLineages keptOf:), in the order of their numbers."
	^ (((self fenced: old first) at: 2) select: [ :each | each first = old last ]) asArray
]

{ #category : #private }
TesseraGroupRecovery >> machineAt: aNumber [
	^ ((self rows at: aNumber) at: 2) utf8Decoded
]

{ #category : #private }
TesseraGroupRecovery >> beganAt [
	"The index after which the old group's log began: 0, or where what it began from ended."
	^ (((self fenced: old first) at: 3) detect: [ :each | each first = old last ]) at: 2
]

{ #category : #private }
TesseraGroupRecovery >> votersIn: someDirectories [
	| rows found |
	rows := self rows.
	someDirectories do: [ :each |
		(rows anySatisfy: [ :row | (row at: 2) utf8Decoded = each key ]) ifFalse: [ ^ self refuse: each key , ' is no voter of group ' , old last printString , ' of lineage ' , old first printString ] ].
	found := ((1 to: rows size) collect: [ :i | self voter: i recordedAs: (rows at: i) in: someDirectories ]) asArray.
	(found anySatisfy: [ :each | each isRead ]) ifFalse: [ ^ self refuse: 'none of the old voters is kept: the backup is all there is' ].
	^ found
]

{ #category : #private }
TesseraGroupRecovery >> voter: aNumber recordedAs: aRow in: someDirectories [
	| name kind directory voter |
	name := (aRow at: 2) utf8Decoded.
	kind := aRow at: 4.
	kind isNil ifTrue: [ ^ self refuse: 'nobody said yet what became of ' , name , ' (keep:of:lineage:in:as: or lost:of:lineage:)' ].
	directory := someDirectories detect: [ :each | each key = name ] ifNone: [ nil ].
	kind = 0 ifTrue: [
		directory isNil ifFalse: [ ^ self refuse: name , ' is recorded as not kept, and nothing of it is read' ].
		^ TesseraRetainedVoter node: aNumber unread: #notRetained ].
	directory isNil ifTrue: [ ^ self refuse: name , ' is recorded as kept, and its directory was not given' ].
	voter := (TesseraKeptDirectory on: disk at: (self class pathIn: directory value lineage: old first) node: aNumber) voterRecordedAs: aRow.
	voter isRead ifFalse: [ ^ self refuse: name , ' is recorded as kept, and ' , directory value , ' is not what was recorded (' , voter reason , '): bring that back, or record it as lost' ].
	^ voter
]

{ #category : #recovering }
TesseraGroupRecovery >> write [
	"Put the state that I brought back into a file, where it goes beyond the one that I was given, or was made again: whole, and read again before I say so. Its name is new, or that of the one that was lost."
	| file state |
	(self goesFurther or: [ wasLost ]) ifFalse: [ ^ self ].
	state := self state.
	path := TesseraBackupFile nameOf: 'g' , group printString , '.l' , standing first printString , '.recovered.' through: state description position first.
	file := TesseraBackupFile on: disk at: path.
	file write: state word: #[] credential: #[] madeAt: SystemClock wallMillis.
	file check
]

{ #category : #settling }
TesseraGroupRecovery >> evidenceOfVoters [
	"What stands for what the deployment had said of the voters that I read (TesseraLineages digestOfRows:)."
	^ TesseraLineages digestOfRows: self rows
]

{ #category : #private }
TesseraGroupRecovery >> refuse: aString [
	^ TesseraStoreRefused new signal: aString
]

{ #category : #initialization }
TesseraGroupRecovery >> setGroup: aGroup standing: aStructure disk: aDisk [
	group := aGroup.
	standing := aStructure.
	disk := aDisk
]
