"Fixture of example 19 (§33.6 item 19): another module's failure that happens to declare the same
tag name, #PaymentDeclined, with descriptive delivery. Its schema was established independently
of ExamplePaymentDeclined's, so its tag is a different nominal identity (§19.11.2: 'Two
independently established schemas do not acquire the same tag merely because their declared names
match'): a TransactionFailure describing it answers the tag #PaymentDeclined too, and
ExamplePaymentDeclined isDeclined: still tells the two apart."
Class {
	#name : #ExampleLegacyDeclined,
	#superclass : #Error,
	#escapeSchema : { #tag : #PaymentDeclined, #delivery : #descriptive, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Examples-ProgrammingModel'
}
