"The tests of Tessera-Recovery (TESSERA §6.4.3, §6.4.4, §7.6; milestone TM9): the verdicts on a fenced lineage's log against the gate's cases by hand, against the cases that the model of crates/mt-conformance computes on its own (TesseraVerdictCases), and against what really happened in random schedules of a group of voters, stopped at any step."
Package {
	#name : #'Tessera-Recovery-Tests',
	#requires : [ #'Tessera-Recovery', #'Tessera-Simulation', #'Tessera-Simulation-Tests', #'Tessera-Store', #'Tessera-Store-Tests', #SUnit ]
}
