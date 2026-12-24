"TESSERA §1.2's example across processes (milestone TM3's first slice; decision T21's moment; over channels since TM7's slice 7d), the caller's side, class side only: what an application's process does to ask a deployment. The identity authority and a node that serves the stock run in processes of their own (TesseraAuthorityMain, TesseraNodeMain); I run in a third, on a machine that is certified for the caller alice (TesseraTrustSetup, roles: { TesseraTrustRecords caller: 'alice' utf8Encoded }):

	manytalk run --project tessera --kernel corpus --build-dir <b> --data-dir <d> --keys-dir <k> --connect 7400 --connect 7411 --eval 'TesseraNodeExample exchangeWithNode: ''node-1'' port: 7411 authorityPort: 7400'

A process connects only to its own listeners and to the ports granted when it starts (decision T32). I ask the authority for a session and the node for the facts of its home, replenish the stock by two under one key, retry the key and read the count, and answer the line 'committed 2; retry same receipt true; read 2': the request ran once, its retry was answered from the record (§1.4), the read follows it (§2.3)."
Class {
	#name : #TesseraNodeExample,
	#superclass : #IdentityObject,
	#category : 'Tessera-Examples'
}

{ #category : #calling }
TesseraNodeExample class >> exchangeWithNode: aMachineName port: aPort authorityPort: anAuthorityPort [
	"The exchange, with the node on the machine aMachineName: a line saying what was answered."
	| keeper connections alice authority statement client facts first again read |
	keeper := TesseraCredentialKeeper startOn: SystemData suite: TesseraSignedSuite new at: anAuthorityPort telling: [ :why | Transcript show: why; cr ].
	connections := keeper connections.
	alice := TesseraTrustRecords caller: 'alice' utf8Encoded.
	authority := TesseraAuthorityClient to: keeper store issuerMachine port: anAuthorityPort role: alice over: connections within: 20000.
	authority isNil ifTrue: [ ^ 'no channel to the authority at port ' , anAuthorityPort printString ].
	statement := authority sessionFor: 'alice'.
	authority close.
	client := TesseraNodeClient to: aMachineName utf8Encoded port: aPort role: alice peerRole: (TesseraTrustRecords replicaOfGroup: 1) over: connections within: 20000.
	client isNil ifTrue: [ ^ 'no channel to the node at port ' , aPort printString ].
	facts := self factsFrom: client.
	first := client submit: (TesseraNodeClient attemptFor: facts send: #replenish: with: #(2) caller: 'alice' statement: statement token: 'tm3-first' attempt: 1).
	again := client submit: (TesseraNodeClient attemptFor: facts send: #replenish: with: #(2) caller: 'alice' statement: statement token: 'tm3-first' attempt: 2).
	read := client query: (TesseraNodeClient queryFor: facts send: #count with: #()) references: #().
	client close.
	(first isCommitted and: [ read kind = #read ]) ifFalse: [ ^ 'unexpected: ' , first kind , ' ' , again kind , ' ' , read kind ].
	^ 'committed ' , first result printString , '; retry same receipt ' , (again receipt = first receipt) printString , '; read ' , read result printString
]

{ #category : #calling }
TesseraNodeExample class >> factsFrom: aClient [
	"{ timeline. homeId. rootOid } of the node's home, asked every 100 ms until the home is open and its replica holds the root."
	| var facts |
	facts := aClient hello.
	[ (facts at: 3) isNil ] whileTrue: [
		SystemClock sleepMillis: 100.
		facts := aClient hello ].
	^ facts
]
