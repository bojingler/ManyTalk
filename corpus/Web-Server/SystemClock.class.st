"The clocks of the host, read through mt-net primitives (PRIMITIVES.md). Reading a clock is an external input (an external effect in the terms of section 30.1); sleeping is a suspension, measured on the scheduler's clock: in real time under manytalk run and manytalk serve and with --parallel, on a virtual clock under manytalk test's reference executor, where a sleep ends as soon as nothing else can run and no service operation is pending, so a test's interleaving replays from its seed (ADR-011 notes WS-K3). Milliseconds throughout, but for the continuous clock's microseconds. The monotonic clock counts from an arbitrary origin and never goes backwards, but stops while the machine sleeps on macOS and Linux; the wall clock counts from the Unix epoch and may jump. On the branch TESSERA (ADR-T01 F row H13; slice tessera-hood-clock) the continuous clock counts microseconds from the machine's boot and keeps counting while the machine sleeps or hibernates, so that readings taken before and after a suspension, or by a process and by its successor on the same machine, compare: a lease holder's timer (TESSERA's Appendix A). Where the platform has no such clock the primitive fails, and so does continuousMicros."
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
SystemClock class >> continuousMicros [
	"Microseconds since the machine's boot on a monotonic clock that keeps counting while the machine sleeps (ADR-T01 F row H13): never less than an earlier reading of the same boot, whichever process took it."
	<primitive: #clockContinuousMicros>
	^ self error: 'no clock that counts through sleep is available'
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
