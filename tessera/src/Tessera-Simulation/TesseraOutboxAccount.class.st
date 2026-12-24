"I am the group's outbox account that a voter keeps as leader memory (TESSERA §2.4 L1028 to L1030, 'When a home or group reaches its outbox quota'; L1104; TM6's slice 6i), as its store's shares are: for each home of the group, the bytes of outbox items its replica on this voter has applied (report:home:, which the replica sends after each pass of applying that changed its outbox, leader or follower, so that a voter that comes to lead knows them), and the charge of the effectful transition the home reserved before proposing it (reserve:home:quota:). A home has at most one entry unresolved at a time, its serialized admission slot, so at most one reservation, which stands until the home releases it once the transition is resolved — applied, and reported with the backlog, or never appended — (release:): between the report and the release its charge counts twice, which refuses more and never less. A change of leadership drops every reservation (clearReservations). A transition is reserved only where every home's backlog and every reservation, with it, stay within the group's quota, so that two homes' effectful turns at the quota's edge cannot both pass: the one voter that proposes both answers them one at a time."
Class {
	#name : #TesseraOutboxAccount,
	#superclass : #IdentityObject,
	#instVars : [ 'backlogs', 'reserved' ],
	#category : 'Tessera-Simulation'
}

{ #category : #initialization }
TesseraOutboxAccount >> initialize [
	backlogs := Dictionary new.
	reserved := Dictionary new
]

{ #category : #accounting }
TesseraOutboxAccount >> report: someBytes home: aHome [
	"aHome's replica on this voter has applied outbox items of someBytes in all. A reservation of aHome's stands until it is released (release:): an entry applied while its transition waits is no sign that the transition was."
	backlogs at: aHome put: someBytes
]

{ #category : #accounting }
TesseraOutboxAccount >> reserve: someBytes home: aHome quota: aQuota [
	"Reserve the charge of aHome's effectful transition before it is proposed: #reserved where every home's backlog and every reservation, with it in place of any of aHome's still standing, stay within the group's quota aQuota; #full otherwise, nothing reserved (§2.4 L1030, item 1)."
	(self total - (reserved at: aHome ifAbsent: [ 0 ]) + someBytes) > aQuota ifTrue: [ ^ #full ].
	reserved at: aHome put: someBytes.
	^ #reserved
]

{ #category : #accounting }
TesseraOutboxAccount >> total [
	"Every home's applied backlog and every reservation, in bytes."
	^ (backlogs values inject: 0 into: [ :sum :each | sum + each ]) + (reserved values inject: 0 into: [ :sum :each | sum + each ])
]

{ #category : #accounting }
TesseraOutboxAccount >> clearReservations [
	"Leadership changed: no reservation of an earlier term stands."
	reserved := Dictionary new
]

{ #category : #accounting }
TesseraOutboxAccount >> report [
	"{ total. { home. backlog. reserved } of each home } read-only, for a run's report."
	| homes |
	homes := (backlogs keys asArray , reserved keys asArray) asSet asArray sorted: [ :a :b | a <= b ].
	^ { self total. (homes collect: [ :each | { each. backlogs at: each ifAbsent: [ 0 ]. reserved at: each ifAbsent: [ 0 ] } asReadOnlyCopy ]) asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #accounting }
TesseraOutboxAccount >> release: aHome [
	"aHome's reserved transition is resolved — applied, and reported with the backlog, or never appended —: its reservation is over."
	reserved removeKey: aHome ifAbsent: [ nil ]
]

{ #category : #accounting }
TesseraOutboxAccount >> bytesOf: aHome [
	"What aHome's outbox takes, or will once its reserved transition is applied: its applied backlog and its reservation (TesseraStorageAccount holdingsOf:; TM6's slice 6i2)."
	^ (backlogs at: aHome ifAbsent: [ 0 ]) + (reserved at: aHome ifAbsent: [ 0 ])
]
