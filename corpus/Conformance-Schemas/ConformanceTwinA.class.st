"Fixture (F-34.3-173): one of two exception classes declaring #tag : #Twin. The two schemas share
their tagName but are distinct nominal tags (ExceptionEscapeSchema >> tagIdentity, §19.11.2), so a
typed description of mine reconstructs me and is caught by handlers on me alone."
Class {
	#name : #ConformanceTwinA,
	#superclass : #Error,
	#escapeSchema : { #tag : #Twin, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'Conformance-Schemas'
}
