"A node's links to the non-production journal's process (TesseraJournalLink; TM6's slice 6k2), driven by a probe in place of the node's loop (TesseraJournalLinkProbe), over channels between machines of a deployment (TesseraTestDeployment; TM7's slice 7d): without a journal listening a call is answered #(#unavailable) at once and nothing is outstanding; a call made while the channel opens waits for it, and is #(#unavailable) where it never opens; over an open channel to a journal's loop in the same image a call is answered with what the journal answered, an answer a full mailbox refuses is given again in the next pass, and a call outstanding when the journal's process ends is answered #(#lost); the journal and the recipient are called apart; a channel behind its credentials is drained and replaced. Every pass is the test's own."
Class {
	#name : #TesseraJournalLinkTest,
	#superclass : #TestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #tests }
TesseraJournalLinkTest >> testACallWithoutAJournalIsAnsweredUnavailable [
	| connections probe link listener port |
	listener := NetListener on: 0.
	port := listener port.
	listener close.
	connections := TesseraTestDeployment connectionsOf: 'node-1' deployment: 'tessera-journal'.
	probe := TesseraJournalLinkProbe new.
	link := self linkTo: TesseraTrustRecords journal port: port over: connections.
	link want: { 7. #journal. #authorize:. #(7). 3 } for: probe.
	self assert: probe answers equals: { { 7. 3. #(#unavailable) } }.
	self assert: link status equals: #(false 0 0 0) asArray.
	connections close
]

{ #category : #helpers }
TesseraJournalLinkTest >> loopOver: someRecords port: aPort [
	"The journal's loop over someRecords, on the journal's machine (TesseraTestDeployment), listening on aPort."
	| loop |
	loop := TesseraJournalLoop records: someRecords recipient: #idempotent connections: (TesseraTestDeployment connectionsOf: 'journal' deployment: 'tessera-journal').
	loop listenOn: aPort.
	^ loop
]

{ #category : #helpers }
TesseraJournalLinkTest >> linkTo: aRole port: aPort over: someConnections [
	"A link of node-1 to the journal's machine in aRole."
	^ TesseraJournalLink
		to: 'journal' utf8Encoded
		port: aPort
		role: (TesseraTestDeployment roleOf: 'node-1')
		peerRole: aRole
		over: someConnections
]

{ #category : #helpers }
TesseraJournalLinkTest >> passes: aLoop links: someLinks over: someConnections probe: aProbe until: aBlock [
	"The journal's loop and node-1's links take their passes until aBlock holds, for 30 s; whether it did (TesseraTestDeployment until:step:)."
	^ TesseraTestDeployment until: aBlock step: [
		TesseraConnections wait: (aLoop isStopped ifTrue: [ { someConnections } ] ifFalse: [ { someConnections. aLoop connections } ]) millis: 5.
		aLoop isStopped ifFalse: [ aLoop pass ].
		someConnections step.
		someLinks do: [ :each | each readFor: aProbe ] ]
]

{ #category : #tests }
TesseraJournalLinkTest >> testACallIsAnsweredOverTheChannelAndLostWithIt [
	| connections loop probe link |
	connections := TesseraTestDeployment connectionsOf: 'node-1' deployment: 'tessera-journal'.
	loop := self loopOver: TesseraJournalRecords inMemory port: 0.
	probe := TesseraJournalLinkProbe new.
	link := self linkTo: TesseraTrustRecords journal port: loop port over: connections.
	[ link want: { 7. #journal. #lookup:. #(7). 3 } for: probe.
	  self assert: link status equals: #(false 1 0 0) asArray.
	  self assert: probe answers isEmpty description: 'a call waits while the channel opens'.
	  self assert: (self passes: loop links: { link } over: connections probe: probe until: [ probe answers notEmpty ]).
	  self assert: probe answers equals: { { 7. 3. #(#unknown) asArray } }.
	  self assert: link status equals: #(true 0 0 1) asArray.
	  probe refusing: true.
	  link want: { 7. #journal. #lookup:. #(8). 4 } for: probe.
	  self assert: (self passes: loop links: { link } over: connections probe: probe until: [ loop notes size = 2 and: [ (link status at: 3) = 0 ] ]).
	  self assert: probe answers size equals: 1.
	  probe refusing: false.
	  link readFor: probe.
	  self assert: probe answers last equals: { 7. 4. #(#unknown) asArray }.
	  link want: { 7. #journal. #lookup:. #(9). 5 } for: probe.
	  loop stop.
	  self assert: (self passes: loop links: { link } over: connections probe: probe until: [ probe answers size = 3 ]).
	  self assert: probe answers last equals: { 7. 5. #(#lost) }.
	  self assert: link status equals: #(false 0 0 3) asArray ]
		ensure: [
			loop isStopped ifFalse: [ loop stop ].
			connections close ]
]

{ #category : #tests }
TesseraJournalLinkTest >> testACallThatWaitedForAChannelThatNeverOpenedNeverLeft [
	"The machine that listens is not the journal: node-1 refuses it, and the call that waited is #unavailable, for no journal saw it."
	| connections other probe link port |
	connections := TesseraTestDeployment connectionsOf: 'node-1' deployment: 'tessera-journal'.
	other := TesseraTestDeployment connectionsOf: 'node-2' deployment: 'tessera-journal'.
	port := other listenOn: 0 admitting: [ :context | true ] whenOpen: nil.
	probe := TesseraJournalLinkProbe new.
	link := self linkTo: TesseraTrustRecords journal port: port over: connections.
	link want: { 7. #journal. #authorize:. #(7). 3 } for: probe.
	TesseraTestDeployment until: [ probe answers notEmpty ] step: [
		TesseraConnections wait: { connections. other } millis: 5.
		other step.
		connections step.
		link readFor: probe ].
	self assert: probe answers equals: { { 7. 3. #(#unavailable) } }.
	self assert: link status equals: #(false 0 0 0) asArray.
	connections close.
	other close
]

{ #category : #tests }
TesseraJournalLinkTest >> testTheJournalAndTheRecipientHaveChannelsOfTheirOwn [
	"§6.5.3, 'Role confinement': a delivery on the channel to the journal ends it, unperformed; on the recipient's it is performed; and only a caller is given the notes."
	| connections loop probe toJournal toRecipient harness |
	connections := TesseraTestDeployment connectionsOf: 'node-1' deployment: 'tessera-journal'.
	loop := self loopOver: TesseraJournalRecords inMemory port: 0.
	probe := TesseraJournalLinkProbe new.
	toJournal := self linkTo: TesseraTrustRecords journal port: loop port over: connections.
	toRecipient := self linkTo: TesseraTrustRecords recipient port: loop port over: connections.
	harness := TesseraTestDeployment connectionsOf: 'checker' deployment: 'tessera-journal'.
	[ | asked got |
	  toJournal want: { 7. #recipient. #deliver:. { 7. #[1]. #(1 5 0) }. 3 } for: probe.
	  self assert: (self passes: loop links: { toJournal } over: connections probe: probe until: [ probe answers size = 1 ]).
	  self assert: probe answers last equals: { 7. 3. #(#lost) }.
	  self assert: loop recipient orderCount equals: 0.
	  toRecipient want: { 7. #recipient. #deliver:. { 7. #[1]. #(1 5 0) }. 4 } for: probe.
	  self assert: (self passes: loop links: { toRecipient } over: connections probe: probe until: [ probe answers size = 2 ]).
	  self assert: probe answers last last first equals: #created.
	  self assert: loop recipient orderCount equals: 1.
	  asked := harness
		connectTo: 'journal' utf8Encoded
		port: loop port
		role: (TesseraTestDeployment roleOf: 'checker')
		peerRole: TesseraTrustRecords journal
		millis: 2000.
	  asked whenOpen: [ :its | harness write: (TesseraJournalWire notesRequest: 1) to: its ].
	  got := OrderedCollection new.
	  self assert: (self passes: loop links: #() over: harness probe: probe until: [
			harness read: { asked } do: [ :its :payload | got addLast: (TesseraJournalWire answerFrom: payload) ].
			got notEmpty ]).
	  self assert: ((got first at: 2) collect: [ :each | each at: 4 ]) asArray equals: #(#deliver:) asArray ]
		ensure: [
			loop stop.
			connections close.
			harness close ]
]

{ #category : #tests }
TesseraJournalLinkTest >> testAChannelBehindItsCredentialsIsDrainedFirst [
	"§6.5.4, 'Ending', where a lost answer costs something (§6.4.5): node-1 renews while a call is outstanding. No further call goes on that channel, the outstanding one is answered on it, and then its successor takes the call that waited; none is lost."
	| connections loop probe link var trust var given |
	connections := TesseraTestDeployment connectionsOf: 'node-1' deployment: 'tessera-journal'.
	loop := self loopOver: TesseraJournalRecords inMemory port: 0.
	probe := TesseraJournalLinkProbe new.
	link := self linkTo: TesseraTrustRecords journal port: loop port over: connections.
	[ link want: { 7. #journal. #lookup:. #(7). 3 } for: probe.
	  self assert: (self passes: loop links: { link } over: connections probe: probe until: [ probe answers size = 1 ]).
	  link want: { 7. #journal. #lookup:. #(8). 4 } for: probe.
	  self assert: link status equals: #(true 0 1 2) asArray.
	  trust := connections trust.
	  given := TesseraTestDeployment renewalOf: 'node-1' deployment: 'tessera-journal'.
	  trust installIssuer: given first credential: (given at: 3) key: trust keyName.
	  self assert: link isDraining.
	  link want: { 7. #journal. #lookup:. #(9). 5 } for: probe.
	  self assert: link status equals: #(true 1 1 2) asArray.
	  self assert: (self passes: loop links: { link } over: connections probe: probe until: [ probe answers size = 3 ]).
	  self assert: probe answers asArray last equals: { 7. 5. #(#unknown) asArray }.
	  self assert: (probe answers at: 2) equals: { 7. 4. #(#unknown) asArray }.
	  self assert: link status equals: #(true 0 0 3) asArray.
	  self deny: link isDraining ]
		ensure: [
			loop isStopped ifFalse: [ loop stop ].
			connections close ]
]
