"The test journal and the test recipient of NonProduction mode, alone (TESSERA §6.4.1 L1602–L1634, §6.4.2 L1636–L1646, §6.4.5 L1784–L1797, §7.6 L2669; TM6's slice 6g): registration idempotent for the same association and quarantined for another; authorization before dispatch, at most one attempt outstanding for a recipient without atomic idempotency, an unknown outcome unresolved until reconciliation, and for an idempotent recipient resolved by a retry under the same effect ID; reconciliation as the operator's part; acknowledgment, the compaction evidence, only of a resolution; the faults; createIfAbsent's one order; and the counterexample of a recipient that marks an ID seen before it creates the order. A registration here is a JREG built by TesseraRecords over a key of the shop's and stand-in structures for the rest, which the journal reads only for the key and the effects."
Class {
	#name : #TesseraTestJournalTest,
	#superclass : #TestCase,
	#category : 'Tessera-Dispatch-Tests'
}

{ #category : #helpers }
TesseraTestJournalTest >> instruction: anInteger [
	^ TesseraTce encode: { 'ship' utf8Encoded. anInteger }
]

{ #category : #helpers }
TesseraTestJournalTest >> keyOf: aToken [
	^ TesseraRecords keyTimeline: 1 home: 1 caller: 'caller-A' utf8Encoded session: 1001 token: aToken utf8Encoded
]

{ #category : #helpers }
TesseraTestJournalTest >> registrationOf: aToken effects: someEffects binding: aBinding [
	"A JREG's canonical bytes: the key of aToken, aBinding (a stand-in structure), a transition and a receipt digest of the test's, and someEffects, [ordinal, effectId, instruction] each."
	^ TesseraTce encode: (TesseraRecords
		journalRegistrationKey: (self keyOf: aToken)
		binding: aBinding
		transition: #(1 1 1 1 5)
		receipt: #(1 2 3)
		effects: someEffects)
]

{ #category : #tests }
TesseraTestJournalTest >> testANonIdempotentRecipientMakesAnOrderEachTime [
	"§6.4.2 L1646: without atomic idempotency a repeated dispatch makes a second order, and a lost reply cannot be looked up — why the journal authorizes at most one attempt for such a recipient."
	| recipient |
	recipient := TesseraTestRecipient nonIdempotent.
	self deny: recipient isIdempotent.
	recipient loseNextReply.
	self assert: (recipient create: 7 instruction: (self instruction: 1) order: #(1 5 0)) equals: #(#lost) asArray.
	self assert: (recipient lookup: 7) equals: #(#unsupported).
	self assert: (recipient create: 7 instruction: (self instruction: 1) order: #(1 5 0)) equals: #(#created).
	self assert: (recipient ordersOf: 7) size equals: 2
]

{ #category : #tests }
TesseraTestJournalTest >> testARecipientThatMarksSeenBeforeCreatingLosesTheOrder [
	"§6.4.2 ('Writing seen before creating the order is not equivalent'), §7.6 L2669: a recipient that marks an effect ID seen and then crashes before it creates the order answers the retry #exists, and no order was ever made — the counterexample a dispatcher that trusts such a recipient yields."
	| recipient |
	recipient := TesseraTestRecipient seenBeforeCreate.
	recipient crashBetweenSeenAndCreate.
	self assert: (recipient createIfAbsent: 7 instruction: (self instruction: 1) order: #(1 5 0)) equals: #(#crashed).
	self assert: (recipient createIfAbsent: 7 instruction: (self instruction: 1) order: #(1 5 0)) first equals: #exists.
	self assert: (recipient ordersOf: 7) isEmpty description: 'the order was never made'.
	self assert: (recipient lookup: 7) equals: #(#absent)
]

{ #category : #tests }
TesseraTestJournalTest >> testARegistrationIsIdempotentAndAnotherAssociationIsQuarantined [
	"§6.4.1 L1606, R8: the same association again is registered again; another binding or effect set under the key is quarantined and authorizes nothing of its own; what is no JREG is malformed."
	| journal first again other |
	journal := TesseraTestJournal forIdempotentRecipient: true.
	first := journal register: (self registrationOf: 't1' effects: { { 0. 7. self instruction: 1 } } binding: #(1 1)).
	self assert: first first equals: #registered.
	again := journal register: (self registrationOf: 't1' effects: { { 0. 7. self instruction: 1 } } binding: #(1 1)).
	self assert: again equals: first.
	other := journal register: (self registrationOf: 't1' effects: { { 0. 8. self instruction: 2 } } binding: #(1 2)).
	self assert: other equals: #(#quarantined) asArray.
	self assert: journal quarantined size equals: 1.
	self assert: (journal authorize: 8) equals: #(#unknown) asArray.
	self assert: (journal authorize: 7) equals: #(#authorized 1) asArray.
	self assert: (journal register: #[1 2 3]) equals: #(#malformed) asArray
]

{ #category : #tests }
TesseraTestJournalTest >> testAcknowledgmentFollowsOnlyAResolution [
	"§1.5, §6.4.5 L1788, L1797: the compaction evidence is given for a resolved effect, the same again for one acknowledged already; an effect not resolved is refused, since there is no discard."
	| journal acknowledged |
	journal := TesseraTestJournal forIdempotentRecipient: true.
	journal register: (self registrationOf: 't1' effects: { { 0. 7. self instruction: 1 } } binding: #(1 1)).
	self assert: (journal acknowledge: 7) equals: #(#refused #registered) asArray.
	journal authorize: 7.
	journal report: 7 attempt: 1 outcome: #created evidence: #[5].
	acknowledged := journal acknowledge: 7.
	self assert: acknowledged first equals: #acknowledged.
	self assert: (journal acknowledge: 7) equals: acknowledged.
	self assert: (journal lookup: 7) first equals: #acknowledged
]

{ #category : #tests }
TesseraTestJournalTest >> testAnIdempotentRecipientsLostReplyIsResolvedByTheSameId [
	"§6.4.2 L1638–L1641: with createIfAbsent, a lost reply is resolved by a retry under the same effect ID: the journal authorizes a second attempt, the recipient recognizes the order, and one order exists."
	| journal recipient answer |
	journal := TesseraTestJournal forIdempotentRecipient: true.
	recipient := TesseraTestRecipient idempotent.
	journal register: (self registrationOf: 't1' effects: { { 0. 7. self instruction: 1 } } binding: #(1 1)).
	self assert: (journal authorize: 7) equals: #(#authorized 1) asArray.
	recipient loseNextReply.
	self assert: (recipient createIfAbsent: 7 instruction: (self instruction: 1) order: #(1 5 0)) equals: #(#lost) asArray.
	self assert: (journal report: 7 attempt: 1 outcome: #unknown evidence: nil) equals: #(#retryable) asArray.
	self assert: (journal authorize: 7) equals: #(#authorized 2) asArray.
	answer := recipient createIfAbsent: 7 instruction: (self instruction: 1) order: #(1 5 0).
	self assert: answer first equals: #exists.
	self assert: (journal report: 7 attempt: 2 outcome: answer first evidence: answer last) equals: #(#resolved) asArray.
	self assert: (recipient ordersOf: 7) size equals: 1.
	self assert: (recipient lookup: 7) first equals: #found
]

{ #category : #tests }
TesseraTestJournalTest >> testCreateIfAbsentMakesOneOrderAndRejectsOtherData [
	"§6.4.2 L1638: createIfAbsent creates one durable order or recognizes the same one, and rejects different instruction data for the ID; the order keeps its { homeId. revision. ordinal } (L1634)."
	| recipient created |
	recipient := TesseraTestRecipient idempotent.
	created := recipient createIfAbsent: 7 instruction: (self instruction: 1) order: #(1 5 0).
	self assert: created first equals: #created.
	self assert: (recipient createIfAbsent: 7 instruction: (self instruction: 1) order: #(1 5 0)) equals: { #exists. created last }.
	self assert: (recipient createIfAbsent: 7 instruction: (self instruction: 2) order: #(1 5 0)) equals: #(#rejected).
	self assert: (recipient ordersOf: 7) size equals: 1.
	self assert: ((recipient ordersOf: 7) first at: 3) equals: #(1 5 0) asArray.
	self assert: (recipient lookup: 8) equals: #(#absent).
	recipient beUnavailable.
	self assert: (recipient createIfAbsent: 8 instruction: (self instruction: 1) order: #(1 6 0)) equals: #(#unavailable).
	self assert: recipient orderCount equals: 1
]

{ #category : #tests }
TesseraTestJournalTest >> testReconciliationResolvesOrAuthorizesOneFurtherAttempt [
	"§6.4.1 L1624, §6.4.5 L1793: an unresolved effect is left only by reconciliation, the operator's part: it resolves the effect with its own evidence, or authorizes one further attempt; neither applies to an effect that is not unresolved. A report of the latest attempt again answers the state it left (a lost answer reported again; TM6's slice 6h); one of an attempt that is not the latest is stale."
	| journal |
	journal := TesseraTestJournal forIdempotentRecipient: false.
	journal register: (self registrationOf: 't1' effects: { { 0. 7. self instruction: 1 }. { 1. 9. self instruction: 2 } } binding: #(1 1)).
	journal authorize: 7.
	journal report: 7 attempt: 1 outcome: #unknown evidence: nil.
	self assert: (journal report: 7 attempt: 1 outcome: #unknown evidence: nil) equals: #(#unresolved) asArray.
	self assert: (journal reconcile: 7 resolve: 'delivered by hand' utf8Encoded) equals: #(#resolved) asArray.
	self assert: (journal lookup: 7) last first equals: #reconciled.
	journal authorize: 9.
	journal report: 9 attempt: 1 outcome: #unknown evidence: nil.
	self assert: (journal reconcileAuthorizingAnother: 9) equals: #(#retryable) asArray.
	self assert: (journal report: 9 attempt: 1 outcome: #created evidence: nil) equals: #(#retryable) asArray.
	self assert: (journal authorize: 9) equals: #(#authorized 2) asArray.
	self assert: (journal report: 9 attempt: 1 outcome: #created evidence: nil) equals: #(#stale) asArray.
	self assert: (journal report: 9 attempt: 2 outcome: #created evidence: #[1]) equals: #(#resolved) asArray.
	self assert: (journal report: 9 attempt: 2 outcome: #created evidence: #[1]) equals: #(#resolved) asArray.
	self assert: (journal reconcile: 9 resolve: #[2]) equals: #(#refused #resolved) asArray.
	self assert: (journal reconcileAuthorizingAnother: 9) equals: #(#refused #resolved) asArray
]

{ #category : #tests }
TesseraTestJournalTest >> testTheJournalsFaults [
	"§6.4.5 L1790–L1792: while unavailable the journal refuses every call and records nothing; a lost reply and an ambiguous one each answer so, the call having taken effect."
	| journal |
	journal := TesseraTestJournal forIdempotentRecipient: true.
	journal beUnavailable.
	self assert: (journal register: (self registrationOf: 't1' effects: { { 0. 7. self instruction: 1 } } binding: #(1 1))) equals: #(#unavailable).
	self assert: (journal lookup: 7) equals: #(#unknown).
	journal beAvailable.
	journal loseNextReply.
	self assert: (journal register: (self registrationOf: 't1' effects: { { 0. 7. self instruction: 1 } } binding: #(1 1))) equals: #(#lost) asArray.
	self assert: (journal lookup: 7) first equals: #registered.
	journal ambiguousNextReply.
	self assert: (journal authorize: 7) equals: #(#ambiguous) asArray.
	self assert: (journal lookup: 7) first equals: #dispatching
]

{ #category : #tests }
TesseraTestJournalTest >> testWithoutIdempotencyAtMostOneAttemptAndAnUnknownOutcomeIsUnresolved [
	"§6.4.2 L1646: for a recipient without atomic idempotency the journal authorizes at most one outbound attempt; a second while it is unreported is refused, and an unknown outcome leaves the effect unresolved, refusing blind retry, until reconciliation."
	| journal |
	journal := TesseraTestJournal forIdempotentRecipient: false.
	journal register: (self registrationOf: 't1' effects: { { 0. 7. self instruction: 1 } } binding: #(1 1)).
	self assert: (journal authorize: 7) equals: #(#authorized 1) asArray.
	self assert: (journal authorize: 7) equals: #(#refused #dispatching) asArray.
	self assert: (journal report: 7 attempt: 1 outcome: #unknown evidence: nil) equals: #(#unresolved) asArray.
	self assert: (journal authorize: 7) equals: #(#refused #unresolved) asArray.
	self assert: (journal lookup: 7) first equals: #unresolved
]
