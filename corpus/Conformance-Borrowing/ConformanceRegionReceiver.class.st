"Fixture (F-34.3-258, F-34.3-264): an actor that receives a region in a message — the region of a
transfer unit, which it dissolves, or a shared region, into which it allocates while another
execution lends it."
Class {
	#name : #ConformanceRegionReceiver,
	#superclass : #IdentityObject,
	#category : 'Conformance-Borrowing'
}

{ #category : #turns }
ConformanceRegionReceiver >> dissolve: anEnvelope [
	"The unit's region is this actor's from the acceptance on (§4.17.5); its owner dissolves it."
	anEnvelope unit unseal.
	Checkpoint reach: #dissolved258
]

{ #category : #turns }
ConformanceRegionReceiver >> allocateIn: aSharedRegion log: aLog [
	"Allocate twice under one binding of aSharedRegion: while it is lent and after its return."
	aSharedRegion allocateDuring: [
		Checkpoint reach: #selected264.
		Checkpoint await: #lent264.
		ConformanceBorrowCase
			logEntry: (ConformanceSelectedRegionTest outcomeOf: [ Array new: 1 ])
			in: aLog.
		Checkpoint reach: #refused264.
		Checkpoint await: #returned264.
		ConformanceBorrowCase
			logEntry: (ConformanceSelectedRegionTest outcomeOf: [ Array new: 1 ])
			in: aLog ]
]
