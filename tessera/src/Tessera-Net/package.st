"TESSERA between processes, milestone TM3 (the TESSERA session's TM3 design; decisions T28 to T30): frames over loopback connections (hood item H4), each a payload with its length and its checksum C, verified on read (§7.3); the wire forms of a caller's deliveries and of a home's answers, canonical encodings (TCE-1) of the port's own; and a home served to callers in other processes (TesseraNodeServer, TesseraNodeClient). Loopback only, as every connection of ManyTalk is (ADR-008); the security layer comes in TM7 (§6.5)."
Package {
	#name : #'Tessera-Net',
	#requires : [ #'Kernel-Objects', #'Kernel-Values', #'Kernel-Exceptions', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Numbers', #'Kernel-Actors', #'Web-Server', #'Tessera-Encoding', #'Tessera-Trust', #'Tessera-Homes' ]
}
