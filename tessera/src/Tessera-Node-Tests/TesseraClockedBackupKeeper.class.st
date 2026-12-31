"A keeper of backups whose wall clock the test sets."
Class {
	#name : #TesseraClockedBackupKeeper,
	#superclass : #TesseraBackupKeeper,
	#instVars : [ 'clock' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraClockedBackupKeeper >> now [
	^ clock
]

{ #category : #setting }
TesseraClockedBackupKeeper >> now: someMillis [
	clock := someMillis
]
