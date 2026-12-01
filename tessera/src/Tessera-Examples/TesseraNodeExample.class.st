"TESSERA §1.2's example across two processes (milestone TM3's first slice; decision T21's moment), class side only. One process serves the example's home: manytalk run --project tessera --no-step-limit --eval 'TesseraNodeExample serveStock: 0 port: 7411' (TesseraNodeServer, until the process is stopped). Another is its caller: manytalk run --project tessera --connect 7411 --eval 'TesseraNodeExample exchangeWithPort: 7411', which is granted the node's port (decision T32: a process connects only to its own listeners and to the ports granted when it starts) and connects, asks the node's facts and a session, replenishes the stock by two under one key, retries the key and reads the count, and answers the line 'committed 2; retry same receipt true; read 2' — the request ran once, its retry was answered from the record (§1.4), the read follows it (§2.3). TM3's harness runs the pair (decision T30)."
Class {
	#name : #TesseraNodeExample,
	#superclass : #IdentityObject,
	#category : 'Tessera-Examples'
}

{ #category : #calling }
TesseraNodeExample class >> exchangeWithPort: aPort [
	"The caller's side, in another process: a line saying what the node answered."
	| client facts statement first again read |
	client := TesseraNodeClient connectToPort: aPort within: 20000.
	client ifNil: [ ^ 'no connection to port ' , aPort printString ].
	facts := client hello.
	statement := client sessionFor: 'alice'.
	first := client submit: (TesseraNodeClient attemptFor: facts send: #replenish: with: #(2) caller: 'alice' statement: statement token: 'tm3-first' attempt: 1).
	again := client submit: (TesseraNodeClient attemptFor: facts send: #replenish: with: #(2) caller: 'alice' statement: statement token: 'tm3-first' attempt: 2).
	read := client query: (TesseraNodeClient queryFor: facts send: #count with: #()) references: #().
	client close.
	(first isCommitted and: [ read kind = #read ]) ifFalse: [ ^ 'unexpected: ' , first kind , ' ' , again kind , ' ' , read kind ].
	^ 'committed ' , first result printString , '; retry same receipt ' , (again receipt = first receipt) printString , '; read ' , read result printString
]

{ #category : #serving }
TesseraNodeExample class >> serveStock: aCount port: aPort [
	"Deploy the example with aCount items here and serve its home on the loopback port aPort (0: one the system chooses) until the process ends; the Transcript says 'tessera node listening on <port>' once it listens, which manytalk run echoes on standard output as it is written."
	| deployment server |
	deployment := TesseraExampleDeployment withStock: aCount.
	server := TesseraNodeServer
		home: deployment home
		authority: deployment authority
		facts: { deployment configuration timeline. deployment configuration home. deployment stock oid }
		port: aPort.
	Transcript show: 'tessera node listening on ' , server port printString; cr.
	server serveUntilStopped
]
