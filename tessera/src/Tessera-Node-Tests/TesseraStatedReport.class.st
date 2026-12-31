"I stand in for a reconciliation (TesseraReconciliation) that reports what a test says, and keep what I was asked (TesseraOldVotersTest)."
Class {
	#name : #TesseraStatedReport,
	#superclass : #IdentityObject,
	#instVars : [ 'report', 'recovered', 'asked' ],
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
