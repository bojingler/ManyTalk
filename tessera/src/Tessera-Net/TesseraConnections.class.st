"I hold the connections of one process of a machine (TESSERA §6.5.4; the TESSERA session's TM7 design, slice 7d): what the machine trusts and shows for itself (TesseraMachineTrust), its pools of places (TesseraChannelPools), the ports it listens on, and every link it accepted or made (TesseraChannelLink). There is no other way to a socket: whatever TESSERA's processes say to each other passes over a channel on which both sides proved who they are. The one exception opens no channel: a machine asks the issuer to certify its key (askAt:millis:with:; §6.5.3, 'Enrollment'), and the identity authority's desk answers at its port (listenOn:admitting:whenOpen:desk:).

Where a machine listens is named by a place, here and wherever a message takes a port of TESSERA's processes: an Integer is a port of loopback, and a String names an address with its port as manytalk run --listen and --connect take them, '192.0.2.7:7401' or '[2001:db8::7]:7401' (decision T70; TM7's slice 7l). The process must have been started with it: --listen for its own place beyond loopback, --connect for each other one.

A loop calls step once in each of its passes. In one look at all my connections (NetSocket class readyAmong:timeoutMillis:) I find those that have something; then I accept, at most four at a door, move on the openings that something came for or whose deadline passed, and once a second look for a channel whose keys are an hour old and for one that is silent (tendAt:). Judging a peer costs signatures, so at most four openings end in one step, well or badly, and the others keep their turn. read:do: gives the loop the frames of the links it names, at most sixteen of each, and write:to: sends one, waiting for no peer: what a connection does not take goes out in my next passes, a peer that takes nothing for ten seconds loses its link alone, and one that asks and does not read its answers is not heard until it does (holdsBack:). connectTo:port:role:peerRole:millis: waits for nobody either: the link is there at once, and its connection is made while the loop goes on. wait:millis:, on my class, lets a loop, or several of one process, rest until one of its connections has something.

A link whose peer gives no sign of life for ten seconds after this machine wrote on it ends alone too, since a path can forget its connections and tell nobody (TesseraChannelLink lookAt:; TM7's slice 7n). My steps give the signs that the other machines wait for; so a loop that takes longer than that over one pass loses the links that others made to it, and they make them again.

A link that fails is closed alone, and nothing is sent on it: my reporter hears why, the peer sees only the end. Of a link whose connection nobody took it hears nothing, since a peer that is down is normal. Whoever holds a link finds it closed at its next look.

A client with nothing else to do takes openTo:port:role:peerRole:millis:, which waits for the open channel.

I ask my trust to be told of every floor it installs, and close there, before anything more is judged or read, each channel of which the floor refuses either credential. A channel is behind once this machine holds a later credential than the one that opened it, or the other machine has shown a later one on any channel of mine (isBehind:; TM7's slice 7g): whoever keeps it opens its successor before the floor passes it."
Class {
	#name : #TesseraConnections,
	#superclass : #IdentityObject,
	#instVars : [ 'trust', 'pools', 'doors', 'links', 'tendDueAt', 'reporter', 'shown', 'idleMicros' ],
	#category : 'Tessera-Net'
}

{ #category : #bounds }
TesseraConnections class >> openingsPerStep [
	"How many openings end in one step at most (my class comment)."
	^ 4
]

{ #category : #places }
TesseraConnections class >> addressAndPortOf: aPlace [
	"{ address. port } of aPlace (my class comment), the address as NetSocket and NetListener take it, an IPv6 one without its brackets. They judge both; NetError for a String that names no port."
	| var colon address port |
	aPlace isString ifFalse: [ ^ { '127.0.0.1'. aPlace } ].
	colon := aPlace size.
	[ colon > 0 and: [ (aPlace at: colon) ~= $: ] ] whileTrue: [ colon := colon - 1 ].
	port := (aPlace copyFrom: colon + 1 to: aPlace size) asInteger.
	(colon < 2 or: [ port isNil or: [ port < 0 or: [ port printString ~= (aPlace copyFrom: colon + 1 to: aPlace size) ] ] ])
		ifTrue: [ ^ NetError signal: 'no address with its port: ' , aPlace printString ].
	address := aPlace copyFrom: 1 to: colon - 1.
	^ (address first = $[ and: [ address last = $] ])
		ifTrue: [ { address copyFrom: 2 to: address size - 1. port } ]
		ifFalse: [ { address. port } ]
]

{ #category : #places }
TesseraConnections class >> beginAt: aPlace millis: milliseconds [
	"A socket whose connection to aPlace begins now and is made within milliseconds or not at all; nothing is waited for (NetSocket class beginConnectToAddress:port:timeoutMillis:). NetError for a place that was not granted."
	| parts |
	parts := self addressAndPortOf: aPlace.
	^ NetSocket beginConnectToAddress: parts first port: parts last timeoutMillis: milliseconds
]

{ #category : #places }
TesseraConnections class >> connectAt: aPlace millis: milliseconds [
	"A socket connected to aPlace, or nil where nobody takes the connection within milliseconds, waiting for it. NetError for a place that was not granted."
	| parts |
	parts := self addressAndPortOf: aPlace.
	^ NetSocket connectToAddress: parts first port: parts last timeoutMillis: milliseconds
]

{ #category : #places }
TesseraConnections class >> listenerAt: aPlace [
	"A listener at aPlace; port 0, for one the system chooses, on loopback alone. NetError for a place that was not granted, or where somebody listens already."
	| parts |
	parts := self addressAndPortOf: aPlace.
	^ NetListener onAddress: parts first port: parts last
]

{ #category : #'instance creation' }
TesseraConnections class >> trust: aTrust [
	"The connections of a process under aTrust, the pools the profile's (Appendix A, Channels and pending connections), with fewer callers where the process may not open as many connections."
	^ self trust: aTrust pools: (TesseraChannelPools within: NetSocket descriptorLimit)
]

{ #category : #'instance creation' }
TesseraConnections class >> trust: aTrust pools: somePools [
	^ self new setTrust: aTrust pools: somePools
]

{ #category : #waiting }
TesseraConnections class >> wait: someConnections millis: milliseconds [
	"Rest at most milliseconds, or until a connection of someConnections, a sequence of my instances in this process, has something; not at all where one holds more than was taken from it."
	(someConnections anySatisfy: [ :each | each hasArrivals ]) ifTrue: [ ^ self ].
	NetSocket
		readyAmong: (someConnections inject: #() into: [ :all :each | all , each watchedPlaces ])
		timeoutMillis: milliseconds
]

{ #category : #private }
TesseraConnections >> acceptAt: aDoor reading: aReading [
	"Take the connections that wait at aDoor, at most four a step; none is taken while no pending place is free. A machine without a credential that stands opens nothing: it ends them."
	4 timesRepeat: [ | socket link |
		socket := aDoor first acceptTimeout: 0.
		socket isNil ifTrue: [ ^ self ].
		link := [ TesseraChannelLink respond: socket trust: trust admitting: (aDoor at: 2) pools: pools at: aReading ]
			on: TesseraTrustRefused, NetError
			do: [ :e | e return: nil ].
		link isNil
			ifTrue: [ socket close ]
			ifFalse: [
				link watched.
				link whenOpen: (aDoor at: 3).
				link desk: (aDoor at: 4).
				links addLast: link ] ]
]

{ #category : #accessing }
TesseraConnections >> accepted [
	"The open links that peers made, in the order they came."
	^ (links select: [ :each | each isOpen and: [ each isInitiator not ] ]) asArray
]

{ #category : #private }
TesseraConnections >> advanceAt: aReading [
	"Move on the openings that something came for, and end those whose deadline passed; those that ended, well or badly, or whose request for a key was answered, are counted (openingsPerStep), so that a peer who sends its message byte by byte takes nobody's turn. An opening that this machine cannot sign, since its own key pair is gone or its directory of keys fails (TesseraTrustUnavailable), ends alone as well, whoever began it."
	| var ended |
	ended := 0.
	links asArray do: [ :each |
		(each isOpen not and: [ each isClosed not and: [ each hasArrived or: [ each isLateAt: aReading ] ] ]) ifTrue: [ | answered |
			answered := each isDone.
			[ each stepAt: aReading ]
				on: NetError, TesseraFrameError, TesseraTrustRefused, TesseraTrustUnavailable
				do: [ :e | e return: (self end: each because: e) ].
			each isOpen ifTrue: [ self noteOpened: each ].
			(answered not and: [ each isOpen or: [ each isClosed or: [ each isDone ] ] ]) ifTrue: [
				ended := ended + 1.
				ended >= self class openingsPerStep ifTrue: [ ^ self ] ] ] ]
]

{ #category : #ending }
TesseraConnections >> close [
	"Close every link and stop listening."
	links do: [ :each | each close ].
	doors do: [ :door | door first close ].
	links := OrderedCollection new.
	doors := OrderedCollection new
]

{ #category : #'making and accepting' }
TesseraConnections >> connectTo: aMachineId port: aPort role: aRole peerRole: anotherRole millis: milliseconds [
	"A link to aMachineId in the role anotherRole, this machine in the role aRole, over a connection to the place aPort that begins now. Nobody waits: my steps see the connection made and its channel opened, and the opening deadline runs from here. The link closes by itself where nobody takes the connection within milliseconds (TesseraChannelLink isUntaken): a peer that is down is normal. NetError for a place that was not granted; TesseraTrustRefused, and no connection is tried, where this machine holds no credential that stands (§6.5.4, 'Ending')."
	| began link |
	self checkStanding.
	began := self reading.
	link := self newLinkTo: aMachineId over: (self class beginAt: aPort millis: milliseconds) role: aRole peerRole: anotherRole at: began.
	link watched.
	^ link
]

{ #category : #private }
TesseraConnections >> checkStanding [
	(trust stands: trust credential) ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine''s own credential does not stand' ]
]

{ #category : #ending }
TesseraConnections >> end: aLink because: anException [
	"Close aLink alone, and report why, unless nobody took its connection."
	aLink isUntaken ifTrue: [ ^ aLink closeBecause: 'nobody took the connection' ].
	self end: aLink with: anException class name , ': ' , (anException messageText ifNil: [ '' ])
]

{ #category : #ending }
TesseraConnections >> end: aLink with: aString [
	aLink closeBecause: aString.
	reporter isNil ifFalse: [ reporter value: aLink value: aString ]
]

{ #category : #private }
TesseraConnections >> hasArrivals [
	"Whether a link that may be read holds more than was taken from it."
	^ links anySatisfy: [ :each | each isClosed not and: [ each hasArrived and: [ (self holdsBack: each) not ] ] ]
]

{ #category : #'making and accepting' }
TesseraConnections >> listenOn: aPort admitting: aBlock whenOpen: anotherBlock [
	"Listen at the place aPort, on loopback 0 for a port the system chooses, and answer the port. aBlock answers whether this path admits a TesseraChannelContext (TesseraWireRoles); anotherBlock, or nil, is given each link once its channel is open. At most 64 connections of the process are pending at a time, each until its deadline (Appendix A)."
	^ self listenOn: aPort admitting: aBlock whenOpen: anotherBlock desk: nil
]

{ #category : #private }
TesseraConnections >> markArrived [
	"Tell each link that has something, and answer the doors at which a connection waits. What readyAmong: answers stands in the order it was asked in."
	| places found var next waiting |
	places := self watchedPlaces.
	places isEmpty ifTrue: [ ^ #() ].
	found := NetSocket readyAmong: places timeoutMillis: 0.
	next := 1.
	waiting := OrderedCollection new.
	doors do: [ :door |
		(next <= found size and: [ (found at: next) == door first ]) ifTrue: [
			waiting addLast: door.
			next := next + 1 ] ].
	links do: [ :each |
		(next <= found size and: [ (found at: next) == each socket ]) ifTrue: [
			each arrived.
			next := next + 1 ] ].
	^ waiting
]

{ #category : #ending }
TesseraConnections >> meetFloor: aFloor [
	"aFloor was just installed: end each open channel of which it refuses either credential, with whatever had arrived on it (§6.5.4, 'Ending')."
	links asArray do: [ :each |
		(each isOpen and: [ each channel isRefusedBy: aFloor ]) ifTrue: [ self end: each with: 'the floor refuses a credential of this channel' ] ]
]

{ #category : #private }
TesseraConnections >> newLinkTo: aMachineId over: aSocket role: aRole peerRole: anotherRole at: aReading [
	| link |
	link := [ TesseraChannelLink initiate: aSocket trust: trust role: aRole to: aMachineId role: anotherRole pools: pools at: aReading ]
		ifCurtailed: [ aSocket close ].
	links addLast: link.
	^ link
]

{ #category : #accessing }
TesseraConnections >> openCount [
	"How many of my links are open, accepted and made."
	^ links inject: 0 into: [ :sum :each | each isOpen ifTrue: [ sum + 1 ] ifFalse: [ sum ] ]
]

{ #category : #'making and accepting' }
TesseraConnections >> openTo: aMachineId port: aPort role: aRole peerRole: anotherRole millis: milliseconds [
	"The open link to aMachineId, as connectTo:port:role:peerRole:millis: names it, waiting for the connection, at most milliseconds, and until its channel is open: for a client with nothing else to do. nil where nobody takes the connection. A failure is signalled: a NetError where the peer ends it, as it does where it refuses this machine, whose reason it does not say; TesseraTrustRefused where this machine refuses the peer or itself."
	| began socket link |
	self sweep.
	self checkStanding.
	began := self reading.
	socket := self class connectAt: aPort millis: milliseconds.
	socket isNil ifTrue: [ ^ nil ].
	link := self newLinkTo: aMachineId over: socket role: aRole peerRole: anotherRole at: began.
	link openWaiting.
	^ link
]

{ #category : #accessing }
TesseraConnections >> openingCount [
	"How many of my links are still opening."
	^ links inject: 0 into: [ :sum :each | (each isOpen or: [ each isClosed ]) ifTrue: [ sum ] ifFalse: [ sum + 1 ] ]
]

{ #category : #accessing }
TesseraConnections >> pools [
	^ pools
]

{ #category : #messages }
TesseraConnections >> read: someLinks do: aBlock [
	"Value aBlock with a link and a payload for each whole frame that the open links of someLinks hold, at most sixteen of each link. A link on which much waits for its peer is not read before the peer took some of it (holdsBack:). A link that ended, carries a damaged frame (§7.3), or whose message aBlock refuses with a TesseraFrameError or TesseraTrustRefused, is closed alone."
	someLinks asArray do: [ :each |
		(each isOpen and: [ each hasArrived and: [ (self holdsBack: each) not ] ]) ifTrue: [
			[ self readFrom: each do: aBlock ]
				on: NetError, TesseraFrameError, TesseraTrustRefused
				do: [ :e | e return: (self end: each because: e) ] ] ]
]

{ #category : #private }
TesseraConnections >> readFrom: aLink do: aBlock [
	16 timesRepeat: [ | payload |
		payload := aLink nextPayload.
		payload isNil ifTrue: [ ^ self ].
		aBlock value: aLink value: payload.
		(aLink isClosed or: [ aLink isPaused ]) ifTrue: [ ^ self ].
		(self holdsBack: aLink) ifTrue: [ ^ aLink lookAgain ] ].
	aLink lookAgain
]

{ #category : #stepping }
TesseraConnections >> reading [
	"The machine's monotonic timer, in microseconds."
	^ SystemClock monotonicMillis * 1000
]

{ #category : #bounds }
TesseraConnections class >> idleMicros [
	"After how long without a word of its maker the authority and the journal close a channel (endIdleAfter:): three order check intervals, 30 minutes. A machine that stays at the authority asks in each (TesseraCredentialKeeper), so that one which lost two questions keeps its channel."
	^ 3 * TesseraProfile orderCheckIntervalMicros
]

{ #category : #initialization }
TesseraConnections >> endIdleAfter: someMicros [
	"Whether and when an accepted channel on which its maker says nothing is closed; nil, as at first, for never. For a process that others keep channels to and seldom ask: where a path forgot such a channel, nobody closes this half of it, and where nothing is written on it the system never does, so that it would keep its place for ever (TM7's slice 7n). A maker that lives asks more often, or opens another."
	idleMicros := someMicros
]

{ #category : #stepping }
TesseraConnections >> tendAt: aReading [
	"Once a second: the channels whose keys are an hour old get new ones (TesseraChannelLink rekeyIfDueAt:), and each link's silence is looked at (lookAt:), save where this machine made the link and something stands on it that its loop has not read yet, or where a client waits on it by itself. An accepted link that was idle for long ends (endIdleAfter:)."
	aReading >= tendDueAt ifFalse: [ ^ self ].
	tendDueAt := aReading + TesseraChannelLink lookMicros.
	links asArray do: [ :each |
		[ each rekeyIfDueAt: aReading.
		(each isInitiator and: [ each hasArrived ]) ifFalse: [ each lookAt: aReading ].
		(idleMicros notNil and: [ each isInitiator not and: [ each isOpen and: [ each isIdleFor: idleMicros ] ] ]) ifTrue: [ self end: each with: 'idle' ] ] on: NetError do: [ :e | e return: (self end: each because: e) ] ]
]

{ #category : #initialization }
TesseraConnections >> reporter: aBlock [
	"Value aBlock with a link and a text whenever a link ended by a failure or a floor."
	reporter := aBlock
]

{ #category : #initialization }
TesseraConnections >> setTrust: aTrust pools: somePools [
	trust := aTrust.
	pools := somePools.
	doors := OrderedCollection new.
	links := OrderedCollection new.
	tendDueAt := 0.
	idleMicros := nil.
	reporter := nil.
	shown := Dictionary new.
	trust whenFloorRises: [ :floor | self meetFloor: floor ]
]

{ #category : #waiting }
TesseraConnections >> isSending [
	"Whether bytes wait on a link for the peer to take them, which wait:millis: does not tell."
	^ links anySatisfy: [ :each | each hasWaiting and: [ each isClosed not ] ]
]

{ #category : #waiting }
TesseraConnections >> restMillis [
	"In how many milliseconds step has something to do that no peer's bytes tell of, 0 or less for now: the bytes that wait to go, the end of an opening at its deadline, the look at the open channels once a second (tendAt:)."
	| reading |
	self isSending ifTrue: [ ^ 0 ].
	reading := self reading.
	^ links inject: (tendDueAt - reading + 999) // 1000 into: [ :least :each |
		(each isOpen or: [ each isClosed ]) ifTrue: [ least ] ifFalse: [ least min: (each deadline - reading + 999) // 1000 ] ]
]

{ #category : #stepping }
TesseraConnections >> step [
	"One pass over my connections (my class comment)."
	self stepAt: self reading
]

{ #category : #stepping }
TesseraConnections >> stepAt: aReading [
	| waiting |
	self sweep.
	self flushAt: aReading.
	waiting := self markArrived.
	waiting do: [ :door | self acceptAt: door reading: aReading ].
	self advanceAt: aReading.
	self tendAt: aReading
]

{ #category : #private }
TesseraConnections >> sweep [
	"Forget the links that are closed."
	(links anySatisfy: [ :each | each isClosed ]) ifTrue: [ links := links reject: [ :each | each isClosed ] ]
]

{ #category : #accessing }
TesseraConnections >> trust [
	^ trust
]

{ #category : #private }
TesseraConnections >> watchedPlaces [
	"My listeners, then the sockets of my links that may be read: neither closed nor paused nor held back (holdsBack:), whose peers' bytes would keep me from resting."
	^ (doors collect: [ :door | door first ]) asArray , ((links reject: [ :each | each isClosed or: [ each isPaused or: [ self holdsBack: each ] ] ]) collect: [ :each | each socket ]) asArray
]

{ #category : #messages }
TesseraConnections >> write: aPayload to: aLinkOrNil [
	"Send aPayload as one frame, behind what waits on the link already; whether it went or waits. It does not without an open link, and a link that fails, or on which too much waits (TesseraChannelLink waitingMaximum), is closed. TesseraFrameError for a payload beyond the frame bound, the link as it was."
	(aLinkOrNil isNil or: [ aLinkOrNil isOpen not ]) ifTrue: [ ^ false ].
	^ [ aLinkOrNil write: aPayload.
		true ]
		on: NetError
		do: [ :e |
			self end: aLinkOrNil because: e.
			e return: false ]
]

{ #category : #'making and accepting' }
TesseraConnections >> listenOn: aPort admitting: aBlock whenOpen: anotherBlock desk: aDesk [
	"As listenOn:admitting:whenOpen:, and aDesk, where it is not nil, answers the requests to certify a key that come to this port (TesseraChannelLink desk:): the identity authority's alone has one."
	| listener |
	listener := self class listenerAt: aPort.
	[ listener pendingPlaces: TesseraProfile pendingConnectionsBound deadlineMillis: TesseraProfile openingDeadlineMicros // 1000 ] ifCurtailed: [ listener close ].
	doors addLast: { listener. aBlock. anotherBlock. aDesk }.
	^ listener port
]

{ #category : #'making and accepting' }
TesseraConnections >> askAt: aPort millis: milliseconds with: aBlock [
	"A link to the issuer's machine at the place aPort, over a connection that begins now, on which this machine asks for a key to be certified: aBlock is given the block that answers the connection's exporter for a context, and answers the asking (TesseraKeyAsking), told what to ask. My steps move it on, and it closes by itself: isDone once the credential is installed, isUntaken where nobody took the connection within milliseconds, else its failure says why. It needs no credential, since none is presented (§6.5.3, 'Enrollment')."
	| began socket link |
	began := self reading.
	socket := self class beginAt: aPort millis: milliseconds.
	link := [ TesseraChannelLink ask: socket with: (aBlock value: [ :context | socket exporterFor: context ]) at: began ]
		ifCurtailed: [ socket close ].
	link watched.
	links addLast: link.
	^ link
]

{ #category : #credentials }
TesseraConnections >> isBehind: aLink [
	"Whether a channel that opened now in place of aLink's would be bound to a later credential: this machine shows another one than when it opened, or its peer has shown one of a later epoch, on another channel or by the authority's word (TesseraMachineTrust authorities). A floor that passes the earlier one will end it (§6.5.4, 'Ending')."
	| channel its mine authority |
	channel := aLink channel.
	channel isNil ifTrue: [ ^ false ].
	mine := trust credentialRecord.
	(mine notNil and: [ mine identity ~= channel own identity ]) ifTrue: [ ^ true ].
	its := channel peer.
	(shown at: its machineId ifAbsent: [ 0 ]) > its epoch ifTrue: [ ^ true ].
	authority := trust authorityRecord.
	^ authority notNil and: [ authority machineId = its machineId and: [ authority epoch > its epoch ] ]
]

{ #category : #credentials }
TesseraConnections >> noteOpened: aLink [
	"The epoch under which the peer of aLink, just opened, speaks now."
	| its |
	its := aLink channel peer.
	shown at: its machineId put: its epoch
]

{ #category : #private }
TesseraConnections >> flushAt: aReading [
	"Send on each link what waits there, as far as its peer takes it now; one whose peer takes nothing any more ends alone (TesseraChannelLink flushAt:)."
	links do: [ :each |
		(each hasWaiting and: [ each isClosed not ]) ifTrue: [
			[ each flushAt: aReading ] on: NetError do: [ :e | e return: (self end: each because: e) ] ] ]
]

{ #category : #private }
TesseraConnections >> holdsBack: aLink [
	"Whether the peer of aLink is to take what waits for it before it is heard again (§6.5.4, 'A peer that does not read'; the unsent bound, TesseraChannelLink crowdedBytes): whoever asks and does not read takes this machine's memory no further. It holds on either side of a channel; of the side that made one TesseraChannelLink lookAt: then counts no silence."
	^ aLink isCrowded
]

{ #category : #places }
TesseraConnections class >> place: aPlace withPort: aNumber [
	"aPlace with the port aNumber, which a listener there answered, in place of the one it names, which may have been 0."
	| var colon |
	aPlace isString ifFalse: [ ^ aNumber ].
	colon := aPlace size.
	[ (aPlace at: colon) ~= $: ] whileTrue: [ colon := colon - 1 ].
	^ (aPlace copyFrom: 1 to: colon) , aNumber printString
]
