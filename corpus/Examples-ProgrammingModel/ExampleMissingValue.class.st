"Fixture of example 56 (§33.6 item 56): an error that can be resumed with a value. Its escape schema
says what with, #resumption : #scalar, so that a plan may answer #resume at the boundary of a process or
a transaction (§19.12.2). Without that the standard restart is there for handlers only."
Class {
	#name : #ExampleMissingValue,
	#superclass : #Error,
	#escapeSchema : { #tag : #ExampleMissingValue, #delivery : #typed, #resumption : #scalar, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Examples-ProgrammingModel'
}

{ #category : #testing }
ExampleMissingValue >> isResumable [
	"An Error is not, unless its class says so."
	^ true
]
