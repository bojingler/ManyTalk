"What a new group can begin with beyond its backup (TesseraGroupRecovery; TESSERA §6.4.3, step 5; §6.4.4; TM9's slice 9g5): TesseraRestoredStoreTest's group and authority, a backup made before the last two requests, and the directories of three old voters on the operator's disk, which hold more."
Class {
	#name : #TesseraOldVotersTest,
	#superclass : #TesseraRestoredStoreTest,
	#instVars : [ 'stores', 'keys' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraOldVotersTest >> goOn [
	"Two more requests are committed: each old voter has the log on its own storage, on which the authority gave it a lease, and shows committed what it has. Voter 1 stopped one entry earlier than the others."
	self stock: 1 at: 1 token: 'x'.
	self stock: 2 at: 2 token: 'y'.
	stores := (1 to: 3) collect: [ :i | self oldVoter: i through: (i = 1 ifTrue: [ self last - 1 ] ifFalse: [ self last ]) ].
	1 to: 3 do: [ :i | self tell: #requestLease:at: with: { { self machine: i. 1. self request: i. (stores at: i) storageId }. 1000000 } ].
	self tell: #commitGrants:at: with: { self tell: #proposeGrantsAt: with: { 1000000 }. 1000000 }
]

{ #category : #running }
TesseraOldVotersTest >> setUp [
	super setUp.
	self tell: #advanceTo: with: { 36000000000 }
]

{ #category : #fixtures }
TesseraOldVotersTest >> machine: aNumber [
	^ ('node-' , aNumber printString) utf8Encoded
]

{ #category : #fixtures }
TesseraOldVotersTest >> request: aNumber [
	^ ByteArray withAll: (Array new: 16 withAll: aNumber)
]

{ #category : #fixtures }
TesseraOldVotersTest >> oldVoter: aNumber through: anIndex [
	"A voter of group 1 with the log through anIndex, eligible and committed, in the directory of its node."
	| store entries last |
	store := TesseraFileStore node: aNumber disk: disk prefix: 'node-' , aNumber printString , '/raft' segmentBytes: 8388608 quota: 10000000.
	store homes: #(1 2).
	store attach: 1.
	entries := ((log request: #entriesFrom: with: 1) observation value) copyFrom: 1 to: anIndex.
	entries do: [ :each | store append: each acceptedIn: each term by: 1 ].
	last := entries last.
	store setTerm: last term vote: aNumber by: 1.
	store recordEligibility: { last index. last term. last term. aNumber } committed: last index by: 1.
	^ store
]

{ #category : #fixtures }
TesseraOldVotersTest >> directory: aNumber [
	^ TesseraKeptDirectory on: disk at: 'node-' , aNumber printString , '/raft' node: aNumber
]

{ #category : #fixtures }
TesseraOldVotersTest >> keep: someNumbers [
	"The deployment says of the three old voters that these are kept, and the others not."
	1 to: 3 do: [ :i | | isKept |
		isKept := someNumbers includes: i.
		self tell: #keep:of:in:as:digest:caller:key: with: {
			self machine: i. 1. 1. isKept ifTrue: [ 1 ] ifFalse: [ 0 ]. isKept ifTrue: [ (self directory: i) digest ] ifFalse: [ nil ]. 'operator' utf8Encoded. self newKey } ]
]

{ #category : #fixtures }
TesseraOldVotersTest >> newKey [
	keys := (keys ifNil: [ 0 ]) + 1.
	^ self request: 100 + keys
]

{ #category : #fixtures }
TesseraOldVotersTest >> read: someNumbers [
	^ self read: someNumbers from: 'backups/mine'
]

{ #category : #fixtures }
TesseraOldVotersTest >> read: someNumbers from: aPath [
	"The recovery of group 2 by those of its old voters, as TesseraRestorer has it done."
	| recovery |
	recovery := TesseraGroupRecovery of: 2 standing: (self tell: #standingOfLineages with: #()) disk: disk.
	recovery
		from: aPath
		reading: (someNumbers collect: [ :i | ('node-' , i printString) -> ('node-' , i printString) ])
		homes: (self configurationsFrom: self facts);
		write.
	^ recovery
]

{ #category : #fixtures }
TesseraOldVotersTest >> order: aRecovery [
	^ self tell: #recoverGroup:in:from:caller:key: with: { 2. 2. aRecovery recovered description bytes. 'operator' utf8Encoded. self newKey }
]

{ #category : #fixtures }
TesseraOldVotersTest >> lineOf: aText [
	^ aText collect: [ :each | each isSeparator ifTrue: [ Character space ] ifFalse: [ each ] ]
]

{ #category : #tests }
TesseraOldVotersTest >> testANewMachineBeginsWithWhatAnOldVoterShows [
	"One of three is left. Its log goes two requests beyond the backup, and it knew them committed: the state after them is written, the authority names it, and a machine of the new group begins with it, and no longer with the backup."
	| recovery store |
	self keep: #(2).
	recovery := self read: #(2).
	self assert: recovery goesFurther.
	self assert: recovery recovered description position first equals: self last.
	self assert: recovery gain equals: self last - made description position first.
	self assert: recovery path equals: 'g2.l2.recovered.' , (TesseraBackupFile nameOf: '' through: self last).
	self assert: (self order: recovery) equals: recovery recovered description digest.
	store := self storeOnDisk.
	self assert: ((self refusalOf: [ self begin: store from: 'backups/mine' ]) beginsWith: 'the file backups/mine is the backup').
	self assert: (self begin: store from: recovery path).
	self assert: { store base. store lastIndex } equals: { self last. self last }.
	#(1 2) do: [ :home | self assertStateOf: home in: store ].
	self assert: (self lineOf: recovery account) equals: 'group 2 begins from ' , recovery path , ', the state after entry ' , self last printString , ' of lineage 1, ' , recovery gain printString , ' entries beyond the backup. Take that file to each of its machines (beginningFrom:)   node-1: not kept   node-2: its log from entry 1 to ' , self last printString , '   node-3: not kept '
]

{ #category : #tests }
TesseraOldVotersTest >> testAVoterFoundLaterTakesTheStateFurther [
	"Voter 1 stopped one request earlier than voter 2, which is found only afterwards: what the first run wrote is what the second goes on from. A third brings nothing more, and nothing is written."
	| first second third size |
	self keep: #(1).
	first := self read: #(1).
	self assert: first recovered description position first equals: self last - 1.
	self order: first.
	disk delete: first path.
	self assert: first isNews.
	self deny: (self read: #(1)) isNews.
	self assert: ((TesseraBackupFile on: disk at: first path) backup description digest) equals: first recovered description digest.
	self keep: #(1 2).
	self assert: ((self refusalOf: [ self read: #(1 2) ]) beginsWith: 'group 2 begins neither from what backups/mine holds nor from what these voters show beyond it, but from ').
	second := self read: #(1 2) from: first path.
	self assert: second gain equals: 1.
	self order: second.
	self keep: #(1 2 3).
	size := (disk list: '') size.
	third := self read: #(1 2 3) from: second path.
	self deny: third goesFurther.
	self assert: third path isNil.
	self assert: (third account beginsWith: 'the old voters show nothing beyond the file given, which goes through entry ' , self last printString , ': group 2 begins from it').
	self assert: (disk list: '') size equals: size.
	self assert: (self begin: self storeOnDisk from: second path)
]

{ #category : #tests }
TesseraOldVotersTest >> testWhatIsOrderedOfTheHomes [
	"Where the group began with what the voters show, the report lacks nothing: runs and tables alone. Where it began with the backup and they were read later, what they show beyond it is told first. The sessions are those that lineage 1 issued. With one voter alone nothing is shown never to have run."
	| recovery reports var orders runs |
	reports := [ :some | some collect: [ :each | (TesseraTce decode: each) last ] ].
	self keep: #(2 3).
	recovery := self read: #(2 3).
	orders := reports value: (recovery ordersFor: 1).
	self assert: orders size equals: 2.
	self assert: (orders collect: [ :each | { each first. (each at: 5) size. (each at: 2) isEmpty } ]) asArray equals: { { 1. 1. true }. { 1. 0. false } }.
	runs := orders last at: 2.
	self assert: { runs first first. runs last last } equals: { 1. (((self tell: #standingOfLineages with: #()) at: 3) first) at: 3 }.
	self assert: (orders last at: 6) notEmpty.
	self assert: (orders collect: [ :each | each at: 4 ]) asSet size equals: 1.
	self order: recovery.
	orders := reports value: ((self read: #(2 3)) ordersFor: 1).
	self assert: orders size equals: 1.
	orders := reports value: ((self read: #(2 3) from: recovery path) ordersFor: 1).
	self assert: orders size equals: 1.
	self assert: orders first last notEmpty.
	self keep: #(2).
	orders := reports value: ((self read: #(2) from: recovery path) ordersFor: 1).
	self assert: (orders first at: 2) isEmpty
]

{ #category : #tests }
TesseraOldVotersTest >> testWhatTheReportIsAskedAbout [
	"The sessions that the old lineage issued, those above the fence of the lineage before it; and what stands for all that was read, which is another for another directory. Each kind of finding comes in an order of its own, the completions first."
	| standing var recovery stub ask first |
	standing := [ :kept | {
		3. nil. { { 1. 1. 9. true. true. { { 1. #(). nil } } }. { 2. 2. 77. true. true. { { 2. #(). nil } } }. { 3. 3. nil. false. true. { { 3. #(). made description digest } } } }.
		#(). 0. #(). #(). 0. false.
		{ { 2. { { 2. 'node-1' utf8Encoded. nil. 1. kept } }. { { 2. 0 } } } } } ].
	stub := TesseraStatedReport report: { 2. { { 10. 77 } }. { #[1]. #[2] }. #[7]. { #[3] }. { { 11. #[4] } } } recovered: made.
	ask := [ :kept |
		recovery := TesseraGroupRecovery of: 3 standing: (standing value: kept) disk: disk.
		recovery instVarNamed: 'backup' put: made; instVarNamed: 'old' put: { 2. 2 }; instVarNamed: 'isAgain' put: false; instVarNamed: 'reconciliation' put: stub.
		(recovery ordersFor: 5) collect: [ :each | ((TesseraTce decode: each) last copyFrom: 2 to: 6) collect: [ :field | field size ] ] ].
	self assert: (ask value: #[1]) asArray equals: { { 0. 0. 1. 1. 0 }. { 1. 0. 1. 0. 1 }. { 0. 2. 1. 0. 0 } }.
	first := stub asked.
	self assert: (first copyFrom: 1 to: 4) equals: { 5. 2. 10. 77 }.
	self assert: first last isNil.
	ask value: #[2].
	self assert: (stub asked at: 5) ~= (first at: 5)
]

{ #category : #tests }
TesseraOldVotersTest >> testALongReportIsCut [
	| recovery parts |
	recovery := TesseraGroupRecovery of: 2 standing: #() disk: disk.
	self assert: (recovery cut: #()) isEmpty.
	parts := recovery cut: ((1 to: 5) collect: [ :i | ByteArray new: 1500000 ]).
	self assert: (parts collect: [ :each | each size ]) asArray equals: { 2. 2. 1 }.
	self assert: (recovery cut: { ByteArray new: 5000000. #[1] }) size equals: 2
]

{ #category : #tests }
TesseraOldVotersTest >> testWhatTheOperatorHasToSettleFirst [
	"Nothing is written and nothing concluded: a lease that may be in force; a voter of which nobody said anything; one that is kept and was not given, or given and not kept, or of another group; one that is not as it was recorded; none kept at all; a file that is no backup of the group; a path into a directory."
	| var standing refusal files |
	files := (disk list: '') size.
	refusal := [ :numbers | self refusalOf: [ self read: numbers ] ].
	self assert: (refusal value: #(1)) equals: 'nobody said yet what became of node-1 (keep:of:lineage:in:copied: or lost:of:lineage:)'.
	self keep: #(1 2).
	self assert: (refusal value: #(1)) equals: 'node-2 is recorded as kept, and its directory was not given'.
	self assert: (refusal value: #(1 2 3)) equals: 'node-3 is recorded as not kept, and nothing of it is read'.
	self assert: (refusal value: #(1 2 7)) equals: 'node-7 is no voter of group 1 of lineage 1'.
	(stores at: 2) setTerm: 99 vote: 2 by: 1.
	self assert: (refusal value: #(1 2)) equals: 'node-2 is recorded as kept, and node-2 is not what was recorded (changed): bring that back, or record it as lost'.
	self keep: #().
	self assert: (refusal value: #()) equals: 'none of the old voters is kept: the backup is all there is'.
	self keep: #(1).
	self write: self backup at: 'backups/other'.
	self assert: ((self refusalOf: [ self read: #(1) from: 'backups/other' ]) beginsWith: 'group 2 begins neither from what backups/other holds nor').
	self assert: (self refusalOf: [ TesseraGroupRecovery pathIn: 'a/b' lineage: 1 ]) equals: 'a node''s directory is named by one name, directly under this process''s data directory'.
	standing := self tell: #standingOfLineages with: #().
	standing := (standing copyFrom: 1 to: 7) asArray , { 2000001 } , (standing copyFrom: 9 to: standing size) asArray.
	self assert: (self refusalOf: [ (TesseraGroupRecovery of: 2 standing: standing disk: disk) from: 'backups/mine' reading: #() homes: #() ]) equals: 'a lease of a fenced lineage may last another 3 s, and its voters may still commit until then'.
	self assert: (disk list: '') size equals: files.
	self assert: (self read: #(1)) goesFurther
]

{ #category : #tests }
TesseraOldVotersTest >> testEntriesThatNobodyHoldsAreSaid [
	"The voters recorded a commit through the entry after the backup. A checkpoint of home 1 goes one further, and what home 2 did there stands in no log that was read: the state stays where all is at hand, and the operator is told."
	| recovery through entries voter account |
	through := made description position first + 1.
	entries := ((log request: #entriesFrom: with: 1) observation value) copyFrom: 1 to: through.
	voter := [ :node | TesseraRetainedVoter
		node: node base: 0 term: 0 entries: entries accepted: (entries collect: [ :each | each term ])
		eligibility: nil committed: through copies: { self checkpointOf: 1 } restoring: false ].
	self keep: #().
	recovery := TesseraGroupRecovery of: 2 standing: (self tell: #standingOfLineages with: #()) disk: disk.
	recovery instVarNamed: 'backup' put: made.
	recovery instVarNamed: 'old' put: { 1. 1 }.
	recovery instVarNamed: 'voters' put: { voter value: 1. voter value: 2. voter value: 3 }.
	recovery instVarNamed: 'path' put: 'a file'.
	recovery instVarNamed: 'reconciliation' put: (TesseraReconciliation
		of: made
		verdicts: (TesseraVerdicts of: { voter value: 1. voter value: 2. voter value: 3 } mechanism: 3)
		lineage: 1
		group: 1
		configurations: (self configurationsFrom: self facts)).
	account := self lineOf: recovery account.
	self assert: (account includesSubstring: 'the state after entry ' , through printString) description: account.
	self assert: (account includesSubstring: 'ENTRIES THROUGH ' , self last printString , ' ARE SHOWN COMMITTED, AND THOSE AFTER ' , through printString , ' STAND IN NO LOG THAT WAS READ') description: account
]

{ #category : #tests }
TesseraOldVotersTest >> testTheOldGroupOfASecondRestoration [
	"Lineage 2 was given up before it made a backup of its own: lineage 3 begins from what lineage 2 began from, and the voters to read are those of lineage 2, whose logs begin where that ends. With a backup that lineage 2 made they are the same. With one of lineage 1 from which none of lineage 2 began nobody can say."
	| digest other standing var recovery |
	digest := made description digest.
	other := TesseraSha384 digestOf: #[1].
	standing := [ :began | {
		3. nil. { { 1. 1. 9. true. true. { { 1. #(). nil } } }. { 2. 2. 9. false. true. { { 5. #(). other }. { 2. #(). began } } }. { 3. 3. nil. false. true. { { 3. #(). digest } } } }.
		#(). 0. #(). #(). 0. false.
		{ { 1. #(). { { 1. 0 } } }. { 2. #(). { { 5. 77 }. { 2. 41 } } } } } ].
	recovery := TesseraGroupRecovery of: 3 standing: (standing value: digest) disk: disk.
	recovery instVarNamed: 'backup' put: made.
	self assert: recovery origin equals: digest.
	self assert: recovery oldGroup equals: { 2. 2 }.
	recovery instVarNamed: 'old' put: recovery oldGroup.
	self assert: recovery beganAt equals: 41.
	recovery := TesseraGroupRecovery of: 3 standing: (standing value: other) disk: disk.
	recovery instVarNamed: 'backup' put: made.
	self assert: ((self refusalOf: [ recovery oldGroup ]) beginsWith: 'the backup is of lineage 1, and no group of lineage 2').
	recovery instVarNamed: 'backup' put: (TesseraBackup of: (self voterOn: self newStore with: copies) through: self last deployment: 'deployment-1' utf8Encoded lineage: 2 group: 2 timeline: 1 suite: 0).
	self assert: recovery oldGroup equals: { 2. 2 }.
	self assert: ((self refusalOf: [ (TesseraGroupRecovery of: 7 standing: (standing value: digest) disk: disk) origin ]) beginsWith: 'lineage 3 has no group 7').
	self assert: ((self refusalOf: [ (TesseraGroupRecovery of: 1 standing: { 1. nil. { { 1. 1. nil. true. true. { { 1. #(). nil } } } } } disk: disk) origin ]) beginsWith: 'group 1 begins from no backup')
]

{ #category : #tests }
TesseraOldVotersTest >> testAFileThatDidNotReachTheDiskIsNotNamed [
	"The authority would name a state that nobody has, and the group could begin from nothing else."
	| recovery files |
	self keep: #(1).
	files := TesseraLosingDisk over: disk path: 'recovered'.
	recovery := TesseraGroupRecovery of: 2 standing: (self tell: #standingOfLineages with: #()) disk: files.
	self assert: ((self refusalOf: [ recovery from: 'backups/mine' reading: { 'node-1' -> 'node-1' } homes: (self configurationsFrom: self facts); write ]) includesSubstring: 'is damaged')
]
