"TesseraNodeServer and TesseraNodeClient over a loopback connection (hood item H4), in one image: the example's home served on a port the system chooses, and a caller on another connection that knows nothing of it but the port — it asks the node's facts and a session, builds its key and binding from them (TesseraRecords), and is answered as the home's actor answers a caller in its image: the request commits once, its retry answers the same receipt (§1.4), a strict query reads the result (§2.3). Across two processes the same exchange is decision T21's moment (TM3's harness, T30)."
Class {
	#name : #TesseraNodeServerTest,
	#superclass : #TestCase,
	#category : 'Tessera-Net-Tests'
}

{ #category : #tests }
TesseraNodeServerTest >> testACallerOnAnotherConnectionCommitsOnceAndReads [
	| deployment home authority facts cell cellRef served client hello statement session root key binding first again read log |
	deployment := TesseraExampleDeployment withStock: 0.
	home := deployment home.
	authority := deployment authority.
	facts := { deployment configuration timeline. deployment configuration home. deployment stock oid } asReadOnlyCopy.
	cell := SharedQueue new: 2.
	cellRef := cell reference.
	served := Task execute: [ | server |
		server := TesseraNodeServer home: home authority: authority facts: facts port: 0.
		(SharedQueue on: cellRef) nextPut: server port.
		server serveConnections: 1 ].
	client := TesseraNodeClient connectToPort: cell next.
	self assert: client notNil description: 'a connection to the node'.
	hello := client hello.
	self assert: hello equals: facts.
	statement := client sessionFor: 'alice'.
	session := (TesseraStatement fromSigned: statement) body first.
	root := TesseraQualifiedReference timeline: hello first oid: (hello at: 3).
	key := TesseraTce encode: (TesseraRecords keyTimeline: hello first home: (hello at: 2) caller: 'alice' utf8Encoded session: session token: 't1' utf8Encoded).
	binding := TesseraTce encode: (TesseraRecords bindingReceiver: root operation: (TesseraRecords sendOperation: #replenish:) arguments: #(2) preconditions: #() declared: (TesseraRecords declared: #())).
	first := client submit: (TesseraAttempt key: key binding: binding statement: statement attempt: 1).
	self assert: first isCommitted.
	self assert: first result equals: 2.
	again := client submit: (TesseraAttempt key: key binding: binding statement: statement attempt: 2).
	self assert: again receipt = first receipt description: 'the retry answers the same receipt (§1.4)'.
	read := client query: (TesseraTce encode: (TesseraRecords queryReceiver: root operation: (TesseraRecords sendOperation: #count) arguments: #() declared: #())) references: #().
	self assert: read kind equals: #read.
	self assert: read result equals: 2.
	log := client entriesFrom: 1.
	self assert: (log collect: [ :each | each fields ]) = (deployment entries collect: [ :each | each fields ]) description: 'the committed log crosses as the home has it, a harness''s evidence (T27)'.
	self assert: log last type equals: #strictObservation.
	client close.
	self assert: served value equals: 6.
	deployment close
]
