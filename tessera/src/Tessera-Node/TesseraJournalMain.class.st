"I start the non-production journal of a deployment in a process of its own (TM6's slice 6k2; TESSERA §6.4.5 L1778: a test journal and a test recipient, never a production one), class side only: manytalk run --project tessera --kernel corpus --build-dir <journal>/build --data-dir <journal>/data --keys-dir <journal>/keys --no-step-limit --eval 'TesseraJournalMain runJournal: 7404 recipient: #idempotent authorityPort: 7400', its machine admitted in the roles of the journal and of the recipient (TesseraTrustSetup). recordsOn: opens the journal's records in a disk's directory journal (TesseraJournalRecords over a TesseraFileStore), for the process's one writer; runJournal:recipient:authorityPort: does this over the process's data directory (SystemData, hood item H5), does not start without a credential that stands (TesseraCredentialKeeper startOn:suite:at:staying:telling:) or where the continuous clock fails (hood item H13: its notes are timed by it), replays the records (TesseraJournalLoop), listens on its port, writes 'tessera journal ready' on the Transcript, and runs its loop until the process ends. Killed and started again over the same data directory, it answers as it did, what it recorded replayed. Nodes reach it where they are told of it (TesseraNodeMain journal:port:outboxQuota:), a caller's history through TesseraJournalClient."
Class {
	#name : #TesseraJournalMain,
	#superclass : #IdentityObject,
	#category : 'Tessera-Node'
}

{ #category : #configuration }
TesseraJournalMain class >> recordsOn: aDisk [
	"The journal's records in aDisk's directory journal, written by this process alone (incarnation 1 at every start: the writer before it is gone with its process, as the authority's is: TesseraAuthorityMain)."
	^ TesseraJournalRecords on: (TesseraFileStore node: 0 disk: aDisk prefix: 'journal' segmentBytes: 8388608 quota: TesseraJournalRecords quota) incarnation: 1
]

{ #category : #running }
TesseraJournalMain class >> runJournal: aPort recipient: aMode authorityPort: anotherPort [
	"Run the journal and a test recipient of aMode (#idempotent, #nonIdempotent, #seenBeforeCreate) at the place aPort (TesseraConnections), its machine certified by the identity authority that listens on anotherPort, until the process ends; answer how many passes its loop ran."
	| keeper loop |
	SystemClock continuousMicros.
	keeper := TesseraCredentialKeeper startOn: SystemData suite: TesseraSignedSuite new at: anotherPort staying: true telling: [ :why | Transcript show: 'tessera journal: ' , why; cr ].
	loop := TesseraJournalLoop records: (self recordsOn: SystemData) recipient: aMode connections: keeper connections.
	loop keeper: keeper.
	loop listenOn: aPort.
	Transcript show: 'tessera journal ready'; cr.
	^ TesseraNodeLoop run: { loop }
]
