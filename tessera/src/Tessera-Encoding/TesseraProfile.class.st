"I hold the values of TESSERA's default execution profile, P0-default-22 (Appendix A, the sizing part), that the port's code uses, class side only: each method answers one value and names its row. The port's own profile (working name MT-P0-1, ADR-T01 G) takes these values and states every difference; until it is published these are the numbers in force. A value changes only by a new profile version, never in place (TESSERA §0.5)."
Class {
	#name : #TesseraProfile,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Encoding'
}

{ #category : #'encoded sizes' }
TesseraProfile class >> bindingBound [
	"Appendix A, Encoded sizes: a binding of at most 8 KiB."
	^ 8192
]

{ #category : #transition }
TesseraProfile class >> dependencyCharge [
	"Appendix A, Transition: 32 bytes for each object in the dependency set."
	^ 32
]

{ #category : #transition }
TesseraProfile class >> effectCharge [
	"Appendix A, Transition: 128 bytes for each effect."
	^ 128
]

{ #category : #effects }
TesseraProfile class >> effectsPerRequest [
	"Appendix A, Effects: at most 16 per request."
	^ 16
]

{ #category : #'encoded sizes' }
TesseraProfile class >> entryBound [
	"Appendix A, Encoded sizes: an entry of at most 1 MiB."
	^ 1048576
]

{ #category : #'encoded sizes' }
TesseraProfile class >> keyBound [
	"Appendix A, Encoded sizes: a request key of at most 1 KiB."
	^ 1024
]

{ #category : #identity }
TesseraProfile class >> profileName [
	"The profile version these values belong to (TESSERA Appendix A)."
	^ 'P0-default-22'
]

{ #category : #'encoded sizes' }
TesseraProfile class >> resultBound [
	"Appendix A, Encoded sizes: a result of at most 64 KiB."
	^ 65536
]

{ #category : #transition }
TesseraProfile class >> transitionBound [
	"Appendix A, Transition: 960 KiB charged to one evaluation."
	^ 983040
]

{ #category : #turns }
TesseraProfile class >> turnWork [
	"Appendix A, Turn work: at most 1,000,000 bytecodes (on ManyTalk: steps, ADR-T01 G item 3)."
	^ 1000000
]

{ #category : #'identity reservations' }
TesseraProfile class >> oidReservation [
	"Appendix A, Identity reservations: OIDs are reserved to a home 2^20 at a time."
	^ 1048576
]

{ #category : #'identity reservations' }
TesseraProfile class >> effectIdReservation [
	"Appendix A, Identity reservations: effect IDs are reserved to a home 2^16 at a time."
	^ 65536
]

{ #category : #sessions }
TesseraProfile class >> sessionLifetimeMillis [
	"Appendix A, Session lifetime T_session: at most 7 days open."
	^ 604800000
]

{ #category : #effects }
TesseraProfile class >> effectBytes [
	"Appendix A, Effects: at most 64 KiB in total per request, which the port reads as the sum of the requests' encoded instructions (edition 16 R8)."
	^ 65536
]
