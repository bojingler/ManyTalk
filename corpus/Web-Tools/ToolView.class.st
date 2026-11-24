"One view of a browser tab's page that registered what it shows with the dependency registry (ADR-035 K.2, K.3; the administrator's decision D140; slice WS-MV2): its name as the page gave it (changes.watch's view — the browser's lists and panes are 'browser'), its CodeDependent — a dependent of its own, by its session's number and the view (CodeDependent tab:view:notifying:'s form; ToolSession >> dependentOfView:queue:) —, the SharedQueue the registry puts its notices on, which the session's front process drains into changes.changed and changes.gap events, and the CodeAspects it registered last, so that the next changes.watch registers what is new and drops what the view no longer shows. Process-owned: it never leaves the session's front process; only the queue's SharedReference reaches the notifier."
Class {
	#name : #ToolView,
	#superclass : #IdentityObject,
	#instVars : [ 'name', 'dependent', 'queue', 'aspects' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
ToolView class >> named: aString dependent: aCodeDependent queue: aSharedQueue [
	^ self basicNew setName: aString dependent: aCodeDependent queue: aSharedQueue
]

{ #category : #initialization }
ToolView >> setName: aString dependent: aCodeDependent queue: aSharedQueue [
	name := aString.
	dependent := aCodeDependent.
	queue := aSharedQueue.
	aspects := #()
]

{ #category : #accessing }
ToolView >> name [
	"The view's name, as the page gave it."
	^ name
]

{ #category : #accessing }
ToolView >> dependent [
	"The view's CodeDependent."
	^ dependent
]

{ #category : #accessing }
ToolView >> owner [
	"The owner word of the view's dependent, its tab's ('browser session 3')."
	^ dependent owner
]

{ #category : #accessing }
ToolView >> queue [
	"The consumer side of the queue the registry puts the view's notices on."
	^ queue
]

{ #category : #accessing }
ToolView >> aspects [
	"The CodeAspects the view registered last, an Array."
	^ aspects
]

{ #category : #accessing }
ToolView >> aspects: anArray [
	aspects := anArray
]

{ #category : #printing }
ToolView >> printOn: aStream [
	aStream nextPutAll: 'ToolView('; nextPutAll: name; nextPutAll: ', '; print: aspects size; nextPutAll: ' aspects)'
]
