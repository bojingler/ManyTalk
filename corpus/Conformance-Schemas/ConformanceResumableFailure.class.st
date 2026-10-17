"Fixture (F-34.3-185): a resumable exception (an Exception, not an Error) with a typed schema.
The original resumes; its typed reconstruction is a fresh identity without resumption authority
(§19.11.8): resume: on it signals ProtectedSemanticsError."
Class {
	#name : #ConformanceResumableFailure,
	#superclass : #Exception,
	#escapeSchema : { #tag : #ConformanceResumableFailure, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'Conformance-Schemas'
}
