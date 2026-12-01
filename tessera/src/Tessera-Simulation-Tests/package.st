"The tests of Tessera-Simulation: the seeded generator is a pure function of its seed, the event queue orders by time and then by arrival, the memory store keeps what it acknowledged, verifies every entry it hands back, refuses past its quota and a second writer, and stops at a damaged entry; Raft's voters elect one leader a term and commit by majority; the world's voters survive crashes and partitions; and TESSERA §1.2's example runs on a simulated group of three (TesseraGroupCase), the decisive test of §8 among its cases, with §7.2's receipt, coalescing and stale-read cases and §7.3's crash and corruption cases."
Package {
	#name : #'Tessera-Simulation-Tests',
	#requires : [ #'Tessera-Simulation', #'Tessera-Examples', #'Tessera-Homes-Tests', #'Tessera-Requests', #'Tessera-Authority', #SUnit ]
}
