"I find out for an operator how much more than its backup a group of the new lineage can begin with (TESSERA §6.4.3, step 5; §6.4.4; TM9's slice 9g5): from the backup's file and the directories of the old voters that were kept, all of them in this process's data directory, and from what the identity authority says stands (TesseraAuthority standingOfLineages). I read the voters that the authority's record says are kept, and none else (TesseraKeptDirectory voterRecordedAs:), have TesseraReconciliation bring the state as far as they show it committed, and write that state into a file, from which the group's machines begin in the backup's place. The authority hears of it after that (TesseraRestorer recover:from:reading:like:), so that it never names a state that nobody has.

I conclude nothing where something is left open that the operator can settle: a lease of the old lineage that may be in force, a voter of which nobody said what became of it, one that is recorded as kept and cannot be read as it was recorded, or whose directory I was not given. Evidence that contradicts itself is signalled by whoever finds it (TesseraEvidenceConflict)."
Class {
	#name : #TesseraGroupRecovery,
	#superclass : #IdentityObject,
	#instVars : [ 'group', 'standing', 'disk', 'backup', 'old', 'voters', 'reconciliation', 'path', 'isAgain' ],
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

{ #category : #recovering }
TesseraGroupRecovery >> from: aFileName reading: someDirectories homes: someConfigurations [
	"aFileName is the file of what the group begins from as things stand, or the one before that, where the file that I wrote then was lost: the same voters bring back the same bytes. someDirectories are { the old machine's name -> its node's directory } of each voter that is kept; someConfigurations are the homes', in the present lineage. write puts what I bring back into a file."
	self checkWait.
	backup := (TesseraBackupFile on: disk at: aFileName) backup.
	isAgain := backup description digest ~= self origin.
	old := self oldGroup.
	voters := self votersIn: someDirectories.
	reconciliation := TesseraReconciliation
		of: backup
		verdicts: (TesseraVerdicts of: voters mechanism: 3 beganAt: self beganAt)
		lineage: old first
		group: old last
		configurations: someConfigurations.
	(isAgain and: [ self recovered description digest ~= self origin ]) ifTrue: [
		^ self refuse: 'group ' , group printString , ' begins neither from what ' , aFileName , ' holds nor from what these voters show beyond it, but from ' , (TesseraTce hexOf: self origin) ].
]

{ #category : #accessing }
TesseraGroupRecovery >> isNews [
	"Whether the authority is to hear of what I brought back."
	^ self goesFurther and: [ isAgain not ]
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

{ #category : #settling }
TesseraGroupRecovery >> ordersFor: aHome [
	"The orders by which aHome commits what the old voters show about the sessions of their lineage (TesseraHome carryOut:; TesseraReconciliation reportOn:issuedIn:from:through:evidence:since:), in bytes: a report cut into parts that each fit a frame and stand by themselves. The completions that the home lacks come first, since only with them the tables are complete."
	| whole parts |
	whole := reconciliation
		reportOn: aHome
		issuedIn: old first
		from: self firstSession
		through: self lastSession
		evidence: self evidence
		since: ((self goesFurther and: [ isAgain not ]) ifTrue: [ backup ] ifFalse: [ nil ]).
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
		ifFalse: [ stream nextPutAll: 'the old voters show nothing beyond the file given, which goes through entry '; print: through; nextPutAll: ': group '; print: group; nextPutAll: ' begins from it' ].
	stream cr.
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
		stream cr ].
	^ stream contents
]

{ #category : #private }
TesseraGroupRecovery >> checkWait [
	(standing at: 8) > 0 ifTrue: [ ^ self refuse: 'a lease of a fenced lineage may last another ' , ((standing at: 8) + 999999 // 1000000) printString , ' s, and its voters may still commit until then' ]
]

{ #category : #private }
TesseraGroupRecovery >> groupsOf: aLineage [
	"{ number. machines. the digest of what it began from, or nil } of each group of aLineage."
	^ (self rowOf: aLineage) at: 6
]

{ #category : #private }
TesseraGroupRecovery >> rowOf: aLineage [
	^ (standing at: 3) detect: [ :each | each first = aLineage ]
]

{ #category : #private }
TesseraGroupRecovery >> origin [
	"The digest of what my group begins from as things stand."
	| its |
	its := (self groupsOf: standing first) detect: [ :each | each first = group ] ifNone: [ ^ self refuse: 'lineage ' , standing first printString , ' has no group ' , group printString ].
	^ (its at: 3) ifNil: [ self refuse: 'group ' , group printString , ' begins from no backup' ]
]

{ #category : #private }
TesseraGroupRecovery >> fencedLast [
	"What the authority says of the lineage that ended last: { its number. what is kept of its voters. where the log of each of its groups began }."
	(standing at: 10) isEmpty ifTrue: [ ^ self refuse: 'no lineage is fenced' ].
	^ (standing at: 10) last
]

{ #category : #private }
TesseraGroupRecovery >> oldGroup [
	"{ lineage. group } whose voters go on where the backup ends: the group that it was made of, or where that is of an earlier lineage, the one of the lineage that ended last that began from it."
	| last its |
	last := self fencedLast first.
	backup description lineage = last ifTrue: [ ^ { last. backup description group } ].
	its := (self groupsOf: last) detect: [ :each | (each at: 3) = backup description digest ] ifNone: [
		^ self refuse: 'the backup is of lineage ' , backup description lineage printString , ', and no group of lineage ' , last printString , ', which ended last, began from it' ].
	^ { last. its first }
]

{ #category : #private }
TesseraGroupRecovery >> rows [
	"What the deployment said of each voter of the old group (TesseraLineages keptOf:), in the order of their numbers."
	^ ((self fencedLast at: 2) select: [ :each | each first = old last ]) asArray
]

{ #category : #private }
TesseraGroupRecovery >> machineAt: aNumber [
	^ ((self rows at: aNumber) at: 2) utf8Decoded
]

{ #category : #private }
TesseraGroupRecovery >> beganAt [
	"The index after which the old group's log began: 0, or where what it began from ended."
	^ ((self fencedLast at: 3) detect: [ :each | each first = old last ]) last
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
	kind isNil ifTrue: [ ^ self refuse: 'nobody said yet what became of ' , name , ' (keep:of:lineage:in:copied: or lost:of:lineage:)' ].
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
	"Put the state that I brought back into a file, where it goes beyond the one that I was given: whole, and read again before I say so. Its name is new then."
	| file |
	self goesFurther ifFalse: [ ^ self ].
	path := TesseraBackupFile nameOf: 'g' , group printString , '.l' , standing first printString , '.recovered.' through: self recovered description position first.
	file := TesseraBackupFile on: disk at: path.
	file write: self recovered word: #[] credential: #[] madeAt: SystemClock wallMillis.
	file check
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
