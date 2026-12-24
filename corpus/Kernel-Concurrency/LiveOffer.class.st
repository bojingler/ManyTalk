"I am the handle by which a process answers a pending offer of a child that it supervises (spec
§19.12.9; ADR-041 J.5): the child waits at its signal point until I am answered or declined.
description is the OfferDescription. I belong to the supervising process alone: every boundary refuses
me, and another process that holds me nevertheless gets OwnershipError. An offer is answered at most
once.

Only the runtime makes me. No operation of this version does so yet."
Class {
	#name : #LiveOffer,
	#superclass : #IdentityObject,
	#instVars : [ 'record', 'description', 'owner' ],
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
LiveOffer class >> new [
	"A live offer comes from the child that makes it, never from here."
	^ self shouldNotImplement
]

{ #category : #accessing }
LiveOffer >> description [
	"The OfferDescription: what failed, and what may be chosen."
	^ description
]
