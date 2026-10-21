"Fixture (F-34.3-017's region-0 leg; ADR-019 D.7, Q.3): a class-side var binding, Current — a
mutable class variable is shared storage of region 0 (§3.4.1, §4.9.1), boundary validated on
every store and, since WS-T2.2, a versioned location under its binding's own orec for ordinary
and transactional accesses alike (ADR-019 D.1, D.7). Its only writer is ConformanceTransferTest >>
testRegionZeroWritesRejectOwnedReferencesBeforeMutation (ADR-014: a var class variable names its
writer); the class-side initialize binds it to nil in the boot phase."
Class {
	#name : #ConformanceSharedBinding,
	#superclass : #IdentityObject,
	#classVars : [ 'var Current' ],
	#category : 'Conformance-Transfer'
}

{ #category : #'class initialization' }
ConformanceSharedBinding class >> initialize [
	"Boot phase: the binding starts empty."
	Current := nil
]

{ #category : #'instance creation' }
ConformanceSharedBinding class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
ConformanceSharedBinding class >> current [
	^ Current
]

{ #category : #accessing }
ConformanceSharedBinding class >> current: anObject [
	"Store anObject into the shared binding: BoundaryViolation before the binding changes unless
	anObject is admissible for repeated sharing (ADR-011 E.3)."
	Current := anObject
]
