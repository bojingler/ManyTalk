"I make the backups of a node's group and keep them (TESSERA §6.4.3, step 3; §6.5.5; TM9's slice 9g2), in Tasks of their own beside the voter's loop, which I ask four short questions and never keep waiting: whether it hears a leader, how far the log is committed, what the machine says of a backup, and that the identity authority register it (TesseraNodeLogPort). Everything else I read from the voter's files myself (TesseraFileStore node:besideVoterOf:prefix:).

Each backup is one file (TesseraBackupFile) under backups in the node's data directory, named for the group, the node, the lineage and the entry it ends at. every: says how long after the last one the next is made, by the wall clock, over the ends of the process too, and keeping: how many stay. The newest that is registered stays beside those, since one that the authority did not register can never be restored.

What I register I have read again from the disk, each record of it, and compared with its description, and that with my group. So no older file goes before a newer one was found good. A file with another name than I give, or of another node or lineage, I leave alone, and one that I find damaged too: it may still hold what somebody needs. The name of the one that I am writing stands in a file of its own meanwhile, and what is left of that one where the process ends, and that one alone, I delete.

I ask how far the log is committed before I read any of it. Asked afterwards, the voter could name entries that it has taken since in the place of ones that I read and that no majority had. A voter that hears no leader knows neither, so I wait for one.

Whatever fails here I say, once for each reason, and try again at the next look. A backup lies on the same disk as what it is a backup of. Whoever runs the group copies it to another place."
Class {
	#name : #TesseraBackupKeeper,
	#superclass : #IdentityObject,
	#instVars : [ 'disk', 'port', 'node', 'deployment', 'timeline', 'group', 'lineage', 'suite', 'homes', 'every', 'keeping', 'teller', 'dueAt', 'makeAt', 'said', 'good', 'damaged' ],
	#category : 'Tessera-Node'
}

{ #category : #paths }
TesseraBackupKeeper class >> directory [
	"The directory of the backups in a node's data directory."
	^ 'backups'
]

{ #category : #bounds }
TesseraBackupKeeper class >> lookMillis [
	"How often I look whether something is due, and so how long after something failed it is tried again. The first look comes as long after the start, when the voter has heard its leader."
	^ 60000
]

{ #category : #bounds }
TesseraBackupKeeper class >> restMillis [
	"How long nothing is made after the making of a backup found the disk full, or ended on more than an error, out of memory: such an attempt takes what everybody else in the process needs."
	^ 3600000
]

{ #category : #bounds }
TesseraBackupKeeper class >> leastMillis [
	"Backups follow each other no faster than this: the authority keeps a line for each, in a journal of 64 MiB that is never shortened. Ten nodes that each make one every ten minutes fill it in a year and a half."
	^ 600000
]

{ #category : #running }
TesseraBackupKeeper class >> begin: someMillis [
	"Where the first round goes on: it is due someMillis from now, by the clock that nobody sets."
	^ { SystemClock monotonicMillis + someMillis. 0. #(). #(). #() } asReadOnlyCopy
]

{ #category : #running }
TesseraBackupKeeper class >> run: aPort from: aState rounds: aBlock telling: aTeller [
	"Look after the backups until the node's loop, which aPort leads to, is gone. aBlock is given where the last round left off (state) and answers the Task in which another one runs, whose value is where that one did. A Task for each: what takes much memory may end the one it runs in, and somebody has to be left who says so."
	| var state |
	state := aState.
	[ aPort isGone ] whileFalse: [
		state first <= SystemClock monotonicMillis ifTrue: [ state := self after: (aBlock value: state) from: state telling: aTeller ].
		SystemClock sleepMillis: 200 ]
]

{ #category : #running }
TesseraBackupKeeper class >> after: aTask from: aState telling: aTeller [
	"Where the round in aTask left off, or where to go on when it ended without saying so."
	^ [ aTask value ] on: Error do: [ :e | | why known |
		why := 'the making of it ended on ' , e class name.
		known := (aState at: 3) includes: why.
		known ifFalse: [ aTeller value: { #noBackup. why } ].
		e return: {
			SystemClock monotonicMillis + self restMillis.
			0.
			(known ifTrue: [ aState at: 3 ] ifFalse: [ (aState at: 3) copyWith: why ]) asReadOnlyCopy.
			aState at: 4.
			aState at: 5 } asReadOnlyCopy ]
]

{ #category : #'instance creation' }
TesseraBackupKeeper class >> disk: aDisk port: aPort node: anId of: someFacts homes: someConfigurations [
	"someFacts are { deployment. timeline. group. recovery lineage. the suite's number }; someConfigurations are those of the replicas that the node runs (TesseraBackup copyOf:in:through:)."
	^ self new setDisk: aDisk port: aPort node: anId facts: someFacts homes: someConfigurations
]

{ #category : #'what I am told' }
TesseraBackupKeeper >> every: someMillis keeping: aCount telling: aBlock [
	"aBlock is given each event as it happens: { #registered. the name of the backup }, { #noBackup. why }."
	every := someMillis.
	keeping := aCount.
	teller := aBlock
]

{ #category : #running }
TesseraBackupKeeper >> state [
	"{ when I look next, by the clock that nobody sets. before when nothing is made. the reasons said since the last backup was registered. the names of the files that were read and found good. of those found damaged }: where the next round goes on, in a Task of its own."
	^ { dueAt. makeAt. said asArray asReadOnlyCopy. good asArray asReadOnlyCopy. damaged asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #running }
TesseraBackupKeeper >> state: aState [
	dueAt := aState first.
	makeAt := aState at: 2.
	said := Set withAll: (aState at: 3).
	good := Set withAll: (aState at: 4).
	damaged := Set withAll: (aState at: 5)
]

{ #category : #running }
TesseraBackupKeeper >> step [
	"Where a look is due: clear away what a stop left, make a backup where one is due, have those registered that are not, and let go of what is no longer kept, each whatever became of the one before; an authority out of reach for weeks must not fill the disk on which the voter writes its log. Answers whether a look was due."
	self ticks < dueAt ifTrue: [ ^ false ].
	dueAt := self ticks + (self class lookMillis min: every).
	self trying: [ self dropUnfinished ].
	self registerThem.
	self trying: [ (self ticks >= makeAt and: [ (self nextAfter: self now) <= self now ]) ifTrue: [ self make ] ].
	self registerThem.
	self trying: [ self letGo ].
	^ true
]

{ #category : #private }
TesseraBackupKeeper >> registerThem [
	"Before a backup is made too: when the next is due hangs on the last good one."
	self trying: [ self files do: [ :each | self trying: [ self register: each ] ] ]
]

{ #category : #running }
TesseraBackupKeeper >> now [
	"Milliseconds of the wall clock, by which backups are apart, also where the process was started again between them."
	^ SystemClock wallMillis
]

{ #category : #running }
TesseraBackupKeeper >> ticks [
	"Milliseconds of the clock that nobody sets, by which I look."
	^ SystemClock monotonicMillis
]

{ #category : #private }
TesseraBackupKeeper >> trying: aBlock [
	[ aBlock value ] on: Error do: [ :e |
		self say: (e messageText ifNil: [ e class name asString ]).
		e return: nil ]
]

{ #category : #private }
TesseraBackupKeeper >> nextAfter: now [
	"When the next backup is due: every after the last one was made; now where there is none, and where the last one claims to be of a time that has not come, since the clock was set back."
	| files last |
	files := self files.
	files isEmpty ifTrue: [ ^ now ].
	last := files last madeAt.
	^ last > now ifTrue: [ now ] ifFalse: [ last + every ]
]

{ #category : #private }
TesseraBackupKeeper >> make [
	"A backup through the last entry known to be committed (my class comment), where the last one does not go as far."
	| committed files store backup word |
	port leaderHint isNil ifTrue: [ ^ self refuse: 'this node hears no leader of its group' ].
	committed := port committedIndex.
	files := self files.
	(files notEmpty and: [ files last description position first >= committed ]) ifTrue: [ ^ self ].
	store := TesseraFileStore node: node besideVoterOf: disk prefix: (TesseraNodeMain storePathIn: lineage).
	store isStopped ifTrue: [ ^ self refuse: store fault ].
	(store base > 0 and: [ store baseHomes isNil ]) ifTrue: [ ^ self refuse: 'an earlier version shortened the log and did not record which homes it held' ].
	backup := TesseraBackup
		of: store
		through: (committed min: store lastIndex)
		making: homes
		deployment: deployment
		lineage: lineage
		group: group
		timeline: timeline
		suite: suite.
	word := port wordOnBackup: backup description bytes.
	word isNil ifTrue: [ ^ self refuse: 'this machine can say nothing of its backup now' ].
	self write: backup word: word
]

{ #category : #private }
TesseraBackupKeeper >> write: aBackup word: aPair [
	"The name of the file stands on the disk before it does (my class comment). Where the writing fails, what is left of it is deleted at once, and nothing is made for a while: a full disk would stop the voter."
	| name |
	name := TesseraBackupFile nameOf: self stem through: aBackup description position first.
	good remove: name ifAbsent: [ nil ].
	damaged remove: name ifAbsent: [ nil ].
	[ disk replace: self markPath bytes: name utf8Encoded.
	(self fileNamed: name) write: aBackup word: aPair first credential: aPair last madeAt: self now.
	disk delete: self markPath ]
		ifCurtailed: [
			makeAt := self ticks + self class restMillis.
			self trying: [ self dropUnfinished ] ]
]

{ #category : #private }
TesseraBackupKeeper >> dropUnfinished [
	"The process, or the writing, ended before the backup did whose name was noted: it is none. One that has come to its end is whole, and stays. Where the process ended as it noted the name, what was to be the note is left."
	| size name |
	TesseraFileStore removeLeftoversIn: self class directory of: disk.
	size := disk sizeOf: self markPath.
	size isNil ifTrue: [ ^ self ].
	name := (disk read: self markPath from: 0 count: size) utf8Decoded.
	((self isMine: name) and: [ (self fileNamed: name) isWhole not ]) ifTrue: [ (self fileNamed: name) delete ].
	disk delete: self markPath
]

{ #category : #private }
TesseraBackupKeeper >> register: aFile [
	"Where it is not: read again first, whole, and compared (check:)."
	| answer |
	aFile isRegistered ifTrue: [ ^ self ].
	self check: aFile.
	answer := port registerBackup: aFile description bytes.
	answer == #registered ifFalse: [
		^ self refuse: 'the backup ' , aFile path , ' is not registered: ' , (answer == #unreachable ifTrue: [ 'the identity authority does not answer' ] ifFalse: [ answer ]) ].
	aFile noteRegistered.
	said := Set new.
	teller value: { #registered. aFile path }
]

{ #category : #private }
TesseraBackupKeeper >> check: aFile [
	"That aFile, read from the disk now, is whole and undamaged (TesseraBackupFile check), and that this is a backup of my group through the entry that its name gives; once in the life of the process. One that is none counts as damaged."
	| name why |
	name := self nameOf: aFile.
	(good includes: name) ifTrue: [ ^ self ].
	why := [ aFile check. self reasonAgainst: aFile description named: name ]
		on: TesseraStoreRefused
		do: [ :e | e return: e messageText ].
	why isNil ifTrue: [ ^ good add: name ].
	damaged add: name.
	self refuse: 'the backup ' , aFile path , ' is damaged: ' , why
]

{ #category : #private }
TesseraBackupKeeper >> reasonAgainst: aDescription named: aName [
	(aDescription deployment = deployment
		and: [ aDescription lineage = lineage
		and: [ aDescription group = group
		and: [ aDescription suiteNumber = suite
		and: [ aName = (TesseraBackupFile nameOf: self stem through: aDescription position first) ] ] ] ]) ifTrue: [ ^ nil ].
	^ 'it is a backup of something else'
]

{ #category : #private }
TesseraBackupKeeper >> letGo [
	"Delete what is not kept: all but the last keeping of my files and the last one registered."
	| files registered |
	files := self files.
	registered := files reversed detect: [ :each | each isRegistered ] ifNone: [ nil ].
	(files copyFrom: 1 to: (files size - keeping max: 0)) do: [ :each | each == registered ifFalse: [ each delete ] ]
]

{ #category : #private }
TesseraBackupKeeper >> files [
	"The backups that this node made in this lineage, the oldest first: those that are whole and were not found damaged. The others I name and leave."
	| found |
	found := OrderedCollection new.
	self names do: [ :name | | file |
		file := self fileNamed: name.
		self trying: [
			(damaged includes: name) ifFalse: [
				file isWhole ifTrue: [ found add: file ] ifFalse: [ self refuse: 'the backup ' , file path , ' is damaged' ] ] ] ].
	^ found asArray
]

{ #category : #private }
TesseraBackupKeeper >> names [
	"The names of the files that this node made in this lineage, the oldest first."
	^ (((disk list: self class directory) select: [ :each | each value not and: [ self isMine: each key ] ]) collect: [ :each | each key ]) asArray sorted: [ :a :b | a <= b ]
]

{ #category : #private }
TesseraBackupKeeper >> isMine: aName [
	| stem |
	stem := self stem.
	^ (aName beginsWith: stem) and: [ TesseraFileStore isSegmentName: (aName copyFrom: stem size + 1 to: aName size) ]
]

{ #category : #private }
TesseraBackupKeeper >> nameOf: aFile [
	^ aFile path copyFrom: self class directory size + 2 to: aFile path size
]

{ #category : #private }
TesseraBackupKeeper >> fileNamed: aName [
	^ TesseraBackupFile on: disk at: self class directory , '/' , aName
]

{ #category : #private }
TesseraBackupKeeper >> markPath [
	"The file that names the backup being written."
	^ self class directory , '/' , self stem , 'writing'
]

{ #category : #private }
TesseraBackupKeeper >> stem [
	^ TesseraBackupFile stemOfGroup: group node: node lineage: lineage
]

{ #category : #private }
TesseraBackupKeeper >> refuse: aReason [
	^ TesseraStoreRefused new signal: aReason
]

{ #category : #private }
TesseraBackupKeeper >> say: aReason [
	"Once for each reason until a backup is registered again."
	(said includes: aReason) ifTrue: [ ^ self ].
	said add: aReason.
	teller value: { #noBackup. aReason }
]

{ #category : #initialization }
TesseraBackupKeeper >> setDisk: aDisk port: aPort node: anId facts: someFacts homes: someConfigurations [
	disk := aDisk.
	port := aPort.
	node := anId.
	deployment := someFacts first.
	timeline := someFacts at: 2.
	group := someFacts at: 3.
	lineage := someFacts at: 4.
	suite := someFacts at: 5.
	homes := someConfigurations.
	self state: { 0. 0. #(). #(). #() }
]
