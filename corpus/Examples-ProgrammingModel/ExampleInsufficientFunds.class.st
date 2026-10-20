"Fixture of example 16 (§33.6 item 16): a domain exception whose escape schema (§19.11.1–19.11.4)
asks for typed reconstruction and declares every stored field it keeps — the message text as
#immutableText, the account as a #survivingReference, the amounts requested and available as
#completedValue — so that across Transaction atomic: the handlers outside receive an instance of
this class carrying them (§19.11.8). Its own methods, such as shortfall, are ordinary behaviour
and work on the reconstruction as on the original. signalContext, a runtime exception-control
field, is the runtime's (§19.11.1)."
Class {
	#name : #ExampleInsufficientFunds,
	#superclass : #Error,
	#instVars : [ 'account', 'requested', 'available' ],
	#escapeSchema : { #tag : #ExampleInsufficientFunds, #delivery : #typed, #fields : { #messageText : #immutableText, #account : #survivingReference, #requested : #completedValue, #available : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleInsufficientFunds class >> account: anAccount requested: aMoney available: anotherMoney [
	^ self new setAccount: anAccount requested: aMoney available: anotherMoney
]

{ #category : #initialization }
ExampleInsufficientFunds >> setAccount: anAccount requested: aMoney available: anotherMoney [
	account := anAccount.
	requested := aMoney.
	available := anotherMoney
]

{ #category : #accessing }
ExampleInsufficientFunds >> account [
	"The account that could not pay: the same object after an abort (a surviving reference,
	§19.4), whose contents the rollback restored."
	^ account
]

{ #category : #accessing }
ExampleInsufficientFunds >> requested [
	^ requested
]

{ #category : #accessing }
ExampleInsufficientFunds >> available [
	^ available
]

{ #category : #accessing }
ExampleInsufficientFunds >> shortfall [
	"How much was missing: ordinary behaviour over the payload (§19.11.8)."
	^ requested - available
]
