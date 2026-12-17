"I am the records of the non-production journal's process (TesseraJournalLoop; TM6's slice 6k2): TesseraAuthorityJournal's mechanism — each record appended and synced before the call it records is answered, all replayed in order to rebuild the journal and its recipient, one writer at a time — over entries of group 'journal' and the port's own type journalRecord (code 23), in a TesseraFileStore under the prefix journal (the process's data directory, TesseraJournalMain) or a TesseraMemoryStore (inMemory, the tests). Each record is [1, micros, home, target, operation, arguments, answer] (TesseraJournalLoop call:): the continuous clock's microseconds when the journal handled the call, the calling home, 1 for the test journal or 2 for the test recipient, the operation's UTF-8 bytes, and the call's arguments and answer in TesseraJournalWire's tagged form."
Class {
	#name : #TesseraJournalRecords,
	#superclass : #TesseraAuthorityJournal,
	#category : 'Tessera-Node'
}

{ #category : #records }
TesseraJournalRecords class >> group [
	"The log identity of my entries."
	^ 'journal' utf8Encoded
]

{ #category : #records }
TesseraJournalRecords class >> recordType [
	"The log type of my entries: the port's own journalRecord (code 23; TesseraLogEntry typeNames)."
	^ #journalRecord
]
