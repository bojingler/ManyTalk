"The host's clocks as SystemClock reads them, so far the continuous clock of the branch TESSERA (ADR-T01 F row H13; slice tessera-hood-clock): read twice it never goes back, and across a wait the monotonic clock times it advances as that clock does, in microseconds. Each reading is bracketed by two readings of the monotonic clock, so that a preemption between them widens the bounds and never fails the test; the slack is Windows' clock tick, 16 ms, at which its interrupt time moves. The wait is a busy one: under manytalk test's reference executor a sleep is virtual and lets no real time pass. That the continuous clock counts the time the machine sleeps no test can show; ADR-T01's notes of the slice give the manual check, and crates/mt-platform/tests/clock.rs checks its zero point against the machine's boot."
Class {
	#name : #SystemClockTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #tests }
SystemClockTest >> testContinuousClockNeverGoesBack [
	| first second |
	first := SystemClock continuousMicros.
	second := SystemClock continuousMicros.
	self assert: first isInteger.
	self assert: first > 0.
	self assert: second >= first
]

{ #category : #tests }
SystemClockTest >> testContinuousClockCountsMicroseconds [
	"30 ms on the monotonic clock, busy-waited, are at least 13 ms on the continuous one and at most the outer brackets' time: the readings' brackets, each widened by a clock tick of 16 ms and the monotonic clock's millisecond."
	| before first start finish second after elapsed |
	before := SystemClock monotonicMillis.
	first := SystemClock continuousMicros.
	start := SystemClock monotonicMillis.
	[ SystemClock monotonicMillis - start < 30 ] whileTrue.
	finish := SystemClock monotonicMillis.
	second := SystemClock continuousMicros.
	after := SystemClock monotonicMillis.
	elapsed := second - first.
	self
		assert: elapsed >= ((finish - start - 1) * 1000 - 16000)
		description: 'the continuous clock advanced ', elapsed printString, ' microseconds in ', (finish - start) printString, ' ms'.
	self
		assert: elapsed <= ((after - before + 1) * 1000 + 16000)
		description: 'the continuous clock advanced ', elapsed printString, ' microseconds in at most ', (after - before) printString, ' ms'
]
