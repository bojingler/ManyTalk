"The tests of Tessera-Simulation: the seeded generator is a pure function of its seed, the event queue orders by time and then by arrival, the memory store keeps what it acknowledged, verifies every entry it hands back, refuses past its quota and a second writer, and stops at a damaged entry."
Package {
	#name : #'Tessera-Simulation-Tests',
	#requires : [ #'Tessera-Simulation', #SUnit ]
}
