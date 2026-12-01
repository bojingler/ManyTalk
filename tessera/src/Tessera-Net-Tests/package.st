"The tests of Tessera-Net: a frame carries its payload and refuses a damaged one (§7.3); every delivery and answer of the wire crosses unchanged and a form the wire does not know is refused; and a home served by TesseraNodeServer answers a caller on another connection as its actor answers a caller in its image — a request commits once and its retry answers the same receipt, a strict query reads it (TM3's first slice, decision T21's two parties)."
Package {
	#name : #'Tessera-Net-Tests',
	#requires : [ #'Tessera-Net', #'Tessera-Examples', #'Tessera-Trust', #'Tessera-Encoding', #'Tessera-Homes', #'Kernel-Concurrency', #'Kernel-Shared', #SUnit ]
}
