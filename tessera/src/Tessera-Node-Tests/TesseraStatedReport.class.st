"I stand in for a reconciliation (TesseraReconciliation) that reports what a test says, and keep what I was asked (TesseraOldVotersTest)."
Class {
	#name : #TesseraStatedReport,
	#superclass : #IdentityObject,
	#instVars : [ 'report', 'recovered', 'asked', 'sessions' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #'instance creation' }
TesseraStatedReport class >> report: aStructure recovered: aBackup [
	^ self new setReport: aStructure recovered: aBackup
]

{ #category : #accessing }
TesseraStatedReport >> reportOn: aHome issuedIn: aLineage from: low through: high evidence: aDigest since: aBackupOrNil [
	asked := { aHome. aLineage. low. high. aDigest. aBackupOrNil }.
	^ report
]

{ #category : #initialization }
TesseraStatedReport >> sessions: someRuns [
	sessions := someRuns
]

{ #category : #accessing }
TesseraStatedReport >> sessions [
	"Those that the lineage reported about had issued."
	^ sessions
]

{ #category : #accessing }
TesseraStatedReport >> endedOf: aHome since: aBackup from: low through: high [
	"One request under session 11, and the sessions 20 to 22 compacted."
	^ { { { 11. nil. nil } }. { { 20. 22 } } }
]

{ #category : #accessing }
TesseraStatedReport >> asked [
	^ asked
]

{ #category : #accessing }
TesseraStatedReport >> recovered [
	^ recovered
]

{ #category : #initialization }
TesseraStatedReport >> setReport: aStructure recovered: aBackup [
	report := aStructure.
	recovered := aBackup
]
