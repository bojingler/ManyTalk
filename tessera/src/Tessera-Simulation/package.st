"TESSERA's simulated deployment for milestone TM2 (the TESSERA session's design note; TESSERA §2.1, §2.4, §7.2, §7.3, §7.8): the pieces a group of replicas runs on inside one image, deterministic so that a schedule replays — TesseraSeededRandom, a seeded generator that decides faults; TesseraEventQueue, the simulated time's pending events in the order of their time and then of their arrival; TesseraMemoryStore, a node's durable state (entries with their checksums verified on read, the term and vote record, a byte quota, a corruption hook and one writer at a time), which a crash keeps. The network, the clock and the replicas' Raft come in the slices that follow."
Package {
	#name : #'Tessera-Simulation',
	#requires : [ #'Kernel-Objects', #'Kernel-Values', #'Kernel-Exceptions', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Numbers', #'Tessera-Encoding', #'Tessera-Log' ]
}
