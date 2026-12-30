"Each reason for which a home refuses a delivery, NotAdmitted(reason) or Unavailable(reason), and whether the same delivery may be answered later (TesseraResponse mayComeLater), decided one by one from TESSERA. The reasons are read from the port's own methods, so that a new one fails here until it is decided too. Whoever hears of a refusal is offered to send again (TesseraUnavailable canSendAgain), or not, by what stands here."
Class {
	#name : #TesseraRefusalReasonsTest,
	#superclass : #TestCase,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraRefusalReasonsTest >> decided [
	"{ reason. whether the same delivery may be answered later. where TESSERA says so }."
	^ {
		{ #QueueFull. true. '§6.2, A full queue: which attempt waits outside, for as long as the queue is full' }.
		{ #BindingNotRetained. true. '§2.5: says nothing of the load, and the caller retries at once' }.
		{ #LeadershipLost. true. '§2.3, §7.2: a read of a deposed leader, which the next one serves' }.
		{ #ResourceExhausted. true. '§2.4: conforms only while the general budget is in fact full' }.
		{ #OutboxBacklogExceeded. true. '§2.4: while the items do not fit what is left of the quota' }.
		{ #AllocationExhausted. true. '§1.1.1, §2.5: until the identity authority gives a further range' }.
		{ #UnstagedDependency. true. '§2.5: conforms only while a declared dependency cannot be staged' }.
		{ #SessionUnverified. true. '§1.4, The refusal: this home cannot now establish the session; the same request is admitted once a statement verifies' }.
		{ #'LimitExceeded(openSessions)'. true. '§1.4, Open sessions: the same request is admitted once a recorded session closes at the home' }.
		{ #Unreconciled. true. '§6.4.3, steps 3 to 6: a restored home before its recovered baseline; the same request is admitted, and the same read served, once that is declared (the decision T94)' }.
		{ #'LimitExceeded(stagedBytes)'. false. '§1.2 rule 6: decided by the binding, at every attempt, while nothing is deleted (§4.3)' }.
		{ #'LimitExceeded(turnWork)'. false. '§1.3, §2.5: work that does not fit is owed no execution' }.
		{ #'LimitExceeded(instructionSet)'. false. 'edition 18 R5.7: an instruction outside the set' }.
		{ #'LimitExceeded(privateAllocation)'. false. '§1.3, §2.5' }.
		{ #'LimitExceeded(dependencySet)'. false. '§1.3, §2.5' }.
		{ #'LimitExceeded(effectsPerRequest)'. false. '§1.3, §2.5' }.
		{ #'LimitExceeded(effectBytes)'. false. '§1.3, §2.5' }.
		{ #'LimitExceeded(resultBytes)'. false. '§1.3, §2.5' }.
		{ #'LimitExceeded(transitionBytes)'. false. '§1.3, §2.5' }.
		{ #'LimitExceeded(entryBytes)'. false. '§1.3, §2.5' }.
		{ #'LimitExceeded(nesting)'. false. '§1.3, §2.5' }.
		{ #MutationRequiresRequest. false. '§1.1.4: a query that would change the home; a response of its own to a strict query' } }
]

{ #category : #reading }
TesseraRefusalReasonsTest >> literalsOf: aCompiledCode into: aCollection [
	"The literals of a method or a block, of its blocks too."
	aCompiledCode literals do: [ :each |
		(each isKindOf: CompiledBlock) ifTrue: [ self literalsOf: each into: aCollection ] ifFalse: [ aCollection add: each ] ].
	^ aCollection
]

{ #category : #reading }
TesseraRefusalReasonsTest >> isReason: aText [
	"Whether aText is written as a reason is: a capital, letters alone, and a bound in parentheses perhaps. CannotReturn is what the compiler notes in a method for a return out of a block."
	(aText notEmpty and: [ aText first >= $A and: [ aText first <= $Z ] ]) ifFalse: [ ^ false ].
	(aText allSatisfy: [ :each | each isLetter or: [ each = $( or: [ each = $) ] ] ]) ifFalse: [ ^ false ].
	^ (aText includes: $() = (aText last = $)) and: [ aText ~= 'CannotReturn' ]
]

{ #category : #reading }
TesseraRefusalReasonsTest >> reasonsIn: aMethod [
	"The reasons that aMethod gives: what is written as one in a method that makes a refusal, and the bound that bounding:during: is told."
	| literals names bindings found |
	literals := self literalsOf: aMethod into: OrderedCollection new.
	names := literals select: [ :each | each isString or: [ each isSymbol ] ].
	bindings := aMethod sourceCode includesSubstring: 'TesseraNotAdmitted new signal:'.
	(bindings or: [ aMethod selector == #reasonOfRefusal: or: [ #(#notAdmitted: #unavailable: #refusal:of:) anySatisfy: [ :each | names includes: each ] ] ]) ifFalse: [
		(names includes: #bounding:during:) ifFalse: [ ^ #() ].
		^ self boundsAmong: names ].
	found := (names select: [ :each | self isReason: each asString ]) collect: [ :each | each asString asSymbol ].
	^ found , ((names includes: #bounding:during:) ifTrue: [ self boundsAmong: names ] ifFalse: [ #() ])
]

{ #category : #reading }
TesseraRefusalReasonsTest >> boundsAmong: someNames [
	^ (someNames select: [ :each | each isSymbol not and: [ each asString endsWith: 'Bytes' ] ])
		collect: [ :each | ('LimitExceeded(' , each asString , ')') asSymbol ]
]

{ #category : #reading }
TesseraRefusalReasonsTest >> given [
	"Every reason that a method of the port gives, the tests' own apart."
	| found |
	found := Set new.
	(Behavior withAllSubclassesOf: Object) do: [ :class | | package |
		package := (Behavior packageOf: class) ifNil: [ '' ] ifNotNil: [ :name | name asString ].
		((package startsWith: 'Tessera-') and: [ (package endsWith: '-Tests') not and: [ class ~~ TesseraResponse ] ]) ifTrue: [
			{ class. Behavior classSideOf: class } do: [ :side |
				(Behavior methodDictionaryOf: side) do: [ :method | found addAll: (self reasonsIn: method) ] ] ] ].
	^ found
]

{ #category : #tests }
TesseraRefusalReasonsTest >> testEachReasonComesLaterOrStaysAsItsSectionSays [
	"In both forms, and as the text that a response has when it came over the wire."
	self decided do: [ :each | | reason |
		reason := each first.
		{ TesseraResponse notAdmitted: reason. TesseraResponse unavailable: reason. TesseraResponse notAdmitted: reason asString } do: [ :response |
			self assert: response mayComeLater = (each at: 2) description: reason , ': ' , each last ].
		self assert: (TesseraResponse notAdmitted: reason) isSentAgainAtOnce equals: reason == #BindingNotRetained ]
]

{ #category : #tests }
TesseraRefusalReasonsTest >> testEveryReasonThatThePortGivesIsDecided [
	"A new reason is decided in decided, with its section, and stands in TesseraResponse class >> reasonsThatStay where it stays; one that is given no more goes from both."
	| decided given |
	decided := (self decided collect: [ :each | each first ]) asSet.
	given := self given.
	self assert: (given reject: [ :each | decided includes: each ]) asArray equals: { }.
	self assert: (decided reject: [ :each | given includes: each ]) asArray equals: { }.
	self assert: (TesseraResponse reasonsThatStay reject: [ :each | decided includes: each ]) asArray equals: { }
]

{ #category : #tests }
TesseraRefusalReasonsTest >> testTheKindsThatAreNoAnswer [
	"§1.4, §2.3: what says nothing of the request may be followed by an answer; an answer is one, and what is malformed or another caller's is admitted at no time."
	{ TesseraResponse outcomeUnknown. TesseraResponse redirect: nil. TesseraResponse redirect: 2. TesseraResponse noCachedValue } do: [ :each |
		self assert: each mayComeLater description: each printString ].
	{ TesseraResponse malformed: 'a key'. TesseraResponse unauthorized: 'another caller'. TesseraResponse conflict. TesseraResponse unrecorded: 7. TesseraResponse mutationRequiresRequest.
		TesseraResponse retired: #WasCommitted revision: 7. TesseraResponse closedSession: 3 revision: 7. TesseraResponse sessionRetired: nil revision: 7 } do: [ :each |
		self deny: each mayComeLater description: each printString ]
]
