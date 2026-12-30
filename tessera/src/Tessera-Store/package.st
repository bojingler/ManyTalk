"A voter's durable state in files, milestone TM3 (the TESSERA session's TM3 design, slice 3b; TESSERA §2.1, §7.3): TesseraFileStore keeps a node's Raft log as segment files of checksummed records and its term-and-vote record in two copies, each replaced atomically, on a disk — the class SystemData of a process's data directory (hood item H5), or any object with its class-side protocol — and answers TesseraMemoryStore's protocol, so that TesseraRaftNode runs over either. Every record is verified when it is read; a torn tail left by a process killed in an append is cut on open, and any other damage stops the node, which then waits to be rebuilt from its peers (§2.1)."
Package {
	#name : #'Tessera-Store',
	#requires : [ #'Kernel-Objects', #'Kernel-Values', #'Kernel-Exceptions', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Numbers', #'Tessera-Encoding', #'Tessera-Log', #'Tessera-Recovery', #'Tessera-Simulation' ]
}
