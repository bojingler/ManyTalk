"Fixture of example 19 (§33.6 item 19): the payment module's own failure, whose escape schema asks
for descriptive delivery under the domain tag #PaymentDeclined (#delivery : #descriptive;
§19.11.7): beyond a restricted boundary the module's class does not travel, only a safe
description with the protected tag and the converted payloads — the message text and the
processor's detail as bounded immutable text, the decline code as a scalar. isDeclined: is how
code outside recognises it: by the tag identity, the schema object (§19.11.2), not by the class
and not by the tag's name."
Class {
	#name : #ExamplePaymentDeclined,
	#superclass : #Error,
	#instVars : [ 'code', 'detail' ],
	#escapeSchema : { #tag : #PaymentDeclined, #delivery : #descriptive, #fields : { #messageText : #immutableText, #code : #scalar, #detail : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExamplePaymentDeclined class >> code: anInteger detail: aString [
	^ self new setCode: anInteger detail: aString
]

{ #category : #testing }
ExamplePaymentDeclined class >> isDeclined: aTransactionFailure [
	"Whether aTransactionFailure describes one of my instances: its description carries my
	schema, the protected tag identity (§19.11.2, §19.11.7), whatever other schema shares the tag
	name."
	^ aTransactionFailure description notNil
		and: [ aTransactionFailure description schema == (ExceptionEscapeSchema for: self) ]
]

{ #category : #initialization }
ExamplePaymentDeclined >> setCode: anInteger detail: aString [
	code := anInteger.
	detail := aString
]

{ #category : #accessing }
ExamplePaymentDeclined >> code [
	"The processor's decline code."
	^ code
]

{ #category : #accessing }
ExamplePaymentDeclined >> detail [
	"The processor's response, as long as it came."
	^ detail
]
