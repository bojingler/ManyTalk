"What an offering child signals in ConformanceOfferTest where the summary of the offer and the delivered
failure differ (§19.12.3): number passes everywhere; resource, a surviving reference, goes to the
recipient of the failure and is withheld from the summary."
Class {
	#name : #ConformanceOfferFailure,
	#superclass : #Error,
	#instVars : [ 'number', 'resource' ],
	#escapeSchema : { #tag : #ConformanceOfferFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #number : #scalar, #resource : #survivingReference }, #summary : { #resource : #absent } },
	#category : 'Conformance-Structured'
}

{ #category : #'instance creation' }
ConformanceOfferFailure class >> number: anInteger resource: anObject [
	^ self new setNumber: anInteger resource: anObject
]

{ #category : #initialization }
ConformanceOfferFailure >> setNumber: anInteger resource: anObject [
	number := anInteger.
	resource := anObject
]

{ #category : #accessing }
ConformanceOfferFailure >> number [
	^ number
]

{ #category : #accessing }
ConformanceOfferFailure >> resource [
	^ resource
]
