"I make the backups of a node's group and keep them (TESSERA §6.4.3, step 3; §6.5.5; TM9's slice 9g2), in Tasks of their own beside the voter's loop, which I ask three short questions and never keep waiting: how far the log is committed, what the machine says of a backup, and that the identity authority register it (TesseraNodeLogPort). Everything else I read from the voter's files myself (TesseraFileStore node:besideVoterOf:prefix:).

Each backup is one file (TesseraBackupFile) under backups in the node's data directory, named for the group, the node, the lineage and the entry it ends at. every: says how long after the last one the next is made, by the wall clock, over the ends of the process too, and keeping: how many stay. The newest that is registered stays beside those, since one that the authority did not register can never be restored. What I did not make — a file of another node or lineage — I leave alone.

I ask how far the log is committed before I read any of it. Asked afterwards, the voter could name entries that it has taken since in the place of ones that I read and that no majority had.

Nothing that fails here ends the voter: I say why, once for each reason, and try again after retryMillis. A backup lies on the same disk as what it is a backup of. Whoever runs the group copies it to another place."
Class {
	#name : #TesseraBackupKeeper,
	#superclass : #IdentityObject,
	#instVars : [ 'disk', 'port', 'node', 'deployment', 'timeline', 'group', 'lineage', 'suite', 'every', 'keeping', 'teller', 'dueAt', 'said', 'failed' ],
	#category : 'Tessera-Node'
}

{ #category : #paths }
TesseraBackupKeeper class >> directory [
	"The directory of the backups in a node's data directory."
	^ 'backups'
]

{ #category : #bounds }
TesseraBackupKeeper class >> retryMillis [
	"How long after something failed it is tried again, where the next backup is not due sooner."
	^ 60000
]

{ #category : #bounds }
TesseraBackupKeeper class >> exhaustedMillis [
	"How long after a round ended on more than an error — it ran out of memory — the next one is tried: such an attempt takes the memory of everybody in the process."
	^ 3600000
]

{ #category : #running }
TesseraBackupKeeper class >> run: aPort rounds: aBlock telling: aTeller [
	"Look after the backups until the node's loop, which aPort leads to, is gone. aBlock is given where the last round left off (state) and answers the Task in which another one runs, whose value is where that one did. A Task for each: what takes much memory may end the one it runs in, and somebody has to be left who says so."
	| var state |
	state := { 0. #() } asReadOnlyCopy.
	[ aPort isGone ] whileFalse: [
		state first <= SystemClock wallMillis ifTrue: [ state := self after: (aBlock value: state) from: state telling: aTeller ].
		SystemClock sleepMillis: 200 ]
]

{ #category : #running }
TesseraBackupKeeper class >> after: aTask from: aState telling: aTeller [
	"Where the round in aTask left off, or where to go on when it ended without saying so."
	^ [ aTask value ] on: Error do: [ :e | | why known |
		why := 'the making of it ended on ' , e class name.
		known := aState last includes: why.
		known ifFalse: [ aTeller value: { #noBackup. why } ].
		e return: {
			SystemClock wallMillis + self exhaustedMillis.
			(known ifTrue: [ aState last ] ifFalse: [ aState last copyWith: why ]) asReadOnlyCopy } asReadOnlyCopy ]
]

{ #category : #'instance creation' }
TesseraBackupKeeper class >> disk: aDisk port: aPort node: anId of: someFacts [
	"someFacts are { deployment. timeline. group. recovery lineage. the suite's number }."
	^ self new setDisk: aDisk port: aPort node: anId facts: someFacts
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
	"{ when something is due next. the reasons said since the last backup was registered }: where the next round goes on, in a Task of its own."
	^ { dueAt. said asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #running }
TesseraBackupKeeper >> state: aState [
	dueAt := aState first.
	said := Set withAll: aState last
]

{ #category : #running }
TesseraBackupKeeper >> step [
	"Where something is due: a backup, the registration of those that are not registered, and what is no longer kept, each whatever became of the one before; an authority out of reach for weeks must not fill the disk on which the voter writes its log. Answers whether anything was due."
	| now |
	now := self now.
	now < dueAt ifTrue: [ ^ false ].
	failed := false.
	self trying: [
		(self nextAfter: now) <= now ifTrue: [ self trying: [ self make: now ] ].
		self files do: [ :each | each isRegistered ifFalse: [ self trying: [ self register: each ] ] ].
		self letGo ].
	dueAt := now + (self class retryMillis min: every).
	self trying: [ failed ifFalse: [ dueAt := dueAt max: (self nextAfter: now) ] ].
	^ true
]

{ #category : #running }
TesseraBackupKeeper >> now [
	"Milliseconds of the wall clock."
	^ SystemClock wallMillis
]

{ #category : #private }
TesseraBackupKeeper >> trying: aBlock [
	[ aBlock value ] on: Error do: [ :e |
		failed := true.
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
TesseraBackupKeeper >> make: now [
	"A backup through the last entry known to be committed (my class comment), where the last one does not go as far. What is left of it where the writing fails is deleted at once: a full disk would stop the voter."
	| committed files store backup word file |
	committed := port committedIndex.
	files := self files.
	(files notEmpty and: [ files last description position first >= committed ]) ifTrue: [ ^ self ].
	store := TesseraFileStore node: node besideVoterOf: disk prefix: 'raft'.
	store isStopped ifTrue: [ ^ TesseraStoreRefused new signal: store fault ].
	store homes do: [ :each | (store checkpointManifestOf: each) isNil ifTrue: [
		^ TesseraStoreRefused new signal: 'home ' , each printString , ' has no checkpoint yet; its first comes half an hour after its first request at the latest' ] ].
	backup := TesseraBackup
		of: store
		through: (committed min: store lastIndex)
		deployment: deployment
		lineage: lineage
		group: group
		timeline: timeline
		suite: suite.
	word := port wordOnBackup: backup description bytes.
	word isNil ifTrue: [ ^ TesseraStoreRefused new signal: 'this machine can say nothing of its backup now' ].
	self dropUnfinished.
	file := self fileNamed: (TesseraBackupFile nameOf: self stem through: backup description position first).
	[ file write: backup word: word first credential: word last madeAt: now ]
		ifCurtailed: [ file delete ]
]

{ #category : #private }
TesseraBackupKeeper >> register: aFile [
	| answer |
	answer := port registerBackup: aFile description bytes.
	answer == #registered ifFalse: [
		^ TesseraStoreRefused new signal: 'the backup ' , aFile path , ' is not registered: ' , (answer == #unreachable ifTrue: [ 'the identity authority does not answer' ] ifFalse: [ answer ]) ].
	aFile noteRegistered.
	said := Set new.
	teller value: { #registered. aFile path }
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
TesseraBackupKeeper >> names [
	"The names of the files that this node made in this lineage, the oldest first."
	| stem |
	stem := self stem.
	^ (((disk list: self class directory) select: [ :each | each value not and: [ each key beginsWith: stem ] ]) collect: [ :each | each key ]) asArray sorted: [ :a :b | a <= b ]
]

{ #category : #private }
TesseraBackupKeeper >> files [
	"The whole backups among them. One that is not whole and is older than another was damaged since: I say so and leave it, since it may still hold what somebody needs."
	| names whole |
	names := self names.
	whole := (names collect: [ :each | self fileNamed: each ]) asArray select: [ :each | each isWhole ].
	names doWithIndex: [ :each :i |
		(i < names size and: [ (whole anySatisfy: [ :one | one path endsWith: each ]) not ]) ifTrue: [ self say: 'the backup ' , each , ' is damaged' ] ].
	^ whole
]

{ #category : #private }
TesseraBackupKeeper >> dropUnfinished [
	"The process ended within the writing of a backup: that one is the last by its name, and is none."
	| names |
	names := self names.
	names isEmpty ifTrue: [ ^ self ].
	(self fileNamed: names last) isWhole ifFalse: [ (self fileNamed: names last) delete ]
]

{ #category : #private }
TesseraBackupKeeper >> fileNamed: aName [
	^ TesseraBackupFile on: disk at: self class directory , '/' , aName
]

{ #category : #private }
TesseraBackupKeeper >> stem [
	^ TesseraBackupFile stemOfGroup: group node: node lineage: lineage
]

{ #category : #private }
TesseraBackupKeeper >> say: aReason [
	"Once for each reason until a backup is registered again."
	(said includes: aReason) ifTrue: [ ^ self ].
	said add: aReason.
	teller value: { #noBackup. aReason }
]

{ #category : #initialization }
TesseraBackupKeeper >> setDisk: aDisk port: aPort node: anId facts: someFacts [
	disk := aDisk.
	port := aPort.
	node := anId.
	deployment := someFacts first.
	timeline := someFacts at: 2.
	group := someFacts at: 3.
	lineage := someFacts at: 4.
	suite := someFacts at: 5.
	dueAt := 0.
	said := Set new.
	failed := false
]
