"The clocks of the host, read through mt-net primitives (PRIMITIVES.md). Reading a clock is an external input (an external effect in the terms of section 30.1); sleeping is a suspension, measured on the scheduler's clock: in real time under manytalk run and manytalk serve and with --parallel, on a virtual clock under manytalk test's reference executor, where a sleep ends as soon as nothing else can run and no service operation is pending, so a test's interleaving replays from its seed (ADR-011 notes WS-K3). Milliseconds throughout. The monotonic clock counts from an arbitrary origin and never goes backwards; the wall clock counts from the Unix epoch and may jump."
Class {
	#name : #SystemClock,
	#superclass : #IdentityObject,
	#category : 'Web-Server'
}

{ #category : #primitives }
SystemClock class >> monotonicMillis [
	"Milliseconds on the monotonic clock."
	<primitive: #clockMonotonicMillis>
	^ self error: 'the monotonic clock is unavailable'
]

{ #category : #primitives }
SystemClock class >> wallMillis [
	"Milliseconds since 1970-01-01T00:00:00Z."
	<primitive: #clockWallMillis>
	^ self error: 'the wall clock is unavailable'
]

{ #category : #primitives }
SystemClock class >> sleepMillis: milliseconds [
	"Suspend the calling process for the given time."
	<primitive: #clockSleepMillis>
	^ self error: 'sleeping is unavailable'
]
