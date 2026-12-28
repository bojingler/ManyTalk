"I keep the credential of a process's machine current, without an operator (TESSERA §6.5.3, 'Renewal' and 'Enrollment'; TM7's slice 7f). When its process starts, and once in each order check interval after that (Appendix A), the machine opens a channel of its own to the issuer's machine under the credential it holds and asks for the credential at the issuer's present epoch. A machine that holds no credential that stands enrolls instead, on the enrollment secret that the operator carried to it (TesseraTrustStore enrollmentOver:). So does one whose opening the issuer ended (§6.5.3, 'Enrollment': it SHOULD): it may have been away while the floor rose, and a side that refuses an opening says nothing (§6.5.4); the enrollment's answer brings the newest floor.

A process with a loop stays on that channel (startOn:suite:at:staying:telling:; slice 7g): the issuer then sends each renewal unasked, so that a floor that rises, or an epoch that begins early, reaches the machine at once. When the channel ends I make another, and ask again. A process that only asks, a caller's or an operator's, closes it after the answer, and has me refresh the credential when it finds itself refused (refreshWithin:).

I hold the process's trust store and its connections. startOn:suite:at:telling: is a process's beginning: it settles, which waits, and refuses a machine that could open no channel. From then on the process's loop calls step in each of its passes, after its connections' step, and I never wait. The next channel opens under a renewed credential; those that are open stay bound to the one they opened with (§6.5.4, 'Rekeying is not renewal'), and whoever keeps one replaces it before the floor ends it (TesseraKeptLink).

After an attempt that brought nothing I wait, from 50 ms, doubled each time, to 5 s, part of it by chance (Appendix A, Client retry). teller is given why, in words for the operator, each time that it is another reason than the last.

I change the machine's key pair, too, where a rotation order names it (§6.5.3, 'Key rotation'; slice 7h), of which I hear with each renewal. The trust store makes the new pair and keeps it with the order; I ask for it on a connection of its own, beside the channel where the machine stays, and in place of the renewal: I asked for that so that none is issued at a newer epoch first, unless the last attempt at a rotation failed: then the machine renews over its old key, as it should while its rotation request has no answer ('Key rotation' 3), so that it does not lapse over it and a rise that waits for the machines in reach does not wait for this one. The answer says which key the issuer's record holds now, and the pair of the other is destroyed, once whoever else uses it has let go of it (destroyWhen:). Until there is an answer I ask again with the same order, kept beside the new pair, and the same two keys, whatever happened to the first request, and draw no conclusion from a refusal: the machine enrolls over neither key, and where its credential stands no more, the rotation's answer brings the next. A machine that holds no enrollment secret cannot rotate; its operator is told so, once for each order. A process that does not stay rotates before it is settled."
Class {
	#name : #TesseraCredentialKeeper,
	#superclass : #IdentityObject,
	#instVars : [ 'store', 'connections', 'port', 'teller', 'random', 'link', 'answered', 'refused', 'dueAt', 'wait', 'told', 'attempts', 'failing', 'stays', 'askedAt', 'begunAt', 'orders', 'asking', 'askedOn', 'askAgainAt', 'askWait', 'askTold', 'asks', 'unable', 'destroying', 'stood', 'endings', 'endingToldAt' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraCredentialKeeper class >> store: aStore at: aPort telling: aBlock [
	"The keeper of the machine whose trust store aStore is, over connections made here, the issuer's machine listening at the place aPort (TesseraConnections); my class comment says what aBlock is given."
	^ self new setStore: aStore port: aPort teller: aBlock
]

{ #category : #'instance creation' }
TesseraCredentialKeeper class >> startOn: aDisk suite: aSuite at: aPort telling: aBlock [
	"startOn:suite:at:staying:telling: for a process that asks once and closes: a caller's, whose channels count in the callers' pool."
	^ self startOn: aDisk suite: aSuite at: aPort staying: false telling: aBlock
]

{ #category : #private }
TesseraCredentialKeeper >> ask [
	"Begin an attempt: a link on which this machine enrolls or renews, or nil, and why was told."
	| made |
	attempts := attempts + 1.
	answered := false.
	stood := false.
	begunAt := self now.
	made := [ self needsEnrollment ifTrue: [ self enroll ] ifFalse: [ self renew ] ]
		on: NetError, TesseraTrustRefused, TesseraTrustUnavailable
		do: [ :e |
			self tell: (e messageText ifNil: [ e class name ]).
			e return: self ].
	^ made == self ifTrue: [ nil ] ifFalse: [ made ]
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
	"What I asked on my link is over, or the channel on which this machine stayed has ended: that one is opened again at once, unless it stood for less than a second, when I wait as after an attempt that brought nothing. So is one that had been answered on and gave no answer to a later question (stood): a path had forgotten it, or the issuer's process ended meanwhile."
	| ended |
	ended := link.
	link := nil.
	ended isUntaken ifTrue: [
		"Nobody was there, which refuses nothing."
		refused := false.
		self tell: 'the identity authority is not reached'.
		^ self waitLonger ].
	(answered or: [ ended isDone ]) ifTrue: [
		refused := false.
		told := nil.
		stays ifFalse: [
			wait := 50.
			dueAt := self now + (TesseraProfile orderCheckIntervalMicros // 1000).
			^ self ].
		self now - begunAt < 1000 ifTrue: [ ^ self waitLonger ].
		wait := 50.
		dueAt := self now.
		^ self ].
	stood ifTrue: [
		self tellEnding: (ended failure ifNil: [ 'the connection ended' ]).
		wait := 50.
		dueAt := self now.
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
	"Whether a process may begin: an attempt was made and is over, or answered on the channel where this machine stays, a machine that does not stay has asked for the key that an order wants, and the machine holds a credential that stands, or no attempt can bring it one."
	(attempts > 0 and: [ link isNil or: [ stays and: [ answered ] ] ]) ifFalse: [ ^ false ].
	(stays or: [ asking isNil and: [ asks > 0 or: [ self wantsRotation not ] ] ]) ifFalse: [ ^ false ].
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
	refused := self canEnroll.
	made whenOpen: [ :opened |
		refused := false.
		self askOn: opened ].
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
	wait := 50.
	stays := false.
	askedAt := 0.
	begunAt := 0.
	orders := #().
	asking := nil.
	askAgainAt := 0.
	askWait := 50.
	asks := 0.
	unable := Set new.
	stood := false.
	endings := 0.
	endingToldAt := nil
]

{ #category : #keeping }
TesseraCredentialKeeper >> settle [
	"Wait until the process may begin (isSettled): a machine that holds a credential that stands asks once, and goes on with what it holds where nothing comes of it, as while the authority is down (§7.2 L2401); one that holds none asks until it has one."
	[ self step.
	self isSettled ] whileFalse: [ self rest ]
]

{ #category : #keeping }
TesseraCredentialKeeper >> step [
	"Move on what I asked for, and ask when it is time to; my caller steps the connections."
	self stepRenewal.
	self stepRotation
]

{ #category : #private }
TesseraCredentialKeeper >> stepRenewal [
	"The channel on which I ask for the credential, or the connection on which the machine enrolls."
	link isNil ifFalse: [
		connections read: { link } do: [ :from :payload | self take: (TesseraAuthorityWire answerFrom: payload) ].
		link isClosed ifTrue: [ ^ self end ].
		link isOpen ifFalse: [ ^ self ].
		^ self stay ].
	(self now < dueAt or: [ self awaitsRotation ]) ifTrue: [ ^ self ].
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
	"The issuer's answer to a renewal, or what it tells a machine that stays: my trust judges and takes the credential, the floor and the authority's credential (TesseraMachineTrust takeRenewal:), over the same key."
	answered := false.
	anAnswer first = #renewed ifFalse: [ ^ TesseraTrustRefused new signal: 'no answer to a renewal' ].
	store trust takeRenewal: (anAnswer at: 2).
	orders := (anAnswer at: 2) at: 4.
	answered := true.
	refused := false.
	told := nil.
	stays ifFalse: [ ^ link close ].
	stood := true.
	dueAt := self now + self quietMillis
]

{ #category : #private }
TesseraCredentialKeeper >> tellEnding: aString [
	"My channel gave no answer any more, for aString, and I make another. The operator hears of the first at once and of further ones once an hour, with their number: again and again it means a path that forgets quiet connections."
	endings := endings + 1.
	(endingToldAt notNil and: [ self now - endingToldAt < 3600000 ]) ifTrue: [ ^ self ].
	teller value: 'the channel to the identity authority gave no answer (' , aString , ') and is made again' , (endings = 1 ifTrue: [ '' ] ifFalse: [ ', ' , endings printString , ' times since the last such line' ]).
	endings := 0.
	endingToldAt := self now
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

{ #category : #'instance creation' }
TesseraCredentialKeeper class >> startOn: aDisk suite: aSuite at: aPort staying: aBoolean telling: aBlock [
	"The keeper for a process that begins, over the trust store in aDisk, once its machine has asked for its credential (settle); refused where it could open no channel then either (TesseraTrustStore checkStanding). aBoolean says whether the machine stays on its channel to the issuer's machine, as a process does that goes on stepping me."
	| store keeper |
	store := TesseraTrustStore on: (TesseraTrustJournal onDisk: aDisk) suite: aSuite.
	keeper := self store: store at: aPort telling: aBlock.
	keeper staying: aBoolean.
	store isProvisioned ifTrue: [ keeper settle ].
	store checkStanding.
	^ keeper
]

{ #category : #initialization }
TesseraCredentialKeeper >> staying: aBoolean [
	"Whether this machine stays on its channel to the issuer's machine and is told there of every change (my class comment); before I am stepped."
	stays := aBoolean
]

{ #category : #private }
TesseraCredentialKeeper >> askOn: aLink [
	"Ask for the renewal on aLink, whose channel is open; for none beside a rotation order where this machine can rotate and its last attempt did not fail."
	| request |
	askedAt := self now.
	request := (askWait = 50 and: [ self canEnroll ])
		ifTrue: [ TesseraAuthorityWire rotatingRequest: stays ]
		ifFalse: [ stays ifTrue: [ TesseraAuthorityWire stayingRequest ] ifFalse: [ TesseraAuthorityWire renewalRequest ] ].
	connections write: request to: aLink
]

{ #category : #keeping }
TesseraCredentialKeeper >> stay [
	"My channel is open. A question that got no answer within an opening deadline ends it. Once answered, a machine that stays opens it again where it is behind (TesseraConnections isBehind:), so that the issuer sees the new credential in use, and otherwise asks again once an order check interval has passed."
	answered ifFalse: [
		self now - askedAt > (TesseraProfile openingDeadlineMicros // 1000) ifTrue: [ link closeBecause: 'no answer' ].
		^ self ].
	(connections isBehind: link) ifTrue: [
		link close.
		^ self end ].
	self now < dueAt ifTrue: [ ^ self ].
	answered := false.
	self askOn: link
]

{ #category : #testing }
TesseraCredentialKeeper >> isStaying [
	"Whether my machine is on an open channel to the issuer's machine, answered, and will be told there of every change."
	^ stays and: [ answered and: [ link notNil and: [ link isOpen ] ] ]
]

{ #category : #keeping }
TesseraCredentialKeeper >> refreshWithin: someMillis [
	"For a client that waits for its answers and steps nobody: ask now and wait until it is settled (isSettled), for someMillis at most. Such a client calls me where no channel opens, since a floor may have passed its credential meanwhile, and an opening that is refused says nothing; it then enrolls."
	| deadline |
	deadline := self now + someMillis.
	attempts := 0.
	dueAt := 0.
	asks := 0.
	askAgainAt := 0.
	[ self step.
	self isSettled or: [ self now >= deadline ] ] whileFalse: [ self rest ]
]

{ #category : #keeping }
TesseraCredentialKeeper >> restMillis [
	"In how many milliseconds step has something to do that no connection tells of, 0 or less for now, or nil for nothing: the next question to the issuer, the end of the wait for an answer to the last, the next question for a rotation's key. A retired key pair whose channel has ended is destroyed by whichever pass comes next."
	| due |
	due := OrderedCollection new.
	link isNil
		ifTrue: [ due add: (self awaitsRotation ifTrue: [ askAgainAt ] ifFalse: [ dueAt ]) ]
		ifFalse: [ link isOpen ifTrue: [ due add: (answered ifTrue: [ dueAt ] ifFalse: [ askedAt + (TesseraProfile openingDeadlineMicros // 1000) + 1 ]) ] ].
	(asking isNil and: [ self wantsRotation ]) ifTrue: [ due add: askAgainAt ].
	due isEmpty ifTrue: [ ^ nil ].
	^ (due inject: due first into: [ :least :each | least min: each ]) - self now
]

{ #category : #bounds }
TesseraCredentialKeeper class >> quietMillisWithin: orderCheckMillis [
	"How long a machine that stays lets its channel to the issuer be quiet before it asks again: 30 s, or orderCheckMillis, Appendix A's order check interval, where that is shorter. The issuer tells it of every change on this channel, unasked. But a path that forgot the connection, as a firewall does that starts again, tells nobody, and whoever only listens never learns of it. So the machine asks: a question that finds no answer ends the channel (stay), the next one brings the newest floor, and a revocation reaches every machine that reaches the issuer within three quarters of a minute."
	^ 30000 min: orderCheckMillis
]

{ #category : #keeping }
TesseraCredentialKeeper >> quietMillis [
	"How long I leave my channel quiet this time: as long as I may (quietMillisWithin:), less up to a quarter of it by chance. After the issuer's process started again all machines come back within a few seconds; so they do not go on asking all at once."
	| most |
	most := self class quietMillisWithin: TesseraProfile orderCheckIntervalMicros // 1000.
	^ most - (random nextInt: most // 4)
]

{ #category : #keeping }
TesseraCredentialKeeper >> isDue [
	"Whether an order check interval has passed since my last answer, or a rotation is to be asked for again, for a client that steps me nowhere else."
	^ link isNil and: [ asking isNil and: [ self now >= dueAt or: [ self wantsRotation and: [ self now >= askAgainAt ] ] ] ]
]

{ #category : #'key rotation' }
TesseraCredentialKeeper >> askRotation [
	"Begin an attempt at the rotation under way, or at one on the next order: a link on which this machine asks for its other key, or nil, and why was told."
	| made |
	attempts := attempts + 1.
	made := [
		store isRotating ifFalse: [ store beginRotation: self nextOrder ].
		askedOn := store rotation first.
		connections askAt: port millis: TesseraNodeLoop connectMillis with: [ :exporter | store rotationOver: exporter ] ]
		on: NetError, TesseraTrustRefused, TesseraTrustUnavailable
		do: [ :e |
			self tellRotation: (e messageText ifNil: [ e class name ]).
			e return: self ].
	made == self ifTrue: [ ^ nil ].
	made isNil ifTrue: [ self tellRotation: 'the identity authority is not reached' ].
	^ made
]

{ #category : #'key rotation' }
TesseraCredentialKeeper >> awaitsRotation [
	"Whether a rotation's answer, and nothing else, brings the machine's next credential: it holds none that stands or was refused with it, and does not know which of two keys the issuer's record holds (§6.5.3, 'Key rotation' 7)."
	^ store isRotating and: [ self needsEnrollment and: [ self canEnroll ] ]
]

{ #category : #'key rotation' }
TesseraCredentialKeeper >> destroyWhen: aBlock [
	"aBlock answers whether everyone in this process has let go of the machine's last key pair (TesseraSharedTrust isTaken); I destroy it at my next step otherwise."
	destroying := aBlock
]

{ #category : #'key rotation' }
TesseraCredentialKeeper >> endRotation [
	"The connection on which I asked for another key has ended. With an answer, the machine holds a credential over the key that the issuer's record holds, and opens its channels again under it, at once; without one it knows nothing, and asks again."
	| ended |
	ended := asking.
	asking := nil.
	asks := asks + 1.
	refused := false.
	ended isDone ifFalse: [
		self tellRotation: (ended failure ifNil: [ 'the connection ended' ]).
		^ self waitToAskAgain ].
	askWait := 50.
	askAgainAt := 0.
	askTold := nil.
	store isRotating
		ifTrue: [
			store endRotation.
			teller value: 'this machine''s key stays as it was: no rotation is made on the order ' , (TesseraTce hexOf: askedOn) ]
		ifFalse: [ teller value: 'this machine''s key was changed on the order ' , (TesseraTce hexOf: askedOn) ].
	self openAgain
]

{ #category : #'key rotation' }
TesseraCredentialKeeper >> nextOrder [
	"The first order of which the issuer told this machine and on which it has not had its answer, or nil."
	^ orders detect: [ :each | (store isAnswered: each) not ] ifNone: [ nil ]
]

{ #category : #'key rotation' }
TesseraCredentialKeeper >> openAgain [
	"The machine's credential is another one: the floor beside it has ended my channel, or its opening is under the old one and would fail. One that is open still is replaced as any that is behind (stay)."
	told := nil.
	(link notNil and: [ link isOpen ]) ifTrue: [ ^ self ].
	link isNil ifFalse: [ link close ].
	link := nil.
	wait := 50.
	dueAt := self now + (stays ifTrue: [ 0 ] ifFalse: [ TesseraProfile orderCheckIntervalMicros // 1000 ])
]

{ #category : #private }
TesseraCredentialKeeper >> rest [
	"For settle and refreshWithin:, whose caller steps nobody: until something comes for what I asked, or it may be time to ask, 100 ms at most."
	| var due |
	(link isNil and: [ asking isNil ]) ifFalse: [
		TesseraConnections wait: { connections } millis: 100.
		^ connections step ].
	due := self awaitsRotation ifTrue: [ askAgainAt ] ifFalse: [ dueAt ].
	self wantsRotation ifTrue: [ due := due min: askAgainAt ].
	SystemClock sleepMillis: ((due - self now max: 1) min: 100)
]

{ #category : #'key rotation' }
TesseraCredentialKeeper >> stepRotation [
	"The connection on which I ask for the key that an order wants, and the pair of which nothing is left to do."
	asking isNil ifFalse: [ ^ asking isClosed ifTrue: [ self endRotation ] ].
	(store hasRetiredKeys and: [ destroying isNil or: [ destroying value ] ]) ifTrue: [
		store destroyRetiredKeys ifNotNil: [ :why | teller value: why ] ].
	self wantsRotation ifFalse: [ ^ self tellUnable ].
	self now < askAgainAt ifTrue: [ ^ self ].
	asking := self askRotation.
	asking isNil ifTrue: [
		asks := asks + 1.
		self waitToAskAgain ]
]

{ #category : #'key rotation' }
TesseraCredentialKeeper >> tellRotation: aString [
	"Why this machine has not changed its key yet, each time that it is another reason than the last."
	aString = askTold ifTrue: [ ^ self ].
	askTold := aString.
	teller value: 'this machine''s key is not changed yet: ' , aString
]

{ #category : #'key rotation' }
TesseraCredentialKeeper >> tellUnable [
	"An order names this machine, and it cannot ask for a rotation: its operator hears why, once for each order. The old key's signature alone rotates nothing (§6.5.3, 'What key rotation answers')."
	| order |
	order := store isRotating ifTrue: [ store rotation first ] ifFalse: [ self nextOrder ].
	(order isNil or: [ unable includes: order ]) ifTrue: [ ^ self ].
	unable add: order.
	teller value: 'this machine cannot change its key on the order ' , (TesseraTce hexOf: order) , ': it holds no enrollment secret ' , store secretName
]

{ #category : #'key rotation' }
TesseraCredentialKeeper >> waitToAskAgain [
	"As waitLonger, for the rotation."
	askAgainAt := self now + (askWait // 2) + (random nextInt: askWait // 2).
	askWait := askWait * 2 min: 5000
]

{ #category : #'key rotation' }
TesseraCredentialKeeper >> wantsRotation [
	"Whether this machine is to ask for another key: a rotation is under way, or an order names it, and it holds the secret for it."
	^ (store isRotating or: [ self nextOrder notNil ]) and: [ self canEnroll ]
]
