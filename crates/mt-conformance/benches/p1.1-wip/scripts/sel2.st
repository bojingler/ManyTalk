| cls sels var ok var failed t0 |
cls := Smalltalk at: #SchedulerTest. sels := cls testSelectors. ok := 0. failed := 0.
t0 := SystemClock monotonicMillis.
sels do: [ :s | | outcome |
	outcome := (Task execute: [ (cls selector: s) runCase. true ]) awaitOutcome.
	outcome isSucceeded ifTrue: [ ok := ok + 1 ] ifFalse: [ failed := failed + 1 ] ].
{ sels size. ok. failed. SystemClock monotonicMillis - t0 }
