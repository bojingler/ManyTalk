"A keeper of backups whose two clocks the test sets, the wall's and the one that nobody sets elsewhere."
Class {
	#name : #TesseraClockedBackupKeeper,
	#superclass : #TesseraBackupKeeper,
	#instVars : [ 'clock', 'timer' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraClockedBackupKeeper >> now [
	^ clock
]

{ #category : #running }
TesseraClockedBackupKeeper >> ticks [
	^ timer
]

{ #category : #setting }
TesseraClockedBackupKeeper >> now: someMillis [
	"Both."
	clock := someMillis.
	timer := someMillis
]

{ #category : #setting }
TesseraClockedBackupKeeper >> ticks: someMillis [
	timer := someMillis
]
