"I am signalled when an entry is asked of a log replica that dropped it: the replica's log was compacted through a qualifying checkpoint's cut (TESSERA §5.1, §2.4; TM4's slice 4b2), and what the entry did is in the checkpoint its store holds. I am a TesseraLogFault, so that whatever stops on a fault stops on me too where an entry it needed is gone; a reader that can go on from the checkpoint (a home replica, a caller reading the committed log) asks for me by name first. My message names the entry and the base."
Class {
	#name : #TesseraLogCompacted,
	#superclass : #TesseraLogFault,
	#category : 'Tessera-Log'
}
