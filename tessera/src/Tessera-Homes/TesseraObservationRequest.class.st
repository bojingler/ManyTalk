"I am a request for an observation of publication (TESSERA §2.3, 'Observations of publication'; TM5's slice 5e1), a value that the leader of a staging home, the requester, sends to the leader of the home that the OIDs I name belong to: for each OID, whether anything is published under it in my timeline at the revision of the observation, and whether it is spent there (§1.2 rule 5, 'By an observation of publication at its home').

requester is the staging home's ID, timeline the turn's timeline, oids the OIDs, each 16 bytes, each named once, in the order of the attempts the requester names in queue order (§2.3, 'What a request names'). I take no queue position at the home that receives me and am never QueueFull: it keeps only the latest request of each other home (TesseraPublicationRequests) and answers it with its next observation (TesseraObservationAnswer). A request is resent only when its channel closes or the home's leadership changes, never for time (§2.3, 'One request at a time')."
Class {
	#name : #TesseraObservationRequest,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #requester, #timeline, #oids ],
	#equalityKey : [ #requester, #timeline, #oids ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraObservationRequest class >> requester: aHome timeline: aTimeline oids: someOids [
	^ self basicNew
		setRequester: aHome timeline: aTimeline oids: (someOids asArray collect: [ :each | each asByteArray ]) asReadOnlyCopy;
		complete
]

{ #category : #accessing }
TesseraObservationRequest >> oids [
	^ oids
]

{ #category : #accessing }
TesseraObservationRequest >> requester [
	^ requester
]

{ #category : #private }
TesseraObservationRequest >> setRequester: aHome timeline: aTimeline oids: someOids [
	requester := aHome.
	timeline := aTimeline.
	oids := someOids
]

{ #category : #accessing }
TesseraObservationRequest >> timeline [
	^ timeline
]
