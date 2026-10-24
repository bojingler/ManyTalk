| filters selection var n | filters := #('Conformance-' 'Examples-ProgrammingModel' 'SchedulerTest' 'ActorTest' 'ToolSessionTest>>testOrdersTheAttemptsAsTheirFamiliesTree').
selection := (((TestCase allSubclasses reject: [ :c | c isAbstract ]) asArray sorted: [ :a :b | a name <= b name ])
	collect: [ :c | { c. (c testSelectors select: [ :s | | name | name := c package , '.' , c name , '>>' , s.
		filters anySatisfy: [ :f | name includesSubstring: f ] ]) asArray sorted: [ :a :b | a <= b ] } ])
	select: [ :pair | (pair at: 2) notEmpty ].
n := 0. selection do: [ :pair | n := n + (pair at: 2) size ].
{ selection size. n }
