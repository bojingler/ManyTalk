"Fixture of the restart offers' tests: a MessageNotUnderstood whose schema names the kind of the
value that its signal may be resumed with from outside. Whether it can be resumed I leave to
MessageNotUnderstood, so its signal offers #resume (§19.12.2)."
Class {
	#name : #ConformanceOfferedNotUnderstood,
	#superclass : #MessageNotUnderstood,
	#escapeSchema : { #tag : #OfferedNotUnderstood, #delivery : #typed, #resumption : #scalar, #fields : { #messageText : #immutableText, #selector : #immutableText }, #omitting : { #signalContext : nil, #message : nil, #receiver : nil } },
	#category : 'Conformance-Schemas'
}
