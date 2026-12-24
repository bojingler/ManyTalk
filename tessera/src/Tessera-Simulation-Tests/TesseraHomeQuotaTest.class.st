"The per-home storage quota (TESSERA §1.1.2 'Size': 'A home at its quota refuses admission that would grow it'; §2.4 'Admission is budgeted in bytes and work'; Appendix A, Per-home quota; TM6's slice 6i2): two homes in one simulated group of three whose stores have a quota Q of 64,000 bytes, so that a home's quota is 8,000 and the group's normal high-water mark 44,800 (reported, as a gate run must; the profile's are 8 GiB, 1 GiB and 70%). A home takes of its quota the bytes of its log and what its next checkpoint copy can take (TesseraStorageAccount). The cases: with checkpoint storage withheld one home fills its quota and is refused what would grow it — NotAdmitted(ResourceExhausted), nothing recorded —, under this leader and the next, while it is still read and its neighbour, whose quota it does not touch, commits; a home that its own state fills, its log dropped, stays refused and stays read until retirement makes it smaller, and then the refused request commits under its key; a home that its logged reads fill is read again once the refusal has had both homes checkpoint; and a neighbour that is quiet, whose old copy keeps the log, holds no room back from a busy home."
Class {
	#name : #TesseraHomeQuotaTest,
	#superclass : #TesseraManyHomesCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraHomeQuotaTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture)
]

{ #category : #running }
TesseraHomeQuotaTest >> configure: aConfiguration [
	"Ticks of 6.4 s, T_retire 60 s and an inclusion lag bound of 12.8 s, as TesseraStorageClassTest scales them."
	^ (aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000
]

{ #category : #helpers }
TesseraHomeQuotaTest >> fill: aPlace [
	"Requests that grow home aPlace, token after token, until one is refused; answers { the tokens committed. the refused token. its response }, the last two nil where none was within 20."
	| done var refused var token |
	done := OrderedCollection new.
	1 to: 20 do: [ :i |
		refused isNil ifTrue: [ | response |
			response := self grow: 'g' , i printString attempt: 1 home: aPlace.
			response isCommitted
				ifTrue: [ done add: 'g' , i printString ]
				ifFalse: [
					refused := response.
					token := 'g' , i printString ] ] ].
	^ { done asArray. token. refused }
]

{ #category : #helpers }
TesseraHomeQuotaTest >> fillState: aPlace [
	"As fill:, but wherever a request is refused both homes are checkpointed, so that the logs are dropped and the account knows how large the home is, and the request is tried again: answers { the tokens committed. the token refused then too. its response }."
	| done var refused var token |
	done := OrderedCollection new.
	1 to: 20 do: [ :i |
		refused isNil ifTrue: [ | var response |
			response := self grow: 'g' , i printString attempt: 1 home: aPlace.
			response isCommitted ifFalse: [
				self checkpoint: 1.
				self checkpoint: 2.
				response := self grow: 'g' , i printString attempt: 2 home: aPlace ].
			response isCommitted
				ifTrue: [ done add: 'g' , i printString ]
				ifFalse: [
					refused := response.
					token := 'g' , i printString ] ] ].
	^ { done asArray. token. refused }
]

{ #category : #helpers }
TesseraHomeQuotaTest >> grow: aToken attempt: anInteger home: aPlace [
	"A request whose result of 500 bytes home aPlace keeps in its completion and in its receipt."
	^ self submit: #bytesOfSize: with: #(500) token: aToken attempt: anInteger home: aPlace
]

{ #category : #running }
TesseraHomeQuotaTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #running }
TesseraHomeQuotaTest >> storeQuota [
	"Q scaled to 64,000 bytes: a home's quota 8,000, three or four requests of 500 bytes' result."
	^ 64000
]

{ #category : #tests }
TesseraHomeQuotaTest >> testAFullHomeIsRefusedWhileItsNeighbourCommits [
	"§1.1.2 'Size' and §2.4, checkpoint storage withheld from every voter: the first home's requests fill its quota while the group is far from its high-water mark, and the next is NotAdmitted(ResourceExhausted) and recorded nowhere; the home is still read, by a query, a lookup and a retry; its neighbour commits what would have grown the first home, before and after a change of leader, whose account refuses the first home alike."
	| filled use |
	self withholdAll: true.
	self assert: (self submit: #stock:count: with: #('x' 3) token: 's1' attempt: 1 home: 1) isCommitted.
	self assert: (self submit: #stock:count: with: #('x' 5) token: 's2' attempt: 1 home: 2) isCommitted.
	filled := self fill: 1.
	self assert: filled first size >= 2.
	self assert: filled last kind equals: #notAdmitted.
	self assert: filled last text equals: #ResourceExhausted.
	use := self useOf: 1.
	self assert: use first + use last <= self homeShare.
	self assert: use first + use last + 2300 > self homeShare description: 'the home''s quota is in fact full'.
	self assert: self groupUse * 2 < self groupShare description: 'the group is far from its high-water mark'.
	self assert: (self lookUp: #bytesOfSize: with: #(500) token: (filled at: 2) home: 1) kind equals: #unrecorded.
	self assert: (self query: #countOf: with: #('x') home: 1) result equals: 3.
	self assert: (self grow: filled first first attempt: 2 home: 1) isCommitted description: 'a retry of a recorded request is answered its record'.
	self assert: (self grow: 'n1' attempt: 1 home: 2) isCommitted.
	self fault: { #crash. self leader } asReadOnlyCopy.
	self runFor: 3000.
	self assert: (self grow: (filled at: 2) attempt: 2 home: 1) text equals: #ResourceExhausted.
	self assert: (self query: #countOf: with: #('x') home: 1) result equals: 3.
	self assert: (self grow: 'n2' attempt: 1 home: 2) isCommitted.
	self assert: (self query: #countOf: with: #('x') home: 2) result equals: 5.
	self assert: (self digestsAt: 1) asSet size equals: 1.
	self assert: (self digestsAt: 2) asSet size equals: 1
]

{ #category : #tests }
TesseraHomeQuotaTest >> testAHomeItsStateFillsIsReadUntilRetirementMakesRoom [
	"§1.1.2 'Size' and §2.4: with checkpoints kept, the first home is filled by what it holds — its completions, each with its receipt —, not by its log, which the voters dropped. What would grow it is refused, its reads are answered, and its neighbour commits. Once its completions are retired (§1.5) the home is smaller, which its next copy shows: the refused request, sent again, is refused once more, which asks for that copy (TesseraHome askForRoom), and then commits under its key; a retired one is answered RetiredRequest."
	| filled use after |
	self assert: (self submit: #stock:count: with: #('x' 3) token: 's1' attempt: 1 home: 1) isCommitted.
	filled := self fillState: 1.
	self assert: filled last notNil.
	self assert: filled last text equals: #ResourceExhausted.
	use := self useOf: 1.
	self assert: use first < 500 description: 'the home''s log was dropped'.
	self assert: (use at: 2) * 2 > self homeShare description: 'the home itself fills its quota'.
	self assert: (self query: #countOf: with: #('x') home: 1) result equals: 3.
	self assert: (self grow: 'n1' attempt: 1 home: 2) isCommitted.
	self runFor: 120000.
	self assert: (self grow: (filled at: 2) attempt: 3 home: 1) text equals: #ResourceExhausted.
	self runFor: self roundTicks.
	after := self useOf: 1.
	self assert: (after at: 2) * 2 < (use at: 2) description: 'the retired completions left the home''s copy'.
	self assert: (self grow: (filled at: 2) attempt: 4 home: 1) isCommitted.
	self assert: (self grow: filled first first attempt: 2 home: 1) kind equals: #retiredRequest.
	self assert: (self query: #countOf: with: #('x') home: 1) result equals: 3.
	self assert: (self digestsAt: 1) asSet size equals: 1
]

{ #category : #tests }
TesseraHomeQuotaTest >> testTheQuotasOfAScaledStore [
	"Appendix A's ratios hold at every Q (TesseraProfile homeShareOf:, storageShareOf:quota:): a home's quota is an eighth, less than the 15% kept for a new copy, and eight homes' quotas pass the group's high-water mark of 70%, which then binds."
	self assert: self homeShare equals: 8000.
	self assert: self groupShare equals: 44800.
	self assert: (TesseraProfile homeShareOf: TesseraProfile storageQuota) equals: TesseraProfile homeQuota.
	self assert: self homeShare < (TesseraProfile storageShareOf: #recovery quota: self storeQuota).
	self assert: self homeShare * 8 > self groupShare.
	self assert: (self homeStorage collect: [ :each | each first ]) asArray equals: homes
]

{ #category : #helpers }
TesseraHomeQuotaTest >> roundTicks [
	"How long a caller waits after a refusal for want of room before it sends again: more than the tick interval of 6.4 s in which the homes that are behind checkpoint (TesseraHome askForRoom), and their copies' qualifying."
	^ 10000
]

{ #category : #tests }
TesseraHomeQuotaTest >> testAHomeItsReadsFillIsReadAgain [
	"§7.3 'General resource exhaustion test', item 4: status lookups and strict reads, each logging its observation, fill the first home's quota, and the next read is Unavailable(ResourceExhausted). Nothing at the home waits for an inclusion, so no checkpoint would come by itself; the refusal asks for room, both homes checkpoint, the voters drop their logs, and the read is answered again."
	| refused before |
	self assert: (self submit: #stock:count: with: #('x' 3) token: 's1' attempt: 1 home: 1) isCommitted.
	self assert: (self submit: #stock:count: with: #('x' 5) token: 's2' attempt: 1 home: 2) isCommitted.
	self runFor: 30000.
	refused := self readUntilRefused: 1.
	self assert: refused notNil description: 'the reads fill the home''s quota'.
	self assert: refused text equals: #ResourceExhausted.
	before := (self useOf: 1) first.
	self assert: before + 100 > self homeShare description: 'the home''s log is what fills its quota'.
	self runFor: self roundTicks.
	self assert: (self useOf: 1) first * 2 < before description: 'its log was dropped'.
	self assert: (self query: #countOf: with: #('x') home: 1) result equals: 3.
	self assert: (self query: #countOf: with: #('x') home: 2) result equals: 5
]

{ #category : #tests }
TesseraHomeQuotaTest >> testAQuietNeighbourHoldsNoRoomBack [
	"A store drops its log only through the oldest copy among its homes' (§5.1, L1012). The second home is quiet once it is checkpointed, and would cut no other copy by itself; the first home goes on writing one item anew, whose label is long, so that its log fills its quota again and again. Each refusal has the quiet home checkpoint too, so that every request commits, at the latest when it is sent again after the round."
	| refusals |
	refusals := OrderedCollection new.
	self assert: (self submit: #stock:count: with: #('x' 5) token: 's2' attempt: 1 home: 2) isCommitted.
	self runFor: 30000.
	1 to: 8 do: [ :i | | token first |
		token := 'w' , i printString.
		first := self submit: #stock:count: with: { self longLabel. i } token: token attempt: 1 home: 1.
		first isCommitted ifFalse: [
			self assert: first text equals: #ResourceExhausted.
			refusals add: i.
			self runFor: self roundTicks.
			self assert: (self submit: #stock:count: with: { self longLabel. i } token: token attempt: 2 home: 1) isCommitted description: 'the refused request commits after the round' ] ].
	self assert: refusals size >= 2 description: 'the home''s quota was reached more than once'.
	self assert: (self query: #countOf: with: { self longLabel } home: 1) result equals: 36.
	self assert: (self query: #countOf: with: #('x') home: 2) result equals: 5.
	self assert: (self digestsAt: 1) asSet size equals: 1.
	self assert: (self digestsAt: 2) asSet size equals: 1
]

{ #category : #helpers }
TesseraHomeQuotaTest >> longLabel [
	"An item's label of 300 characters, which an entry that names the item carries: a shipment sent as a query, whose failure says of what there is not enough, and a transition that writes the item anew."
	^ String new: 300 withAll: $x
]

{ #category : #helpers }
TesseraHomeQuotaTest >> readUntilRefused: aPlace [
	"Eight status lookups of keys never used and a strict read of the item 'x' delivered to home aPlace at once, round after round, each logging its observation, until the read is refused; answers its response, or nil where none was within 60 rounds."
	1 to: 60 do: [ :round | | queue read |
		1 to: 8 do: [ :i | self deliver: (self attempt: #bytesOfSize: with: #(1) token: 'u' , round printString , '-' , i printString attempt: 1 home: aPlace) operation: #lookUp: home: aPlace ].
		queue := self deliver: (self queryBytes: #countOf: with: #('x') home: aPlace) operation: #query: home: aPlace.
		self runFor: 500.
		read := self answerFrom: queue.
		read kind = #unavailable ifTrue: [ ^ read ] ].
	^ nil
]
