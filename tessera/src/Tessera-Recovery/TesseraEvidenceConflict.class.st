"I am signalled where the retained state of a fenced lineage's voters contradicts itself (TesseraVerdicts): two of them show different entries committed at one index, or hold different entries of one index and term. Raft allows neither, so one of them is not what the deployment's record says it is — a voter that was started again, a copy of another group —, and no verdict is given on any of it: a wrong one would tell a caller something false for good, an absent one leaves OutcomeUnknown (TESSERA §6.4.4). My messageText names the index."
Class {
	#name : #TesseraEvidenceConflict,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraEvidenceConflict, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Recovery'
}
