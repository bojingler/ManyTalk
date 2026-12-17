"A node's link to the non-production journal's process (TesseraJournalLink; TM6's slice 6k2), driven by a probe in place of the node's loop (TesseraJournalLinkProbe): without a journal listening a call is answered #(#unavailable) at once and nothing is outstanding; over a real loopback connection to a journal's loop in the same image a call is answered with what the journal answered, an answer a full mailbox refuses is given again in the next pass, and a call outstanding when the journal's process ends is answered #(#lost). The connection's cases run in real time: skipped on manytalk test's virtual clock, as TesseraNodeLoopTest's loops are."
Class {
	#name : #TesseraJournalLinkTest,
	#superclass : #TestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraJournalLinkTest >> passes: aLoop link: aLink probe: aProbe until: aBlock [
	"The journal's loop and the node's link take their passes, 10 ms apart, until aBlock answers true or 5 s have passed; whether it did."
	| deadline |
	deadline := SystemClock monotonicMillis + 5000.
	[ aLoop isStopped ifFalse: [ aLoop pass ].
	  aLink readFor: aProbe.
	  aBlock value ifTrue: [ ^ true ].
	  SystemClock monotonicMillis < deadline ] whileTrue: [ SystemClock sleepMillis: 10 ].
	^ false
]

{ #category : #helpers }
TesseraJournalLinkTest >> sleepsInRealTime [
	"Whether a sleep here takes real time (TesseraNodeLoopTest sleepsInRealTime)."
	| began |
	began := SystemClock monotonicMillis.
	SystemClock sleepMillis: 50.
	^ SystemClock monotonicMillis - began >= 40
]

{ #category : #tests }
TesseraJournalLinkTest >> testACallIsAnsweredOverTheConnectionAndLostWithIt [
	| loop probe link |
	self sleepsInRealTime ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): the journal''s loop and the link poll real sockets' ].
	loop := TesseraJournalLoop records: TesseraJournalRecords inMemory recipient: #idempotent.
	loop listenOn: 0.
	probe := TesseraJournalLinkProbe new.
	link := TesseraJournalLink port: loop port.
	[ link want: { 7. #journal. #lookup:. #(7). 3 } for: probe.
	  self assert: (self passes: loop link: link probe: probe until: [ probe answers notEmpty ]).
	  self assert: probe answers equals: { { 7. 3. #(#unknown) } }.
	  self assert: link status equals: #(true 0 1).
	  probe refusing: true.
	  link want: { 7. #journal. #lookup:. #(8). 4 } for: probe.
	  self passes: loop link: link probe: probe until: [ loop notes size = 2 and: [ (link status at: 2) = 0 ] ].
	  self assert: probe answers size equals: 1.
	  probe refusing: false.
	  link readFor: probe.
	  self assert: probe answers last equals: { 7. 4. #(#unknown) }.
	  link want: { 7. #journal. #lookup:. #(9). 5 } for: probe.
	  loop stop.
	  self assert: (self passes: loop link: link probe: probe until: [ probe answers size = 3 ]).
	  self assert: probe answers last equals: { 7. 5. #(#lost) }.
	  self assert: link status equals: #(false 0 3) ]
		ensure: [
			loop isStopped ifFalse: [ loop stop ].
			link close ]
]

{ #category : #tests }
TesseraJournalLinkTest >> testACallWithoutAJournalIsAnsweredUnavailable [
	| probe link listener port |
	listener := NetListener on: 0.
	port := listener port.
	listener close.
	probe := TesseraJournalLinkProbe new.
	link := TesseraJournalLink port: port.
	link want: { 7. #journal. #authorize:. #(7). 3 } for: probe.
	self assert: probe answers equals: { { 7. 3. #(#unavailable) } }.
	self assert: link status equals: #(false 0 0)
]
