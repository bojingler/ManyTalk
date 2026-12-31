"The way from one block to another.
Changed from Havlak/BasicBlockEdge.som of ""Are We Fast Yet"": Copyright 2011 Google Inc. (Apache License 2.0;
LICENSES.md)."
Class {
	#name : #HavlakBasicBlockEdge,
	#superclass : #IdentityObject,
	#instVars : [ #from, #to ],
	#category : 'AWFY-Havlak'
}

{ #category : #initialization }
HavlakBasicBlockEdge >> initialize: cfg from: fromName to: toName [
	from := cfg createNode: fromName.
	to := cfg createNode: toName.
	from addOutEdge: to.
	to addInEdge: from.
	cfg addEdge: self
]
