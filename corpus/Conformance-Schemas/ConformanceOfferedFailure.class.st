"Fixture of the restart offers' tests (§19.12.3): a typed failure whose fields are references that the
process that receives it may have and that an offer's summary leaves out or keeps. ledger, owner and
witness have an alternative for the summary, #absent, #typeTag and #typeTag; region, footprint and type
have none and are for what a summary may hold. ConformancePayloadFailure has no alternative for its
reference."
Class {
	#name : #ConformanceOfferedFailure,
	#superclass : #Error,
	#instVars : [ 'ledger', 'owner', 'witness', 'region', 'footprint', 'type' ],
	#escapeSchema : { #tag : #OfferedFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #ledger : #survivingReference, #owner : #survivingReference, #witness : #survivingReference, #region : #survivingReference, #footprint : #survivingReference, #type : #survivingReference }, #summary : { #ledger : #absent, #owner : #typeTag, #witness : #typeTag } },
	#category : 'Conformance-Schemas'
}

{ #category : #'instance creation' }
ConformanceOfferedFailure class >> ledger: anObject [
	^ self new setLedger: anObject owner: nil witness: nil
]

{ #category : #'instance creation' }
ConformanceOfferedFailure class >> ledger: anObject owner: another witness: aThird [
	^ self new setLedger: anObject owner: another witness: aThird
]

{ #category : #initialization }
ConformanceOfferedFailure >> setLedger: anObject owner: another witness: aThird [
	ledger := anObject.
	owner := another.
	witness := aThird
]

{ #category : #initialization }
ConformanceOfferedFailure >> region: aDescriptor footprint: aFootprint type: aClass [
	region := aDescriptor.
	footprint := aFootprint.
	type := aClass
]

{ #category : #accessing }
ConformanceOfferedFailure >> ledger [
	^ ledger
]

{ #category : #accessing }
ConformanceOfferedFailure >> owner [
	^ owner
]

{ #category : #accessing }
ConformanceOfferedFailure >> witness [
	^ witness
]
