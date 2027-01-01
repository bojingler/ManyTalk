"Whatever a home commits rests on the state just before it (TESSERA §1.2, §2.1). I look for a case in which it does not, and do not have to know which one: for each kind of work that a leader does, and for each contact that the home has with its log meanwhile, there is a run in which something happens right there (TesseraSteppedAddress). With me another leader does its own work there and the lead comes back; with my subclasses the home's turn ends by itself there (TesseraEveryStepEndsTest), the turn ends after another leader did its work (TesseraEveryStepOfANewTermTest), or the log has no room for what is proposed there (TesseraEveryStepWithoutRoomTest).

Then the home is asked for the same again and for a strict read, and the log is read from its beginning, entry by entry: each has to be one that a leader may commit on the state before it (whyNot:before:), no replica refuses it, and the home serves. My voter appends ticks between the turns, as a group's does.

The places in which that was not so until 2027-01-01 are found by us with their repair taken out (ADR-T01, 'the term of a proposal')."
Class {
	#name : #TesseraEveryStepTest,
	#superclass : #TesseraHomeTest,
	#instVars : [ 'first', 'armed', 'hits', 'asked', 'effect', 'highest', 'highestEffect', 'effects', 'unexpected' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraEveryStepTest class >> testSelectors [
	"My own cases alone, not those of my superclass."
	^ ((Behavior selectorsOf: self) select: [ :each | each asString beginsWith: 'test' ]) asArray
]

{ #category : #running }
TesseraEveryStepTest >> everyStepFrom: prepareBlock before: readyBlock turns: turnsBlock others: worksBlock [
	"One run for each contact and each kind, in a fresh deployment. prepareBlock has home, the other leader, do what comes before; readyBlock answers the messages that first gets then, and turnsBlock those of the work that is looked at, worksBlock the other leader's; each { selector. arguments }."
	self kinds do: [ :kind | | var at var met |
		at := 0.
		met := ''.
		[ | hit |
			at := at + 1.
			hit := self run: kind at: at from: prepareBlock before: readyBlock turns: turnsBlock others: worksBlock.
			hit isNil ifFalse: [ met := met , ' ' , hit ].
			hit notNil ] whileTrue.
		self assert: at > 3 description: 'the work has no contact with its log but' , met ]
]

{ #category : #running }
TesseraEveryStepTest >> kinds [
	^ #(#lead)
]

{ #category : #running }
TesseraEveryStepTest >> look [
	"A strict read after the work: its observation names the revision at which it stands."
	^ rootRef isNil ifTrue: [ #() ] ifFalse: [ { self query } ]
]

{ #category : #running }
TesseraEveryStepTest >> run: aKind at: aNumber from: prepareBlock before: readyBlock turns: turnsBlock others: worksBlock [
	"The selector of the contact at which it happened, or nil where the work has fewer."
	| works turns hit var why |
	self setUp.
	armed := SharedQueue new: 2.
	hits := SharedQueue new: 2.
	asked := SharedQueue new: 400.
	unexpected := OrderedCollection new.
	prepareBlock value.
	works := { { home. #ensureReady. #() } } , (worksBlock value collect: [ :each | { home } , each ]).
	first := TesseraHome
		spawnWith: (configuration withDispatchMode: #nonProduction)
		log: (TesseraSteppedAddress log: log kind: aKind at: aNumber works: (self shared: works) queues: { armed reference. hits reference. asked reference } asReadOnlyCopy).
	self tell: first all: { { #recover. #() }. { #ensureReady. #() }. { #probe:. { true } } }.
	self tell: first all: readyBlock value.
	turns := turnsBlock value.
	armed nextPut: true.
	self tell: first all: { { #proposeTick. #() } } , turns , { { #proposeTick. #() } } , turns , self look.
	armed next.
	hit := hits isEmpty ifTrue: [ nil ] ifFalse: [ hits next ].
	self beginLastSession.
	self submitLast.
	why := self whatIsWrong.
	why := why ifNil: [ unexpected isEmpty ifTrue: [ nil ] ifFalse: [ unexpected first ] ].
	why := why ifNil: [ (self ask: first to: #isQuarantined) ifTrue: [ 'the home serves no more' ] ifFalse: [ nil ] ].
	why := why ifNil: [ (self submitLast isCommitted) ifTrue: [ nil ] ifFalse: [ 'the home answers nobody' ] ].
	self assert: why isNil description: [ aKind printString , ' at contact ' , aNumber printString , ' (' , hit printString , '): ' , why printString ] value.
	^ hit
]

{ #category : #running }
TesseraEveryStepTest >> submitLast [
	"A request of its own session, for the work may have closed the other, asked twice: the first may find that the lead is gone."
	rootRef ifNil: [ rootRef := self ask: first to: #openIfLeading ].
	^ self ask: first to: #submit: with: (self attempt: #stock:count: with: { 'last'. 1 } token: 'last')
]

{ #category : #running }
TesseraEveryStepTest >> beginLastSession [
	statement := self ask: authority to: #issueSessionTo: with: caller.
	session := (TesseraStatement fromSigned: statement) body first
]

{ #category : #running }
TesseraEveryStepTest >> tell: aReplica all: someMessages [
	"Whoever asks may hear that the leadership was lost, that the log had no room, or that a turn ended for want of memory; and what a home answers itself with does not cross. Anything else is a turn that failed."
	someMessages do: [ :each |
		[ (aReplica request: each first withArguments: (self shared: each last)) observation value ] on: Error do: [ :e |
			(self expectedErrors includes: e class name asSymbol) ifFalse: [
				unexpected add: each first asString , ' failed: ' , e class name asString , ' ' , (e messageText ifNil: [ '' ]) ].
			e return: nil ] ]
]

{ #category : #running }
TesseraEveryStepTest >> shared: aStructure [
	"aStructure read-only at every level, as it has to be to cross to an actor."
	^ aStructure isArray ifTrue: [ (aStructure collect: [ :each | self shared: each ]) asArray asReadOnlyCopy ] ifFalse: [ aStructure ]
]

{ #category : #running }
TesseraEveryStepTest >> expectedErrors [
	^ #(#TesseraLeadershipLost #TesseraLogExhausted #ResourceExhausted #BoundaryViolation)
]

{ #category : #judging }
TesseraEveryStepTest >> whatIsWrong [
	"The first entry of the log that no leader may commit where it stands, in words, or nil."
	| replica |
	replica := TesseraHome newActorBehaviour: { configuration. log }.
	highest := 0.
	highestEffect := 0.
	effects := Set new.
	((log request: #entriesFrom: with: 1) observation value select: [ :each | each home = configuration home ]) do: [ :each | | entry why |
		entry := TesseraTce decode: each payload.
		why := self whyNot: entry before: replica.
		why ifNotNil: [ ^ 'entry ' , each index printString , ' of term ' , each term printString , ': ' , why ].
		replica applyThrough: each index.
		replica isQuarantined ifTrue: [ ^ 'every replica refuses entry ' , each index printString , ' of term ' , each term printString , ', a ' , each type printString ] ].
	^ nil
]

{ #category : #judging }
TesseraEveryStepTest >> whyNot: anEntry before: aReplica [
	"Why a leader may not commit anEntry on the state of aReplica, by the specification and not by what the home checks: or nil."
	| kind |
	kind := anEntry first.
	kind = 64 ifTrue: [
		(aReplica records: (TesseraRecords digestOf: (anEntry at: 2))) ifTrue: [ ^ 'a second completion of one key' ].
		(aReplica isClosedOrRetired: ((anEntry at: 2) at: 5)) ifTrue: [ ^ 'a completion under a closed session' ].
		(anEntry at: 6) do: [ :each |
			(effects includes: (each at: 2)) ifTrue: [ ^ 'one effect ID for two requests' ].
			effects add: (each at: 2) ] ].
	kind = 65 ifTrue: [ (aReplica instVarNamed: 'root') isNil ifFalse: [ ^ 'a second root' ] ].
	kind = 66 ifTrue: [ ((TesseraTce decode: (anEntry at: 2)) at: 4) = (aReplica revision + 1) ifFalse: [ ^ 'an observation of another revision' ] ].
	kind = 77 ifTrue: [ (anEntry at: 3) = (aReplica revision + 1) ifFalse: [ ^ 'an observation of publication of another revision' ] ].
	kind = 68 ifTrue: [ ^ self whyNotBlock: anEntry ].
	kind = 74 ifTrue: [ ^ self whyNotRetire: anEntry last before: aReplica ].
	kind = 75 ifTrue: [ (aReplica isClosedOrRetired: (anEntry at: 3)) ifTrue: [ ^ 'a second closure of a session' ] ].
	kind = 76 ifTrue: [ ^ self whyNotCompact: (anEntry at: 3) as: (anEntry at: 4) before: aReplica ].
	kind = 78 ifTrue: [ (((aReplica instVarNamed: 'coverage') union: (aReplica instVarNamed: 'retiredRanges')) includesAll: (TesseraIdRuns from: (anEntry at: 3) to: (anEntry at: 4))) ifTrue: [ ^ 'a second closure of a range' ] ].
	kind = 79 ifTrue: [ (aReplica rangesOf: (#(#oids #effectIds) at: (anEntry at: 3))) size + 1 = (anEntry at: 5) ifFalse: [ ^ 'a range with the number of another one' ] ].
	kind = 92 ifTrue: [ ^ self whyNotRetireRange: anEntry before: aReplica ].
	kind = 93 ifTrue: [ (anEntry at: 3) do: [ :change | (self whyNotChange: change before: aReplica) ifNotNil: [ :why | ^ why ] ] ].
	^ nil
]

{ #category : #judging }
TesseraEveryStepTest >> whyNotBlock: anEntry [
	"Two leaders never allocate from the same numbers, of objects or of effects (§1.1.1)."
	(anEntry at: 4) <= (anEntry at: 5) ifTrue: [
		(anEntry at: 4) > highest ifFalse: [ ^ 'a block of numbers that were given out already' ].
		highest := anEntry at: 5 ].
	(anEntry at: 6) <= (anEntry at: 7) ifTrue: [
		(anEntry at: 6) > highestEffect ifFalse: [ ^ 'a block of effect IDs that were given out already' ].
		highestEffect := anEntry at: 7 ].
	^ nil
]

{ #category : #judging }
TesseraEveryStepTest >> whyNotCompact: aSession as: aCode before: aReplica [
	"§1.5: a closed session without a completion, and the disposition says whether anything was admitted under it: 1 nothing, 2 something."
	| own |
	((aReplica instVarNamed: 'closed') includesKey: aSession) ifFalse: [ ^ 'the compaction of a session that is not there' ].
	own := ((aReplica instVarNamed: 'sessionKeys') at: aSession ifAbsent: [ #() ]) asArray.
	(own anySatisfy: [ :each | (aReplica instVarNamed: 'completions') includesKey: each ]) ifTrue: [ ^ 'the compaction of a session with a completion' ].
	^ aCode = (own isEmpty ifTrue: [ 1 ] ifFalse: [ 2 ]) ifTrue: [ nil ] ifFalse: [ 'a compaction that says wrongly whether something was admitted' ]
]

{ #category : #judging }
TesseraEveryStepTest >> whyNotRetireRange: anEntry before: aReplica [
	"SRR [92, home, low, high, sessions with admissions]: every session of the range is closed and without a completion, and those under which something was admitted are named."
	| range keys |
	range := TesseraIdRuns from: (anEntry at: 3) to: (anEntry at: 4).
	keys := aReplica instVarNamed: 'sessionKeys'.
	(range difference: (aReplica instVarNamed: 'retiredRanges')) isEmpty ifTrue: [ ^ 'a second retirement of a range' ].
	(((aReplica instVarNamed: 'sessions') keys asArray , keys keys asArray) select: [ :each | range includes: each ]) do: [ :each | | own |
		own := (keys at: each ifAbsent: [ #() ]) asArray.
		(aReplica isClosedOrRetired: each) ifFalse: [ ^ 'an open session retired with its range' ].
		(own anySatisfy: [ :key | (aReplica instVarNamed: 'completions') includesKey: key ]) ifTrue: [ ^ 'a session with a completion retired with its range' ].
		(own isEmpty or: [ (anEntry at: 5) includes: each ]) ifFalse: [ ^ 'a range that does not name a session with admissions' ] ].
	^ nil
]

{ #category : #judging }
TesseraEveryStepTest >> whyNotRetire: someRows before: aReplica [
	"A completion is retired once, after a checkpoint that holds it was included, and as what it is: 1 committed, 2 rejected."
	someRows do: [ :each | | held |
		held := (aReplica instVarNamed: 'completions') at: each first ifAbsent: [ ^ 'the retirement of a completion that is not there' ].
		held revision > (aReplica instVarNamed: 'includedRevision') ifTrue: [ ^ 'a completion retired before its inclusion' ].
		(held isCommitted ifTrue: [ 1 ] ifFalse: [ 2 ]) = each last ifFalse: [ ^ 'a completion retired as what it is not' ] ].
	^ nil
]

{ #category : #judging }
TesseraEveryStepTest >> whyNotChange: aChange before: aReplica [
	"§6.4.1: Pending, Registered, Dispatching n, UnresolvedDelivery n, Resolved, and then no item any more; the attempts rise, and none begins after the effect was resolved."
	| item code |
	code := aChange at: 2.
	item := aReplica outboxStates detect: [ :each | each first = aChange first ] ifNone: [ ^ 'a change of an effect that is not there' ].
	((#(#(#pending) #(#registered #dispatching #unresolvedDelivery) #(#registered #dispatching #unresolvedDelivery) #(#registered #dispatching) #(#resolved)) at: code) includes: (item at: 2))
		ifFalse: [ ^ 'change ' , code printString , ' of an effect that is ' , (item at: 2) printString ].
	(code = 2 and: [ (aChange at: 3) <= (item at: 3) ]) ifTrue: [ ^ 'an earlier attempt after a later one, or the same again' ].
	((#(3 4) includes: code) and: [ (aChange at: 3) < (item at: 3) ]) ifTrue: [ ^ 'what became of an earlier attempt, after a later one' ].
	^ nil
]

{ #category : #work }
TesseraEveryStepTest >> reserve: aToken [
	^ { #submit:. { self attempt: #reserve:of: with: { 2. 'widget' } token: aToken } }
]

{ #category : #work }
TesseraEveryStepTest >> query [
	^ { #query:. { TesseraTce encode: (TesseraRecords queryReceiver: rootRef operation: (TesseraRecords sendOperation: #countOf:) arguments: { 'widget' } declared: #()) } }
]

{ #category : #work }
TesseraEveryStepTest >> close [
	^ { #closeSession:. { TesseraSessionClose session: session requester: caller statement: statement } }
]

{ #category : #work }
TesseraEveryStepTest >> stocked [
	self assert: (self submit: #stock:count: with: { 'widget'. 9 } token: 's1') isCommitted
]

{ #category : #work }
TesseraEveryStepTest >> shippedAndThen: someCodes [
	"An effect in the outbox, and the changes of those codes to it."
	self stocked.
	self assert: (self submit: #ship:of: with: { 1. 'widget' } token: 's2') isCommitted.
	effect := (self ask: home to: #outboxStates) first first.
	someCodes do: [ :code | self tell: home all: { self change: code } ]
]

{ #category : #work }
TesseraEveryStepTest >> change: aCode [
	"The other leader's own work with the effect, by what the journal told it: it is registered, an attempt is authorized, resolved, unresolved, acknowledged."
	^ {
		{ #journalRegistered:reply:. { { effect }. #(#registered) } }.
		{ #journalAuthorized:reply:. { effect. #(#authorized 1) } }.
		{ #journalReported:attempt:reply:. { effect. 1. #(#resolved) } }.
		{ #commitOutbox:. { { { effect. 4. 1. #[] } } } }.
		{ #journalAcknowledged:reply:. { effect. #(#acknowledged #[7]) } } } at: aCode
]

{ #category : #work }
TesseraEveryStepTest >> answer: aReply to: anOperation [
	"The answer to what first asked last of the journal or the recipient under that name."
	| var token |
	token := nil.
	[ asked isEmpty ] whileFalse: [ | request |
		request := asked next.
		(request at: 3) = anOperation ifTrue: [ token := request at: 5 ] ].
	self assert: token notNil description: 'the home never asked ' , anOperation.
	^ { #dispatched:. { { token. aReply } } }
]

{ #category : #work }
TesseraEveryStepTest >> observationDue [
	^ { #holdPublicationRequest:. { { TesseraObservationRequest requester: 7 timeline: 1 oids: { rootRef oid }. #observePublication:. nil } } }
]

{ #category : #tests }
TesseraEveryStepTest >> testARequest [
	"Another leader answers the same key, or changes the same object under another one, or both."
	{ { 't' }. { 'u' }. { 'u'. 't' } } do: [ :tokens |
		self
			everyStepFrom: [ self stocked ]
			before: [ #() ]
			turns: [ { self reserve: 't' } ]
			others: [ tokens collect: [ :each | self reserve: each ] ] ]
]

{ #category : #tests }
TesseraEveryStepTest >> testARequestThatOnlyTriggersAnEffect [
	| notify |
	notify := [ { #submit:. { self attempt: #notify: with: { 'widget' } token: 't' } } ].
	self everyStepFrom: [ self stocked ] before: [ #() ] turns: [ { notify value } ] others: [ { notify value } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testTwoRequestsThatCameTogether [
	"As a node hands them over, one behind the other in the queue: what the first left undone the second finds."
	| delivery |
	delivery := [ :token | { (self reserve: token) last first. #submit:. nil } ].
	self
		everyStepFrom: [ self stocked ]
		before: [ #() ]
		turns: [ { { #worldServe:. { { delivery value: 't'. delivery value: 'u' } } }. { #worldServe:. { #() } } } ]
		others: [ { self reserve: 'u' } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testAnAnswerAfterAnotherTurn [
	"The journal's answer waits behind a request, and an observation of publication becomes due between them: it names the revision at which it is committed."
	self
		everyStepFrom: [ self shippedAndThen: #(1) ]
		before: [ #() ]
		turns: [ { self reserve: 't'. self observationDue. self answer: #(#authorized 1) to: #authorize: } ]
		others: [ { self reserve: 'u' } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testAQuery [
	self everyStepFrom: [ self stocked ] before: [ #() ] turns: [ { self query } ] others: [ { self reserve: 'u' } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testALookUp [
	"Of a key that another leader answers meanwhile."
	self
		everyStepFrom: [ self stocked ]
		before: [ #() ]
		turns: [ { { #lookUp:. (self reserve: 't') last } } ]
		others: [ { self reserve: 't' } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testAnObservationOfPublication [
	self
		everyStepFrom: [ self stocked ]
		before: [ { self observationDue } ]
		turns: [ { { #worldServe:. { #() } } } ]
		others: [ { self reserve: 'u' } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testTheClosureOfASession [
	"Another leader closes it too, or completes a request under it before."
	{ [ { self close } ]. [ { self reserve: 'u' } ]. [ { self reserve: 'u'. self close } ] } do: [ :others |
		self everyStepFrom: [ self stocked ] before: [ #() ] turns: [ { self close } ] others: others ]
]

{ #category : #tests }
TesseraEveryStepTest >> testARequestUnderASessionThatIsClosed [
	self everyStepFrom: [ self stocked ] before: [ #() ] turns: [ { self reserve: 't' } ] others: [ { self close } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testACheckpoint [
	self
		everyStepFrom: [ self stocked ]
		before: [ #() ]
		turns: [ { { #checkpoint. #() }. self reserve: 't' } ]
		others: [ { self reserve: 'u'. { #checkpoint. #() } } ]
]

{ #category : #work }
TesseraEveryStepTest >> passADay [
	"A checkpoint of now is included, and more than a day is credited after it."
	| cut |
	cut := self entries.
	self tell: home all: {
		{ #checkpoint. #() }.
		{ #commit:type:. { TesseraTce encode: (TesseraHomeEntries inclusionHome: configuration home cut: cut sum: #[1] holders: #(1 2) committed: cut + 1 reading: 0). #tick } }.
		{ #commit:type:. { TesseraTce encode: (TesseraHomeEntries tickHome: configuration home committed: cut + 2 reading: 2000000000000). #tick } } }
]

{ #category : #tests }
TesseraEveryStepTest >> testTheRetirementOfCompletions [
	self
		everyStepFrom: [
			self stocked.
			self passADay ]
		before: [ #() ]
		turns: [ { { #retireDue. #() } } ]
		others: [ { { #retireDue. #() } } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testTheCompactionOfASession [
	self
		everyStepFrom: [
			self stocked.
			self tell: home all: { self close }.
			self passADay.
			self tell: home all: { { #retireDue. #() } } ]
		before: [ #() ]
		turns: [ { { #compactDue. #() } } ]
		others: [ { { #compactDue. #() } } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testWhatIsDueAltogether [
	"With an observation of publication that takes the slot first."
	self
		everyStepFrom: [
			self stocked.
			self tell: home all: { self close }.
			self passADay ]
		before: [ { self observationDue } ]
		turns: [ { { #takeDueWork. #() } } ]
		others: [ { { #takeDueWork. #() } } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testAFurtherRange [
	| grant |
	grant := [ { #commitRange:. { { #oids. 2. { 1000000. 1000999 } } } } ].
	self everyStepFrom: [ self stocked ] before: [ #() ] turns: [ { grant value } ] others: [ { grant value } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testTheCertifiedClosureOfSessions [
	| certified |
	certified := [ (authority request: #closedRunsFrom:limit: with: 1 with: 10) observation value first ].
	self
		everyStepFrom: [
			self stocked.
			(authority request: #closeSession:requestedBy: with: session with: caller) observation value ]
		before: [ { { #askForCertificationAtElection. #() } } ]
		turns: [ { { #certified:. { { (self ask: first to: #certificationReport) last. certified value. false } } } } ]
		others: [ { { #commitRangeClose:. { { 2. TesseraSha384 digestOf: #[1]. session. session } } } } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testTheOpeningOfAHome [
	self
		everyStepFrom: [
			configuration := self configurationOfHome: (self ask: authority to: #createHome).
			home := TesseraHome spawnWith: configuration log: log.
			rootRef := nil ]
		before: [ #() ]
		turns: [ { { #openIfLeading. #() } } ]
		others: [ { { #openIfLeading. #() } } ]
]

{ #category : #work }
TesseraEveryStepTest >> everyStepOfAnAnswer: aReply to: anOperation after: someCodes [
	"The journal's answer waited in the mailbox. Another leader brings the effect to its end meanwhile, or as far as Resolved; and with an observation of publication that is due first."
	{ #(3). #(3 5) } do: [ :codes |
		#(false true) do: [ :isDue |
			self
				everyStepFrom: [ self shippedAndThen: someCodes ]
				before: [ (isDue ifTrue: [ { self observationDue } ] ifFalse: [ #() ])
					, (anOperation = #lookup: ifTrue: [ { self answer: #(#refused) to: #authorize: } ] ifFalse: [ #() ]) ]
				turns: [ { self answer: aReply to: anOperation } ]
				others: [ (codes reject: [ :each | someCodes includes: each ]) collect: [ :each | self change: each ] ] ] ]
]

{ #category : #tests }
TesseraEveryStepTest >> testTheJournalRegisteredAnEffect [
	{ #(1). #(1 3). #(1 2 3 5) } do: [ :codes |
		self
			everyStepFrom: [ self shippedAndThen: #() ]
			before: [ #() ]
			turns: [ { self answer: #(#registered) to: #register: } ]
			others: [ codes collect: [ :each | self change: each ] ] ]
]

{ #category : #tests }
TesseraEveryStepTest >> testTheJournalAuthorizedAnAttempt [
	self everyStepOfAnAnswer: #(#authorized 1) to: #authorize: after: #(1)
]

{ #category : #tests }
TesseraEveryStepTest >> testTheJournalTookAReport [
	self everyStepOfAnAnswer: #(#resolved 1) to: #report:attempt:outcome:evidence: after: #(1 2)
]

{ #category : #tests }
TesseraEveryStepTest >> testTheJournalTookAReportOfAnUnknownOutcome [
	self everyStepOfAnAnswer: #(#unresolved 1) to: #report:attempt:outcome:evidence: after: #(1 2)
]

{ #category : #tests }
TesseraEveryStepTest >> testTheJournalKnowsAnEffectAsResolved [
	self everyStepOfAnAnswer: #(#resolved 1) to: #lookup: after: #(1)
]

{ #category : #tests }
TesseraEveryStepTest >> testTheJournalKnowsAnEffectAsUnresolved [
	self everyStepOfAnAnswer: #(#unresolved 1) to: #lookup: after: #(1)
]

{ #category : #tests }
TesseraEveryStepTest >> testTheJournalDoesNotKnowAnEffect [
	self everyStepOfAnAnswer: #(#unknown) to: #lookup: after: #(1)
]

{ #category : #tests }
TesseraEveryStepTest >> testTheJournalAcknowledgedAnEffect [
	self everyStepOfAnAnswer: #(#acknowledged #[7]) to: #acknowledge: after: #(1 2 3)
]

{ #category : #work }
TesseraEveryStepTest >> queryOf: aSelector with: someArguments [
	^ { #query:. { TesseraTce encode: (TesseraRecords queryReceiver: rootRef operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments declared: #()) } }
]

{ #category : #work }
TesseraEveryStepTest >> sessionsClosedAtTheAuthority [
	"The session is closed at the authority, and the home has the certification of it."
	(authority request: #closeSession:requestedBy: with: session with: caller) observation value.
	self tell: home all: { { #commitRangeClose:. { { 2. TesseraSha384 digestOf: #[1]. session. session } } } }
]

{ #category : #tests }
TesseraEveryStepTest >> testAQueryThatStoresOrFails [
	"A NoOp stands where its observation would."
	{ [ self queryOf: #stock:count: with: { 'widget'. 1 } ]. [ self queryOf: #shipAndFail: with: { 'widget' } ] } do: [ :query |
		self everyStepFrom: [ self stocked ] before: [ #() ] turns: [ { query value } ] others: [ { self reserve: 'u' } ] ]
]

{ #category : #tests }
TesseraEveryStepTest >> testARequestThatNeedsAFurtherBlock [
	"The blocks are so small that each request that makes an object takes a further one, of both kinds of numbers."
	self
		everyStepFrom: [
			configuration := ((self configurationOfHome: (self ask: authority to: #createHome)) withBlocksOf: 6 effects: 2 reserving: 5 and: 2).
			home := TesseraHome spawnWith: configuration log: log.
			rootRef := self ask: home to: #open.
			self stocked ]
		before: [ #() ]
		turns: [ { { #submit:. { self attempt: #stock:count: with: { 'gadget'. 2 } token: 't' } }. { #submit:. { self attempt: #ship:of: with: { 1. 'widget' } token: 'v' } } } ]
		others: [ { { #submit:. { self attempt: #stock:count: with: { 'thing'. 2 } token: 'u' } }. { #submit:. { self attempt: #ship:of: with: { 1. 'widget' } token: 'w' } } } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testARangeThatIsRetired [
	self
		everyStepFrom: [
			self stocked.
			self sessionsClosedAtTheAuthority.
			self passADay.
			self tell: home all: { { #retireDue. #() } } ]
		before: [ #() ]
		turns: [ { { #compactDue. #() } } ]
		others: [ { { #compactDue. #() } } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testEverythingDueWithACertifiedSession [
	self
		everyStepFrom: [
			self stocked.
			self sessionsClosedAtTheAuthority.
			self passADay ]
		before: [ { self observationDue } ]
		turns: [ { { #takeDueWork. #() } } ]
		others: [ { { #takeDueWork. #() } } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testAClosureByTheAuthoritysWord [
	"A caller presents the certification itself."
	| word |
	word := [ ((authority request: #closedRunsFrom:limit: with: 1 with: 10) observation value first) first ].
	self
		everyStepFrom: [
			self stocked.
			(authority request: #closeSession:requestedBy: with: session with: caller) observation value ]
		before: [ #() ]
		turns: [ { { #closeSession:. { TesseraSessionClose session: session requester: nil statement: word value } } } ]
		others: [ { self reserve: 'u'. { #commitRangeClose:. { { 2. TesseraSha384 digestOf: #[1]. session. session } } } } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testWakesAndAnswersBetweenRequests [
	"A due retry of the dispatch, the recipient's answer, a wake of the checkpoint and one for room, and a request in between, as their messages come."
	self
		everyStepFrom: [ self shippedAndThen: #(1) ]
		before: [ { self answer: #(#authorized 1) to: #authorize: } ]
		turns: [ {
			{ #wake:. { #(#checkpoint) } }.
			self reserve: 't'.
			self answer: #(#created #[1]) to: #deliver:.
			{ #wake:. { #(#room) } } } ]
		others: [ { self change: 3. self reserve: 't' } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testFourKindsOfDeliveriesInOneTurn [
	"A request, a look-up, a query and a closure, as a node hands them over together."
	| key |
	key := [ :token | (self reserve: token) last first ].
	self
		everyStepFrom: [ self stocked ]
		before: [ { self observationDue } ]
		turns: [ {
			{ #worldServe:. { { { key value: 't'. #submit:. nil }. { key value: 'u'. #lookUp:. nil }. { self query last first. #query:. nil }. { self close last first. #closeSession:. nil } } } }.
			{ #worldServe:. { #() } }. { #worldServe:. { #() } }. { #worldServe:. { #() } }. { #worldServe:. { #() } } } ]
		others: [ { self reserve: 'u'. self close } ]
]

{ #category : #tests }
TesseraEveryStepTest >> testAnAnswerAfterARequest [
	"The journal authorized attempt 1, and its answer waits behind a request. Another leader finds the effect unresolved, or resolved, before the request makes the home ready anew."
	{ #(4). #(3) } do: [ :codes |
		self
			everyStepFrom: [ self shippedAndThen: #(1) ]
			before: [ #() ]
			turns: [ { self reserve: 't'. self answer: #(#authorized 1) to: #authorize: } ]
			others: [ codes collect: [ :each | self change: each ] ] ]
]
