"I am the failed outcome of a parallel collection operation — parallelCollect:, parallelDo:,
parallelCollectTransfer: and their under: forms (spec §11.6, §11.9; ADR-018 F.4–F.5): the
callback failures by input position, the operation-level failures apart, and the cancellation
information. A failed transfer collection claims no unit: every escrowed unit was discarded
before I was delivered (§11.9.4)."
Class {
	#name : #CollectionFailure,
	#superclass : #StructuredFailure,
	#category : 'Kernel-Structured'
}
