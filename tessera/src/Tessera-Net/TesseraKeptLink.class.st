"I keep one channel of this machine to another machine open, for a loop that steps me in each of its passes and never waits (TESSERA §6.5.4; TM7's slice 7g). I make the connection, and make it again where nobody took it, the opening failed or the channel ended, but no sooner than backoffMillis after the last attempt: a channel that stood for longer is made again at once. So one that a floor ended, because the key of either machine was rotated (§6.5.3, 'Key rotation' 6; slice 7h), costs an opening and no wait. So does one that ended for silence, since its path forgot it (TesseraChannelLink lookAt:; slice 7n).

A channel stays bound to the two credentials that opened it, and ends when a floor refuses either. A machine that has renewed should open its channels again before the floor passes the old credential, so that a rise closes nothing still in use (§6.5.4, 'Ending'). So where my channel is behind (TesseraConnections isBehind:), because this machine or the other one shows a later credential by now, I open a second one beside it, and close the first once the second is open. After an attempt at that I wait replaceMillis, should the other machine go on showing the old one.

What I carry are messages that their sender repeats: while my channel is crowded (TesseraChannelLink isCrowded), because the other machine reads slowly or not at all, write: leaves a message out and answers false.

link answers the channel to speak on, or nil; whenOpen: is told of each one that takes this place. reporter is given the words of an attempt that this machine refused."
Class {
	#name : #TesseraKeptLink,
	#superclass : #IdentityObject,
	#instVars : [ 'connections', 'machine', 'port', 'role', 'peerRole', 'link', 'next', 'greeted', 'retryAt', 'replaceAt', 'whenOpen', 'reporter' ],
	#category : 'Tessera-Net'
}

{ #category : #bounds }
TesseraKeptLink class >> backoffMillis [
	"How long after an attempt the next one waits, whatever became of it."
	^ 250
]

{ #category : #bounds }
TesseraKeptLink class >> connectMillis [
	"How long a connection may take to be made, of which nobody waits for: longer than a round trip between any two machines takes, with one packet lost on the way, and short enough that a machine that comes back is found soon after."
	^ 2000
]

{ #category : #bounds }
TesseraKeptLink class >> replaceMillis [
	"How long after an attempt to replace a channel that is behind the next such attempt waits: the two machines take their new credentials one after the other."
	^ 1000
]

{ #category : #'instance creation' }
TesseraKeptLink class >> to: aMachineId port: aPort role: aRole peerRole: anotherRole over: someConnections [
	"The channel to the machine aMachineId in the role anotherRole, listening at the place aPort (TesseraConnections), this machine in the role aRole; not yet tried."
	^ self new setMachine: aMachineId port: aPort role: aRole peerRole: anotherRole connections: someConnections
]

{ #category : #channel }
TesseraKeptLink >> close [
	"Close what I hold; I am not stepped any more."
	link isNil ifFalse: [ link close ].
	next isNil ifFalse: [ next close ].
	link := nil.
	next := nil
]

{ #category : #private }
TesseraKeptLink >> connect [
	^ [ connections connectTo: machine port: port role: role peerRole: peerRole millis: self class connectMillis ]
		on: NetError, TesseraTrustRefused
		do: [ :e |
			reporter isNil ifFalse: [ reporter value: (e messageText ifNil: [ e class name ]) ].
			e return: nil ]
]

{ #category : #stepping }
TesseraKeptLink >> dueAt [
	"When stepAt: tries again to make my channel, on the loop's clock, or nil where I have one or one is being made. A channel that is behind is replaced by the pass that finds it so (stepAt:), which nothing else hastens: the peer takes the old one until then."
	^ (link isNil and: [ next isNil ]) ifTrue: [ retryAt ] ifFalse: [ nil ]
]

{ #category : #testing }
TesseraKeptLink >> isOpen [
	^ link notNil and: [ link isOpen ]
]

{ #category : #channel }
TesseraKeptLink >> link [
	"The link whose channel is mine now, open or still opening; nil where I have none."
	^ link
]

{ #category : #channel }
TesseraKeptLink >> links [
	"What I hold, for whoever reads it: my link, where I have one."
	^ link isNil ifTrue: [ #() ] ifFalse: [ { link } ]
]

{ #category : #accessing }
TesseraKeptLink >> reporter: aBlock [
	reporter := aBlock
]

{ #category : #initialization }
TesseraKeptLink >> setMachine: aMachineId port: aPort role: aRole peerRole: anotherRole connections: someConnections [
	machine := aMachineId.
	port := aPort.
	role := aRole.
	peerRole := anotherRole.
	connections := someConnections.
	link := nil.
	next := nil.
	greeted := nil.
	retryAt := 0.
	replaceAt := 0
]

{ #category : #channel }
TesseraKeptLink >> stepAt: aMillis [
	"Once in each pass, after the connections' step, the loop's clock reading aMillis: see to my channel as my class comment says."
	(link notNil and: [ link isClosed ]) ifTrue: [ link := nil ].
	next isNil ifFalse: [
		next isClosed ifTrue: [ next := nil ] ifFalse: [
			next isOpen ifTrue: [
				link isNil ifFalse: [ link close ].
				link := next.
				next := nil ] ] ].
	(link isNil and: [ next isNil ]) ifTrue: [
		aMillis >= retryAt ifFalse: [ ^ self ].
		retryAt := aMillis + self class backoffMillis.
		link := self connect.
		^ self ].
	self isOpen ifFalse: [ ^ self ].
	greeted == link ifFalse: [
		greeted := link.
		whenOpen isNil ifFalse: [ whenOpen value: link ] ].
	(next isNil and: [ aMillis >= replaceAt and: [ connections isBehind: link ] ]) ifTrue: [
		replaceAt := aMillis + self class replaceMillis.
		next := self connect ]
]

{ #category : #accessing }
TesseraKeptLink >> whenOpen: aBlock [
	"Value aBlock with each link that becomes mine, once its channel is open."
	whenOpen := aBlock
]

{ #category : #channel }
TesseraKeptLink >> write: aPayload [
	"Send aPayload as one frame on my channel; whether it went (TesseraConnections write:to:). It does not where the channel is crowded (TesseraChannelLink isCrowded): what I carry are messages that their sender repeats, and a late one is worth less than a short queue."
	(link notNil and: [ link isCrowded ]) ifTrue: [ ^ false ].
	^ connections write: aPayload to: link
]
