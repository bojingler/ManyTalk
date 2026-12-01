"The tests of Tessera-Store, over TesseraMemoryDisk, a disk in memory with SystemData's class-side protocol and its path rules, whose faults a test injects: a record cut short (a process killed in an append), a byte damaged, a power loss that keeps only what was synced. The file store keeps what it acknowledged through a reopen, rolls its log over into segments and truncates across them, cuts a torn tail and nothing else, stops at any damage it reads (TESSERA §2.1, §7.3), keeps its term and vote in two copies, and is rebuilt with them; TesseraRaftNode's tests run again over file stores (TesseraRaftNodeOverFilesTest); and the store's cases run again over real files in manytalk test's scratch data directory (TesseraFileStoreOnFilesTest over a TesseraScratchDisk, hood item H5)."
Package {
	#name : #'Tessera-Store-Tests',
	#requires : [ #'Tessera-Store', #'Tessera-Simulation-Tests', #'Web-Server', #SUnit ]
}
