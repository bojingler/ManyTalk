"I am what a home's replica is started with (TESSERA §1.1.2, §6.4.1): its home ID and timeline, the identity of its group's log, the name of its root object's class and the names of the classes its objects may have (a class is no value, so it is named, ADR-T01 B), the reservation of serials the identity authority made for it and the reservation of its effect IDs (§6.4.1: ""Effect IDs come from durable non-reusing reservations""; none when not given, so that effect-producing work is not admitted, AllocationExhausted), the code manifest identity its receipts name (§1.1.6), and the identity authority's credential and floor, as signed bytes, under which it verifies a statement of a session's issuance (§1.4, §6.5.5). A leader allocates from blocks it takes from the reservations (§1.1.1, 'Allocation by term'): blockSerials and blockEffects are a block's size, reserveSerials and reserveEffects what the blocks it holds must still supply before it admits a turn — the most one turn may take —; P0-default-22's values (2^14 and 2^8 a block, 10,000 OIDs and 16 effect IDs a turn) unless a gate run shrinks them (withBlocksOf:effects:reserving:and:). queuePositions and groupBound size the leader's attempt queue and each of its waiting groups (§6.2; 1,024 and 64), which a gate run may scale and must report (Appendix A, Service envelope; withQueueOf:groupsOf:). tickInterval (microseconds) and rateBound (a Fraction) are the ledger of elapsed time's (§1.5): the profile's 60 seconds, which a gate run scales with T_retire and must report, and its timer's rate bound 1.01 (Appendix A, Elapsed-time evidence; withTicksOf:rateBound:). retireAfter is T_retire and inclusionLag the inclusion lag bound, both in microseconds (§1.5; Appendix A: 24 hours and 1 hour), which a gate run may scale — T_retire to no less than 60 seconds — and must report (withRetirementAfter:inclusionLag:). dispositionPeriod (microseconds) and dispositionBound (units of 8 bytes) are those of the records of compacted sessions' dispositions (§1.5; Appendix A: 30 days and 65,536 units), which a gate run may scale — the period to no less than 60 seconds — and must report (withDispositionsFor:bound:)."
Class {
	#name : #TesseraHomeConfiguration,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #home, #timeline, #group, #rootClass, #classNames, #lowSerial, #highSerial, #lowEffect, #highEffect, #manifest, #credential, #floor, #blockSerials, #blockEffects, #reserveSerials, #reserveEffects, #queuePositions, #groupBound, #tickInterval, #rateBound, #retireAfter, #inclusionLag, #dispositionPeriod, #dispositionBound ],
	#equalityKey : [ #home, #timeline, #group, #rootClass, #classNames, #lowSerial, #highSerial, #lowEffect, #highEffect, #manifest, #credential, #floor, #blockSerials, #blockEffects, #reserveSerials, #reserveEffects, #queuePositions, #groupBound, #tickInterval, #rateBound, #retireAfter, #inclusionLag, #dispositionPeriod, #dispositionBound ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraHomeConfiguration class >> home: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange manifest: someBytes credential: credentialBytes floor: floorBytes [
	"A home without effect IDs: effect-producing work is not admitted (AllocationExhausted, §6.4.1)."
	^ self home: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange effects: #(1 0) manifest: someBytes credential: credentialBytes floor: floorBytes
]

{ #category : #accessing }
TesseraHomeConfiguration >> classNames [
	^ classNames
]

{ #category : #accessing }
TesseraHomeConfiguration >> credential [
	^ credential
]

{ #category : #accessing }
TesseraHomeConfiguration >> floor [
	^ floor
]

{ #category : #accessing }
TesseraHomeConfiguration >> group [
	^ group
]

{ #category : #accessing }
TesseraHomeConfiguration >> highSerial [
	^ highSerial
]

{ #category : #accessing }
TesseraHomeConfiguration >> home [
	^ home
]

{ #category : #accessing }
TesseraHomeConfiguration >> lowSerial [
	^ lowSerial
]

{ #category : #accessing }
TesseraHomeConfiguration >> manifest [
	^ manifest
]

{ #category : #accessing }
TesseraHomeConfiguration >> rootClass [
	^ rootClass
]

{ #category : #accessing }
TesseraHomeConfiguration >> timeline [
	^ timeline
]

{ #category : #'instance creation' }
TesseraHomeConfiguration class >> home: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange effects: anEffectRange manifest: someBytes credential: credentialBytes floor: floorBytes [
	"aRange and anEffectRange are { low. high }, as the authority's reservations answer them."
	^ self basicNew
		setHome: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames asArray asReadOnlyCopy serials: aRange effects: anEffectRange manifest: someBytes credential: credentialBytes floor: floorBytes;
		complete
]

{ #category : #accessing }
TesseraHomeConfiguration >> highEffect [
	^ highEffect
]

{ #category : #accessing }
TesseraHomeConfiguration >> lowEffect [
	^ lowEffect
]

{ #category : #initialization }
TesseraHomeConfiguration >> setHome: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange effects: anEffectRange manifest: someBytes credential: credentialBytes floor: floorBytes [
	home := aHome.
	timeline := aTimeline.
	group := aGroup.
	rootClass := aClassName.
	classNames := someClassNames.
	lowSerial := aRange first.
	highSerial := aRange last.
	lowEffect := anEffectRange first.
	highEffect := anEffectRange last.
	manifest := someBytes.
	credential := credentialBytes.
	floor := floorBytes.
	blockSerials := TesseraProfile oidBlock.
	blockEffects := TesseraProfile effectIdBlock.
	reserveSerials := TesseraProfile privateAllocationObjects.
	reserveEffects := TesseraProfile effectsPerRequest.
	queuePositions := TesseraProfile attemptQueuePositions.
	groupBound := TesseraProfile waitingAttemptsPerKey.
	tickInterval := TesseraProfile tickIntervalMicros.
	rateBound := TesseraProfile timerRateBound.
	retireAfter := TesseraProfile retireMicros.
	inclusionLag := TesseraProfile inclusionLagMicros.
	dispositionPeriod := TesseraProfile dispositionPeriodMicros.
	dispositionBound := TesseraProfile dispositionBound
]

{ #category : #copying }
TesseraHomeConfiguration >> withBlocksOf: aSerialCount effects: anEffectCount reserving: aSerialReserve and: anEffectReserve [
	"This configuration with blocks of aSerialCount OIDs and anEffectCount effect IDs, a leader holding aSerialReserve OIDs and anEffectReserve effect IDs before it admits a turn: the shrunk blocks of a gate run (Appendix A, Identity reservations)."
	^ self class basicNew
		setHome: home timeline: timeline group: group root: rootClass classes: classNames serials: { lowSerial. highSerial } effects: { lowEffect. highEffect } manifest: manifest credential: credential floor: floor;
		setBlocksOf: aSerialCount effects: anEffectCount reserving: aSerialReserve and: anEffectReserve;
		setQueueOf: queuePositions groupsOf: groupBound;
		setTicksOf: tickInterval rateBound: rateBound;
		setRetireAfter: retireAfter inclusionLag: inclusionLag;
		setDispositionsFor: dispositionPeriod bound: dispositionBound;
		complete
]

{ #category : #initialization }
TesseraHomeConfiguration >> setBlocksOf: aSerialCount effects: anEffectCount reserving: aSerialReserve and: anEffectReserve [
	blockSerials := aSerialCount.
	blockEffects := anEffectCount.
	reserveSerials := aSerialReserve.
	reserveEffects := anEffectReserve
]

{ #category : #accessing }
TesseraHomeConfiguration >> blockSerials [
	^ blockSerials
]

{ #category : #accessing }
TesseraHomeConfiguration >> blockEffects [
	^ blockEffects
]

{ #category : #accessing }
TesseraHomeConfiguration >> reserveSerials [
	^ reserveSerials
]

{ #category : #accessing }
TesseraHomeConfiguration >> reserveEffects [
	^ reserveEffects
]

{ #category : #copying }
TesseraHomeConfiguration >> withQueueOf: aPositionCount groupsOf: aGroupBound [
	"This configuration with an attempt queue of aPositionCount positions and waiting groups of at most aGroupBound members: the scaled service envelope of a gate run (Appendix A)."
	^ self class basicNew
		setHome: home timeline: timeline group: group root: rootClass classes: classNames serials: { lowSerial. highSerial } effects: { lowEffect. highEffect } manifest: manifest credential: credential floor: floor;
		setBlocksOf: blockSerials effects: blockEffects reserving: reserveSerials and: reserveEffects;
		setQueueOf: aPositionCount groupsOf: aGroupBound;
		setTicksOf: tickInterval rateBound: rateBound;
		setRetireAfter: retireAfter inclusionLag: inclusionLag;
		setDispositionsFor: dispositionPeriod bound: dispositionBound;
		complete
]

{ #category : #initialization }
TesseraHomeConfiguration >> setQueueOf: aPositionCount groupsOf: aGroupBound [
	queuePositions := aPositionCount.
	groupBound := aGroupBound
]

{ #category : #accessing }
TesseraHomeConfiguration >> queuePositions [
	^ queuePositions
]

{ #category : #accessing }
TesseraHomeConfiguration >> groupBound [
	^ groupBound
]

{ #category : #accessing }
TesseraHomeConfiguration >> rateBound [
	"The timer's rate bound against real time; every credited span is divided by it (§1.5)."
	^ rateBound
]

{ #category : #initialization }
TesseraHomeConfiguration >> setTicksOf: someMicros rateBound: aRate [
	tickInterval := someMicros.
	rateBound := aRate
]

{ #category : #accessing }
TesseraHomeConfiguration >> tickInterval [
	"The ledger's tick interval in microseconds (§1.5)."
	^ tickInterval
]

{ #category : #copying }
TesseraHomeConfiguration >> withTicksOf: someMicros rateBound: aRate [
	"This configuration with a tick interval of someMicros microseconds and a timer rate bound of aRate (a number at least 1): a gate run's scaled interval, which it must report (Appendix A, Elapsed-time evidence)."
	^ self class basicNew
		setHome: home timeline: timeline group: group root: rootClass classes: classNames serials: { lowSerial. highSerial } effects: { lowEffect. highEffect } manifest: manifest credential: credential floor: floor;
		setBlocksOf: blockSerials effects: blockEffects reserving: reserveSerials and: reserveEffects;
		setQueueOf: queuePositions groupsOf: groupBound;
		setTicksOf: someMicros rateBound: aRate;
		setRetireAfter: retireAfter inclusionLag: inclusionLag;
		setDispositionsFor: dispositionPeriod bound: dispositionBound;
		complete
]

{ #category : #copying }
TesseraHomeConfiguration >> withRetirementAfter: retireMicros inclusionLag: lagMicros [
	"This configuration with T_retire of retireMicros and an inclusion lag bound of lagMicros microseconds: a gate run's scaled values (T_retire no less than 60 seconds), which it must report (Appendix A)."
	^ self class basicNew
		setHome: home timeline: timeline group: group root: rootClass classes: classNames serials: { lowSerial. highSerial } effects: { lowEffect. highEffect } manifest: manifest credential: credential floor: floor;
		setBlocksOf: blockSerials effects: blockEffects reserving: reserveSerials and: reserveEffects;
		setQueueOf: queuePositions groupsOf: groupBound;
		setTicksOf: tickInterval rateBound: rateBound;
		setRetireAfter: retireMicros inclusionLag: lagMicros;
		setDispositionsFor: dispositionPeriod bound: dispositionBound;
		complete
]

{ #category : #initialization }
TesseraHomeConfiguration >> setRetireAfter: retireMicros inclusionLag: lagMicros [
	retireAfter := retireMicros.
	inclusionLag := lagMicros
]

{ #category : #accessing }
TesseraHomeConfiguration >> retireAfter [
	"T_retire in microseconds (§1.5 condition 3)."
	^ retireAfter
]

{ #category : #accessing }
TesseraHomeConfiguration >> inclusionLag [
	"The inclusion lag bound in microseconds (§1.5)."
	^ inclusionLag
]

{ #category : #copying }
TesseraHomeConfiguration >> withDispositionsFor: periodMicros bound: someUnits [
	"This configuration with a disposition period of periodMicros microseconds and a disposition bound of someUnits units of 8 bytes: a gate run's scaled values (the period no less than 60 seconds), which it must report (Appendix A, Session dispositions)."
	^ self class basicNew
		setHome: home timeline: timeline group: group root: rootClass classes: classNames serials: { lowSerial. highSerial } effects: { lowEffect. highEffect } manifest: manifest credential: credential floor: floor;
		setBlocksOf: blockSerials effects: blockEffects reserving: reserveSerials and: reserveEffects;
		setQueueOf: queuePositions groupsOf: groupBound;
		setTicksOf: tickInterval rateBound: rateBound;
		setRetireAfter: retireAfter inclusionLag: inclusionLag;
		setDispositionsFor: periodMicros bound: someUnits;
		complete
]

{ #category : #initialization }
TesseraHomeConfiguration >> setDispositionsFor: periodMicros bound: someUnits [
	dispositionPeriod := periodMicros.
	dispositionBound := someUnits
]

{ #category : #accessing }
TesseraHomeConfiguration >> dispositionPeriod [
	"The disposition period in microseconds (§1.5; Appendix A: 30 days)."
	^ dispositionPeriod
]

{ #category : #accessing }
TesseraHomeConfiguration >> dispositionBound [
	"The disposition bound in units of 8 bytes (§1.5; Appendix A: 65,536)."
	^ dispositionBound
]
