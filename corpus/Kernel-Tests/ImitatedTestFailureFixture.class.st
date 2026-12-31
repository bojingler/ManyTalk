"Fixture of FailedChildrenTest: an Error whose escape schema has the tag name of TestFailure. The protected type tag is
the schema itself (§19.11.2), so this one is another tag, and the exception no failed assertion."
Class {
	#name : #ImitatedTestFailureFixture,
	#superclass : #Error,
	#escapeSchema : { #tag : #TestFailure, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'Kernel-Tests'
}
