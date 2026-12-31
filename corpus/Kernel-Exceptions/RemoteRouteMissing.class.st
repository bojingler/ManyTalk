"I am signalled when a message a stand-in forwards (ADR-T01 D.2, D.5; the decision T10) reaches
RemoteObject class >> remoteForward:arguments:to: itself: no subclass on the way defines a route
for the remote object's class, so no home serves it in this image. I name the class by its name
and the forwarded selector. An Error with a typed escape schema, like my neighbours', so that I
cross a transaction's boundary as myself."
Class {
	#name : #RemoteRouteMissing,
	#superclass : #Error,
	#instVars : [ 'className', 'selector' ],
	#escapeSchema : { #tag : #RemoteRouteMissing, #delivery : #typed, #fields : { #messageText : #immutableText, #className : #completedValue, #selector : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #signalling }
RemoteRouteMissing class >> signalFor: aClass selector: aSelector [
	"ADR-T01 D.2."
	^ self new
		setClassName: aClass name selector: aSelector;
		signal: 'no route serves ' , aClass name , ': #' , aSelector
			, ' forwarded by a stand-in reached RemoteObject class >> remoteForward:arguments:to:'
]

{ #category : #initialization }
RemoteRouteMissing >> setClassName: aSymbol selector: aSelector [
	className := aSymbol.
	selector := aSelector
]

{ #category : #accessing }
RemoteRouteMissing >> className [
	"The name of the remote object's class."
	^ className
]

{ #category : #accessing }
RemoteRouteMissing >> selector [
	"The selector the stand-in forwarded."
	^ selector
]
