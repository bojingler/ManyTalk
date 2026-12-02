"I am signalled when a voter, as leader, refuses an entry before effect because the entry's storage class has no room left in its store (TESSERA §2.4, 'Admission is budgeted in bytes and work'; Appendix A, Normal admission and Reserves; TesseraProfile storageLimitOf:quota:): normal admission stops at its high-water mark, so that it never spends what is reserved for reclamation control, readiness and recovery. Nothing is appended and nothing changes; the entry may be proposed again once the store has room, after a checkpoint lets it drop its log's prefix. My message names the class. A home answers a write so refused NotAdmitted(ResourceExhausted) and a read Unavailable(resourceExhausted), and a control transition waits for its next turn. I am no TesseraLogFault: the voter serves on."
Class {
	#name : #TesseraLogExhausted,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraLogExhausted, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Log'
}
