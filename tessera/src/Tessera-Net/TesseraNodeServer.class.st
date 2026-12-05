"I serve one home to callers in other processes over loopback connections (milestone TM3's first slice): each connection carries frames (TesseraFrames), one delivery in and its answer out (TesseraWire), until the caller closes it. A delivery goes to the home's actor as a caller in the home's own image would send it — submit:, lookUp:, query:references: —, and its response goes back; hello answers the facts a caller builds its keys and bindings from, { timeline. homeId. rootOid }; session: asks the identity authority to issue a session to a caller (Phase 0's single authority, §6.4): its actor in my image (home:authority:facts:port:), or since TM4's slice 4f4 its process, on whose port I relay each session through a connection of its own (home:authorityPort:facts:port:; TesseraAuthorityClient, answerMillis), refusing it as 'the identity authority is unavailable' when no connection is made or no answer comes (§7.2 L2371); entriesFrom: answers the group's committed log as the home's replica has it, a harness's evidence for the checker (T27). Until TM7's security layer anyone may ask for either. A frame that cannot be read ends its connection; a delivery the wire does not know is answered with a refusal (answerTo:, answerFor:). serveConnections: serves that many connections one after the other; serveUntilStopped serves until the process ends. I run in the process that serves, never in the home's actor.

A node that runs replicas of several homes of its group serves them all (TM5's slice 5i1; homes:authorityPort:port:): homes holds { replica. facts. mark } for each, in the order the homes opened, and a delivery goes to the home it names (TesseraWire delivery:toHome:), or to the first where it names none, as a caller of one home sends them; a delivery naming a home I serve no replica of is refused. A node of one home holds one.

A replica a node's loop drives is marked #queued (homes:authorityPort:port:; TM5's slice 5i2): its turns are taken as a simulated group's are, so a request, a status lookup and a strict query without references go into its queue with a reference to a reply cell (TesseraHome worldServe:), and my task waits on the cell, at most answerMillis, for the turn that answers it — the one it arrived in, or one after a staging of its declared dependencies (strict:operation:at:); no answer within the bound is answered with a refusal. A home on a local log (home:authority:facts:port:), whose turns nothing drives, is served at once, as before."
Class {
	#name : #TesseraNodeServer,
	#superclass : #IdentityObject,
	#instVars : [ 'homes', 'authority', 'authorityPort', 'listener' ],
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
	self setHomes: { { aHome. someFacts } } authority: anAuthority authorityPort: nil listener: aListener
]

{ #category : #serving }
TesseraNodeServer >> currentFacts [
	"The facts of the first home I serve (currentFactsOf:)."
	^ self currentFactsOf: homes first
]

{ #category : #serving }
TesseraNodeServer >> answerFor: aDelivery [
	"The answer's bytes to a delivery the wire read, { selector. its arguments } and the home it names, if any (servedFor:): the home's facts, a session's statement (sessionFor:), the committed entries (a harness's evidence, T27), or the home's response; a refusal for a home I serve no replica of. At a replica a node's loop drives (#queued), a request and a status lookup, and a strict query that names no references, go into the home's queue as a simulated caller's do and are answered on a reply cell, in whichever later turn the home answers them, after a staging of declared dependencies too (strict:operation:at:; TM5's slice 5i2); a query with references, and every delivery to a home on a local log, are served at once, staging nothing."
	| selector arguments served |
	selector := aDelivery first.
	arguments := aDelivery at: 2.
	served := self servedFor: (aDelivery size > 2 ifTrue: [ aDelivery at: 3 ] ifFalse: [ nil ]).
	served isNil ifTrue: [ ^ TesseraWire errorBytes: 'no replica of home ' , (aDelivery at: 3) printString , ' on this node' ].
	selector = #hello ifTrue: [ ^ TesseraWire helloBytes: (self currentFactsOf: served) ].
	selector = #session: ifTrue: [ ^ TesseraWire sessionBytes: (self sessionFor: arguments first) ].
	selector = #entriesFrom: ifTrue: [ ^ TesseraWire entriesBytes: (served first request: #committedEntriesFrom: with: arguments first) observation value ].
	(served at: 3) = #queued ifTrue: [
		(#(#submit: #lookUp:) includes: selector) ifTrue: [ ^ self responseBytesOf: (self strict: arguments first operation: selector at: served first) ].
		(selector = #query:references: and: [ (arguments at: 2) isEmpty ]) ifTrue: [ ^ self responseBytesOf: (self strict: arguments first operation: #query: at: served first) ] ].
	^ TesseraWire responseBytes: (served first request: selector withArguments: arguments) observation value
]

{ #category : #serving }
TesseraNodeServer >> sessionFor: aCallerName [
	"The statement of a session issued to aCallerName (its bytes): by the authority's actor, or relayed to the authority's process through a connection of its own; TesseraAuthorityUnavailable when no connection is made or no answer comes (§7.2 L2371), TesseraAuthorityRefused when the authority refuses."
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
	self setHomes: { { aHome. someFacts } } authority: nil authorityPort: aPort listener: aListener
]

{ #category : #'instance creation' }
TesseraNodeServer class >> home: aHome authorityPort: anAuthorityPort facts: someFacts port: aPort [
	"Serve aHome (an actor's reference) on the loopback port aPort, 0 for one the system chooses, relaying sessions to the identity authority's process on anAuthorityPort (TM4's slice 4f4); someFacts as home:authority:facts:port: takes them."
	^ self new setHome: aHome authorityPort: anAuthorityPort facts: someFacts listener: (NetListener on: aPort)
]

{ #category : #'instance creation' }
TesseraNodeServer class >> homes: someHomes authorityPort: anAuthorityPort port: aPort [
	"Serve the homes of someHomes, { replica (an actor's reference). facts } each in the order they opened, facts as home:authority:facts:port: takes them, on the loopback port aPort, 0 for one the system chooses, relaying sessions to the identity authority's process on anAuthorityPort (TM5's slice 5i1). The replicas are a node loop's, which takes their turns as a simulated world does, so that their strict deliveries go into their queues and are answered on a reply cell (answerFor:; TM5's slice 5i2); a home on a local log (home:authority:facts:port:) is served at once."
	^ self new
		setHomes: (someHomes collect: [ :each | { each first. each at: 2. #queued } asReadOnlyCopy ]) asArray
		authority: nil
		authorityPort: anAuthorityPort
		listener: (NetListener on: aPort)
]

{ #category : #serving }
TesseraNodeServer >> currentFactsOf: aServed [
	"{ timeline. homeId. rootOid } of the home aServed, { replica. facts }: the root's OID as I was given it, or, given none, as the home's replica holds it once it has applied the home's opening, nil before — a node in a process of its own learns its root from its log (slice 3c)."
	| facts reference |
	facts := aServed at: 2.
	(facts at: 3) isNil ifFalse: [ ^ facts ].
	reference := (aServed first request: #rootReference) observation value.
	^ { facts first. facts at: 2. reference isNil ifTrue: [ nil ] ifFalse: [ reference oid ] } asReadOnlyCopy
]

{ #category : #serving }
TesseraNodeServer >> servedFor: aHomeOrNil [
	"{ replica. facts } of the home aHomeOrNil, the first for nil; nil for a home I serve no replica of."
	aHomeOrNil isNil ifTrue: [ ^ homes first ].
	^ homes detect: [ :each | ((each at: 2) at: 2) = aHomeOrNil ] ifNone: [ nil ]
]

{ #category : #initialization }
TesseraNodeServer >> setHomes: someHomes authority: anAuthority authorityPort: aPort listener: aListener [
	"someHomes are { replica. facts } each, with #queued as a third element for a replica a node's loop drives, whose strict deliveries I hand to its queue (answerFor:; TM5's slice 5i2)."
	homes := (someHomes collect: [ :each |
		{ each first. (each at: 2) asReadOnlyCopy. each size > 2 ifTrue: [ each at: 3 ] ifFalse: [ nil ] } asReadOnlyCopy ]) asArray asReadOnlyCopy.
	authority := anAuthority.
	authorityPort := aPort.
	listener := aListener
]

{ #category : #serving }
TesseraNodeServer >> strict: aRequest operation: aSelector at: aReplica [
	"The home's response to one strict delivery (TM5's slice 5i2): handed to aReplica as a simulated world hands it (TesseraHome worldServe:), { request. operation. a reference to a reply cell }, and answered on the cell by the turn that answers it (TesseraNodeLogPort reply:delivery:) — the turn it arrived in, or one after a staging of its declared dependencies, an observation of publication or a lookup; nil where no answer comes within answerMillis, a replica gone with its loop."
	| cell deadline |
	cell := SharedQueue new: 1.
	aReplica send: #worldServe: withArguments: { { { aRequest. aSelector. cell reference } asReadOnlyCopy } asReadOnlyCopy }.
	deadline := SystemClock continuousMicros // 1000 + self class answerMillis.
	[ cell isEmpty ] whileTrue: [
		SystemClock continuousMicros // 1000 > deadline ifTrue: [ ^ nil ].
		SystemClock sleepMillis: 1 ].
	^ cell next
]

{ #category : #serving }
TesseraNodeServer >> responseBytesOf: aResponseOrNil [
	"The wire's bytes of a home's response, or a refusal where none came (strict:operation:at:)."
	aResponseOrNil isNil ifTrue: [ ^ TesseraWire errorBytes: 'no answer from the home within ' , self class answerMillis printString , ' ms' ].
	^ TesseraWire responseBytes: aResponseOrNil
]

{ #category : #bounds }
TesseraNodeServer class >> answerMillis [
	"How long a server's task waits for a home's answer to a strict delivery before it answers a refusal (strict:operation:at:; TM5's slice 5i2): 50 s, below a caller's own wait (TesseraNodeClient answerMillis, 60 s), so that the caller hears the refusal rather than giving up on its connection."
	^ 50000
]
