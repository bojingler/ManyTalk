| pages s0 s1 me | Processor activeProcess name: 'p11steps'.
me := [ :rows | (rows detect: [ :r | (r at: 2) = 'p11steps' ]) at: 6 ].
s0 := me value: RuntimeDiagnostics processes.
pages := Array new: 100.
1 to: 100 do: [ :p | | page | page := Array new: 1000.
	0 to: 124 do: [ :j | | b | b := j * 8.
		page at: b + 1 put: (Array basicNew: 8). page at: b + 2 put: (Array basicNew: 8).
		page at: b + 3 put: (Array basicNew: 8). page at: b + 4 put: (Array basicNew: 8).
		page at: b + 5 put: (Array basicNew: 8). page at: b + 6 put: (Array basicNew: 8).
		page at: b + 7 put: (Array basicNew: 8). page at: b + 8 put: (Array basicNew: 8) ].
	pages at: p put: page ].
s1 := me value: RuntimeDiagnostics processes.
{ s1 - s0 }
