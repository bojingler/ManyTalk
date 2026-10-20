"Fixture of example 18 (§33.6 item 18): the failure of a reservation the bins cannot fill. Its
escape schema asks for typed reconstruction and declares the reservation as a #completedValue
(§19.11.4): a value encoded with its complete representation (§19.3), which admits no embedded
identity that the receiving boundary refuses — in particular none the aborted attempt allocated.
When the reservation embeds one, the export cannot be faithful, and the failure is delivered
descriptively as a TransactionFailure with the field omitted (§19.11.6, §19.8)."
Class {
	#name : #ExampleReservationRejected,
	#superclass : #Error,
	#instVars : [ 'reservation' ],
	#escapeSchema : { #tag : #ExampleReservationRejected, #delivery : #typed, #fields : { #messageText : #immutableText, #reservation : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleReservationRejected class >> reservation: anExampleReservation [
	^ self new setReservation: anExampleReservation
]

{ #category : #initialization }
ExampleReservationRejected >> setReservation: anExampleReservation [
	reservation := anExampleReservation
]

{ #category : #accessing }
ExampleReservationRejected >> reservation [
	^ reservation
]
