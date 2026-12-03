"Retirement on a simulated group of three (TESSERA §1.5 'Retirement', §1.4 rule 2; TM4's slice 4c): a completion is retired once a qualifying checkpoint includes it and T_retire has been credited since that inclusion's anchor, and a retired key then answers RetiredRequest with its disposition — WasCommitted or WasRejected — to every delivery, whatever its binding, and never runs again; nothing retires early, nor while no checkpoint can qualify; lookups around the retirement see the completion with its exact receipt and then RetiredRequest, never the other way round (L2143–2144, L2176); a change of leader during the delay retires later, not earlier; retired keys survive a restart from a copy. A gate run's scaled values, reported here: T_retire 60 seconds (Appendix A's least), a tick interval of 6.4 seconds and an inclusion lag bound of 12.8 seconds, so that a leader cuts a checkpoint 6.4 s after a completion."
Class {
	#name : #TesseraRetirementTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraRetirementTest >> configure: aConfiguration [
	^ (aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000
]

{ #category : #helpers }
TesseraRetirementTest >> replenish: aCount token: aToken [
	| response |
	response := self submit: (self attempt: #replenish: with: { aCount } token: aToken session: alice attempt: 1) at: self leader.
	self assert: response isCommitted.
	^ response
]

{ #category : #helpers }
TesseraRetirementTest >> lookUpReplenish: aCount token: aToken attempt: anInteger [
	"A status lookup of the key aToken, with the binding of replenish: aCount, at the leader."
	^ self lookUp: (self attempt: #replenish: with: { aCount } token: aToken session: alice attempt: anInteger) at: self leader
]

{ #category : #tests }
TesseraRetirementTest >> testACommittedKeyRetiresAndAnswersRetiredRequest [
	"§1.5: not before T_retire has been credited since the verified inclusion; after it, RetiredRequest(WasCommitted) to a lookup, to a retry, and to a delivery under another binding (§1.4 rule 2 ahead of rule 3), none of which runs. The inclusion lag is measured, and within the bound (12.8 s here; §1.5 'What is reported')."
	| first early late again other count lags |
	first := self replenish: 3 token: 'deploy'.
	self runFor: 50000.
	early := self lookUpReplenish: 3 token: 'deploy' attempt: 2.
	self assert: early isCommitted description: 'not retired before T_retire has been credited since its inclusion'.
	self assert: early receipt equals: first receipt.
	self runFor: 40000.
	late := self lookUpReplenish: 3 token: 'deploy' attempt: 3.
	self assert: late kind equals: #retiredRequest.
	self assert: late disposition equals: #WasCommitted.
	again := self submit: (self attempt: #replenish: with: #(3) token: 'deploy' session: alice attempt: 4) at: self leader.
	self assert: again kind equals: #retiredRequest.
	other := self submit: (self attempt: #replenish: with: #(4) token: 'deploy' session: alice attempt: 5) at: self leader.
	self assert: other kind equals: #retiredRequest.
	count := self queryAt: self leader selector: #count with: #().
	self assert: count result equals: 3.
	self assert: self digests asSet size equals: 1.
	lags := self ask: #inclusionLags.
	self assert: (lags at: 2) >= 1 description: 'the inclusion lag was measured'.
	self assert: lags first <= 12800 description: 'within the inclusion lag bound'
]

{ #category : #tests }
TesseraRetirementTest >> testARejectedKeyRetiresAsWasRejected [
	"A recorded rejection retires as a completion does, its disposition WasRejected."
	| sold late |
	sold := self submit: (self attempt: #sellOneFor: with: #('order-1') token: 'order-1' session: alice attempt: 1) at: self leader.
	self assert: sold isRejected.
	self runFor: 90000.
	late := self lookUp: (self attempt: #sellOneFor: with: #('order-1') token: 'order-1' session: alice attempt: 2) at: self leader.
	self assert: late kind equals: #retiredRequest.
	self assert: late disposition equals: #WasRejected.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraRetirementTest >> testNothingRetiresWhileNoCheckpointQualifies [
	"§1.5 'What late inclusion costs': with checkpoint storage withheld on two voters no manifest qualifies, and nothing is retired, here for longer than T_retire and the inclusion lag together; once the storage is back the leader's next checkpoint qualifies, within the inclusion lag bound of that moment (§7.3 'Checkpoints withheld'), and the key retires T_retire later. The storage comes back at least 80 s after the commit, so a lag from the commit of at most 80 s and the bound (12.8 s here) keeps that bound."
	| leader others first waiting late lags |
	leader := self leader.
	others := (#(1 2 3) reject: [ :each | each = leader ]) asReadOnlyCopy.
	others do: [ :each | self fault: { #withhold. each. true } asReadOnlyCopy ].
	first := self replenish: 3 token: 'deploy'.
	self runFor: 80000.
	waiting := self lookUpReplenish: 3 token: 'deploy' attempt: 2.
	self assert: waiting isCommitted description: 'nothing retires while no checkpoint qualifies'.
	self assert: waiting receipt equals: first receipt.
	self assert: (self inclusions allSatisfy: [ :each | each last isNil ]).
	others do: [ :each | self fault: { #withhold. each. false } asReadOnlyCopy ].
	self runFor: 100000.
	late := self lookUpReplenish: 3 token: 'deploy' attempt: 3.
	self assert: late kind equals: #retiredRequest.
	self assert: self digests asSet size equals: 1.
	lags := self ask: #inclusionLags.
	self assert: (lags at: 2) >= 1 description: 'the inclusion lag was measured'.
	self assert: lags first <= (80000 + 12800) description: 'included within the bound of the storage''s return'
]

{ #category : #tests }
TesseraRetirementTest >> testLookupsAroundTheRetirementNeverGoBack [
	"L2143–2144, L2176: lookups one after another across the retirement answer the completion with its exact receipt, then RetiredRequest, and a lookup invoked after a RetiredRequest was received never answers Committed again."
	| first kinds firstRetired |
	first := self replenish: 3 token: 'deploy'.
	self runFor: 60000.
	kinds := OrderedCollection new.
	1 to: 16 do: [ :i | | response |
		response := self lookUpReplenish: 3 token: 'deploy' attempt: i + 1.
		kinds add: response kind.
		response isCommitted ifTrue: [ self assert: response receipt equals: first receipt ] ].
	self assert: (kinds includes: #committed) description: 'the window begins before the retirement'.
	self assert: (kinds includes: #retiredRequest) description: 'the window ends after it'.
	firstRetired := kinds indexOf: #retiredRequest.
	self assert: ((firstRetired to: kinds size) allSatisfy: [ :i | (kinds at: i) = #retiredRequest ]) description: 'never Committed after RetiredRequest'
]

{ #category : #tests }
TesseraRetirementTest >> testALeaderChangeDuringTheDelayRetiresLater [
	"§1.5 'What a change of leader costs': the leader is lost while the delay runs; the next leader goes on from the delay's baseline in the home's state, with what its own term credits, and retires the key; the old leader comes back with the same state."
	| first old late |
	first := self replenish: 3 token: 'deploy'.
	self runFor: 30000.
	old := self leader.
	self fault: { #crash. old } asReadOnlyCopy.
	self runFor: 100000.
	late := self lookUpReplenish: 3 token: 'deploy' attempt: 2.
	self assert: late kind equals: #retiredRequest.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 5000.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraRetirementTest >> testRetiredKeysSurviveARestartFromACopy [
	"Retirement evidence survives recovery (§1.5): a checkpoint taken after the retirement holds it, a replica restored from it has the others' state, and a later leader answers RetiredRequest."
	| follower late |
	self replenish: 3 token: 'deploy'.
	self runFor: 90000.
	self checkpointAt: self leader.
	self runFor: 3000.
	follower := #(1 2 3) detect: [ :each | each ~= self leader ].
	self fault: { #crash. follower } asReadOnlyCopy.
	self runFor: 500.
	self fault: { #restart. follower } asReadOnlyCopy.
	self runFor: 3000.
	self assert: ((self ask: #log) anySatisfy: [ :each | (each includes: #restored) and: [ (each at: 2) = follower ] ]) description: 'the restarted replica loaded its copy'.
	self assert: self digests asSet size equals: 1.
	self fault: { #crash. self leader } asReadOnlyCopy.
	self runFor: 3000.
	late := self lookUpReplenish: 3 token: 'deploy' attempt: 2.
	self assert: late kind equals: #retiredRequest
]

{ #category : #tests }
TesseraRetirementTest >> testTheHistoryOfVersionTwoCarriesTheRetirement [
	"TM4's slice 4g: a run with a retirement, written in the history format's version 2 — the header names version 2 and the home's first reservations, the retired key's lookup is answered retiredRequest with its disposition, and the log's entries carry the ticks, the checkpoint's cut and inclusion, and the retirement with the key and its disposition, mapped back from the digest the RET names."
	| lines retirement |
	self replenish: 3 token: 'deploy'.
	self runFor: 90000.
	self assert: (self lookUpReplenish: 3 token: 'deploy' attempt: 2) kind equals: #retiredRequest.
	lines := self historyLinesOfVersion: 2.
	self assert: (lines first includesSubstring: '"version":2').
	self assert: (lines first includesSubstring: '"oids":[').
	self assert: (lines anySatisfy: [ :each | (each includesSubstring: '"kind":"retiredRequest"') and: [ each includesSubstring: '"disposition":"wasCommitted"' ] ]) description: 'the reply names its disposition'.
	self assert: (lines anySatisfy: [ :each | each includesSubstring: '"type":"tick"' ]) description: 'the ticks'.
	self assert: (lines anySatisfy: [ :each | each includesSubstring: '"control":"cut"' ]) description: 'the checkpoint''s cut'.
	self assert: (lines anySatisfy: [ :each | each includesSubstring: '"control":"inclusion"' ]) description: 'its inclusion'.
	retirement := lines detect: [ :each | each includesSubstring: '"type":"retirement"' ] ifNone: [ nil ].
	self assert: retirement notNil description: 'the retirement'.
	self assert: (retirement includesSubstring: '"token":"deploy"').
	self assert: (retirement includesSubstring: '"disposition":"wasCommitted"').
	self deny: ((self historyLinesOfVersion: 1) anySatisfy: [ :each | each includesSubstring: '"control":' ]) description: 'version 1 is written as before'
]
