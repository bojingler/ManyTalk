"Further waits for the first home (TESSERA §7.2 L2308 to L2310, L2315; §1.2 rule 5, 'When an attempt comes to wait', 'After an answer shows an OID published', 'When the floor refuses one', 'One request may serve every attempt that began staging before it was sent'; §2.3, 'What a request names', 'The first request, and the next at once', 'Rounds are bounded'; TM5's slices 5e6 and 5g; their names and the answer's revision from TESSERA v1.6, slice 5k), on the ground of TesseraLaggingReplicaCase. Not held by another home (L2308): a key that declares an unpublished OID of B and C's object, whose fetch is held back, awaits B and has its answer while C is held, begins a further wait when C's object reaches a leaf the lagging replica lags, and once the answer shows the leaf published, the leaf's fetch names the answer's revision. A second wait in the same pass (L2309): a rise of the floor refuses an answer the attempt holds, which showed published an OID a lagging replica's fetch found unpublished, and the next request names that OID again, although an earlier one named it. An attempt ahead begins to wait later (L2310): of three attempts that each await one OID of B, the one ahead whose staging reaches B last is named before the one behind it in the next request, within the bound. An answer from before the commit (L2315): once B has committed an object under an OID that an earlier answer found unpublished, a later key whose fetch goes to the replica that lags the commit awaits B again and commits, neither decided by the earlier answer nor recorded Rejected(NotYetPublished). The same cases with a collected member are §7.5's (L2601 to L2604), which the port does not run: Appendix A disables deletion."
Class {
	#name : #TesseraFurtherWaitTest,
	#superclass : #TesseraLaggingReplicaCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #tests }
TesseraFurtherWaitTest >> testAWaitBeginsWhileAnotherHomeHoldsItsFetchBack [
	"§7.2 L2308, 'Not held by another home'; §1.2 rule 5, 'When an attempt comes to wait', 'After an answer shows an OID published'; §2.3, 'The first request, and the next at once' (TM5's slice 5e6; the answer's revision, TESSERA v1.6, slice 5k): the key at A declares X, an OID of B under which nothing is published, and C's object, which holds a leaf of B that the lagging replica lags, and the fetches of C's object are held back (the world's #holdFetchesOf). Once X's fetch is answered the key awaits B and is named in a request while C is held, and that request is answered before C is released; when C's object arrives and the leaf's fetch, which names no revision, finds nothing published, the key begins a further wait for B, and the next request names it with the leaf alone. Once that answer shows the leaf published, the leaf's fetch names the answer's revision: the lagging replica declines it and another supplier answers it. The key commits: X, answered, is declared and not sent to. The case with the leaf collected in place of a lagging replica is §7.5's (L2602), which the port does not run: Appendix A disables deletion."
	| root holder unused key mark replies var requests response fetches leaf records log ofLeaf |
	self cutOffTheStagersSupplier.
	root := self publishAtB: #publishLeaves: with: #(1) reading: #() token: 'leaves'.
	holder := self publishHolderOf: root.
	unused := (self unpublishedOfB: 1) first.
	key := Tessera attemptOn: secondTarget reading: { unused. holder } testing: #() requestId: (bob requestId: 'key') send: #sumOfLabelsIn: withArguments: { holder } attempt: 1.
	mark := (self ask: #fetchLog) size.
	self fault: { #holdFetchesOf. holder oid } asReadOnlyCopy.
	replies := { self deliver: key toSecondGroupHome: second home }.
	self assert: (self run: [ self requestsToB notEmpty and: [ (self requestsToB first at: 7) notNil ] ] within: 5000) description: 'no answer of B while C was held back'.
	requests := self requestsToB.
	self assert: 1 equals: requests size.
	self assert: 1 equals: (requests first at: 3).
	self assert: 1 equals: (self namedOf: (self digestOf: key) in: requests first).
	self assert: replies first size = 0 description: 'the key was decided while C was held back'.
	self fault: { #releaseFetchesOf. holder oid } asReadOnlyCopy.
	self runUntilDecided: replies.
	response := replies first next.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the key did not commit: ' , response printString.
	self assert: 1 equals: response result.
	requests := self requestsToB.
	self assert: 2 equals: requests size.
	self assert: 1 equals: ((requests at: 2) at: 3).
	self assert: 1 equals: (self namedOf: (self digestOf: key) in: (requests at: 2)).
	fetches := (self fetchesOfBSince: mark) first.
	self assert: { lagging } equals: (fetches at: unused oid) asArray.
	leaf := fetches keys detect: [ :each | (each = unused oid) not ].
	self assert: 3 equals: (fetches at: leaf) size.
	self assert: { lagging. lagging } equals: ((fetches at: leaf) asArray copyFrom: 1 to: 2).
	self deny: (fetches at: leaf) last = lagging.
	records := ((self askSecondGroupHome: second home selector: #answerRecords) select: [ :each | (each at: 2) = configuration home ]) asArray.
	self assert: 2 equals: records size.
	log := self ask: #fetchLog.
	ofLeaf := ((mark + 1 to: log size) collect: [ :index | log at: index ]) select: [ :each | (each at: 2) = #fetch and: [ (each at: 5) = leaf and: [ (each at: 6) > 0 ] ] ].
	self assert: 3 equals: ofLeaf size.
	self assert: 0 equals: (ofLeaf first at: 7).
	self assert: { records last at: 5. records last at: 5 } equals: { (ofLeaf at: 2) at: 7. (ofLeaf at: 3) at: 7 }.
	Transcript show: 'not held by another home, L2308: the key named with X while C was held back, answered before C was released, then named again with the leaf C''s object reaches (requests to B naming ' , (requests collect: [ :each | each at: 3 ]) printString , ' OIDs); the leaf''s fetches after the answer named its revision ' , (records last at: 5) printString , '; committed ' , response result printString; cr
]

{ #category : #tests }
TesseraFurtherWaitTest >> testAnAnswerFromBeforeTheCommitDecidesNoLaterKey [
	"§7.2 L2315; §1.2 rule 5, 'One request may serve every attempt that began staging before it was sent' (TM5's slice 5e6): B's replica on A's leader's machine is cut off, and the OID X under which B will publish its next catalogue is learned as TesseraAwaitingTest testAnOidGivenOutLaterLeavesTheFirstKeyRejected learns it. A first key at A that sends to X finds it unpublished, awaits B, and is recorded Rejected(NotYetPublished) at the revision of its request's observation. Then B commits a catalogue under X, its caller sees the commit, and a further key at A that sends to X fetches it from the lagging replica, which lags the commit and finds nothing published. That key is not decided by the earlier answer and is not recorded Rejected(NotYetPublished): it awaits B again, the new answer shows X published, the fetch made again is declined by the lagging replica and answered by another, and the key commits."
	| first secondSerial next standIn mark k1 published k2 response suppliers |
	self cutOffTheStagersSupplier.
	first := TesseraOids serialOf: (self publishAtB: #publishCatalogue:of: with: #(1 8) reading: #() token: 'p1') oid.
	secondSerial := TesseraOids serialOf: (self publishAtB: #publishCatalogue:of: with: #(1 8) reading: #() token: 'p2') oid.
	next := TesseraOids oidOfHome: configuration home serial: secondSerial + (secondSerial - first).
	standIn := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: next timeline: 1.
	mark := (self ask: #fetchLog) size.
	k1 := self deliver: (self attemptReading: { standIn } token: 'k1') toSecondGroupHome: second home.
	self runUntilDecided: { k1 }.
	self assert: k1 next isRecordedAs: (self unpublished: #NotYetPublished oid: next home: configuration home position: (self publicationRevisionsOf: configuration home) last).
	published := self publishAtB: #publishCatalogue:of: with: #(1 8) reading: #() token: 'p3'.
	self assert: next equals: published oid.
	k2 := self deliver: (self attemptReading: { standIn } token: 'k2') toSecondGroupHome: second home.
	self runUntilDecided: { k2 }.
	response := k2 next.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the further key was decided by the earlier answer: ' , response printString.
	self assert: 'catalogue' equals: response result.
	self assert: 2 equals: self requestsToB size.
	suppliers := ((self fetchesOfBSince: mark) first at: next) asArray.
	self assert: 4 equals: suppliers size.
	self assert: { lagging. lagging. lagging } equals: (suppliers copyFrom: 1 to: 3).
	self deny: suppliers last = lagging.
	Transcript show: 'an answer from before the commit, L2315: the further key awaited B again (' , self requestsToB size printString , ' requests to B), its fetch of X declined by the lagging replica and answered by another; committed ' , response result printString; cr
]

{ #category : #tests }
TesseraFurtherWaitTest >> testAnAttemptAheadThatBeginsToWaitLaterIsNamedFirst [
	"§7.2 L2310; §2.3, 'What a request names', 'Rounds are bounded' (TM5's slice 5e6): three attempts at A — Z, E and T, in the order of their positions — each declare one OID of B under which nothing is published. B's observations are held (#holdObservations), and so are the fetches of E's and T's OIDs (#holdFetchesOf), so that the first request names Z alone. Then T's fetch is answered, and T awaits B while that request is out; then E's, and E, ahead of T, begins to await B after T and before the next request is built, its staging reaching B later. Once B's observations are released the next request names E before T, and T is named within j + 1 requests sent after it began to wait, E's wait counted in j. All three are decided Rejected(NotYetPublished). The form in which E comes back from awaiting publication is not run."
	| unused z e t mark replies requests rounds |
	unused := self unpublishedOfB: 3.
	z := self attemptReading: { unused first } token: 'z'.
	e := self attemptReading: { unused at: 2 } token: 'e'.
	t := self attemptReading: { unused at: 3 } token: 't'.
	mark := (self ask: #fetchLog) size.
	self fault: { #holdObservations. configuration home } asReadOnlyCopy.
	self fault: { #holdFetchesOf. (unused at: 2) oid } asReadOnlyCopy.
	self fault: { #holdFetchesOf. (unused at: 3) oid } asReadOnlyCopy.
	replies := { z. e. t } collect: [ :each | self deliver: each toSecondGroupHome: second home ].
	self assert: (self run: [ self requestsToB notEmpty ] within: 2000) description: 'Z did not come to await B'.
	self fault: { #releaseFetchesOf. (unused at: 3) oid } asReadOnlyCopy.
	self assert: (self run: [ ((self fetchesOfBSince: mark) at: 2) = 1 ] within: 2000) description: 'T''s fetch was not answered'.
	self runFor: 100.
	self fault: { #releaseFetchesOf. (unused at: 2) oid } asReadOnlyCopy.
	self assert: (self run: [ ((self fetchesOfBSince: mark) at: 2) = 0 ] within: 2000) description: 'E''s fetch was not answered'.
	self runFor: 100.
	self assert: 1 equals: self requestsToB size.
	self fault: { #releaseObservations. configuration home } asReadOnlyCopy.
	self runUntilDecided: replies.
	1 to: 3 do: [ :i | self assertNotYetPublished: (replies at: i) next oid: (unused at: i) oid ].
	requests := self requestsToB.
	self assert: 2 equals: requests size.
	self assert: { self digestOf: z } equals: ((requests first at: 4) collect: [ :each | each first ]) asArray.
	self assert: { self digestOf: e. self digestOf: t } equals: (((requests at: 2) at: 4) collect: [ :each | each first ]) asArray.
	rounds := self roundsOf: (self digestOf: t) in: requests.
	self assert: rounds size <= 2 description: 'T named in round ' , rounds size printString , ' against j + 1 = 2'.
	Transcript show: 'an attempt ahead begins to wait later, L2310: the first request named Z; the next named E before T, T in round ' , rounds size printString , ' (bound j + 1 = 2)'; cr
]

{ #category : #tests }
TesseraFurtherWaitTest >> testAnAnswerTheFloorDropsIsAskedForAgainByName [
	"§7.2 L2309, 'A second wait in the same pass': an answer of B shows published an OID that a lagging replica's fetch found unpublished, a rise of the floor refuses that answer while the attempt holds it, and the attempt must begin a second wait in the same pass, the next request naming it with that OID although an earlier request named it; §1.2 rule 5, 'When the floor refuses one' (TM5's slice 5g, as L2309's repeat; named so by TESSERA v1.6, slice 5k): B's replica on A's leader's machine is cut off, and the OID X under which B will publish its next catalogue is learned as testAnAnswerFromBeforeTheCommitDecidesNoLaterKey learns it. With B's observations held, a key at A that sends to X fetches it from the lagging replica, finds nothing published and awaits B; B then commits a catalogue under X. The fetches of X are held and the request released: its answer shows X published, under the credential of B's leader's machine, and the fetch that follows is held. That machine renews its credential and the floor rises past the one the answer came under: the answer is dropped, the attempt holds no place for the wait it begins (#answerDropped; rule 5: it keeps its position and does not end), and the next request names X again — the one OID the key awaits —, although the first named it; once the fetches are released the key commits on the new answer. A leader that sends a next request only for attempts the last one did not name would never ask for X again, and the key would never be decided. The case with a collected member in place of the rise of the floor is §7.5's (L2603), which the port does not run: Appendix A disables deletion."
	| first secondSerial next standIn attempt k published records outcomes requests response |
	self cutOffTheStagersSupplier.
	first := TesseraOids serialOf: (self publishAtB: #publishCatalogue:of: with: #(1 8) reading: #() token: 'p1') oid.
	secondSerial := TesseraOids serialOf: (self publishAtB: #publishCatalogue:of: with: #(1 8) reading: #() token: 'p2') oid.
	next := TesseraOids oidOfHome: configuration home serial: secondSerial + (secondSerial - first).
	standIn := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: next timeline: 1.
	self fault: { #holdObservations. configuration home } asReadOnlyCopy.
	attempt := self attemptReading: { standIn } token: 'k'.
	k := self deliver: attempt toSecondGroupHome: second home.
	self runFor: 200.
	published := self publishAtB: #publishCatalogue:of: with: #(1 8) reading: #() token: 'p3'.
	self assert: next equals: published oid.
	self fault: { #holdFetchesOf. next } asReadOnlyCopy.
	self fault: { #releaseObservations. configuration home } asReadOnlyCopy.
	self runFor: 300.
	records := ((self askSecondGroupHome: second home selector: #answerRecords) select: [ :each | (each at: 2) = configuration home ]) asArray.
	self assert: 1 equals: records size.
	self assert: (self responseOn: k) isNil description: 'decided before the floor rose'.
	self assert: 1 equals: self requestsToB size.
	self fault: { #renew. self leader } asReadOnlyCopy.
	self fault: { #raiseFloor. { records first at: 3 } asReadOnlyCopy } asReadOnlyCopy.
	self runFor: 300.
	self assert: (self responseOn: k) isNil description: 'the attempt ended, or was evaluated, on the dropped answer'.
	outcomes := (self holdsAtA collect: [ :each | each at: 6 ]) asArray.
	self assert: (outcomes includes: #answerDropped) description: 'no hold was given up for the dropped answer: ' , outcomes printString.
	requests := self requestsToB.
	self assert: 2 equals: requests size.
	self assert: #(1 1) asArray equals: (requests collect: [ :each | each at: 3 ]) asArray.
	self assert: #(1 1) asArray equals: (requests collect: [ :each | self namedOf: (self digestOf: attempt) in: each ]) asArray.
	self fault: { #releaseFetchesOf. next } asReadOnlyCopy.
	self runUntilDecided: { k }.
	response := k next.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the key was not decided on the new answer: ' , response printString.
	self assert: 'catalogue' equals: response result.
	Transcript show: 'a second wait in the same pass, L2309: the floor dropped the answer and the next request named X again (' , requests size printString , ' requests to B); committed ' , response result printString; cr
]
