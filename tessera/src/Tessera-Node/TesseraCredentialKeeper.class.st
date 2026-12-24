"I keep the credential of a process's machine current, without an operator (TESSERA §6.5.3, 'Renewal' and 'Enrollment'; TM7's slice 7f). When its process starts, and once in each order check interval after that (Appendix A), the machine opens a channel of its own to the issuer's machine under the credential it holds, asks for the credential at the issuer's present epoch, and closes the channel after the answer. A machine that holds no credential that stands enrolls instead, on the enrollment secret that the operator carried to it (TesseraTrustStore enrollmentOver:). So does one whose opening the issuer ended: it may have been away while the floor rose, and a side that refuses an opening says nothing (§6.5.4); the enrollment's answer brings the newest floor.

I hold the process's trust store and its connections. startOn:suite:at:telling: is a process's beginning: it settles, which waits, and refuses a machine that could open no channel. From then on the process's loop calls step in each of its passes, after its connections' step, and I never wait. The next channel opens under a renewed credential; those that are open stay bound to the one they opened with (§6.5.4, 'Rekeying is not renewal').

After an attempt that brought nothing I wait, from 50 ms, doubled each time, to 5 s, part of it by chance (Appendix A, Client retry). teller is given why, in words for the operator, each time that it is another reason than the last."
Class {
	#name : #TesseraCredentialKeeper,
	#superclass : #IdentityObject,
	#instVars : [ 'store', 'connections', 'port', 'teller', 'random', 'link', 'answered', 'refused', 'dueAt', 'wait', 'told', 'attempts', 'failing' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraCredentialKeeper class >> store: aStore at: aPort telling: aBlock [
	"The keeper of the machine whose trust store aStore is, over connections made here, the issuer's machine listening on the loopback port aPort; my class comment says what aBlock is given."
	^ self new setStore: aStore port: aPort teller: aBlock
]

{ #category : #'instance creation' }
TesseraCredentialKeeper class >> startOn: aDisk suite: aSuite at: aPort telling: aBlock [
	"The keeper for a process that begins, over the trust store in aDisk, once its machine has asked for its credential (settle); refused where it could open no channel then either (TesseraTrustStore checkStanding)."
	| store keeper |
	store := TesseraTrustStore on: (TesseraTrustJournal onDisk: aDisk) suite: aSuite.
	keeper := self store: store at: aPort telling: aBlock.
	store isProvisioned ifTrue: [ keeper settle ].
	store checkStanding.
	^ keeper
]

{ #category : #private }
TesseraCredentialKeeper >> ask [
	"Begin an attempt: a link on which this machine enrolls or renews, or nil, and why was told."
	| made |
	attempts := attempts + 1.
	answered := false.
	made := [ self needsEnrollment ifTrue: [ self enroll ] ifFalse: [ self renew ] ]
		on: NetError, TesseraTrustRefused, TesseraTrustUnavailable
		do: [ :e |
			self tell: (e messageText ifNil: [ e class name ]).
			e return: self ].
	made == self ifTrue: [ ^ nil ].
	made isNil ifTrue: [ self tell: 'the identity authority is not reached' ].
	^ made
]

{ #category : #private }
TesseraCredentialKeeper >> canEnroll [
	"Whether the operator carried this machine's enrollment secret here."
	^ store trust suite holdsSecret: store secretName
]

{ #category : #accessing }
TesseraCredentialKeeper >> connections [
	"The connections of my process, which its loop steps, and I use for mine."
	^ connections
]

{ #category : #private }
TesseraCredentialKeeper >> end [
	"The attempt on my link is over."
	| ended |
	ended := link.
	link := nil.
	(answered or: [ ended isDone ]) ifTrue: [
		refused := false.
		wait := 50.
		told := nil.
		dueAt := self now + (TesseraProfile orderCheckIntervalMicros // 1000).
		^ self ].
	self tell: failing , (ended failure ifNil: [ 'the connection ended' ]).
	self waitLonger
]

{ #category : #private }
TesseraCredentialKeeper >> enroll [
	"A link on which this machine asks for a credential in band. An enrollment that fails is followed by a renewal where the machine holds a credential that stands, so that one lost connection does not decide it."
	refused := false.
	failing := 'no credential was issued to this machine: '.
	self canEnroll ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine holds no credential that stands, and no enrollment secret ' , store secretName ].
	^ connections askAt: port millis: TesseraNodeLoop connectMillis with: [ :exporter | store enrollmentOver: exporter ]
]

{ #category : #testing }
TesseraCredentialKeeper >> isSettled [
	"Whether a process may begin: an attempt was made and is over, and the machine holds a credential that stands, or no attempt can bring it one."
	(attempts > 0 and: [ link isNil ]) ifFalse: [ ^ false ].
	^ self needsEnrollment not or: [ self canEnroll not ]
]

{ #category : #private }
TesseraCredentialKeeper >> needsEnrollment [
	"Whether the credential does not stand, or the issuer ended the last opening under it."
	^ refused or: [ store isCertified not ]
]

{ #category : #private }
TesseraCredentialKeeper >> now [
	^ SystemClock monotonicMillis
]

{ #category : #private }
TesseraCredentialKeeper >> renew [
	"A link on which this machine asks for its credential at the issuer's present epoch, as soon as the channel is open. Until then an end is a refusal: enroll is next, where the machine can."
	| made |
	failing := 'this machine''s credential was not renewed: '.
	made := connections
		connectTo: store issuerMachine
		port: port
		role: store trust credential roles first
		peerRole: TesseraTrustRecords identityAuthority
		millis: TesseraNodeLoop connectMillis.
	made isNil ifTrue: [ ^ nil ].
	refused := self canEnroll.
	made whenOpen: [ :opened |
		refused := false.
		connections write: TesseraAuthorityWire renewalRequest to: opened ].
	^ made
]

{ #category : #keeping }
TesseraCredentialKeeper >> renewSoon [
	"Ask again at the next step."
	dueAt := 0
]

{ #category : #initialization }
TesseraCredentialKeeper >> setStore: aStore port: aPort teller: aBlock [
	store := aStore.
	connections := TesseraConnections trust: aStore trust.
	port := aPort.
	teller := aBlock.
	random := Random new.
	refused := false.
	answered := false.
	attempts := 0.
	dueAt := 0.
	wait := 50
]

{ #category : #keeping }
TesseraCredentialKeeper >> settle [
	"Wait until the process may begin (isSettled): a machine that holds a credential that stands asks once, and goes on with what it holds where nothing comes of it, as while the authority is down (§7.2 L2386); one that holds none asks until it has one."
	[ self step.
	self isSettled ] whileFalse: [
		link isNil
			ifTrue: [ SystemClock sleepMillis: (dueAt - self now max: 1) ]
			ifFalse: [
				TesseraConnections wait: { connections } millis: 100.
				connections step ] ]
]

{ #category : #keeping }
TesseraCredentialKeeper >> step [
	"Move on what I asked for, and ask when it is time to; my caller steps the connections."
	link isNil ifFalse: [
		connections read: { link } do: [ :from :payload | self take: (TesseraAuthorityWire answerFrom: payload) ].
		link isClosed ifFalse: [ ^ self ].
		^ self end ].
	self now < dueAt ifTrue: [ ^ self ].
	link := self ask.
	link isNil ifTrue: [ self waitLonger ]
]

{ #category : #accessing }
TesseraCredentialKeeper >> store [
	"The machine's trust store."
	^ store
]

{ #category : #private }
TesseraCredentialKeeper >> take: anAnswer [
	"The issuer's answer to a renewal: my trust judges and takes the floor and the credential (TesseraMachineTrust takeRenewal:), over the same key."
	anAnswer first = #renewed ifFalse: [ ^ TesseraTrustRefused new signal: 'no answer to a renewal' ].
	store trust takeRenewal: (anAnswer at: 2).
	answered := true.
	link close
]

{ #category : #private }
TesseraCredentialKeeper >> tell: aString [
	aString = told ifTrue: [ ^ self ].
	told := aString.
	teller value: aString
]

{ #category : #accessing }
TesseraCredentialKeeper >> trust [
	"What the machine trusts and shows."
	^ store trust
]

{ #category : #private }
TesseraCredentialKeeper >> waitLonger [
	"Half of the wait for certain and the other by chance, and the next one twice as long."
	dueAt := self now + (wait // 2) + (random nextInt: wait // 2).
	wait := wait * 2 min: 5000
]
