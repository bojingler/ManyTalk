"An attempt that stages, beside its leader's other work and across a change of leader (TESSERA §7.2 L2308, L2330; §6.2, 'One attempt of a key in staging and admission'; TM5's slice 5h3), on the ground of TesseraStagingCase: a stager whose deadline outlasts the test (waitingStager) stages an attempt that reads a catalogue of a further home whose fetches the world holds (heldSupplier), so that the attempt stays in its staging while the test acts. A status lookup of its key is not held behind it: it is answered Unrecorded by an observation of its own while the attempt still stages. A leader replaced while the attempt stages leaves its retry, under the same key, to be staged again by the next leader, where it commits."
Class {
	#name : #TesseraStagingLeaderTest,
	#superclass : #TesseraStagingCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraStagingLeaderTest >> deliver: aRequest operation: aSelector toHome: aHome [
	"Have aRequest delivered now as aSelector (#submit:, #lookUp:) to the leader's replica of the home aHome, without running the world; answers the queue its response comes back on (responseOn:)."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { aRequest. aSelector. self leader. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	^ replies
]

{ #category : #helpers }
TesseraStagingLeaderTest >> observationsAt: aStager [
	"How many logged observations the committed log holds for aStager's home: strict observations (OBS, R8) and observations of publication (log type publicationObservation since TESSERA v1.6's slice 5o)."
	^ ((self ask: #committedLog) select: [ :each | each home = aStager first home and: [ each type = #strictObservation or: [ each type = #publicationObservation ] ] ]) size
]

{ #category : #helpers }
TesseraStagingLeaderTest >> readingOf: anOid token: aToken attempt: anInteger at: aStager [
	"Alice's attempt anInteger of labelOf: at aStager's root, of the catalogue anOid, declared for reading."
	^ Tessera attemptOn: aStager last reading: { self standInOf: anOid } testing: #() requestId: (alice requestId: aToken) send: #labelOf: withArguments: { self standInOf: anOid } attempt: anInteger
]

{ #category : #tests }
TesseraStagingLeaderTest >> testALeaderReplacedWhileAnAttemptStagesLeavesItToTheNext [
	"§7.2 L2308: 'Replace the leader between an attempt's staging and its evaluation. The new leader stages again, and the key still commits.' The leader crashes while the attempt stages a held catalogue; the fetches released, the attempt's retry under the same key, delivered to the new leader, is staged again there (its placeHolds) and commits."
	| stager held old retried committed |
	stager := self waitingStager.
	held := self heldSupplier.
	self deliver: (self readingOf: held token: 'moved' attempt: 1 at: stager) operation: #submit: toHome: stager first home.
	self runFor: 100.
	old := self leader.
	self fault: { #crash. old } asReadOnlyCopy.
	self runFor: 3000.
	self deny: self leader = old.
	self fault: { #releaseFetchesOf. held } asReadOnlyCopy.
	retried := self deliver: (self readingOf: held token: 'moved' attempt: 2 at: stager) operation: #submit: toHome: stager first home.
	committed := self responseOn: retried after: 3000.
	self assert: (committed notNil and: [ committed isCommitted ]) description: 'not committed: ' , committed printString.
	self assert: 'catalogue' equals: committed result.
	self assert: (self at: stager ask: #placeHolds) size >= 1 description: 'the new leader staged nothing'
]

{ #category : #tests }
TesseraStagingLeaderTest >> testALookupBesideAStagingAttemptIsAnsweredByItsOwnObservation [
	"§7.2 L2330 (§6.2: 'A status lookup needs no staging and is not held behind an attempt in progress. It takes a queue position of its own, is ready at once, and is given the slot ahead of an attempt of its key that is still staging'; §2.5, claim 2): while an attempt stages a held catalogue, a status lookup of its key is answered Unrecorded by an observation of its own, and the attempt is still unanswered; released, it commits."
	| stager held attempt staging observations lookup looked early committed |
	stager := self waitingStager.
	held := self heldSupplier.
	attempt := self readingOf: held token: 'staging' attempt: 1 at: stager.
	staging := self deliver: attempt operation: #submit: toHome: stager first home.
	self runFor: 100.
	observations := self observationsAt: stager.
	lookup := self deliver: attempt operation: #lookUp: toHome: stager first home.
	looked := self responseOn: lookup after: 1000.
	self assert: (looked notNil and: [ looked kind = #unrecorded ]) description: 'not Unrecorded: ' , looked printString.
	self assert: observations + 1 equals: (self observationsAt: stager).
	early := self responseOn: staging.
	self assert: early isNil description: 'answered before its staging ended: ' , early printString.
	self fault: { #releaseFetchesOf. held } asReadOnlyCopy.
	committed := self responseOn: staging after: 3000.
	self assert: (committed notNil and: [ committed isCommitted ]) description: 'not committed: ' , committed printString.
	self assert: 'catalogue' equals: committed result
]
