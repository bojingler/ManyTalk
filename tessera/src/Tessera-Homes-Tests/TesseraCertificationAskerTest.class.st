"A leader's memory of its requests for certification (TesseraCertificationAsker; TESSERA §1.5 L879, Appendix A L3356, §7.3 L2550; TM6's slice 6c): when it asks, what resets the count, one request at a time, pages, pending certifications, and the broken variant that keeps the count."
Class {
	#name : #TesseraCertificationAskerTest,
	#superclass : #TestCase,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #tests }
TesseraCertificationAskerTest >> testAnUnansweredRequestIsGivenUpAtTheIntervalAndATermBeginsAfresh [
	| asker first |
	asker := TesseraCertificationAsker new.
	first := asker askedAt: 10.
	self deny: (asker isDueAt: 109 every: 100 count: 0).
	self assert: (asker isDueAt: 110 every: 100 count: 0).
	asker askedAt: 110.
	self deny: (asker answered: first) description: 'the request given up is not awaited'.
	asker addPending: #(#[1] 1001 1002).
	asker beginTerm.
	self assert: asker outstanding isNil.
	self deny: asker hasPending.
	self assert: (asker isDueAt: 111 every: 100 count: 0) description: 'a new leader asks at once'
]

{ #category : #tests }
TesseraCertificationAskerTest >> testItAsksAtReadinessAtTheIntervalAndPastTheCount [
	"L879: a new leader asks once when it is ready; then at the interval, or at once past the count with none outstanding; the count runs from the last request, whatever the answer."
	| asker token |
	asker := TesseraCertificationAsker new.
	self assert: (asker isDueAt: 0 every: 100 count: 2).
	token := asker askedAt: 0.
	self deny: (asker isDueAt: 50 every: 100 count: 2).
	3 timesRepeat: [ asker noteClosedOutsideCoverage ].
	self deny: (asker isDueAt: 50 every: 100 count: 2) description: 'one request at a time'.
	self deny: (asker answered: token + 1).
	self assert: (asker answered: token).
	self deny: (asker answered: token) description: 'answered once'.
	self assert: (asker isDueAt: 50 every: 100 count: 2) description: 'past the count'.
	asker askedAt: 50.
	self assert: asker count equals: 0.
	asker answered: asker outstanding.
	2 timesRepeat: [ asker noteClosedOutsideCoverage ].
	self deny: (asker isDueAt: 60 every: 100 count: 2) description: 'at the count, not past it'.
	self assert: (asker isDueAt: 150 every: 100 count: 2) description: 'at the interval'.
	self assert: asker asks equals: 2
]

{ #category : #tests }
TesseraCertificationAskerTest >> testPagesAndPendingCertifications [
	| asker token page |
	asker := TesseraCertificationAsker new.
	token := asker askedAt: 0.
	asker noteClosedOutsideCoverage.
	self assert: (asker answered: token).
	page := asker continueAt: 5.
	self assert: asker askedAt equals: 0.
	self assert: asker count equals: 1.
	self assert: (asker answered: page).
	asker addPending: #(#[1] 1001 1002).
	asker addPending: #(#[2] 1004 1004).
	self assert: (asker takePending collect: [ :each | each at: 2 ]) asArray equals: #(1001 1004) asArray.
	self deny: asker hasPending.
	asker addPending: #(#[3] 1007 1009).
	asker putBack: { #(#[2] 1004 1004) }.
	self assert: (asker takePending collect: [ :each | each at: 2 ]) asArray equals: #(1004 1007) asArray
]

{ #category : #tests }
TesseraCertificationAskerTest >> testTheBrokenVariantKeepsTheCount [
	"§7.3 L2550, L2975: a home whose request does not reset the count asks again at every closure while the sessions closed at the home stay open at the authority."
	| asker |
	asker := TesseraCertificationAsker new.
	asker keepsCount: true.
	asker answered: (asker askedAt: 0).
	3 timesRepeat: [ asker noteClosedOutsideCoverage ].
	asker answered: (asker askedAt: 1).
	self assert: asker count equals: 3.
	self assert: (asker isDueAt: 2 every: 100 count: 2)
]
