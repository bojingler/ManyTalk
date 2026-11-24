"I am signalled when a request ID completed under another binding (TESSERA §1.4, RequestIdConflict): this binding did not run and never will under that ID."
Class {
	#name : #TesseraRequestIdConflict,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraRequestIdConflict, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Requests'
}
