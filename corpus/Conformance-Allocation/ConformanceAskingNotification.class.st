"Fixture (F-34.3-505; spec §4.21.9, §5.5.6): a notification whose default action asks. When no
handler accepts me, defaultAction signals a Warning, so that a handler of it runs while my own
signal is still active. A settled descendant creates me; its parent, the holder of the allocation
lease my storage consolidated into, signals me and tries to return that lease in the handler."
Class {
	#name : #ConformanceAskingNotification,
	#superclass : #Notification,
	#category : 'Conformance-Allocation'
}

{ #category : #'default action' }
ConformanceAskingNotification >> defaultAction [
	^ Warning signal: 'the default action of a notification runs'
]
