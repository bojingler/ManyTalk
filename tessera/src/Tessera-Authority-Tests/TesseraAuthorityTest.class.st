"TesseraAuthority, the Phase 0 identity authority as an actor, against TESSERA §1.1.1 and §6.4.1; each test spawns its own authority and asks it through requests."
Class {
	#name : #TesseraAuthorityTest,
	#superclass : #TestCase,
	#category : 'Tessera-Authority-Tests'
}

{ #category : #fixtures }
TesseraAuthorityTest >> ask: anAuthority to: aSelector with: someArguments [
	^ (anAuthority request: aSelector withArguments: someArguments) observation value
]

{ #category : #fixtures }
TesseraAuthorityTest >> newAuthority [
	^ (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'deployment-1' utf8Encoded ])) reference
]

{ #category : #tests }
TesseraAuthorityTest >> testAnAbandonedIncarnationReservesNoMore [
	| authority home first next |
	authority := self newAuthority.
	home := self ask: authority to: #createHome with: #().
	first := self ask: authority to: #reserveOidsFor:incarnation: with: { home. 1 }.
	self assert: (self ask: authority to: #abandonIncarnationOf: with: { home }) equals: 2.
	self should: [ self ask: authority to: #reserveOidsFor:incarnation: with: { home. 1 } ] raise: TesseraAuthorityRefused.
	next := self ask: authority to: #reserveOidsFor:incarnation: with: { home. 2 }.
	self assert: next first > first last description: 'the abandoned range stays burned'
]

{ #category : #tests }
TesseraAuthorityTest >> testAnOidNamesItsHomeOnlyWhenReserved [
	| authority home |
	authority := self newAuthority.
	home := self ask: authority to: #createHome with: #().
	self assert: (self ask: authority to: #homeOfOid: with: { TesseraOids oidOfHome: home serial: 5 }) isNil description: 'nothing reserved yet'.
	self ask: authority to: #reserveOidsFor:incarnation: with: { home. 1 }.
	self assert: (self ask: authority to: #homeOfOid: with: { TesseraOids oidOfHome: home serial: 5 }) equals: home.
	self assert: (self ask: authority to: #homeOfOid: with: { TesseraOids oidOfHome: home serial: 1048577 }) isNil.
	self assert: (self ask: authority to: #homeOfOid: with: { TesseraOids oidOfHome: home + 1 serial: 5 }) isNil
]

{ #category : #tests }
TesseraAuthorityTest >> testHomesAreNeverReused [
	| authority homes |
	authority := self newAuthority.
	homes := (1 to: 3) collect: [ :i | self ask: authority to: #createHome with: #() ].
	self assert: homes asArray equals: #(1 2 3)
]

{ #category : #tests }
TesseraAuthorityTest >> testReservationsAreMonotone [
	| authority home other first second effects foreign |
	authority := self newAuthority.
	home := self ask: authority to: #createHome with: #().
	other := self ask: authority to: #createHome with: #().
	first := self ask: authority to: #reserveOidsFor:incarnation: with: { home. 1 }.
	second := self ask: authority to: #reserveOidsFor:incarnation: with: { home. 1 }.
	effects := self ask: authority to: #reserveEffectIdsFor:incarnation: with: { home. 1 }.
	foreign := self ask: authority to: #reserveOidsFor:incarnation: with: { other. 1 }.
	self assert: first equals: #(1 1048576).
	self assert: second first = (first last + 1) description: 'the next range follows, never overlapping'.
	self assert: effects = #(1 65536) description: 'effect IDs are a series of their own'.
	self assert: foreign = #(1 1048576) description: 'another home''s serials are its own'.
	self assert: (self ask: authority to: #reservationCount with: #()) equals: 4
]

{ #category : #tests }
TesseraAuthorityTest >> testSessionsAreIssuedAndClosedByTheirCaller [
	| authority suite signer floor issued session closed |
	authority := self newAuthority.
	suite := TesseraOpenSuite open.
	signer := TesseraCredential fromSigned: (self ask: authority to: #credentialBytes with: #()).
	floor := TesseraFloor fromSigned: (self ask: authority to: #floorBytes with: #()).
	issued := TesseraStatement fromSigned: (self ask: authority to: #issueSessionTo: with: { 'caller-A' utf8Encoded }).
	self assert: issued statementType equals: 1.
	session := issued body first.
	self assert: (issued body at: 2) equals: 'caller-A' utf8Encoded.
	self assert: (issued verifiedWith: suite signer: signer floor: floor roleKind: 2) position equals: session.
	self should: [ self ask: authority to: #closeSession:requestedBy: with: { session. 'caller-B' utf8Encoded } ] raise: TesseraAuthorityRefused.
	self assert: (self ask: authority to: #stateOfSession: with: { session }) equals: #open.
	closed := TesseraStatement fromSigned: (self ask: authority to: #closeSession:requestedBy: with: { session. 'caller-A' utf8Encoded }).
	self assert: closed statementType equals: 2.
	self assert: (self ask: authority to: #stateOfSession: with: { session }) equals: #closed
]

{ #category : #tests }
TesseraAuthorityTest >> testSessionsCloseWhenTheirLifetimeEndsOnTheAuthoritysClock [
	"§1.5 'Session lifetime': every session is issued with T_session (Appendix A: 7 days; scaled here to 60 s, no less) measured on the authority's own clock from its issuance; the authority closes it when that lifetime ends and not before, and certifies the closure (type 2) — which it refuses while the session is open —; a clock reading earlier than one already read changes nothing."
	| authority first second none expired again |
	authority := self newAuthority.
	self should: [ self ask: authority to: #sessionLifetime: with: { 59999999 } ] raise: TesseraAuthorityRefused.
	self ask: authority to: #sessionLifetime: with: { 60000000 }.
	self ask: authority to: #closeExpiredAt: with: { 1000000 }.
	first := (TesseraStatement fromSigned: (self ask: authority to: #issueSessionTo: with: { 'caller-A' utf8Encoded })) body first.
	self ask: authority to: #closeExpiredAt: with: { 31000000 }.
	second := (TesseraStatement fromSigned: (self ask: authority to: #issueSessionTo: with: { 'caller-B' utf8Encoded })) body first.
	self should: [ self ask: authority to: #certificationOf: with: { first } ] raise: TesseraAuthorityRefused.
	none := self ask: authority to: #closeExpiredAt: with: { 60999999 }.
	self assert: none isEmpty.
	expired := self ask: authority to: #closeExpiredAt: with: { 61000000 }.
	self assert: (expired collect: [ :each | (TesseraStatement fromSigned: each) body first ]) asArray equals: { first }.
	self assert: (TesseraStatement fromSigned: expired first) statementType equals: 2.
	self assert: (self ask: authority to: #stateOfSession: with: { first }) equals: #closed.
	self assert: (self ask: authority to: #stateOfSession: with: { second }) equals: #open.
	self assert: (self ask: authority to: #certificationOf: with: { first }) equals: expired first.
	again := self ask: authority to: #closeExpiredAt: with: { 50000000 }.
	self assert: again isEmpty.
	self assert: (self ask: authority to: #closeExpiredAt: with: { 91000000 }) size equals: 1
]
