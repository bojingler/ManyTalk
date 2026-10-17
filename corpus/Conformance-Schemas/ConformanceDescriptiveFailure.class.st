"Fixture (F-34.3-182): a failure whose schema asks for descriptive delivery (#delivery :
#descriptive) under the tag #Described: no typed reconstruction, the description carries the tag
and is delivered as IndependentFailure."
Class {
	#name : #ConformanceDescriptiveFailure,
	#superclass : #Error,
	#escapeSchema : { #tag : #Described, #delivery : #descriptive, #fields : { #messageText : #immutableText } },
	#category : 'Conformance-Schemas'
}
