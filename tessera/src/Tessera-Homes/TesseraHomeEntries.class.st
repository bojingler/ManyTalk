"I build the port's own records of a home's log entries, class side only (decision T17; edition 16 leaves an entry's framing to the implementation, R5.5, R8): type codes from 64 up, which edition 16 does not use. TRN [64, KEY, BIND, outcome, versions, effects, nextSerial, nextEffect] is a keyed request's transition — outcome its RES or REJ (R7), versions the OBJ records (R3) of every object it changed or published in the order of their OIDs, none for a rejection, effects its outbox instructions as [ordinal, effectId, instruction] (§6.4.1: ""requestKey → [(ordinal, effectId, canonicalInstruction), ...]""), none for a rejection, nextSerial and nextEffect the home's counters of OIDs and effect IDs after the turn, so that a burned ID stays burned (§1.1.1, §6.4.1); log type mutationCompletion. GEN [65, homeId, rootOid, versions, nextSerial] publishes the home's root object (§1.1.2); log type installation. OBV [66, OBS] is a logged observation (§2.3; R8's OBS), a status lookup or a strict read; log type strictObservation. Every applied entry advances the home revision (§0.3)."
Class {
	#name : #TesseraHomeEntries,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Homes'
}

{ #category : #records }
TesseraHomeEntries class >> genesisHome: aHome root: anOid versions: someVersions nextSerial: aSerial [
	^ { 65. aHome. anOid. someVersions asArray. aSerial }
]

{ #category : #records }
TesseraHomeEntries class >> observation: anObservation [
	^ { 66. anObservation }
]

{ #category : #records }
TesseraHomeEntries class >> transitionKey: aKey binding: aBinding outcome: anOutcome versions: someVersions effects: someEffects nextSerial: aSerial nextEffect: anEffectSerial [
	^ { 64. aKey. aBinding. anOutcome. someVersions asArray. someEffects asArray. aSerial. anEffectSerial }
]
