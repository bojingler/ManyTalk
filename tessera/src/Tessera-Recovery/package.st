"Restoration from backups (TESSERA §6.4.3, §6.4.4; milestone TM9): what a fenced lineage's voters left behind, read once they can write no more (TesseraRetainedVoter), and what that shows — how far their log is committed, which entries are shown not committed, which keys completed, which were provably never admitted, and what stays unknown (TesseraVerdicts, TesseraRetainedKeys). Before that, the backup itself: made from what a voter's store holds, checked against its description and the authority's registration, replayed to its end and put into the empty store of a new voter (TesseraBackup). Pure objects: no actor, no clock, no wire, and nothing here starts an old voter."
Package {
	#name : #'Tessera-Recovery',
	#requires : [ #'Kernel-Objects', #'Kernel-Values', #'Kernel-Exceptions', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Numbers', #'Tessera-Encoding', #'Tessera-Log', #'Tessera-Homes', #'Tessera-Trust' ]
}
