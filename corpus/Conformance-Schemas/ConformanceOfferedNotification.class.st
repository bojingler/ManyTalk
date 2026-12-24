"Fixture of the restart offers' tests: a Notification whose schema names the kind of the value that
its signal may be resumed with from outside. Whether it can be resumed I leave to Notification, so
its signal offers #resume (§19.12.2)."
Class {
	#name : #ConformanceOfferedNotification,
	#superclass : #Notification,
	#escapeSchema : { #tag : #OfferedNotification, #delivery : #typed, #resumption : #scalar, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Schemas'
}
