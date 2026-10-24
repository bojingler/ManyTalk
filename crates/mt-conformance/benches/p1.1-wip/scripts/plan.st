| n me s0 s1 s2 s3 s4 s5 s6 handles var a1 |
Processor activeProcess name: 'p11plan'.
me := [ :rows | (rows detect: [ :r | (r at: 2) = 'p11plan' ]) at: 6 ].
a1 := 1. n := 4000. handles := Array new: n.
s0 := me value: RuntimeDiagnostics processes.
1 to: n do: [ :i | #(a1) asCapturePlan asIndependentPlan ].
s1 := me value: RuntimeDiagnostics processes.
1 to: n do: [ :i | #(a1 a2 a3 a4 a5 a6 a7 a8) asCapturePlan asIndependentPlan ].
s2 := me value: RuntimeDiagnostics processes.
1 to: n do: [ :i | #() asCapturePlan asIndependentPlan ].
s3 := me value: RuntimeDiagnostics processes.
1 to: n do: [ :i | handles at: i put: [ 7 ] future ].
s4 := me value: RuntimeDiagnostics processes.
1 to: n do: [ :i | handles at: i put: ([ a1 ] futureUnder: #(a1)) ].
s5 := me value: RuntimeDiagnostics processes.
1 to: n do: [ :i | i ].
s6 := me value: RuntimeDiagnostics processes.
{ (s1 - s0) // n. (s2 - s1) // n. (s3 - s2) // n. (s4 - s3) // n. (s5 - s4) // n. (s6 - s5) // n }
