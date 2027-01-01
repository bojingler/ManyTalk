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
	stores := (1 to: 3) collect: [ :i | self oldVoter: i through: (self lastOf: i) ].
	1 to: 3 do: [ :i | self tell: #requestLease:at: with: { { self machine: i. 1. self request: i. (stores at: i) storageId }. 1000000 } ].
	self tell: #commitGrants:at: with: { self tell: #proposeGrantsAt: with: { 1000000 }. 1000000 }
]

{ #category : #running }
TesseraOldVotersTest >> sayWhatBecameOfThem [
	"Each case does (keep:)."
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
	store recordEligibility: { last index. last term. last term. aNumber } committed: (self knownThrough: last index) by: 1.
	^ store
]

{ #category : #fixtures }
TesseraOldVotersTest >> knownThrough: anIndex [
	"How far a voter whose log ends at anIndex knew it committed."
	^ anIndex
]

{ #category : #fixtures }
TesseraOldVotersTest >> lastOf: aNumber [
	"Where that voter's log ends."
	^ aNumber = 1 ifTrue: [ self last - 1 ] ifFalse: [ self last ]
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
	^ self tell: #recoverGroup:in:from:reading:as:caller:key: with: { 2. 2. aRecovery state description bytes. 1. aRecovery evidenceOfVoters. 'operator' utf8Encoded. self newKey }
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
	self order: (self read: #(1)).
	self assert: ((TesseraBackupFile on: disk at: first path) backup description digest) equals: first recovered description digest.
	self keep: #(1 2).
	disk delete: first path.
	second := self read: #(1 2).
	self assert: second gain = 1 description: 'the state that was lost is made again on the way, though a voter was found since'.
	self deny: second path = first path.
	self order: second.
	self keep: #(1 2 3).
	size := (disk list: '') size.
	third := self read: #(1 2 3) from: second path.
	self deny: third goesFurther.
	self assert: third path isNil.
	self assert: (third account beginsWith: 'the old voters read show nothing committed beyond the file given, which goes through entry ' , self last printString , ': group 2 begins from it').
	self assert: (disk list: '') size equals: size.
	self order: third.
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
		3. nil. { { 1. 1. 9. true. true. #() }. { 2. 2. 77. true. true. #() }. { 3. 3. nil. false. true. #() } }.
		#(). 0. #(). #(). 0. false.
		{ { 2. { { 2. 'node-1' utf8Encoded. nil. 1. kept } }. { { 2. 0. nil } } } }.
		{ { 3. { 2. 2. made description digest }. nil. #(). 5. #() } } } ].
	stub := TesseraStatedReport report: { 2. { { 10. 77 } }. { #[1]. #[2] }. #[7]. { #[3] }. { { 11. #[4] } } } recovered: made.
	ask := [ :kept |
		recovery := TesseraGroupRecovery of: 3 standing: (standing value: kept) disk: disk.
		recovery instVarNamed: 'backup' put: made; instVarNamed: 'old' put: { 2. 2 }; instVarNamed: 'wasLost' put: false; instVarNamed: 'reconciliation' put: stub.
		(recovery ordersFor: 5) collect: [ :each | ((TesseraTce decode: each) last copyFrom: 2 to: 6) collect: [ :field | field size ] ] ].
	self assert: (ask value: #[1]) asArray equals: { { 0. 0. 1. 1. 0 }. { 1. 0. 1. 0. 1 }. { 0. 2. 1. 0. 0 } }.
	first := stub asked.
	self assert: (first copyFrom: 1 to: 4) equals: { 5. 2. 10. 77 }.
	self assert: first last isNil.
	ask value: #[2].
	self assert: (stub asked at: 5) ~= (first at: 5).
	self assert: (recovery discardedAt: 5) isEmpty description: 'the group has all that they show'.
	recovery instVarNamed: 'reconciliation' put: (TesseraStatedReport report: nil recovered: self backup).
	self assert: recovery goesFurther.
	self assert: ((recovery discardedAt: 5) runs collect: [ :each | each asArray ]) asArray equals: { { 11. 11 }. { 20. 22 } }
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
	self assert: (refusal value: #(1)) equals: 'nobody said yet what became of node-1 (keep:of:lineage:in:as: or lost:of:lineage:)'.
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
	self assert: ((self refusalOf: [ self read: #(1) from: 'backups/other' ]) beginsWith: 'the file that is needed holds ' , (TesseraTce hexOf: made description digest)).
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
TesseraOldVotersTest >> testTheOldGroupOfALaterRestoration [
	"Lineage 4 began from a backup of lineage 3, that from lineage 1's, since lineage 2, which had begun from the same one, was given up before it made one. Group 7 is lineage 2's that has a history in common with group 9; its sessions are those between the fences of lineage 1 and of itself."
	| one three digest standing recovery |
	digest := TesseraSha384 digestOf: #[9].
	one := TesseraSha384 digestOf: #[1].
	three := TesseraSha384 digestOf: #[3].
	standing := {
		4. nil. { { 1. 1. 9. true. false. #() }. { 2. 2. 9. false. true. #() }. { 3. 3. 20. true. true. #() }. { 4. 4. nil. false. true. #() } }.
		#(). 0. #(). #(). 0. false.
		{ { 1. #(). { { 5. 0. nil }. { 4. 0. nil } } }. { 2. #(). { { 6. 77. { 1. 4. digest } }. { 7. 41. { 1. 5. one } } } }. { 3. #(). { { 8. 41. { 1. 5. one } } } } }.
		{ { 9. { 3. 8. three }. nil. #(). 60. #() }. { 10. nil. nil. #(). nil. #() } } }.
	recovery := TesseraGroupRecovery of: 9 standing: standing disk: disk.
	self assert: { recovery issuer. recovery oldGroup. recovery present } equals: { 3. 8. { 3. 8. 60. three } }.
	recovery issuedIn: 1.
	self assert: recovery oldGroup equals: 5.
	recovery issuedIn: 2.
	self assert: recovery oldGroup equals: 7.
	recovery instVarNamed: 'old' put: { 2. 7 }.
	self assert: { recovery beganAt. recovery firstSession. recovery lastSession } equals: { 41. 10. 9 }.
	self assert: (self refusalOf: [ (TesseraGroupRecovery of: 9 standing: standing disk: disk) issuedIn: 7; oldGroup ]) equals: 'lineage 7 is not fenced'.
	self assert: (self refusalOf: [ (TesseraGroupRecovery of: 8 standing: standing disk: disk) present ]) equals: 'lineage 4 has no group 8'.
	self assert: (self refusalOf: [ (TesseraGroupRecovery of: 10 standing: standing disk: disk) present ]) equals: 'group 10 begins from no backup'
]

{ #category : #fixtures }
TesseraOldVotersTest >> settleReading: someNumbers lineage: aLineageOrNil answering: aBlock [
	"What the operator is told when those voters are read and each home answers what aBlock says."
	^ self lineOf: ((TesseraToldRestorer new standing: (self tell: #standingOfLineages with: #()) homes: (self configurationsFrom: self facts) answering: aBlock; yourself)
		settle: 2 lineage: aLineageOrNil from: 'backups/mine' reading: (someNumbers collect: [ :i | ('node-' , i printString) -> ('node-' , i printString) ]) like: nil on: disk trust: nil)
]

{ #category : #tests }
TesseraOldVotersTest >> testTheOperatorIsToldWhatStaysOpen [
	"One of three is read: it shows what ran, and not of one session that nothing else did. With two of them everything is settled, but where a home holds other requests than they show."
	| var settled var words |
	self keep: #(2).
	self order: (self read: #(2)).
	settled := 0.
	words := self settleReading: #(2) lineage: nil answering: [ :home :order |
		settled := settled + ((order at: 2) at: 2) size.
		{ 1. #(). #(). #(). { { 1. 9 } }. 0 } ].
	self assert: settled equals: 0.
	self assert: (words includesSubstring: 'home 1   STILL UNKNOWN, since no old voter that was read shows which of them ran: requests of before under the sessions 1 to 9 ') description: words.
	self deny: (words includesSubstring: 'every request of before is answered') description: words.
	self keep: #(2 3).
	words := self settleReading: #(2 3) lineage: nil answering: [ :home :order | home = 1 ifTrue: [ { 1. #(). #(). #(). #(). 0 } ] ifFalse: [ { 1. { { 5. 7 }. { 9. 9 } }. #(). #(). { { 5. 7 }. { 9. 9 }. { 5000. 5001 } }. 1 } ] ].
	self assert: words equals: 'home 1   every request of before is answered as what became of it home 2   STILL UNKNOWN, since this home holds other requests under them than the old voters show: those under the sessions 5 to 7, 9   STILL UNKNOWN, and issued by another lineage than the one read now (settle:lineage:from:reading:like:): those under the sessions 5000 to 5001   requests that ended after the state that this group began from, and about which this home knows no decision: 1 (late:home:) '
]

{ #category : #tests }
TesseraOldVotersTest >> testARefusalIsNoSuccess [
	"What a home refuses is said, and one that does not answer; the next home is asked all the same."
	| var words |
	self keep: #(2 3).
	self order: (self read: #(2 3)).
	words := self settleReading: #(2 3) lineage: nil answering: [ :home :order |
		home = 1
			ifTrue: [ TesseraAuthorityRefused new signal: 'home 1 did not answer' ]
			ifFalse: [ (order at: 2) last isEmpty ifTrue: [ { 1. #(). { 'the finding fits no entry' utf8Encoded }. #(). #(). 0 } ] ifFalse: [ { 2. 'no room' utf8Encoded } ] ] ].
	self assert: words equals: 'home 1   NOT ALL OF IT WAS TAKEN: home 1 did not answer home 2   NOT ALL OF IT WAS TAKEN: no room '.
	words := self settleReading: #(2 3) lineage: nil answering: [ :home :order | { 1. #(). { 'the finding fits no entry' utf8Encoded }. #(). #(). 0 } ].
	self assert: words equals: 'home 1   NOT ALL OF IT WAS TAKEN: the finding fits no entry home 2   NOT ALL OF IT WAS TAKEN: the finding fits no entry '
]

{ #category : #fixtures }
TesseraOldVotersTest >> directories: someNumbers [
	^ someNumbers collect: [ :i | ('node-' , i printString) -> ('node-' , i printString) ]
]

{ #category : #fixtures }
TesseraOldVotersTest >> toldAnswering: aBlock [
	"The operator's side, told what stands now."
	^ TesseraToldRestorer new standing: (self tell: #standingOfLineages with: #()) homes: (self configurationsFrom: self facts) answering: aBlock; yourself
]

{ #category : #fixtures }
TesseraOldVotersTest >> giveUpLineageTwo [
	"Lineage 2 ends before anything was recovered for it, and lineage 3 is to begin from the same backup, on node-5."
	self tell: #reserveLineageFor:groups:caller:key: with: { 2. { { 3. { 'node-5' utf8Encoded }. made description digest } }. 'operator' utf8Encoded. self newKey }.
	self tell: #fenceLineage:caller:key: with: { 2. 'operator' utf8Encoded. self newKey }.
	self tell: #ensureGenesisHomes: with: { 2 }.
	self tell: #advanceTo: with: { 72000000000 }
]

{ #category : #tests }
TesseraOldVotersTest >> testAVoterKeptAfterTheRecoveryIsReadToo [
	"Voter 1 is kept and its state recovered; then voter 2 is found, which goes one request further. No machine begins until it was read as well. A machine that has begun ends all that: a voter found then holds up nobody."
	| first second why |
	why := [ ((self tell: #standingOfLineages with: #()) at: 11) first at: 3 ].
	self keep: #(1).
	first := self read: #(1).
	self order: first.
	self assert: why value isNil.
	self keep: #(1 2).
	self assert: why value utf8Decoded equals: 'what the old voters of lineage 1 hold beyond the backup was not brought back yet, and a machine that begins now would shut it out'.
	self assert: (self refusalOf: [ self begin: self storeOnDisk from: first path ]) equals: why value utf8Decoded.
	second := self read: #(1 2) from: first path.
	self assert: second gain equals: 1.
	self order: second.
	self assert: why value isNil.
	self keep: #(1 2 3).
	self order: (self read: #(1 2 3) from: second path).
	self assert: why value isNil description: 'looked at, though it shows no more'.
	self assert: (self begin: self storeOnDisk from: second path).
	self keep: #(1 2).
	self keep: #(1 2 3).
	self assert: (((self tell: #standingOfLineages with: #()) at: 11) first at: 4) first asArray equals: { 1. false }.
	self assert: why value isNil
]

{ #category : #tests }
TesseraOldVotersTest >> testTheVotersOfTheLineageBeforeTheLastAreAskedFor [
	"All three voters of lineage 1 are kept. Before anything was recovered lineage 2 is given up, whose one machine never began, so that nobody need say anything of it. The machine of lineage 3 waits for what the voters of lineage 1 show, and the operator's step finds them without being told which they are."
	| restorer words step |
	self keep: #(1 2 3).
	self giveUpLineageTwo.
	restorer := self toldAnswering: nil.
	self assert: (((self tell: #standingOfLineages with: #()) at: 11) first at: 3) utf8Decoded equals: 'what the old voters of lineage 1 hold beyond the backup was not brought back yet, and a machine that begins now would shut it out'.
	words := self lineOf: (restorer recover: 3 lineage: nil from: 'backups/mine' reading: (self directories: #(1 2 3)) like: nil on: disk trust: nil).
	self assert: (words beginsWith: 'group 3 begins from g3.l3.recovered.') description: words.
	step := restorer steps last.
	self assert: { step first. step last first. step last at: 2. step last at: 4 } equals: { #recover. 3. 3. 1 }.
	self tell: #recoverGroup:in:from:reading:as:caller:key: with: { 3. 3. step last at: 3. 1. step last at: 5. 'operator' utf8Encoded. self newKey }.
	self assert: (((self tell: #standingOfLineages with: #()) at: 11) first at: 3) isNil
]

{ #category : #tests }
TesseraOldVotersTest >> testAGroupGoesOnFromOneOfTwoLineages [
	"Lineage 2 had begun, from the backup, when a voter of lineage 1 was found. Both are kept, and lineage 3 can go on from one of them. The operator has to say from which; what is taken shuts out the other, of which nobody need say anything more."
	| var restorer kept why |
	kept := [ (((self tell: #standingOfLineages with: #()) at: 11) first at: 4) asArray collect: [ :each | each asArray ] ].
	why := [ ((self tell: #standingOfLineages with: #()) at: 11) first at: 3 ].
	self keep: #().
	self begin: self storeOnDisk from: 'backups/mine'.
	self keep: #(1).
	self giveUpLineageTwo.
	self assert: (why value utf8Decoded beginsWith: 'nobody said yet what became of node-4 of lineage 2:').
	self tell: #keep:of:in:as:digest:caller:key: with: { 'node-4' utf8Encoded. 2. 2. 2. TesseraSha384 digestOf: #[4]. 'operator' utf8Encoded. self newKey }.
	self assert: kept value equals: { { 1. false }. { 2. false } }.
	restorer := self toldAnswering: nil.
	self assert: ((self refusalOf: [ restorer recover: 3 lineage: nil from: 'backups/mine' reading: (self directories: #(1)) like: nil on: disk trust: nil ])
		beginsWith: 'voters of the lineages 1, 2 are kept, and the group can go on from one of them alone: name it').
	restorer recover: 3 lineage: 1 from: 'backups/mine' reading: (self directories: #(1)) like: nil on: disk trust: nil.
	self tell: #recoverGroup:in:from:reading:as:caller:key: with: { 3. 3. restorer steps last last at: 3. 1. restorer steps last last at: 5. 'operator' utf8Encoded. self newKey }.
	self assert: kept value equals: { { 1. true } }.
	self assert: why value isNil.
	self keep: #().
	restorer := self toldAnswering: nil.
	self assert: ((self refusalOf: [ restorer recover: 3 lineage: nil from: 'backups/mine' reading: #() like: nil on: disk trust: nil ]) beginsWith: 'no old voter that group 3 could go on from is kept')
]

{ #category : #fixtures }
TesseraOldVotersTest >> carry: aDirectory under: aName [
	"aDirectory, with all that is in it, into the directory aName, as an operator puts a node's data beside others."
	(disk list: aDirectory) do: [ :each | | path |
		path := aDirectory , '/' , each key.
		each value ifTrue: [ self carry: path under: aName ] ifFalse: [ disk replace: aName , '/' , path bytes: (disk read: path from: 0 count: (disk sizeOf: path)) ] ]
]

{ #category : #fixtures }
TesseraOldVotersTest >> serveLineageTwoFrom: aPath [
	"node-4 begins from that file, and lineage 2 is in service: what it answers from now on is committed work."
	| store |
	store := self storeOnDisk.
	self assert: (self begin: store from: aPath).
	self tell: #showStorage:of:in: with: { store storageId. 'node-4' utf8Encoded. 2 }.
	self tell: #declareBaselineOf:accepting:caller:key: with: { 2. #(). 'operator' utf8Encoded. self newKey }.
	^ store
]

{ #category : #tests }
TesseraOldVotersTest >> testNoLineageIsShutOutUnspokenOf [
	"Lineage 2 served from the backup. A disk of lineage 1 was found meanwhile and kept. Lineage 2 is lost, and lineage 3 is to begin from the same backup. Neither the operator's step nor the authority takes anything of lineage 1 before somebody has said what became of node-4 of lineage 2, whose work that would shut out."
	| restorer var why |
	self keep: #().
	self serveLineageTwoFrom: 'backups/mine'.
	self keep: #(1).
	self giveUpLineageTwo.
	restorer := self toldAnswering: nil.
	why := self refusalOf: [ restorer recover: 3 lineage: 1 from: 'backups/mine' reading: (self directories: #(1)) like: nil on: disk trust: nil ].
	self assert: (why beginsWith: 'nobody said yet what became of node-4 of lineage 2 (keep:of:lineage:in:as: or lost:of:lineage:)') description: why.
	self assert: restorer steps isEmpty.
	why := self refusalOf: [ self tell: #recoverGroup:in:from:reading:as:caller:key: with: { 3. 3. made description bytes. 1. TesseraLineages digestOfRows: ((((self tell: #standingOfLineages with: #()) at: 10) first) at: 2). 'operator' utf8Encoded. self newKey } ].
	self assert: (why beginsWith: 'nobody said yet what became of node-4 of lineage 2: what is taken now may shut it out') description: why
]

{ #category : #tests }
TesseraOldVotersTest >> testWhatTheOtherLineageShowsIsListedLater [
	"Lineage 1 is gone on from, further than where lineage 2 began. What node-4 of lineage 2 holds is of another history now: the two part at the backup, whose file is the one that is needed, and what node-4 shows beyond it is all missing here. Another file is refused with the digest of the right one."
	| restorer path store kept recovery why |
	self keep: #().
	store := self serveLineageTwoFrom: 'backups/mine'.
	self keep: #(1).
	self giveUpLineageTwo.
	kept := TesseraKeptDirectory on: disk at: (TesseraNodeMain storePathIn: 2) node: 1.
	self assert: (kept voterOn: store storageId) isRead.
	self tell: #keep:of:in:as:digest:caller:key: with: { 'node-4' utf8Encoded. 2. 2. 1. kept digest. 'operator' utf8Encoded. self newKey }.
	restorer := self toldAnswering: nil.
	restorer recover: 3 lineage: 1 from: 'backups/mine' reading: (self directories: #(1)) like: nil on: disk trust: nil.
	self tell: #recoverGroup:in:from:reading:as:caller:key: with: { 3. 3. restorer steps last last at: 3. 1. restorer steps last last at: 5. 'operator' utf8Encoded. self newKey }.
	path := ((disk list: '') detect: [ :each | each key beginsWith: 'g3.l3.recovered.' ]) key.
	self carry: (TesseraNodeMain storePathIn: 2) under: 'node-4'.
	recovery := [ :file | (TesseraGroupRecovery of: 3 standing: (self tell: #standingOfLineages with: #()) disk: disk) issuedIn: 2; from: file reading: { 'node-4' -> 'node-4' } homes: (self configurationsFrom: self facts); yourself ].
	why := self refusalOf: [ recovery value: path ].
	self assert: (why beginsWith: 'the file that is needed holds ' , (TesseraTce hexOf: made description digest) , ', the state of lineage 1 after entry ' , made description position first printString) description: why.
	self deny: (recovery value: 'backups/mine') goesFurther description: 'node-4 took it over and committed nothing'
]

{ #category : #tests }
TesseraOldVotersTest >> testALineageThatBeganFromALostStateIsReadFromTheBackup [
	"Lineage 2 began from what voter 2 showed and served. That file is gone since, and so are lineage 1's disks; the registered backup is there, and lineage 3 is reserved with it. node-4's checkpoints hold everything, so that the group goes on from them."
	| recovery store kept words restorer |
	self keep: #(2).
	recovery := self read: #(2).
	self order: recovery.
	store := self serveLineageTwoFrom: recovery path.
	self keep: #().
	disk delete: recovery path.
	self giveUpLineageTwo.
	kept := TesseraKeptDirectory on: disk at: (TesseraNodeMain storePathIn: 2) node: 1.
	self tell: #keep:of:in:as:digest:caller:key: with: { 'node-4' utf8Encoded. 2. 2. 1. kept digest. 'operator' utf8Encoded. self newKey }.
	self carry: (TesseraNodeMain storePathIn: 2) under: 'node-4'.
	restorer := self toldAnswering: nil.
	words := self lineOf: (restorer recover: 3 lineage: nil from: 'backups/mine' reading: { 'node-4' -> 'node-4' } like: nil on: disk trust: nil).
	self assert: (words beginsWith: 'group 3 begins from g3.l3.recovered.') description: words.
	self assert: (words includesSubstring: 'the state after entry ' , self last printString , ' of lineage 2') description: words
]

{ #category : #tests }
TesseraOldVotersTest >> testALostStateThatTheVotersDoNotReachIsNotMadeAgain [
	"Group 2 begins from what voter 2 showed. That file is lost, and voter 2's disk with it; voter 1 stopped one request earlier. What it leads to is another state, and it is not taken for the one that was lost: nothing is written, and the refusal says which file is needed."
	| first files why |
	self keep: #(2).
	first := self read: #(2).
	self order: first.
	disk delete: first path.
	self keep: #(1).
	files := (disk list: '') size.
	why := self refusalOf: [ self read: #(1) ].
	self assert: (why beginsWith: 'the file that is needed holds ' , (TesseraTce hexOf: first recovered description digest) , ', the state of lineage 1 after entry ' , self last printString) description: why.
	self assert: (why endsWith: 'these voters do not lead from there to it') description: why.
	self assert: (disk list: '') size equals: files
]

{ #category : #tests }
TesseraOldVotersTest >> testWhatIsOpenIsTheHomesWord [
	"Settled with two voters; then one of the copies is lost, and settle: is run again. The home holds what it was told before, and the operator reads that."
	| words |
	self keep: #(2 3).
	self order: (self read: #(2 3)).
	self keep: #(2).
	words := self settleReading: #(2) lineage: nil answering: [ :home :order | { 1. #(). #(). #(). #(). 0 } ].
	self assert: (words beginsWith: 'home 1   every request of before is answered as what became of it') description: words
]

{ #category : #fixtures }
TesseraOldVotersTest >> toldToAsk: someHomes answering: aBlock [
	"toldAnswering: where the authority tells that those homes of group 2 may not know everything of lineage 1 (TesseraLineages homesOpenIn:), which it does once lineage 2 serves."
	| told restorer |
	told := self tell: #standingOfLineages with: #().
	self assert: ((told at: 17) first at: 2) isEmpty description: 'nobody is asked while a restoration is under way'.
	restorer := TesseraToldRestorer new.
	restorer
		standing: ((1 to: told size) collect: [ :i | i = 17 ifTrue: [ { { 1. someHomes collect: [ :each | { 2. each } ]. nil. 0 } } ] ifFalse: [ told at: i ] ]) asArray
		homes: #()
		answering: aBlock.
	^ restorer
]

{ #category : #tests }
TesseraOldVotersTest >> testTheHomesAreAskedBeforeABodyIsGivenUp [
	"The tool asks the homes that may not know everything, so that the authority hears what each says, and leaves it to the authority to judge. A home that does not answer, or refuses, holds the step up. What the step leaves is said."
	| asked var restorer var why |
	self keep: #(2).
	asked := OrderedCollection new.
	restorer := self toldToAsk: #(1 2) answering: [ :home :order | self assert: order first equals: 0. asked add: home. { 1. #(). #(). #(). { { 2. 2 } }. 0. 0. 30 } ].
	self assert: (restorer giveUpBodyOf: 1) equals: 'the body of lineage 1 is given up'.
	self assert: asked asArray equals: { 1. 2 }.
	self assert: restorer steps asArray equals: { { #surrender. { 1. false } } }.
	restorer := self toldToAsk: #(1 2) answering: [ :home :order | home = 1 ifTrue: [ { 1. #(). #(). #(). #(). 0. 0. 30 } ] ifFalse: [ { 2. 'the storage is full' utf8Encoded } ] ].
	self assert: (self refusalOf: [ restorer giveUpBodyOf: 1 ]) equals: 'the storage is full'.
	self assert: restorer steps isEmpty.
	restorer left: { 1. { 1. 2 }. { 5 }. { { #[10 11]. 'node-9' utf8Encoded. 2. 3. 17 } }. 3 }.
	why := restorer giveUpUnaskedTheBodyOf: 1.
	self assert: why equals: 'the body of lineage 1 is given up; not every home had said that it knows what became of the requests of lineage 1 (missing: 1, 2), and what is unknown there stays so for good; a later lineage began without the homes 5, and what they had cannot be brought back from there any more; what became of the requests of lineage 1 is not known to be in 3 of the backups that may still be restored, and a group that began from one of them could not find it out any more: 0a0b (by node-9, group 3 of lineage 2, through entry 17) and 2 more'.
	self assert: restorer steps asArray equals: { { #surrender. { 1. true } } }.
	self keep: #().
	restorer := self toldAnswering: [ :home :order | self fail: 'asked' ].
	restorer giveUpBodyOf: 1.
	self assert: restorer steps asArray equals: { { #surrender. { 1. false } } }
]

{ #category : #tests }
TesseraOldVotersTest >> testABackupIsChosenByItsFile [
	"The operator reserves with the file that is at hand, which is read whole first; and may ask what a file holds."
	| restorer words |
	restorer := (self toldAnswering: nil) disk: disk; yourself.
	words := restorer look: 'backups/mine'.
	self assert: words equals: 'backups/mine reads whole: lineage 1, group 1, through entry ' , made description position first printString , ', homes 1, 2; digest ' , (TesseraTce hexOf: made description digest) , '; registered'.
	self assert: (restorer digestOfBackup: 'backups/mine') equals: made description digest.
	self assert: (restorer digestOfBackup: (TesseraTce hexOf: made description digest)) equals: made description digest.
	disk damage: 'backups/mine' at: (disk sizeOf: 'backups/mine') - 40.
	self should: [ restorer digestOfBackup: 'backups/mine' ] raise: TesseraStoreRefused.
	self should: [ restorer digestOfBackup: 'backups/none' ] raise: TesseraStoreRefused
]

{ #category : #tests }
TesseraOldVotersTest >> testNoMachineBeginsBeforeTheOldVotersWereRead [
	"The first that begins shuts out the recovery. So a machine that comes with the backup's file is refused while two old voters are kept and nobody has read them; and where they show nothing more, somebody has looked, and it begins with the backup."
	| recovery |
	self keep: #(1 2).
	self assert: ((self refusalOf: [ self begin: self storeOnDisk from: 'backups/mine' ]) beginsWith: 'what the old voters of lineage 1 hold beyond the backup was not brought back yet').
	recovery := self read: #(1 2).
	self assert: recovery goesFurther.
	self order: recovery.
	self assert: (self begin: self storeOnDisk from: recovery path)
]

{ #category : #tests }
TesseraOldVotersTest >> testTheFirstLineagesVotersAreFoundInTheThird [
	"§7.6, 'restoring twice': lineage 2 began from the backup of lineage 1 and was given up; so did lineage 3. Then the voters of lineage 1 are found."
	| var recovery standing |
	self keep: #().
	self begin: self storeOnDisk from: 'backups/mine'.
	self tell: #reserveLineageFor:groups:caller:key: with: { 2. { { 3. { 'node-5' utf8Encoded }. made description digest } }. 'operator' utf8Encoded. self newKey }.
	self tell: #fenceLineage:caller:key: with: { 2. 'operator' utf8Encoded. self newKey }.
	self tell: #ensureGenesisHomes: with: { 2 }.
	self tell: #advanceTo: with: { 72000000000 }.
	self keep: #(1 2 3).
	standing := self tell: #standingOfLineages with: #().
	recovery := TesseraGroupRecovery of: 3 standing: standing disk: disk.
	self assert: recovery issuer = 1 description: 'the lineage that was in service last'.
	recovery issuedIn: 2.
	self assert: ((self refusalOf: [ recovery from: 'backups/mine' reading: { 'node-1' -> 'node-1' } homes: (self configurationsFrom: self facts) ]) beginsWith: 'node-1 is no voter of group 2 of lineage 2').
	recovery := TesseraGroupRecovery of: 3 standing: standing disk: disk.
	recovery from: 'backups/mine' reading: ((1 to: 3) collect: [ :i | ('node-' , i printString) -> ('node-' , i printString) ]) homes: (self configurationsFrom: self facts).
	self assert: recovery gain equals: 2.
	self assert: ((TesseraTce decode: (recovery ordersFor: 1) first) last at: 5) size equals: 1.
	self assert: { recovery firstSession. recovery lastSession } equals: { 1. ((standing at: 3) first at: 3) }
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

{ #category : #tests }
TesseraOldVotersTest >> testAVoterOfABodyGivenUpIsNotCounted [
	"§7.6 L2742 and L2743. Two old voters are kept, and one request that they show stays unsettled. Their body cannot be given up before the new group serves; from then on their directories, which are still whole, count for nothing, and nothing more is ordered of a home. The fence stands, with its epoch and its session fence, also after the authority started again, and an old machine gets no lease."
	| give why fence row store |
	self tell: #restoredBy:bodiesGivenUpBy: with: { #('operator'). #('operator') }.
	self keep: #(2 3).
	self order: (self read: #(2 3)).
	give := [ self refusalOf: [ self tell: #giveUpUnaskedTheBodyOf:caller:key: with: { 1. 'operator' utf8Encoded. self newKey } ] ].
	self assert: give value equals: 'lineage 2 has not declared its baseline yet, and may still need what the machines of lineage 1 kept'.
	store := self storeOnDisk.
	self assert: (self begin: store from: (self read: #(2 3)) path).
	self tell: #showStorage:of:in: with: { store storageId. 'node-4' utf8Encoded. 2 }.
	self tell: #declareBaselineOf:accepting:caller:key: with: { 2. #(). 'operator' utf8Encoded. self newKey }.
	self assert: (self read: #(2 3)) gain = 0 description: 'the group has all that they show'.
	fence := self tell: #fenceStatement with: #().
	row := (self tell: #standingOfLineages with: #()) at: 3.
	self assert: give value isNil.
	why := self refusalOf: [ self read: #(2 3) ].
	self assert: (why includesSubstring: 'node-2') description: why.
	self tell: #crash with: #().
	self tell: #restart with: #().
	self assert: (self tell: #fenceStatement with: #()) equals: fence.
	self assert: { (row first at: 5). (((self tell: #standingOfLineages with: #()) at: 3) first at: 5) } equals: { true. false }.
	self assert: ((((self tell: #standingOfLineages with: #()) at: 3) first) copyFrom: 1 to: 4) asArray equals: (row first copyFrom: 1 to: 4) asArray.
	self assert: (self refusalOf: [ self read: #(2 3) ]) equals: why
]

{ #category : #tests }
TesseraOldVotersTest >> testAllOlderBackupsAreSaidToBeDestroyed [
	"The tool reads the new backup's file whole, asks until the authority has none left that it can stand in for, each time under a key of its own, and says how many it were and how many others there are. Where the file is damaged or not there nothing is said to be destroyed."
	| restorer say |
	self keep: #().
	restorer := self toldAnswering: [ :home :order | self fail: 'asked' ].
	restorer disk: disk.
	say := [ :count :others | restorer older: count others: others. restorer destroyedAllThatIsReplacedBy: 'backups/mine' ].
	self assert: (say value: 130 value: 0) equals: '130 older backups count as destroyed, and backups/mine stands in for them'.
	self assert: restorer steps asArray equals: (Array new: 3 withAll: { #destroyOlder. made description digest }).
	self assert: restorer keys asSet size equals: 3.
	self assert: (say value: 1 value: 2) equals: '1 older backup counts as destroyed, and backups/mine stands in for it. It cannot stand in for 2 others, which hold something that it lacks or are newer: standing tells them, and destroyed: says it of one'.
	self assert: restorer steps size equals: 4.
	disk replace: 'backups/mine' bytes: (disk bytesOf: 'backups/mine') reversed asByteArray.
	self should: [ say value: 1 value: 0 ] raise: TesseraStoreRefused.
	self should: [ restorer destroyedAllThatIsReplacedBy: 'backups/none' ] raise: TesseraStoreRefused.
	self assert: restorer steps size equals: 4
]

{ #category : #tests }
TesseraOldVotersTest >> testStandingTellsNoDeclarationThatNobodyMade [
	"The deployment did not declare that one person holds both rights."
	| words |
	self tell: #restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder: with: { #('operator'). #('keeper'). #('judge'). false }.
	self keep: #(2).
	words := (self toldAnswering: nil) standing.
	self deny: (words includesSubstring: 'one person may restore') description: (self lineOf: words)
]

{ #category : #tests }
TesseraOldVotersTest >> testStandingTellsTheDeclarationThatWasMade [
	"The deployment declared it, and keeps old data until they are settled."
	| words |
	self tell: #restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder: with: { #('operator'). #('operator'). #('operator'). true }.
	self tell: #keepOldData: with: { #untilSettled }.
	self keep: #(2).
	words := (self toldAnswering: nil) standing.
	self assert: (words includesSubstring: 'one person may restore') description: (self lineOf: words)
]

{ #category : #tests }
TesseraOldVotersTest >> testOnlyHomesThatMayNotKnowAreAsked [
	"Home 2 alone may not know everything, and no other is asked: not one that said so before, and none that no group serves, for which nobody would answer. Given up unasked, it is asked too, so that what is told is so, and what it answers, or that it does not, holds nothing up."
	| restorer asked var answer |
	self keep: #(2).
	asked := OrderedCollection new.
	answer := [ { 1. #(). #(). #(). #(). 0. 0. 30 } ].
	restorer := self toldToAsk: #(2) answering: [ :home :order | asked add: home. answer value ].
	self assert: (restorer giveUpBodyOf: 1) equals: 'the body of lineage 1 is given up'.
	self assert: asked asArray equals: { 2 }.
	answer := [ TesseraAuthorityRefused new signal: 'home 2 did not answer' ].
	self assert: (self refusalOf: [ restorer giveUpBodyOf: 1 ]) equals: 'home 2 did not answer'.
	restorer giveUpUnaskedTheBodyOf: 1.
	self assert: asked asArray equals: { 2. 2. 2 }.
	self assert: restorer steps last asArray equals: { #surrender. { 1. true } }
]

{ #category : #tests }
TesseraOldVotersTest >> testStandingMarksABackupThatMayLackWhatIsGone [
	"One that was registered once the body of lineage 1 was given up, and is not known to hold what was settled."
	| told words |
	self keep: #(2).
	told := self tell: #standingOfLineages with: #().
	words := [ :marks | | restorer |
		restorer := TesseraToldRestorer new.
		restorer standing: ((1 to: told size) collect: [ :i | i = 18 ifTrue: [ marks ] ifFalse: [ told at: i ] ]) asArray homes: #() answering: nil.
		restorer standing ].
	self assert: (told at: 4) size equals: 1.
	self assert: (told at: 18) first isEmpty.
	self deny: ((words value: { #() }) includesSubstring: 'NOT KNOWN TO HOLD').
	self assert: ((words value: { { 1. 2 } }) includesSubstring: '; NOT KNOWN TO HOLD all that became of the requests of before, which the old data of lineage 1, 2 might have shown: they are given up')
]

{ #category : #tests }
TesseraOldVotersTest >> testStandingTellsWhatOfTheOldDataIsNeeded [
	"Nothing of lineage 1, as far as is known; nothing of lineage 2 by the deployment's policy, and it is said what that leaves; and why lineage 3's may be needed."
	| told restorer words |
	self keep: #(2).
	told := self tell: #standingOfLineages with: #().
	restorer := TesseraToldRestorer new.
	restorer standing: ((1 to: told size) collect: [ :i | i = 17 ifTrue: [ { { 1. #(). nil. 0 }. { 2. #(). nil. 3 }. { 3. #(). 'this is why' utf8Encoded. 4 } } ] ifFalse: [ told at: i ] ]) asArray homes: #() answering: nil.
	words := restorer standing.
	self assert: (words includesSubstring: 'what the machines of lineage 1 kept is not needed any more (giveUpBodyOf:)') description: words.
	self assert: (words includesSubstring: 'what the machines of lineage 2 kept is not waited for by this deployment''s policy (giveUpBodyOf:), though 3 of the backups that may still be restored are not known to hold what was settled') description: words.
	self assert: (words includesSubstring: 'what the machines of lineage 3 kept may still be needed: this is why') description: words
]
