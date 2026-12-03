"I serve one home to callers in other processes over loopback connections (milestone TM3's first slice): each connection carries frames (TesseraFrames), one delivery in and its answer out (TesseraWire), until the caller closes it. A delivery goes to the home's actor as a caller in the home's own image would send it — submit:, lookUp:, query:references: —, and its response goes back; hello answers the facts a caller builds its keys and bindings from, { timeline. homeId. rootOid }; session: asks the identity authority to issue a session to a caller (Phase 0's single authority, §6.4): its actor in my image (home:authority:facts:port:), or since TM4's slice 4f4 its process, on whose port I relay each session through a connection of its own (home:authorityPort:facts:port:; TesseraAuthorityClient, answerMillis), refusing it as 'the identity authority is unavailable' when no connection is made or no answer comes (§7.2 L2386); entriesFrom: answers the group's committed log as the home's replica has it, a harness's evidence for the checker (T27). Until TM7's security layer anyone may ask for either. A frame that cannot be read ends its connection; a delivery the wire does not know is answered with a refusal (answerTo:, answerFor:). serveConnections: serves that many connections one after the other; serveUntilStopped serves until the process ends. I run in the process that serves, never in the home's actor."
Class {
	#name : #TesseraNodeServer,
	#superclass : #IdentityObject,
	#instVars : [ 'home', 'authority', 'authorityPort', 'facts', 'listener' ],
	#category : 'Tessera-Net'
}

{ #category : #'instance creation' }
TesseraNodeServer class >> home: aHome authority: anAuthority facts: someFacts port: aPort [
	"Serve aHome (an actor's reference) on the loopback port aPort, 0 for one the system chooses; someFacts are { timeline. homeId. rootOid }, rootOid nil when the home's replica is to tell it (currentFacts)."
	^ self new setHome: aHome authority: anAuthority facts: someFacts listener: (NetListener on: aPort)
]

{ #category : #bounds }
TesseraNodeServer class >> idleMillis [
	"How long a connection may wait for its next delivery before it is closed."
	^ 600000
]

{ #category : #serving }
TesseraNodeServer >> answerTo: somePayload [
	"The answer's bytes to one delivery (answerFor:). A delivery the home or the authority fails on is answered as a refusal naming the failure, and serving goes on (a node in a process serves until the process ends)."
	| delivery |
	delivery := [ TesseraWire deliveryFrom: somePayload ] on: TesseraFrameError do: [ :e | e return: nil ].
	delivery ifNil: [ ^ TesseraWire errorBytes: 'a delivery the wire does not know' ].
	^ [ self answerFor: delivery ]
		on: Error
		do: [ :e | e return: (TesseraWire errorBytes: 'the node failed on the delivery: ' , e class name , ': ' , (e messageText ifNil: [ '' ])) ]
]

{ #category : #serving }
TesseraNodeServer >> close [
	listener close
]

{ #category : #accessing }
TesseraNodeServer >> port [
	^ listener port
]

{ #category : #serving }
TesseraNodeServer >> serve: aSocket [
	"Answer every delivery aSocket carries until its caller closes it, a frame cannot be read or it stays idle past idleMillis; answer how many it carried."
	| var count |
	count := 0.
	[ [ true ] whileTrue: [
		TesseraFrames write: (self answerTo: (TesseraFrames readFrom: aSocket timeout: self class idleMillis)) on: aSocket.
		count := count + 1 ] ]
		on: NetError, TesseraFrameError
		do: [ :e | e return: nil ].
	aSocket close.
	^ count
]

{ #category : #serving }
TesseraNodeServer >> serveConnections: aCount [
	"Serve aCount connections one after the other, then stop listening; answer how many deliveries they carried."
	| var served |
	served := 0.
	aCount timesRepeat: [ served := served + (self serve: listener accept) ].
	listener close.
	^ served
]

{ #category : #serving }
TesseraNodeServer >> serveUntilStopped [
	"Serve connection after connection until the process ends."
	[ true ] whileTrue: [ self serve: listener accept ]
]

{ #category : #initialization }
TesseraNodeServer >> setHome: aHome authority: anAuthority facts: someFacts listener: aListener [
	home := aHome.
	authority := anAuthority.
	authorityPort := nil.
	facts := someFacts asReadOnlyCopy.
	listener := aListener
]

{ #category : #serving }
TesseraNodeServer >> currentFacts [
	"{ timeline. homeId. rootOid }: the root's OID as I was given it, or, given none, as the home's replica holds it once it has applied the home's opening, nil before — a node in a process of its own learns its root from its log (slice 3c)."
	| reference |
	(facts at: 3) isNil ifFalse: [ ^ facts ].
	reference := (home request: #rootReference) observation value.
	^ { facts first. facts at: 2. reference isNil ifTrue: [ nil ] ifFalse: [ reference oid ] } asReadOnlyCopy
]

{ #category : #serving }
TesseraNodeServer >> answerFor: aDelivery [
	"The answer's bytes to a delivery the wire read, { selector. its arguments }: the facts, a session's statement (sessionFor:), the committed entries (a harness's evidence, T27), or the home's response."
	| selector arguments |
	selector := aDelivery first.
	arguments := aDelivery at: 2.
	selector = #hello ifTrue: [ ^ TesseraWire helloBytes: self currentFacts ].
	selector = #session: ifTrue: [ ^ TesseraWire sessionBytes: (self sessionFor: arguments first) ].
	selector = #entriesFrom: ifTrue: [ ^ TesseraWire entriesBytes: (home request: #committedEntriesFrom: with: arguments first) observation value ].
	^ TesseraWire responseBytes: (home request: selector withArguments: arguments) observation value
]

{ #category : #serving }
TesseraNodeServer >> sessionFor: aCallerName [
	"The statement of a session issued to aCallerName (its bytes): by the authority's actor, or relayed to the authority's process through a connection of its own; TesseraAuthorityUnavailable when no connection is made or no answer comes (§7.2 L2386), TesseraAuthorityRefused when the authority refuses."
	| client |
	authorityPort isNil ifTrue: [ ^ (authority request: #issueSessionTo: with: aCallerName) observation value ].
	client := TesseraAuthorityClient connectToPort: authorityPort.
	client isNil ifTrue: [ ^ TesseraAuthorityUnavailable new signal: 'the identity authority is unavailable' ].
	^ [ [ client sessionFor: aCallerName ]
			on: NetError, TesseraFrameError
			do: [ :e | e return: (TesseraAuthorityUnavailable new signal: 'the identity authority is unavailable') ] ]
		ensure: [ client close ]
]

{ #category : #initialization }
TesseraNodeServer >> setHome: aHome authorityPort: aPort facts: someFacts listener: aListener [
	home := aHome.
	authority := nil.
	authorityPort := aPort.
	facts := someFacts asReadOnlyCopy.
	listener := aListener
]

{ #category : #'instance creation' }
TesseraNodeServer class >> home: aHome authorityPort: anAuthorityPort facts: someFacts port: aPort [
	"Serve aHome (an actor's reference) on the loopback port aPort, 0 for one the system chooses, relaying sessions to the identity authority's process on anAuthorityPort (TM4's slice 4f4); someFacts as home:authority:facts:port: takes them."
	^ self new setHome: aHome authorityPort: anAuthorityPort facts: someFacts listener: (NetListener on: aPort)
]
