"Fixture (F-34.3-057): a value whose class-side constructor counts its calls by arriving at the
checkpoint #conformanceCountingValueConstructed (ConformanceCountingValue constructedCheckpoint).
A checkpoint arrival is recorded in RuntimeDiagnostics checkpointTrace and survives a
transaction's rollback (ADR-019 B.8, Q.5) — a counter in shared storage would be rolled back
with the attempt that constructed the value —, so the trace counts every call, those inside an
aborted attempt included, and a reconstruction that called the constructor again would show as
one arrival more. Carried as a #completedValue payload (ConformanceValueCarrier), the value is
copied out of an aborted attempt without calling it (ADR-019 L.3)."
Class {
	#name : #ConformanceCountingValue,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #count ],
	#category : 'Conformance-Schemas'
}

{ #category : #'instance creation' }
ConformanceCountingValue class >> count: anInteger [
	"The value with count anInteger; every call arrives at constructedCheckpoint."
	Checkpoint reach: self constructedCheckpoint.
	^ self basicNew setCount: anInteger; complete
]

{ #category : #counting }
ConformanceCountingValue class >> constructedCheckpoint [
	"The checkpoint every call of count: arrives at."
	^ #conformanceCountingValueConstructed
]

{ #category : #initialization }
ConformanceCountingValue >> setCount: anInteger [
	count := anInteger
]

{ #category : #accessing }
ConformanceCountingValue >> count [
	^ count
]
