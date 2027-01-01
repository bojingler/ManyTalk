"An Array with accesses of its own: ElementAccessTest installs basicAt: and basicAt:put: in me and takes them away again. My elements lie behind my variable."
Class {
	#name : #ElementAccessFixture,
	#superclass : #Array,
	#instVars : [ 'label' ],
	#type : #variable,
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
ElementAccessFixture >> second [
	"The second element by my superclass's at:."
	^ super at: 2
]
