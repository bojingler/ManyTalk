"The spikes of TESSERA's milestone TM0: small executable tests of the design's load-bearing assumptions, run in the live image and from the files, before anything is built on them. Spike (a): a home actor whose turn evaluates a request inside Transaction atomic:, leaves the transaction by an exception that carries the encoded change out as bytes (so the applied state is untouched), waits in the turn for the log's commit, and applies the change. The classes here are fixtures, not the extension; the design record says what each spike showed."
Package {
	#name : #'Tessera-Spikes',
	#requires : [ #'Kernel-Objects', #'Kernel-Exceptions', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Transactions', #'Kernel-Actors', #'Kernel-Concurrency', #SUnit ]
}
