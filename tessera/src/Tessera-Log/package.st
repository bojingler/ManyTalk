"A home's replicated log (TESSERA §2.1, §2.2; ADR-T01 A): its entries, each with its group log identity, term, index, type and payload, and a checksum C verified whenever it is read (the storage fault model of §2.1: a checksum failure stops the replica, nothing is skipped or guessed); the protocol a home's turn proposes an entry through and waits on, and reads the committed prefix through to apply it or to rebuild the home from it. Its first form is one replica in memory, whose proposals commit at once (TM1); a Raft group of replica actors takes its place behind the same protocol (TM2), and durable storage behind the storage seam (TM3)."
Package {
	#name : #'Tessera-Log',
	#requires : [ #'Kernel-Objects', #'Kernel-Values', #'Kernel-Exceptions', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Actors', #'Tessera-Encoding' ]
}
