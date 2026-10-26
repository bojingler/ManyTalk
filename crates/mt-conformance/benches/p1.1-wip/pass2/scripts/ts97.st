| cls sels |
cls := TaskSchedulingTest.
sels := #(#testAGrandchildInheritsAChangedPriority #testAGrandchildInheritsAChangedPriority).
sels do: [ :s |
	Transcript show: 'run ' , s; cr.
	((Task execute: [ (cls selector: s) runCase. true ]) awaitOutcome) isSucceeded
		ifFalse: [ Transcript show: '  not succeeded'; cr ] ].
#done
